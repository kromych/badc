//! Post-drop HIR rewrite pass implementing `#[track_caller]` and `Location::caller()`.
//!
//! Non-`#[track_caller]` functions that call `Location::caller()` receive a static
//! `&'static Location` at the call site. Non-`#[track_caller]` functions that call a
//! `#[track_caller]` callee save/swap/restore a thread-local `*const Location` slot
//! around the call, while `#[track_caller]` functions forward the active caller
//! location unchanged and resolve `Location::caller()` from that slot.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use hashbrown::HashMap;

use crate::rust::ast::UnaryOp;
use crate::rust::hir::{
    FnId, GlobalId, HirAsmOperand, HirBlock, HirExpr, HirExprKind, HirFn, HirGlobal, HirGlobalInit,
    HirLocal, HirPat, HirPatKind, HirStmt, LocalId,
};
use crate::rust::sema::const_eval::ConstVal;
use crate::rust::span::Span;
use crate::rust::types::{FileId, TY_NEVER, TY_U32, TY_UNIT, TypeId, TypeKind};

use super::Sema;

struct TrackCallerCtx {
    loc_ty: TypeId,
    loc_ref_ty: TypeId,
    loc_ptr_ty: TypeId,
    caller_fn: FnId,
    swap_fn: FnId,
    get_fn: FnId,
    loc_cache: HashMap<(String, u32, u32), GlobalId>,
}

impl Sema {
    pub(super) fn rewrite_track_caller_calls(&mut self, hir_fns: &mut [HirFn]) {
        let Some(core_mid) = self.core_mod_id else {
            return;
        };
        let Some(&panic_mid) = self.modules[core_mid].submodules.get("panic") else {
            return;
        };
        let Some(&loc_ty) = self.modules[panic_mid].types.get("Location") else {
            return;
        };
        let Some(caller_fn) = self.get_inherent_method(loc_ty, "caller") else {
            return;
        };
        let Some(&swap_fn) = self.modules[panic_mid].fns.get("__badc_caller_loc_swap") else {
            return;
        };
        let Some(&get_fn) = self.modules[panic_mid].fns.get("__badc_caller_loc_get") else {
            return;
        };

        let loc_ref_ty = self.types.intern_ref(false, loc_ty);
        let loc_ptr_ty = self.types.intern_ptr(false, loc_ty);
        let mut ctx = TrackCallerCtx {
            loc_ty,
            loc_ref_ty,
            loc_ptr_ty,
            caller_fn,
            swap_fn,
            get_fn,
            loc_cache: HashMap::new(),
        };

        for f in hir_fns.iter_mut() {
            if f.id == ctx.caller_fn || f.id == ctx.swap_fn || f.id == ctx.get_fn {
                continue;
            }
            let caller_is_tc = self.track_caller_fns.contains(&f.id);
            let fn_file = f.file;
            self.rewrite_tc_block(&mut ctx, caller_is_tc, fn_file, &mut f.locals, &mut f.body);
        }
    }

    fn intern_location_global(
        &mut self,
        ctx: &mut TrackCallerCtx,
        file: FileId,
        span: Span,
    ) -> GlobalId {
        let (file_path, line, col) = if let Some(sf) = self.files.get(file.0 as usize) {
            let lc = sf.line_map.line_col(span.start);
            (sf.path.clone(), lc.line, lc.col)
        } else {
            (String::from("<unknown>"), 0, 0)
        };
        let key = (file_path.clone(), line, col);
        if let Some(&gid) = ctx.loc_cache.get(&key) {
            return gid;
        }
        let st = match self.types.get(ctx.loc_ty).clone() {
            TypeKind::Struct(st) => st,
            _ => unreachable!("core::panic::Location must be a struct"),
        };
        let mut bytes = vec![0u8; (st.size as usize).max(1)];
        let mut relocs = Vec::new();
        for fi in &st.fields {
            let off = fi.offset as usize;
            let fsz = self.types.size_of(fi.ty) as usize;
            let cv = match fi.name.as_str() {
                "file_" => ConstVal::Str(file_path.clone()),
                "line_" => ConstVal::Int(i128::from(line)),
                "col_" => ConstVal::Int(i128::from(col)),
                _ => continue,
            };
            let fty = if fi.name == "line_" || fi.name == "col_" {
                TY_U32
            } else {
                fi.ty
            };
            cv.encode(
                &self.types,
                fty,
                off,
                &mut bytes[off..off + fsz],
                &mut relocs,
            );
        }
        let gid = GlobalId(self.globals.len() as u32);
        let name = format!("__rs_caller_loc_{}", gid.0);
        self.globals.push(HirGlobal {
            id: gid,
            name: name.clone(),
            link_name: name,
            ty: ctx.loc_ty,
            is_mut: false,
            is_extern: false,
            is_exported: false,
            is_thread_local: false,
            is_used: false,
            link_section: None,
            init: HirGlobalInit::Bytes { bytes, relocs },
            file,
            span,
        });
        ctx.loc_cache.insert(key, gid);
        gid
    }

    fn rewrite_tc_block(
        &mut self,
        ctx: &mut TrackCallerCtx,
        caller_is_tc: bool,
        fn_file: FileId,
        locals: &mut Vec<HirLocal>,
        block: &mut HirBlock,
    ) {
        for st in &mut block.stmts {
            match st {
                HirStmt::Let { init: Some(e), .. } | HirStmt::Expr { expr: e, .. } => {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, e);
                }
                HirStmt::Let { init: None, .. } | HirStmt::StorageDead { .. } => {}
            }
        }
        if let Some(tail) = &mut block.tail {
            self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, tail);
        }
    }

    fn rewrite_tc_expr(
        &mut self,
        ctx: &mut TrackCallerCtx,
        caller_is_tc: bool,
        fn_file: FileId,
        locals: &mut Vec<HirLocal>,
        expr: &mut HirExpr,
    ) {
        match &mut expr.kind {
            HirExprKind::Unit
            | HirExprKind::IntLit(_)
            | HirExprKind::FloatLit(_)
            | HirExprKind::BoolLit(_)
            | HirExprKind::CharLit(_)
            | HirExprKind::SizeOf(_)
            | HirExprKind::AlignOf(_)
            | HirExprKind::StrLit(_)
            | HirExprKind::ByteStrLit(_)
            | HirExprKind::CStrLit(_)
            | HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::FnRef(_)
            | HirExprKind::ExternFnRef(_)
            | HirExprKind::ConstBytes { .. }
            | HirExprKind::Continue { .. }
            | HirExprKind::NakedAsm { .. } => {}
            HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
                self.rewrite_tc_block(ctx, caller_is_tc, fn_file, locals, block);
            }
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, cond);
                self.rewrite_tc_block(ctx, caller_is_tc, fn_file, locals, then_blk);
                if let Some(ee) = else_expr {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, ee);
                }
            }
            HirExprKind::Match {
                scrutinee, arms, ..
            } => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, scrutinee);
                for arm in arms {
                    if let Some(g) = &mut arm.guard {
                        self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, g);
                    }
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, &mut arm.body);
                }
            }
            HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
                if let Some(v) = value {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, v);
                }
            }
            HirExprKind::Unary { expr: inner, .. }
            | HirExprKind::Cast { expr: inner }
            | HirExprKind::UnsizeToDyn { expr: inner, .. }
            | HirExprKind::DynUpcast { expr: inner, .. }
            | HirExprKind::Transmute(inner)
            | HirExprKind::UnionInit { value: inner, .. }
            | HirExprKind::ArrayRepeat { value: inner, .. }
            | HirExprKind::Field { base: inner, .. }
            | HirExprKind::UnionField { base: inner, .. }
            | HirExprKind::ArrayToSlice {
                array_ptr: inner, ..
            }
            | HirExprKind::Await {
                into_fut: inner, ..
            }
            | HirExprKind::DropBoxDyn { ptr: inner, .. }
            | HirExprKind::SliceLen(inner)
            | HirExprKind::SlicePtr(inner) => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, inner);
            }
            HirExprKind::Binary { lhs, rhs, .. }
            | HirExprKind::Assign { lhs, rhs }
            | HirExprKind::CompoundAssign { lhs, rhs, .. }
            | HirExprKind::Index {
                base: lhs,
                index: rhs,
            }
            | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
            | HirExprKind::PtrWrite {
                dst: lhs, val: rhs, ..
            }
            | HirExprKind::AssertEq { lhs, rhs, .. } => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, lhs);
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, rhs);
            }
            HirExprKind::BuiltinInt { lhs, rhs, .. }
            | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, lhs);
                if let Some(r) = rhs {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, r);
                }
            }
            HirExprKind::Slice {
                base, start, end, ..
            } => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, base);
                if let Some(s) = start {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, s);
                }
                if let Some(e) = end {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, e);
                }
            }
            HirExprKind::AtomicOp { ptr, val, val2, .. } => {
                if let Some(p) = ptr {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, p);
                }
                if let Some(v) = val {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, v);
                }
                if let Some(v2) = val2 {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, v2);
                }
            }
            HirExprKind::CallExtern { args, .. }
            | HirExprKind::TupleInit(args)
            | HirExprKind::ArrayInit(args)
            | HirExprKind::FormatPrint { args, .. }
            | HirExprKind::Panic { args, .. } => {
                for a in args {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, a);
                }
            }
            HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
                for (_, fe) in fields {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, fe);
                }
            }
            HirExprKind::CallIndirect { callee, args } => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, callee);
                for a in args {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, a);
                }
            }
            HirExprKind::DynMethodCall { receiver, args, .. } => {
                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, receiver);
                for a in args {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, a);
                }
            }
            HirExprKind::InlineAsm {
                operands, labels, ..
            } => {
                for op in operands {
                    match op {
                        HirAsmOperand::In { expr: e, .. } => {
                            self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, e);
                        }
                        HirAsmOperand::Out { place: Some(p), .. } => {
                            self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, p);
                        }
                        HirAsmOperand::Out { place: None, .. } => {}
                        HirAsmOperand::InOut {
                            in_expr, out_place, ..
                        } => {
                            self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, in_expr);
                            if let Some(p) = out_place {
                                self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, p);
                            }
                        }
                    }
                }
                for lbl in labels {
                    self.rewrite_tc_block(ctx, caller_is_tc, fn_file, locals, lbl);
                }
            }
            HirExprKind::CallDirect { callee, args } => {
                let callee_id = *callee;
                for a in args.iter_mut() {
                    self.rewrite_tc_expr(ctx, caller_is_tc, fn_file, locals, a);
                }
                let span = expr.span;
                if callee_id == ctx.caller_fn && args.is_empty() {
                    let gid = self.intern_location_global(ctx, fn_file, span);
                    let loc_ref = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Global(gid),
                                ty: ctx.loc_ty,
                                span,
                            }),
                        },
                        ty: ctx.loc_ref_ty,
                        span,
                    };
                    if caller_is_tc {
                        expr.kind = HirExprKind::CallDirect {
                            callee: ctx.get_fn,
                            args: vec![loc_ref],
                        };
                    } else {
                        expr.kind = loc_ref.kind;
                    }
                    return;
                }
                if !caller_is_tc && self.track_caller_fns.contains(&callee_id) {
                    let gid = self.intern_location_global(ctx, fn_file, span);
                    let orig_args = core::mem::take(args);
                    let ret_ty = expr.ty;
                    let mut stmts = Vec::with_capacity(orig_args.len() + 3);
                    let mut fwd_args = Vec::with_capacity(orig_args.len());
                    for (i, a) in orig_args.into_iter().enumerate() {
                        let aty = a.ty;
                        let aspan = a.span;
                        let lid = LocalId(locals.len() as u32);
                        locals.push(HirLocal {
                            id: lid,
                            name: format!("__tc_arg_{i}"),
                            ty: aty,
                            is_mut: false,
                            is_param: false,
                            span: aspan,
                        });
                        stmts.push(HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: aty,
                                span: aspan,
                            },
                            init: Some(a),
                            span: aspan,
                        });
                        fwd_args.push(HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty: aty,
                            span: aspan,
                        });
                    }
                    let loc_ptr = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Global(gid),
                                        ty: ctx.loc_ty,
                                        span,
                                    }),
                                },
                                ty: ctx.loc_ref_ty,
                                span,
                            }),
                        },
                        ty: ctx.loc_ptr_ty,
                        span,
                    };
                    let prev_lid = LocalId(locals.len() as u32);
                    locals.push(HirLocal {
                        id: prev_lid,
                        name: String::from("__tc_prev_loc"),
                        ty: ctx.loc_ptr_ty,
                        is_mut: false,
                        is_param: false,
                        span,
                    });
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: prev_lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: ctx.loc_ptr_ty,
                            span,
                        },
                        init: Some(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: ctx.swap_fn,
                                args: vec![loc_ptr],
                            },
                            ty: ctx.loc_ptr_ty,
                            span,
                        }),
                        span,
                    });
                    let call_expr = HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: callee_id,
                            args: fwd_args,
                        },
                        ty: ret_ty,
                        span,
                    };
                    let restore_stmt = HirStmt::Expr {
                        expr: HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: ctx.swap_fn,
                                args: vec![HirExpr {
                                    kind: HirExprKind::Local(prev_lid),
                                    ty: ctx.loc_ptr_ty,
                                    span,
                                }],
                            },
                            ty: ctx.loc_ptr_ty,
                            span,
                        },
                        span,
                    };
                    let tail = if ret_ty == TY_NEVER {
                        Some(Box::new(call_expr))
                    } else if ret_ty == TY_UNIT {
                        stmts.push(HirStmt::Expr {
                            expr: call_expr,
                            span,
                        });
                        stmts.push(restore_stmt);
                        Some(Box::new(HirExpr {
                            kind: HirExprKind::Unit,
                            ty: TY_UNIT,
                            span,
                        }))
                    } else {
                        let res_lid = LocalId(locals.len() as u32);
                        locals.push(HirLocal {
                            id: res_lid,
                            name: String::from("__tc_res"),
                            ty: ret_ty,
                            is_mut: false,
                            is_param: false,
                            span,
                        });
                        stmts.push(HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: res_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: ret_ty,
                                span,
                            },
                            init: Some(call_expr),
                            span,
                        });
                        stmts.push(restore_stmt);
                        Some(Box::new(HirExpr {
                            kind: HirExprKind::Local(res_lid),
                            ty: ret_ty,
                            span,
                        }))
                    };
                    expr.kind = HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts,
                            tail,
                            ty: ret_ty,
                            span,
                        },
                    };
                }
            }
        }
    }
}
