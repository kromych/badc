//! `format_args!` / `write!` lowering and format-specifier parsing.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;

impl<'a> BodyChecker<'a> {
    pub(super) fn emit_core_fmt_generic_call(
        &mut self,
        core_fmt_mod: usize,
        fn_name: &str,
        w_ty: TypeId,
        args: Vec<HirExpr>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let gfid = *self.sema.modules[core_fmt_mod]
            .generic_fns
            .get(fn_name)
            .ok_or_else(|| {
                RustError::new(
                    Phase::Sema,
                    span,
                    format!("missing built-in `core::fmt::{fn_name}`"),
                )
            })?;
        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
        let mut subst = SubstEnv::default();
        subst.types.insert(String::from("W"), w_ty);
        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::Free(gfid),
            vec![MonoArg::Type(w_ty)],
            tpl.mod_id,
            tpl.file,
            None,
            &tpl.decl,
            &tpl.attrs,
            subst,
            span,
        )?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        Ok(HirExpr {
            kind: HirExprKind::CallDirect { callee: fid, args },
            ty: sig.ret,
            span,
        })
    }

    pub(super) fn check_format_print(
        &mut self,
        stderr: bool,
        newline: bool,
        fmt: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let mut hargs = Vec::with_capacity(args.len());
        for a in args {
            hargs.push(self.check_expr(a, None)?);
        }
        fn is_direct_printf_ty(types: &TypeTable, ty: TypeId) -> bool {
            match types.get(ty) {
                TypeKind::Bool | TypeKind::Char | TypeKind::Int(_) | TypeKind::Float(_) => true,
                TypeKind::Ref { inner: TY_STR, .. } => true,
                TypeKind::Ref { inner, .. } if !types.is_fat_ptr(ty) => {
                    is_direct_printf_ty(types, *inner)
                }
                TypeKind::Ptr { .. } if !types.is_fat_ptr(ty) => true,
                TypeKind::Struct(st) if st.name == "String" && st.size == 24 => true,
                TypeKind::Struct(st)
                    if st.name.starts_with("Box<")
                        && st.fields.len() == 1
                        && st.fields[0].name == "__ptr"
                        && !types.is_fat_ptr(st.fields[0].ty) =>
                {
                    types
                        .deref_inner(st.fields[0].ty)
                        .is_some_and(|i| is_direct_printf_ty(types, i))
                }
                TypeKind::Enum(e) if !e.has_payload => true,
                _ => false,
            }
        }
        fn fmt_has_complex_spec(fmt: &str) -> bool {
            let bs = fmt.as_bytes();
            let mut i = 0;
            while i < bs.len() {
                if bs[i] == b'{' {
                    if i + 1 < bs.len() && bs[i + 1] == b'{' {
                        i += 2;
                        continue;
                    }
                    let start = i + 1;
                    while i < bs.len() && bs[i] != b'}' {
                        i += 1;
                    }
                    let spec = &fmt[start..i.min(bs.len())];
                    if !matches!(spec, "" | ":x" | ":X" | ":p") {
                        return true;
                    }
                    if i < bs.len() {
                        i += 1;
                    }
                } else {
                    i += 1;
                }
            }
            false
        }
        let all_direct = hargs
            .iter()
            .all(|h| is_direct_printf_ty(&self.sema.types, h.ty));
        if hargs.is_empty() || (all_direct && !fmt_has_complex_spec(fmt)) {
            return Ok(HirExpr {
                kind: HirExprKind::FormatPrint(Box::new(HirFormatPrint {
                    stderr,
                    newline,
                    fmt: String::from(fmt),
                    args: hargs,
                })),
                ty: TY_UNIT,
                span,
            });
        }
        if let Some(core_mod) = self.sema.core_mod_id
            && let Some(&str_mod) = self.sema.modules[core_mod].submodules.get("string")
            && let Some(&str_ty) = self.sema.modules[str_mod].types.get("String")
            && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
        {
            let buf_lid =
                self.alloc_local(String::from("__print_fmt_buf"), str_ty, true, false, span);
            let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
            let fmt_call = self.check_format_write_hir(
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Local(buf_lid),
                            ty: str_ty,
                            span,
                        }),
                    },
                    ty: buf_ref_mut,
                    span,
                },
                span,
                newline,
                fmt,
                hargs,
                span,
            )?;
            let print_call = HirExpr {
                kind: HirExprKind::FormatPrint(Box::new(HirFormatPrint {
                    stderr,
                    newline: false,
                    fmt: String::from("{}"),
                    args: vec![HirExpr {
                        kind: HirExprKind::Local(buf_lid),
                        ty: str_ty,
                        span,
                    }],
                })),
                ty: TY_UNIT,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: Box::new(HirPat {
                                    kind: HirPatKind::Binding {
                                        local: buf_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: str_ty,
                                    span,
                                }),
                                init: Some(Box::new(HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: str_new_fid,
                                        args: Vec::new(),
                                    },
                                    ty: str_ty,
                                    span,
                                })),
                                span,
                            },
                            HirStmt::Expr {
                                expr: fmt_call,
                                span,
                            },
                        ],
                        tail: Some(Box::new(print_call)),
                        ty: TY_UNIT,
                        span,
                    }),
                },
                ty: TY_UNIT,
                span,
            });
        }
        Ok(HirExpr {
            kind: HirExprKind::FormatPrint(Box::new(HirFormatPrint {
                stderr,
                newline,
                fmt: String::from(fmt),
                args: hargs,
            })),
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn check_panic_expr(
        &mut self,
        fmt: Option<&str>,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let mut hargs = Vec::with_capacity(args.len());
        for a in args {
            hargs.push(self.check_expr(a, None)?);
        }
        let Some(fmt) = fmt else {
            return Ok(HirExpr {
                kind: HirExprKind::Panic(Box::new(HirPanic {
                    fmt: None,
                    args: hargs,
                })),
                ty: TY_NEVER,
                span,
            });
        };
        fn is_direct_panic_ty(types: &TypeTable, ty: TypeId) -> bool {
            if types.is_str_ref(ty) {
                return true;
            }
            match types.get(ty) {
                TypeKind::Int(_) | TypeKind::Float(_) | TypeKind::Bool | TypeKind::Char => true,
                TypeKind::Ref { inner, .. } if !types.is_fat_ptr(ty) => {
                    is_direct_panic_ty(types, *inner)
                }
                TypeKind::Ptr { .. } if !types.is_fat_ptr(ty) => true,
                TypeKind::Struct(st) if st.name == "String" && st.size == 24 => true,
                _ => false,
            }
        }
        fn fmt_has_complex_spec(fmt: &str) -> bool {
            let bs = fmt.as_bytes();
            let mut i = 0;
            while i < bs.len() {
                if bs[i] == b'{' {
                    if i + 1 < bs.len() && bs[i + 1] == b'{' {
                        i += 2;
                        continue;
                    }
                    let start = i + 1;
                    while i < bs.len() && bs[i] != b'}' {
                        i += 1;
                    }
                    let spec = &fmt[start..i.min(bs.len())];
                    if !matches!(spec, "" | ":x" | ":X" | ":p") {
                        return true;
                    }
                    if i < bs.len() {
                        i += 1;
                    }
                } else {
                    i += 1;
                }
            }
            false
        }
        if self.sema.config.freestanding || self.sema.panic_handler.is_some() {
            return Ok(HirExpr {
                kind: HirExprKind::Panic(Box::new(HirPanic {
                    fmt: Some(String::from(fmt)),
                    args: Vec::new(),
                })),
                ty: TY_NEVER,
                span,
            });
        }
        let all_direct = hargs
            .iter()
            .all(|h| is_direct_panic_ty(&self.sema.types, h.ty));
        if hargs.is_empty() || (all_direct && !fmt_has_complex_spec(fmt)) {
            return Ok(HirExpr {
                kind: HirExprKind::Panic(Box::new(HirPanic {
                    fmt: Some(String::from(fmt)),
                    args: hargs,
                })),
                ty: TY_NEVER,
                span,
            });
        }
        if let Some(core_mod) = self.sema.core_mod_id
            && let Some(&str_mod) = self.sema.modules[core_mod].submodules.get("string")
            && let Some(&str_ty) = self.sema.modules[str_mod].types.get("String")
            && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
        {
            let buf_lid =
                self.alloc_local(String::from("__panic_fmt_buf"), str_ty, true, false, span);
            let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
            let fmt_call = self.check_format_write_hir(
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Local(buf_lid),
                            ty: str_ty,
                            span,
                        }),
                    },
                    ty: buf_ref_mut,
                    span,
                },
                span,
                false,
                fmt,
                hargs,
                span,
            )?;
            let panic_call = HirExpr {
                kind: HirExprKind::Panic(Box::new(HirPanic {
                    fmt: Some(String::from("{}")),
                    args: vec![HirExpr {
                        kind: HirExprKind::Local(buf_lid),
                        ty: str_ty,
                        span,
                    }],
                })),
                ty: TY_NEVER,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: Box::new(HirPat {
                                    kind: HirPatKind::Binding {
                                        local: buf_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: str_ty,
                                    span,
                                }),
                                init: Some(Box::new(HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: str_new_fid,
                                        args: Vec::new(),
                                    },
                                    ty: str_ty,
                                    span,
                                })),
                                span,
                            },
                            HirStmt::Expr {
                                expr: fmt_call,
                                span,
                            },
                        ],
                        tail: Some(Box::new(panic_call)),
                        ty: TY_NEVER,
                        span,
                    }),
                },
                ty: TY_NEVER,
                span,
            });
        }
        Ok(HirExpr {
            kind: HirExprKind::Panic(Box::new(HirPanic {
                fmt: Some(String::from(fmt)),
                args: hargs,
            })),
            ty: TY_NEVER,
            span,
        })
    }

    pub(super) fn check_format_write(
        &mut self,
        target: &Expr,
        newline: bool,
        fmt: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let htarget = self.check_expr(target, None)?;
        let mut hargs = Vec::with_capacity(args.len());
        for a in args {
            hargs.push(self.check_expr(a, None)?);
        }
        self.check_format_write_hir(htarget, target.span, newline, fmt, hargs, span)
    }

    fn check_format_write_hir(
        &mut self,
        mut htarget: HirExpr,
        target_span: Span,
        newline: bool,
        fmt: &str,
        mut checked_args: Vec<HirExpr>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let Some(core_mod) = self.sema.core_mod_id else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "built-in `core` library is unavailable for `write!`",
            ));
        };
        let core_fmt_mod = self.sema.modules[core_mod].submodules["fmt"];
        let fmt_res_ty = self.sema.modules[core_fmt_mod].types["Result"];
        let formatter_ty = self.sema.modules[core_fmt_mod].types["Formatter"];
        let write_tid = self.sema.modules[core_fmt_mod].traits["Write"];
        let display_tid = self.sema.modules[core_fmt_mod].traits["Display"];
        let debug_tid = self.sema.modules[core_fmt_mod].traits["Debug"];
        let binary_tid = self.sema.modules[core_fmt_mod]
            .traits
            .get("Binary")
            .copied();
        let octal_tid = self.sema.modules[core_fmt_mod].traits.get("Octal").copied();
        let lower_hex_tid = self.sema.modules[core_fmt_mod]
            .traits
            .get("LowerHex")
            .copied();
        let upper_hex_tid = self.sema.modules[core_fmt_mod]
            .traits
            .get("UpperHex")
            .copied();
        let pointer_tid = self.sema.modules[core_fmt_mod]
            .traits
            .get("Pointer")
            .copied();
        let lower_exp_tid = self.sema.modules[core_fmt_mod]
            .traits
            .get("LowerExp")
            .copied();
        let upper_exp_tid = self.sema.modules[core_fmt_mod]
            .traits
            .get("UpperExp")
            .copied();

        let (ok_idx, ok_disc, err_idx, err_disc, err_ty) = match self.sema.types.get(fmt_res_ty) {
            TypeKind::Enum(et) => {
                let (oi, ov) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ok")
                    .unwrap();
                let (ei, ev) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Err")
                    .unwrap();
                (oi, ov.discriminant, ei, ev.discriminant, ev.fields[0].ty)
            }
            _ => unreachable!(),
        };

        // If `&T` itself directly implements `core::fmt::Write` or `std::io::Write`
        // (e.g. `impl fmt::Write for &BootLogger`), keep `&T` as `w_ty` and pass `&mut (&T)`
        // rather than stripping the reference to `T`.
        let io_write_tid_pre = self.sema.core_trait_id("io", "Write");
        let direct_ref_write =
            if let TypeKind::Ref { mutable, inner } = *self.sema.types.get(htarget.ty) {
                let self_impls = self
                    .sema
                    .find_trait_impl_method(htarget.ty, "write_str", Some(write_tid))
                    .is_some()
                    || io_write_tid_pre.is_some_and(|iwt| {
                        self.sema
                            .find_trait_impl_method(htarget.ty, "write_all", Some(iwt))
                            .is_some()
                    });
                if !self_impls {
                    false
                } else if !mutable {
                    true
                } else {
                    self.sema
                        .find_trait_impl_method(inner, "write_str", Some(write_tid))
                        .is_none()
                        && io_write_tid_pre.is_none_or(|iwt| {
                            self.sema
                                .find_trait_impl_method(inner, "write_all", Some(iwt))
                                .is_none()
                        })
                }
            } else {
                false
            };
        if !direct_ref_write {
            // Unwrap nested references `&mut (&mut W)` down to a single `&mut W`.
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(htarget.ty).clone()
                && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
            {
                htarget = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(htarget),
                    },
                    ty: inner,
                    span: target_span,
                };
            }
        }
        let (w_ty, w_ref_ty, w_init) = if direct_ref_write {
            let inner = htarget.ty;
            let mut_ref = self.sema.types.intern_ref(true, inner);
            let init = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::AddrOfMut,
                    expr: Box::new(htarget),
                },
                ty: mut_ref,
                span: target_span,
            };
            (inner, mut_ref, init)
        } else {
            match self.sema.types.get(htarget.ty).clone() {
                TypeKind::Ref { inner, .. } => {
                    let mut_ref = self.sema.types.intern_ref(true, inner);
                    let init = if htarget.ty == mut_ref {
                        htarget
                    } else {
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(htarget),
                            },
                            ty: mut_ref,
                            span: target_span,
                        }
                    };
                    (inner, mut_ref, init)
                }
                _ => {
                    let inner = htarget.ty;
                    let mut_ref = self.sema.types.intern_ref(true, inner);
                    let init = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            expr: Box::new(htarget),
                        },
                        ty: mut_ref,
                        span: target_span,
                    };
                    (inner, mut_ref, init)
                }
            }
        };

        let Some((w_imp_idx, w_imp_subst, w_fdecl, w_fattrs, w_mod, w_file)) = self
            .sema
            .find_trait_impl_method(w_ty, "write_str", Some(write_tid))
        else {
            // Fall back to `std::io::Write::write_all` (e.g. `write!(file, ...)`).
            if let Some(io_write_tid) = self.sema.core_trait_id("io", "Write")
                && let Some(str_ty) = self.sema.core_string_ty()
                && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
                && let Some(str_as_bytes_fid) = self.sema.get_inherent_method(str_ty, "as_bytes")
                && let Some((io_imp_idx, io_imp_subst, io_fdecl, io_fattrs, io_m, io_f)) = self
                    .sema
                    .find_trait_impl_method(w_ty, "write_all", Some(io_write_tid))
            {
                let write_all_fid = self.instantiate_trait_method_direct(
                    io_imp_idx,
                    io_imp_subst,
                    &io_fdecl,
                    &io_fattrs,
                    io_m,
                    io_f,
                    w_ty,
                    "write_all",
                    span,
                )?;
                let io_res_ty = self.sema.fn_sigs[write_all_fid.0 as usize].ret;
                let buf_lid =
                    self.alloc_local(String::from("__io_fmt_buf"), str_ty, true, false, span);
                let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
                let buf_ref_immut = self.sema.types.intern_ref(false, str_ty);
                let u8_slice = self.sema.types.intern_slice(TY_U8);
                let u8_slice_ref = self.sema.types.intern_ref(false, u8_slice);
                let fmt_call = self.check_format_write_hir(
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Local(buf_lid),
                                ty: str_ty,
                                span,
                            }),
                        },
                        ty: buf_ref_mut,
                        span,
                    },
                    target_span,
                    newline,
                    fmt,
                    checked_args,
                    span,
                )?;
                let as_bytes_call = HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: str_as_bytes_fid,
                        args: vec![HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Local(buf_lid),
                                    ty: str_ty,
                                    span,
                                }),
                            },
                            ty: buf_ref_immut,
                            span,
                        }],
                    },
                    ty: u8_slice_ref,
                    span,
                };
                let write_all_call = HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: write_all_fid,
                        args: vec![w_init, as_bytes_call],
                    },
                    ty: io_res_ty,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: buf_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: str_ty,
                                        span,
                                    }),
                                    init: Some(Box::new(HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: str_new_fid,
                                            args: Vec::new(),
                                        },
                                        ty: str_ty,
                                        span,
                                    })),
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: fmt_call,
                                    span,
                                },
                            ],
                            tail: Some(Box::new(write_all_call)),
                            ty: io_res_ty,
                            span,
                        }),
                    },
                    ty: io_res_ty,
                    span,
                });
            }
            if matches!(self.sema.types.get(w_ty), TypeKind::DynTrait(_))
                && let Some(str_ty) = self.sema.core_string_ty()
                && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
                && let Some(str_as_str_fid) = self.sema.get_inherent_method(str_ty, "as_str")
                && let Some((slot_idx, (_, _, _))) = self
                    .sema
                    .dyn_vtable_slots(w_ty)
                    .into_iter()
                    .enumerate()
                    .find(|(_, (st, mname, _))| *st == Some(write_tid) && mname == "write_str")
            {
                let buf_lid =
                    self.alloc_local(String::from("__dyn_fmt_buf"), str_ty, true, false, span);
                let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
                let buf_ref_immut = self.sema.types.intern_ref(false, str_ty);
                let str_ref_ty = self.sema.types.intern_ref(false, TY_STR);
                let fmt_call = self.check_format_write_hir(
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Local(buf_lid),
                                ty: str_ty,
                                span,
                            }),
                        },
                        ty: buf_ref_mut,
                        span,
                    },
                    target_span,
                    newline,
                    fmt,
                    checked_args,
                    span,
                )?;
                let fmt_res_ty = fmt_call.ty;
                let as_str_call = HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: str_as_str_fid,
                        args: vec![HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Local(buf_lid),
                                    ty: str_ty,
                                    span,
                                }),
                            },
                            ty: buf_ref_immut,
                            span,
                        }],
                    },
                    ty: str_ref_ty,
                    span,
                };
                let dyn_write_call = HirExpr {
                    kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                        receiver: Box::new(w_init),
                        slot: slot_idx,
                        args: vec![as_str_call],
                        self_param_ty: TY_USIZE,
                        param_tys: vec![str_ref_ty],
                        ret_ty: fmt_res_ty,
                    })),
                    ty: fmt_res_ty,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: buf_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: str_ty,
                                        span,
                                    }),
                                    init: Some(Box::new(HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: str_new_fid,
                                            args: Vec::new(),
                                        },
                                        ty: str_ty,
                                        span,
                                    })),
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: fmt_call,
                                    span,
                                },
                            ],
                            tail: Some(Box::new(dyn_write_call)),
                            ty: fmt_res_ty,
                            span,
                        }),
                    },
                    ty: fmt_res_ty,
                    span,
                });
            }
            if matches!(self.sema.types.get(w_ty), TypeKind::DynTrait(_))
                && let Some(io_write_tid) = self.sema.core_trait_id("io", "Write")
                && let Some(str_ty) = self.sema.core_string_ty()
                && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
                && let Some(str_as_bytes_fid) = self.sema.get_inherent_method(str_ty, "as_bytes")
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Some(io_err_ty) = self.sema.resolve_type_path(
                    &[
                        String::new(),
                        String::from("std"),
                        String::from("io"),
                        String::from("Error"),
                    ],
                    self.mod_id,
                    None,
                )
                && let Ok(io_res_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(TY_UNIT), MonoArg::Type(io_err_ty)],
                    span,
                )
                && let Some((slot_idx, (_, _, _))) = self
                    .sema
                    .dyn_vtable_slots(w_ty)
                    .into_iter()
                    .enumerate()
                    .find(|(_, (st, mname, _))| *st == Some(io_write_tid) && mname == "write_all")
            {
                let buf_lid =
                    self.alloc_local(String::from("__dyn_io_buf"), str_ty, true, false, span);
                let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
                let buf_ref_immut = self.sema.types.intern_ref(false, str_ty);
                let u8_slice = self.sema.types.intern_slice(TY_U8);
                let u8_slice_ref = self.sema.types.intern_ref(false, u8_slice);
                let fmt_call = self.check_format_write_hir(
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Local(buf_lid),
                                ty: str_ty,
                                span,
                            }),
                        },
                        ty: buf_ref_mut,
                        span,
                    },
                    target_span,
                    newline,
                    fmt,
                    checked_args,
                    span,
                )?;
                let as_bytes_call = HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: str_as_bytes_fid,
                        args: vec![HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Local(buf_lid),
                                    ty: str_ty,
                                    span,
                                }),
                            },
                            ty: buf_ref_immut,
                            span,
                        }],
                    },
                    ty: u8_slice_ref,
                    span,
                };
                let dyn_write_call = HirExpr {
                    kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                        receiver: Box::new(w_init),
                        slot: slot_idx,
                        args: vec![as_bytes_call],
                        self_param_ty: TY_USIZE,
                        param_tys: vec![u8_slice_ref],
                        ret_ty: io_res_ty,
                    })),
                    ty: io_res_ty,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: buf_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: str_ty,
                                        span,
                                    }),
                                    init: Some(Box::new(HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: str_new_fid,
                                            args: Vec::new(),
                                        },
                                        ty: str_ty,
                                        span,
                                    })),
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: fmt_call,
                                    span,
                                },
                            ],
                            tail: Some(Box::new(dyn_write_call)),
                            ty: io_res_ty,
                            span,
                        }),
                    },
                    ty: io_res_ty,
                    span,
                });
            }
            if let Some(dm_tid) = self.sema.core_trait_id("ops", "DerefMut")
                && let Some((dm_imp_idx, dm_imp_subst, dm_fdecl, dm_fattrs, dm_mod, dm_file)) = self
                    .sema
                    .find_trait_impl_method(w_ty, "deref_mut", Some(dm_tid))
                && let Ok(dm_fid) = self.instantiate_trait_method_direct(
                    dm_imp_idx,
                    dm_imp_subst,
                    &dm_fdecl,
                    &dm_fattrs,
                    dm_mod,
                    dm_file,
                    w_ty,
                    "deref_mut",
                    span,
                )
            {
                let dm_ret_ty = self.sema.fn_sigs[dm_fid.0 as usize].ret;
                if dm_ret_ty != w_ref_ty {
                    let dm_call = HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: dm_fid,
                            args: vec![w_init],
                        },
                        ty: dm_ret_ty,
                        span: target_span,
                    };
                    return self.check_format_write_hir(
                        dm_call,
                        target_span,
                        newline,
                        fmt,
                        checked_args,
                        span,
                    );
                }
            }
            if let Some(wf_fid) = self.sema.get_inherent_method(w_ty, "write_fmt")
                && let wf_sig = self.sema.fn_sigs[wf_fid.0 as usize].clone()
                && wf_sig.params.len() == 2
                && let Some(str_ty) = self.sema.core_string_ty()
                && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
                && let Some(from_str_fid) = self
                    .sema
                    .get_inherent_method(wf_sig.params[1], "__from_string")
            {
                let buf_lid =
                    self.alloc_local(String::from("__inherent_wf_buf"), str_ty, true, false, span);
                let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
                let fmt_call = self.check_format_write_hir(
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Local(buf_lid),
                                ty: str_ty,
                                span,
                            }),
                        },
                        ty: buf_ref_mut,
                        span,
                    },
                    target_span,
                    newline,
                    fmt,
                    checked_args,
                    span,
                )?;
                let args_val = HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: from_str_fid,
                        args: vec![HirExpr {
                            kind: HirExprKind::Local(buf_lid),
                            ty: str_ty,
                            span,
                        }],
                    },
                    ty: wf_sig.params[1],
                    span,
                };
                let wf_call = HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: wf_fid,
                        args: vec![w_init, args_val],
                    },
                    ty: wf_sig.ret,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: buf_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: str_ty,
                                        span,
                                    }),
                                    init: Some(Box::new(HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: str_new_fid,
                                            args: Vec::new(),
                                        },
                                        ty: str_ty,
                                        span,
                                    })),
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: fmt_call,
                                    span,
                                },
                            ],
                            tail: Some(Box::new(wf_call)),
                            ty: wf_sig.ret,
                            span,
                        }),
                    },
                    ty: wf_sig.ret,
                    span,
                });
            }
            if let TypeKind::DynTrait(dt) = self.sema.types.get(w_ty).clone()
                && let Some((slot_idx, (_, _, Some((fdecl, trait_mod))))) = self
                    .sema
                    .dyn_vtable_slots(w_ty)
                    .into_iter()
                    .enumerate()
                    .find(|(_, (_, mname, _))| mname == "write_fmt")
                && fdecl.params.len() == 2
                && let FnParam::Typed { ty: arg_te, .. } = &fdecl.params[1]
            {
                let subst = self.sema.dyn_trait_subst(&dt);
                self.sema.push_subst(subst);
                let arg_ty = self.sema.resolve_type(arg_te, trait_mod, Some(w_ty)).ok();
                let ret_ty = match &fdecl.ret {
                    Some(rt) => self.sema.resolve_type(rt, trait_mod, Some(w_ty)).ok(),
                    None => Some(TY_UNIT),
                };
                self.sema.pop_subst();
                if let (Some(arg_ty), Some(ret_ty)) = (arg_ty, ret_ty)
                    && let Some(str_ty) = self.sema.core_string_ty()
                    && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
                    && let Some(from_str_fid) =
                        self.sema.get_inherent_method(arg_ty, "__from_string")
                {
                    let buf_lid =
                        self.alloc_local(String::from("__dyn_wf_buf"), str_ty, true, false, span);
                    let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
                    let fmt_call = self.check_format_write_hir(
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Local(buf_lid),
                                    ty: str_ty,
                                    span,
                                }),
                            },
                            ty: buf_ref_mut,
                            span,
                        },
                        target_span,
                        newline,
                        fmt,
                        checked_args,
                        span,
                    )?;
                    let args_val = HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: from_str_fid,
                            args: vec![HirExpr {
                                kind: HirExprKind::Local(buf_lid),
                                ty: str_ty,
                                span,
                            }],
                        },
                        ty: arg_ty,
                        span,
                    };
                    let wf_call = HirExpr {
                        kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                            receiver: Box::new(w_init),
                            slot: slot_idx,
                            args: vec![args_val],
                            self_param_ty: TY_USIZE,
                            param_tys: vec![arg_ty],
                            ret_ty,
                        })),
                        ty: ret_ty,
                        span,
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts: vec![
                                    HirStmt::Let {
                                        pat: Box::new(HirPat {
                                            kind: HirPatKind::Binding {
                                                local: buf_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: str_ty,
                                            span,
                                        }),
                                        init: Some(Box::new(HirExpr {
                                            kind: HirExprKind::CallDirect {
                                                callee: str_new_fid,
                                                args: Vec::new(),
                                            },
                                            ty: str_ty,
                                            span,
                                        })),
                                        span,
                                    },
                                    HirStmt::Expr {
                                        expr: fmt_call,
                                        span,
                                    },
                                ],
                                tail: Some(Box::new(wf_call)),
                                ty: ret_ty,
                                span,
                            }),
                        },
                        ty: ret_ty,
                        span,
                    });
                }
            }
            return Err(RustError::new(
                Phase::Sema,
                target_span,
                format!(
                    "type `{}` does not implement `core::fmt::Write`",
                    self.sema.types.type_name(w_ty)
                ),
            ));
        };
        let write_str_fid = self.instantiate_trait_method_direct(
            w_imp_idx,
            w_imp_subst,
            &w_fdecl,
            &w_fattrs,
            w_mod,
            w_file,
            w_ty,
            "write_str",
            span,
        )?;

        let blk_lid = self.sema.fresh_label_id();
        let w_lid = self.alloc_local(String::from("__fmt_w"), w_ref_ty, false, false, span);
        let mut stmts = vec![HirStmt::Let {
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: w_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: w_ref_ty,
                span,
            }),
            init: Some(Box::new(w_init)),
            span,
        }];

        let mut push_try_step = |this: &mut Self, call: HirExpr| {
            if call.ty == TY_NEVER {
                let cspan = call.span;
                stmts.push(HirStmt::Expr {
                    expr: call,
                    span: cspan,
                });
                return;
            }
            let err_lid = this.alloc_local(String::from("__fmt_e"), err_ty, false, false, span);
            let mexpr = HirExpr {
                kind: HirExprKind::Match(Box::new(HirMatch {
                    scrutinee: Box::new(call),
                    drop_before_else: false,
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                    variant_idx: ok_idx,
                                    discriminant: ok_disc,
                                    fields: Vec::new(),
                                })),
                                ty: fmt_res_ty,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Unit,
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                    variant_idx: err_idx,
                                    discriminant: err_disc,
                                    fields: vec![(
                                        0,
                                        HirPat {
                                            kind: HirPatKind::Binding {
                                                local: err_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: err_ty,
                                            span,
                                        },
                                    )],
                                })),
                                ty: fmt_res_ty,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Break {
                                    label_id: blk_lid,
                                    value: Some(Box::new(HirExpr {
                                        kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                            variant_idx: err_idx,
                                            discriminant: err_disc,
                                            fields: vec![(
                                                0,
                                                HirExpr {
                                                    kind: HirExprKind::Local(err_lid),
                                                    ty: err_ty,
                                                    span,
                                                },
                                            )],
                                        })),
                                        ty: fmt_res_ty,
                                        span,
                                    })),
                                },
                                ty: TY_NEVER,
                                span,
                            },
                            span,
                        },
                    ],
                })),
                ty: TY_UNIT,
                span,
            };
            stmts.push(HirStmt::Expr { expr: mexpr, span });
        };

        let mut full_fmt = String::from(fmt);
        if newline {
            full_fmt.push('\n');
        }
        let segments = parse_fmt_segments(&full_fmt);
        let mut checked_iter = checked_args.drain(..);

        for seg in segments {
            match seg {
                FmtSeg::Lit(s) => {
                    if !s.is_empty() {
                        let call = HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: write_str_fid,
                                args: vec![
                                    HirExpr {
                                        kind: HirExprKind::Local(w_lid),
                                        ty: w_ref_ty,
                                        span,
                                    },
                                    HirExpr {
                                        kind: HirExprKind::StrLit(s),
                                        ty: TY_STR_REF,
                                        span,
                                    },
                                ],
                            },
                            ty: fmt_res_ty,
                            span,
                        };
                        push_try_step(self, call);
                    }
                }
                FmtSeg::Placeholder(spec) => {
                    let Some(raw_ha) = checked_iter.next() else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "not enough arguments for format string in `write!`",
                        ));
                    };
                    let width_hir = if spec.dyn_width {
                        let Some(raw_w) = checked_iter.next() else {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "not enough arguments for dynamic width in `write!`",
                            ));
                        };
                        let hw = self.auto_deref_all(raw_w);
                        if hw.ty == TY_USIZE {
                            hw
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(hw) },
                                ty: TY_USIZE,
                                span,
                            }
                        }
                    } else {
                        HirExpr {
                            kind: HirExprKind::IntLit(spec.width as i128),
                            ty: TY_USIZE,
                            span,
                        }
                    };
                    let prec_hir = if spec.dyn_prec {
                        let Some(raw_p) = checked_iter.next() else {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "not enough arguments for dynamic precision in `write!`",
                            ));
                        };
                        let hp = self.auto_deref_all(raw_p);
                        if hp.ty == TY_I32 {
                            hp
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(hp) },
                                ty: TY_I32,
                                span,
                            }
                        }
                    } else {
                        HirExpr {
                            kind: HirExprKind::IntLit(i128::from(spec.prec.unwrap_or(-1))),
                            ty: TY_I32,
                            span,
                        }
                    };
                    let arg_span = raw_ha.span;
                    let fmt_tid = if spec.debug {
                        Some(debug_tid)
                    } else if spec.hex_lo {
                        lower_hex_tid
                    } else if spec.hex_hi {
                        upper_hex_tid
                    } else if spec.octal {
                        octal_tid
                    } else if spec.binary {
                        binary_tid
                    } else if spec.exp_lo {
                        lower_exp_tid
                    } else if spec.exp_hi {
                        upper_exp_tid
                    } else {
                        Some(display_tid)
                    };
                    let ha = if spec.pointer {
                        raw_ha
                    } else {
                        let mut cur = raw_ha;
                        while let TypeKind::Ref { inner, .. } = *self.sema.types.get(cur.ty) {
                            if self.sema.types.is_unsized(inner) {
                                break;
                            }
                            if !matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                                && fmt_tid.is_some_and(|tid| {
                                    self.sema
                                        .find_trait_impl_method(cur.ty, "fmt", Some(tid))
                                        .is_some()
                                        && self
                                            .sema
                                            .find_trait_impl_method(inner, "fmt", Some(tid))
                                            .is_none()
                                })
                            {
                                break;
                            }
                            let cspan = cur.span;
                            cur = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(cur),
                                },
                                ty: inner,
                                span: cspan,
                            };
                        }
                        cur
                    };
                    let arg_ty = ha.ty;
                    if arg_ty == TY_NEVER {
                        push_try_step(self, ha);
                        continue;
                    }
                    let w_local = HirExpr {
                        kind: HirExprKind::Local(w_lid),
                        ty: w_ref_ty,
                        span,
                    };

                    // Helper closure to call `Display::fmt` or `Debug::fmt` via a Formatter.
                    let emit_trait_fmt =
                        |this: &mut Self,
                         tid: TraitId,
                         val_expr: HirExpr,
                         val_ty: TypeId|
                         -> Result<Option<HirExpr>, RustError> {
                            let dyn_hit = this.peel_to_dyn_ref(val_expr.clone()).and_then(
                                |(dyn_recv, dyn_ty)| {
                                    let slots = this.sema.dyn_vtable_slots(dyn_ty);
                                    slots
                                        .into_iter()
                                        .enumerate()
                                        .find(|(_, (st, mname, _))| {
                                            mname == "fmt" && *st == Some(tid)
                                        })
                                        .map(|(slot_idx, _)| (dyn_recv, slot_idx))
                                },
                            );
                            let reuse_fmtr = w_ty == formatter_ty
                                && !spec.alt
                                && !spec.sign_plus
                                && !spec.zero_pad
                                && spec.width == 0
                                && !spec.dyn_width
                                && spec.align == 0
                                && spec.fill == ' ';
                            if let Some((dyn_recv, slot_idx)) = dyn_hit {
                                let mut inner_stmts = Vec::new();
                                let fmtr_arg = if reuse_fmtr {
                                    HirExpr {
                                        kind: HirExprKind::Local(w_lid),
                                        ty: w_ref_ty,
                                        span,
                                    }
                                } else {
                                    let mk = this.emit_core_fmt_generic_call(
                                        core_fmt_mod,
                                        "__make_formatter_spec",
                                        w_ty,
                                        vec![
                                            HirExpr {
                                                kind: HirExprKind::Local(w_lid),
                                                ty: w_ref_ty,
                                                span,
                                            },
                                            HirExpr {
                                                kind: HirExprKind::BoolLit(spec.alt),
                                                ty: TY_BOOL,
                                                span,
                                            },
                                            width_hir.clone(),
                                            HirExpr {
                                                kind: HirExprKind::IntLit(spec.align as i128),
                                                ty: TY_U8,
                                                span,
                                            },
                                            HirExpr {
                                                kind: HirExprKind::CharLit(spec.fill as u32),
                                                ty: TY_CHAR,
                                                span,
                                            },
                                            HirExpr {
                                                kind: HirExprKind::BoolLit(spec.sign_plus),
                                                ty: TY_BOOL,
                                                span,
                                            },
                                            HirExpr {
                                                kind: HirExprKind::BoolLit(spec.zero_pad),
                                                ty: TY_BOOL,
                                                span,
                                            },
                                        ],
                                        span,
                                    )?;
                                    let f_lid = this.alloc_local(
                                        String::from("__fmt_fmtr"),
                                        formatter_ty,
                                        true,
                                        false,
                                        span,
                                    );
                                    inner_stmts.push(HirStmt::Let {
                                        pat: Box::new(HirPat {
                                            kind: HirPatKind::Binding {
                                                local: f_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: formatter_ty,
                                            span,
                                        }),
                                        init: Some(Box::new(mk)),
                                        span,
                                    });
                                    let f_ref_ty = this.sema.types.intern_ref(true, formatter_ty);
                                    HirExpr {
                                        kind: HirExprKind::Unary {
                                            op: UnaryOp::AddrOfMut,
                                            expr: Box::new(HirExpr {
                                                kind: HirExprKind::Local(f_lid),
                                                ty: formatter_ty,
                                                span,
                                            }),
                                        },
                                        ty: f_ref_ty,
                                        span,
                                    }
                                };
                                let f_ref_ty = this.sema.types.intern_ref(true, formatter_ty);
                                let call = HirExpr {
                                    kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                                        receiver: Box::new(dyn_recv),
                                        slot: slot_idx,
                                        args: vec![fmtr_arg],
                                        self_param_ty: TY_USIZE,
                                        param_tys: vec![f_ref_ty],
                                        ret_ty: fmt_res_ty,
                                    })),
                                    ty: fmt_res_ty,
                                    span,
                                };
                                return Ok(Some(if inner_stmts.is_empty() {
                                    call
                                } else {
                                    HirExpr {
                                        kind: HirExprKind::Block {
                                            label_id: None,
                                            block: Box::new(HirBlock {
                                                stmts: inner_stmts,
                                                tail: Some(Box::new(call)),
                                                ty: fmt_res_ty,
                                                span,
                                            }),
                                        },
                                        ty: fmt_res_ty,
                                        span,
                                    }
                                }));
                            }
                            let (eff_ty, pass_direct) = if this
                                .sema
                                .find_trait_impl_method(val_ty, "fmt", Some(tid))
                                .is_some()
                            {
                                (val_ty, false)
                            } else if let TypeKind::Ref { inner, .. } =
                                this.sema.types.get(val_ty).clone()
                                && this.sema.types.is_unsized(inner)
                                && this
                                    .sema
                                    .find_trait_impl_method(inner, "fmt", Some(tid))
                                    .is_some()
                            {
                                (inner, true)
                            } else {
                                return Ok(None);
                            };
                            let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) =
                                this.sema.find_trait_impl_method(eff_ty, "fmt", Some(tid))
                            else {
                                return Ok(None);
                            };
                            let fmt_fid = this.instantiate_trait_method_direct(
                                imp_idx, imp_subst, &fdecl, &fattrs, fn_mod, fn_file, eff_ty,
                                "fmt", span,
                            )?;
                            let val_ref_ty = this.sema.types.intern_ref(false, eff_ty);
                            let val_ref = if pass_direct {
                                this.coerce_expr(val_expr, val_ref_ty)?
                            } else {
                                HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        expr: Box::new(val_expr),
                                    },
                                    ty: val_ref_ty,
                                    span,
                                }
                            };
                            let mut inner_stmts = Vec::new();
                            let fmtr_arg = if reuse_fmtr {
                                HirExpr {
                                    kind: HirExprKind::Local(w_lid),
                                    ty: w_ref_ty,
                                    span,
                                }
                            } else {
                                let mk = this.emit_core_fmt_generic_call(
                                    core_fmt_mod,
                                    "__make_formatter_spec",
                                    w_ty,
                                    vec![
                                        HirExpr {
                                            kind: HirExprKind::Local(w_lid),
                                            ty: w_ref_ty,
                                            span,
                                        },
                                        HirExpr {
                                            kind: HirExprKind::BoolLit(spec.alt),
                                            ty: TY_BOOL,
                                            span,
                                        },
                                        width_hir.clone(),
                                        HirExpr {
                                            kind: HirExprKind::IntLit(spec.align as i128),
                                            ty: TY_U8,
                                            span,
                                        },
                                        HirExpr {
                                            kind: HirExprKind::CharLit(spec.fill as u32),
                                            ty: TY_CHAR,
                                            span,
                                        },
                                        HirExpr {
                                            kind: HirExprKind::BoolLit(spec.sign_plus),
                                            ty: TY_BOOL,
                                            span,
                                        },
                                        HirExpr {
                                            kind: HirExprKind::BoolLit(spec.zero_pad),
                                            ty: TY_BOOL,
                                            span,
                                        },
                                    ],
                                    span,
                                )?;
                                let f_lid = this.alloc_local(
                                    String::from("__fmtr"),
                                    formatter_ty,
                                    true,
                                    false,
                                    span,
                                );
                                inner_stmts.push(HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: f_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: formatter_ty,
                                        span,
                                    }),
                                    init: Some(Box::new(mk)),
                                    span,
                                });
                                let f_ref_ty = this.sema.types.intern_ref(true, formatter_ty);
                                HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::AddrOfMut,
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Local(f_lid),
                                            ty: formatter_ty,
                                            span,
                                        }),
                                    },
                                    ty: f_ref_ty,
                                    span,
                                }
                            };
                            let call = HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: fmt_fid,
                                    args: vec![val_ref, fmtr_arg],
                                },
                                ty: fmt_res_ty,
                                span,
                            };
                            Ok(Some(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts: inner_stmts,
                                        tail: Some(Box::new(call)),
                                        ty: fmt_res_ty,
                                        span,
                                    }),
                                },
                                ty: fmt_res_ty,
                                span,
                            }))
                        };

                    let has_width = spec.width > 0 || spec.dyn_width;
                    let is_prim_pad_target = !spec.debug
                        && !spec.pointer
                        && ((self.sema.types.is_int(arg_ty) && !spec.exp_lo && !spec.exp_hi)
                            || (self.sema.types.is_float(arg_ty)
                                && !spec.hex_lo
                                && !spec.hex_hi
                                && !spec.octal
                                && !spec.binary)
                            || ((arg_ty == TY_CHAR || arg_ty == TY_BOOL)
                                && !spec.hex_lo
                                && !spec.hex_hi
                                && !spec.octal
                                && !spec.binary
                                && !spec.exp_lo
                                && !spec.exp_hi));
                    let need_outer_pad = has_width
                        && is_prim_pad_target
                        && (spec.align != 0
                            || spec.fill != ' '
                            || self.sema.types.is_float(arg_ty)
                            || arg_ty == TY_CHAR
                            || arg_ty == TY_BOOL);
                    let outer_pad_ctx = if need_outer_pad
                        && let Some(str_ty) = self.sema.core_string_ty()
                        && let Some(str_new_fid) = self.sema.get_inherent_method(str_ty, "new")
                        && let Some(str_as_str_fid) =
                            self.sema.get_inherent_method(str_ty, "as_str")
                    {
                        let pad_buf_lid = self.alloc_local(
                            String::from("__fmt_pad_buf"),
                            str_ty,
                            true,
                            false,
                            span,
                        );
                        let buf_ref_mut = self.sema.types.intern_ref(true, str_ty);
                        let buf_ref_immut = self.sema.types.intern_ref(false, str_ty);
                        Some((
                            str_ty,
                            str_new_fid,
                            str_as_str_fid,
                            pad_buf_lid,
                            buf_ref_mut,
                            buf_ref_immut,
                        ))
                    } else {
                        None
                    };
                    let (prim_w_ty, prim_w_local, prim_width_hir, prim_zero_pad) =
                        if let Some((str_ty, _, _, pad_buf_lid, buf_ref_mut, _)) = outer_pad_ctx {
                            (
                                str_ty,
                                HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::AddrOfMut,
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Local(pad_buf_lid),
                                            ty: str_ty,
                                            span,
                                        }),
                                    },
                                    ty: buf_ref_mut,
                                    span,
                                },
                                HirExpr {
                                    kind: HirExprKind::IntLit(0),
                                    ty: TY_USIZE,
                                    span,
                                },
                                false,
                            )
                        } else {
                            (w_ty, w_local.clone(), width_hir.clone(), spec.zero_pad)
                        };

                    let step_call = if spec.debug {
                        if let Some(c) = emit_trait_fmt(self, debug_tid, ha.clone(), arg_ty)? {
                            c
                        } else if self.sema.types.is_str_ref(arg_ty)
                            && spec.width == 0
                            && !spec.dyn_width
                        {
                            HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: write_str_fid,
                                    args: vec![w_local, ha],
                                },
                                ty: fmt_res_ty,
                                span,
                            }
                        } else if arg_ty == TY_CHAR {
                            self.emit_core_fmt_generic_call(
                                core_fmt_mod,
                                "__write_char",
                                w_ty,
                                vec![w_local, ha],
                                span,
                            )?
                        } else if arg_ty == TY_BOOL {
                            self.emit_core_fmt_generic_call(
                                core_fmt_mod,
                                "__write_bool",
                                w_ty,
                                vec![w_local, ha],
                                span,
                            )?
                        } else if arg_ty == TY_F32 {
                            self.emit_core_fmt_generic_call(
                                core_fmt_mod,
                                "__write_f32",
                                w_ty,
                                vec![
                                    w_local,
                                    ha,
                                    HirExpr {
                                        kind: HirExprKind::IntLit(-1),
                                        ty: TY_I32,
                                        span,
                                    },
                                ],
                                span,
                            )?
                        } else if self.sema.types.is_float(arg_ty) {
                            let fv = if arg_ty == TY_F64 {
                                ha
                            } else {
                                HirExpr {
                                    kind: HirExprKind::Cast { expr: Box::new(ha) },
                                    ty: TY_F64,
                                    span,
                                }
                            };
                            self.emit_core_fmt_generic_call(
                                core_fmt_mod,
                                "__write_f64",
                                w_ty,
                                vec![
                                    w_local,
                                    fv,
                                    HirExpr {
                                        kind: HirExprKind::IntLit(-1),
                                        ty: TY_I32,
                                        span,
                                    },
                                ],
                                span,
                            )?
                        } else if self.sema.types.is_signed_int(arg_ty) {
                            let iv = if arg_ty == TY_I64 {
                                ha
                            } else {
                                HirExpr {
                                    kind: HirExprKind::Cast { expr: Box::new(ha) },
                                    ty: TY_I64,
                                    span,
                                }
                            };
                            self.emit_core_fmt_generic_call(
                                core_fmt_mod,
                                "__write_i64_dec",
                                w_ty,
                                vec![
                                    w_local,
                                    iv,
                                    HirExpr {
                                        kind: HirExprKind::IntLit(0),
                                        ty: TY_USIZE,
                                        span,
                                    },
                                    HirExpr {
                                        kind: HirExprKind::BoolLit(false),
                                        ty: TY_BOOL,
                                        span,
                                    },
                                ],
                                span,
                            )?
                        } else if self.sema.types.is_int(arg_ty) {
                            let uv = if arg_ty == TY_U64 {
                                ha
                            } else {
                                HirExpr {
                                    kind: HirExprKind::Cast { expr: Box::new(ha) },
                                    ty: TY_U64,
                                    span,
                                }
                            };
                            self.emit_core_fmt_generic_call(
                                core_fmt_mod,
                                "__write_u64_dec",
                                w_ty,
                                vec![
                                    w_local,
                                    uv,
                                    HirExpr {
                                        kind: HirExprKind::IntLit(0),
                                        ty: TY_USIZE,
                                        span,
                                    },
                                    HirExpr {
                                        kind: HirExprKind::BoolLit(false),
                                        ty: TY_BOOL,
                                        span,
                                    },
                                ],
                                span,
                            )?
                        } else {
                            return Err(RustError::new(
                                Phase::Sema,
                                arg_span,
                                format!(
                                    "type `{}` does not implement `core::fmt::Debug`",
                                    self.sema.types.type_name(arg_ty)
                                ),
                            ));
                        }
                    } else if (spec.hex_lo || spec.hex_hi) && matches!(arg_ty, TY_U128 | TY_I128) {
                        let u128_val = if arg_ty == TY_U128 {
                            ha
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: TY_U128,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            "__write_u128_hex",
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                u128_val,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(spec.alt),
                                    ty: TY_BOOL,
                                    span,
                                },
                                HirExpr {
                                    kind: HirExprKind::BoolLit(spec.hex_hi),
                                    ty: TY_BOOL,
                                    span,
                                },
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if (spec.hex_lo || spec.hex_hi) && self.sema.types.is_int(arg_ty) {
                        // Zero-extend signed sub-64-bit integers via their same-width unsigned type
                        // so `(-1i32)` formats as `0xffffffff`, matching Rust `LowerHex`.
                        let unsigned_same = match self.sema.types.int_kind(arg_ty) {
                            Some(IntKind::I8) => Some(TY_U8),
                            Some(IntKind::I16) => Some(TY_U16),
                            Some(IntKind::I32) => Some(TY_U32),
                            _ => None,
                        };
                        let step1 = match unsigned_same {
                            Some(ut) => HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: ut,
                                span,
                            },
                            None => ha,
                        };
                        let u64_val = if step1.ty == TY_U64 {
                            step1
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(step1),
                                },
                                ty: TY_U64,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            "__write_u64_hex",
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                u64_val,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(spec.alt),
                                    ty: TY_BOOL,
                                    span,
                                },
                                HirExpr {
                                    kind: HirExprKind::BoolLit(spec.hex_hi),
                                    ty: TY_BOOL,
                                    span,
                                },
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if (spec.octal || spec.binary) && matches!(arg_ty, TY_U128 | TY_I128) {
                        let u128_val = if arg_ty == TY_U128 {
                            ha
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: TY_U128,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.octal {
                                "__write_u128_oct"
                            } else {
                                "__write_u128_bin"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                u128_val,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(spec.alt),
                                    ty: TY_BOOL,
                                    span,
                                },
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if (spec.octal || spec.binary) && self.sema.types.is_int(arg_ty) {
                        let unsigned_same = match self.sema.types.get(arg_ty) {
                            TypeKind::Int(IntKind::I8) => Some(TY_U8),
                            TypeKind::Int(IntKind::I16) => Some(TY_U16),
                            TypeKind::Int(IntKind::I32) => Some(TY_U32),
                            TypeKind::Int(IntKind::I64) => Some(TY_U64),
                            TypeKind::Int(IntKind::Isize) => Some(TY_USIZE),
                            _ => None,
                        };
                        let step1 = match unsigned_same {
                            Some(ut) => HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: ut,
                                span,
                            },
                            None => ha,
                        };
                        let u64_val = if step1.ty == TY_U64 {
                            step1
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(step1),
                                },
                                ty: TY_U64,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.octal {
                                "__write_u64_oct"
                            } else {
                                "__write_u64_bin"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                u64_val,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(spec.alt),
                                    ty: TY_BOOL,
                                    span,
                                },
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if (spec.exp_lo || spec.exp_hi) && self.sema.types.is_float(arg_ty) {
                        let f64_val = if arg_ty == TY_F64 {
                            ha
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: TY_F64,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.sign_plus {
                                "__write_f64_exp_sign"
                            } else {
                                "__write_f64_exp"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                f64_val,
                                prec_hir.clone(),
                                HirExpr {
                                    kind: HirExprKind::BoolLit(spec.exp_hi),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if spec.hex_lo
                        && let Some(tid) = lower_hex_tid
                        && let Some(c) = emit_trait_fmt(self, tid, ha.clone(), arg_ty)?
                    {
                        c
                    } else if spec.hex_hi
                        && let Some(tid) = upper_hex_tid
                        && let Some(c) = emit_trait_fmt(self, tid, ha.clone(), arg_ty)?
                    {
                        c
                    } else if spec.octal
                        && let Some(tid) = octal_tid
                        && let Some(c) = emit_trait_fmt(self, tid, ha.clone(), arg_ty)?
                    {
                        c
                    } else if spec.binary
                        && let Some(tid) = binary_tid
                        && let Some(c) = emit_trait_fmt(self, tid, ha.clone(), arg_ty)?
                    {
                        c
                    } else if spec.pointer
                        && let Some(tid) = pointer_tid
                        && let Some(c) = emit_trait_fmt(self, tid, ha.clone(), arg_ty)?
                    {
                        c
                    } else if spec.exp_lo
                        && let Some(tid) = lower_exp_tid
                        && let Some(c) = emit_trait_fmt(self, tid, ha.clone(), arg_ty)?
                    {
                        c
                    } else if spec.exp_hi
                        && let Some(tid) = upper_exp_tid
                        && let Some(c) = emit_trait_fmt(self, tid, ha.clone(), arg_ty)?
                    {
                        c
                    } else if arg_ty == TY_F32 && spec.prec.is_none() && !spec.dyn_prec {
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.sign_plus {
                                "__write_f32_sign"
                            } else {
                                "__write_f32"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                ha,
                                HirExpr {
                                    kind: HirExprKind::IntLit(-1),
                                    ty: TY_I32,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if self.sema.types.is_float(arg_ty) {
                        let f64_val = if arg_ty == TY_F64 {
                            ha
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: TY_F64,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.sign_plus {
                                "__write_f64_sign"
                            } else {
                                "__write_f64"
                            },
                            prim_w_ty,
                            vec![prim_w_local, f64_val, prec_hir.clone()],
                            span,
                        )?
                    } else if self.sema.types.is_str_ref(arg_ty)
                        && spec.width == 0
                        && !spec.dyn_width
                    {
                        HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: write_str_fid,
                                args: vec![w_local, ha],
                            },
                            ty: fmt_res_ty,
                            span,
                        }
                    } else if arg_ty == TY_CHAR {
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            "__write_char",
                            prim_w_ty,
                            vec![prim_w_local, ha],
                            span,
                        )?
                    } else if arg_ty == TY_BOOL {
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            "__write_bool",
                            prim_w_ty,
                            vec![prim_w_local, ha],
                            span,
                        )?
                    } else if arg_ty == TY_I128 {
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.sign_plus {
                                "__write_i128_dec_sign"
                            } else {
                                "__write_i128_dec"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                ha,
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if arg_ty == TY_U128 {
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.sign_plus {
                                "__write_u128_dec_sign"
                            } else {
                                "__write_u128_dec"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                ha,
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if self.sema.types.is_signed_int(arg_ty) {
                        let i64_val = if arg_ty == TY_I64 {
                            ha
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: TY_I64,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.sign_plus {
                                "__write_i64_dec_sign"
                            } else {
                                "__write_i64_dec"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                i64_val,
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if self.sema.types.is_int(arg_ty) {
                        let u64_val = if arg_ty == TY_U64 {
                            ha
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast { expr: Box::new(ha) },
                                ty: TY_U64,
                                span,
                            }
                        };
                        self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            if spec.sign_plus {
                                "__write_u64_dec_sign"
                            } else {
                                "__write_u64_dec"
                            },
                            prim_w_ty,
                            vec![
                                prim_w_local,
                                u64_val,
                                prim_width_hir,
                                HirExpr {
                                    kind: HirExprKind::BoolLit(prim_zero_pad),
                                    ty: TY_BOOL,
                                    span,
                                },
                            ],
                            span,
                        )?
                    } else if let Some(c) = emit_trait_fmt(self, display_tid, ha, arg_ty)? {
                        c
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            arg_span,
                            format!(
                                "type `{}` does not implement `core::fmt::Display`",
                                self.sema.types.type_name(arg_ty)
                            ),
                        ));
                    };
                    let step_call = if let Some((
                        str_ty,
                        str_new_fid,
                        str_as_str_fid,
                        pad_buf_lid,
                        _,
                        buf_ref_immut,
                    )) = outer_pad_ctx
                    {
                        let eff_align = if spec.align != 0 {
                            spec.align
                        } else if self.sema.types.is_int(arg_ty) || self.sema.types.is_float(arg_ty)
                        {
                            2
                        } else {
                            1
                        };
                        let as_str_call = HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: str_as_str_fid,
                                args: vec![HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Local(pad_buf_lid),
                                            ty: str_ty,
                                            span,
                                        }),
                                    },
                                    ty: buf_ref_immut,
                                    span,
                                }],
                            },
                            ty: TY_STR_REF,
                            span,
                        };
                        let pad_call = self.emit_core_fmt_generic_call(
                            core_fmt_mod,
                            "__write_padded",
                            w_ty,
                            vec![
                                HirExpr {
                                    kind: HirExprKind::Local(w_lid),
                                    ty: w_ref_ty,
                                    span,
                                },
                                as_str_call,
                                width_hir,
                                HirExpr {
                                    kind: HirExprKind::IntLit(i128::from(eff_align)),
                                    ty: TY_U8,
                                    span,
                                },
                                HirExpr {
                                    kind: HirExprKind::CharLit(spec.fill as u32),
                                    ty: TY_CHAR,
                                    span,
                                },
                            ],
                            span,
                        )?;
                        HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: Box::new(HirBlock {
                                    stmts: vec![
                                        HirStmt::Let {
                                            pat: Box::new(HirPat {
                                                kind: HirPatKind::Binding {
                                                    local: pad_buf_lid,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                ty: str_ty,
                                                span,
                                            }),
                                            init: Some(Box::new(HirExpr {
                                                kind: HirExprKind::CallDirect {
                                                    callee: str_new_fid,
                                                    args: Vec::new(),
                                                },
                                                ty: str_ty,
                                                span,
                                            })),
                                            span,
                                        },
                                        HirStmt::Expr {
                                            expr: step_call,
                                            span,
                                        },
                                    ],
                                    tail: Some(Box::new(pad_call)),
                                    ty: fmt_res_ty,
                                    span,
                                }),
                            },
                            ty: fmt_res_ty,
                            span,
                        }
                    } else {
                        step_call
                    };
                    push_try_step(self, step_call);
                }
            }
        }

        let ok_tail = HirExpr {
            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                variant_idx: ok_idx,
                discriminant: ok_disc,
                fields: vec![(
                    0,
                    HirExpr {
                        kind: HirExprKind::Unit,
                        ty: TY_UNIT,
                        span,
                    },
                )],
            })),
            ty: fmt_res_ty,
            span,
        };
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: Some(blk_lid),
                block: Box::new(HirBlock {
                    stmts,
                    tail: Some(Box::new(ok_tail)),
                    ty: fmt_res_ty,
                    span,
                }),
            },
            ty: fmt_res_ty,
            span,
        })
    }
}

struct FmtSpec {
    debug: bool,
    alt: bool,
    sign_plus: bool,
    hex_lo: bool,
    hex_hi: bool,
    octal: bool,
    binary: bool,
    pointer: bool,
    exp_lo: bool,
    exp_hi: bool,
    zero_pad: bool,
    width: usize,
    dyn_width: bool,
    align: u8,
    fill: char,
    prec: Option<i32>,
    dyn_prec: bool,
}

impl Default for FmtSpec {
    fn default() -> Self {
        Self {
            debug: false,
            alt: false,
            sign_plus: false,
            hex_lo: false,
            hex_hi: false,
            octal: false,
            binary: false,
            pointer: false,
            exp_lo: false,
            exp_hi: false,
            zero_pad: false,
            width: 0,
            dyn_width: false,
            align: 0,
            fill: ' ',
            prec: None,
            dyn_prec: false,
        }
    }
}

enum FmtSeg {
    Lit(String),
    Placeholder(FmtSpec),
}

fn parse_fmt_segments(fmt: &str) -> Vec<FmtSeg> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let bytes = fmt.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                cur.push('{');
                i += 2;
                continue;
            }
            if !cur.is_empty() {
                out.push(FmtSeg::Lit(core::mem::take(&mut cur)));
            }
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'}' {
                end += 1;
            }
            let inner = &fmt[start..end];
            let spec_str = inner.split_once(':').map_or("", |(_, s)| s);
            out.push(FmtSeg::Placeholder(parse_fmt_spec(spec_str)));
            i = if end < bytes.len() { end + 1 } else { end };
        } else if bytes[i] == b'}' && i + 1 < bytes.len() && bytes[i + 1] == b'}' {
            cur.push('}');
            i += 2;
        } else {
            let ch = fmt[i..].chars().next().unwrap();
            cur.push(ch);
            i += ch.len_utf8();
        }
    }
    if !cur.is_empty() {
        out.push(FmtSeg::Lit(cur));
    }
    out
}

fn parse_fmt_spec(s: &str) -> FmtSpec {
    let mut spec = FmtSpec::default();
    if s.ends_with('?') {
        spec.debug = true;
    } else if s.ends_with('x') {
        spec.hex_lo = true;
    } else if s.ends_with('X') {
        spec.hex_hi = true;
    } else if s.ends_with('o') {
        spec.octal = true;
    } else if s.ends_with('b') {
        spec.binary = true;
    } else if s.ends_with('p') {
        spec.pointer = true;
    } else if s.ends_with('e') {
        spec.exp_lo = true;
    } else if s.ends_with('E') {
        spec.exp_hi = true;
    }
    let clean = if s.ends_with(['?', 'x', 'X', 'o', 'b', 'p', 'e', 'E']) {
        let trimmed = &s[..s.len() - 1];
        if spec.debug && trimmed.ends_with(['x', 'X']) {
            if trimmed.ends_with('x') {
                spec.hex_lo = true;
            } else {
                spec.hex_hi = true;
            }
            &trimmed[..trimmed.len() - 1]
        } else {
            trimmed
        }
    } else {
        s
    };
    let (before_dot, after_dot) = match clean.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (clean, None),
    };
    if let Some(pstr) = after_dot {
        if pstr == "*" {
            spec.dyn_prec = true;
        } else if let Ok(p) = pstr.parse::<i32>() {
            spec.prec = Some(p);
        }
    }
    let mut rest = before_dot;
    let mut chars = rest.chars();
    let first_ch = chars.next();
    let second_ch = chars.next();
    if let (Some(fc), Some(sc @ ('<' | '>' | '^'))) = (first_ch, second_ch) {
        spec.fill = fc;
        spec.align = match sc {
            '<' => 1,
            '>' => 2,
            '^' => 3,
            _ => 0,
        };
        rest = chars.as_str();
    } else if let Some(fc @ ('<' | '>' | '^')) = first_ch {
        spec.align = match fc {
            '<' => 1,
            '>' => 2,
            '^' => 3,
            _ => 0,
        };
        rest = &rest[fc.len_utf8()..];
    }
    if rest.contains('#') {
        spec.alt = true;
    }
    if rest.contains('+') {
        spec.sign_plus = true;
    }
    let wpart = rest.trim_start_matches(['#', '+', '-', ' ']);
    if let Some(after0) = wpart.strip_prefix('0') {
        spec.zero_pad = true;
        if after0 == "*" {
            spec.dyn_width = true;
        } else if let Ok(w) = after0.parse::<usize>() {
            spec.width = w;
        }
    } else if wpart == "*" {
        spec.dyn_width = true;
    } else if let Ok(w) = wpart.parse::<usize>() {
        spec.width = w;
    }
    spec
}
