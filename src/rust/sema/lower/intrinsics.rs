//! The functions with the attribute `rustc_intrinsic`, which the compiler expands at the call.

use super::super::generics::GenericTypeKind;
use super::*;
use crate::rust::ast::AdtBody;

impl Lowerer<'_> {
    /// The call of the intrinsic `name` for the arguments `args` of its parameters.
    pub(super) fn intrinsic(
        &mut self,
        name: &str,
        args: &Args,
        mut values: Vec<HirExpr>,
        ret: TypeId,
        span: Span,
    ) -> Res<HirExpr> {
        let mut tys = Vec::with_capacity(args.len());
        for t in args.iter().filter_map(|a| a.ty()) {
            tys.push(self.sema.type_id_of(t)?);
        }
        if let Some((op, order)) = atomic(name) {
            return Ok(self.atomic(op, order, values, ret, span));
        }
        if let Some(op) = int_op(name) {
            let rhs = (values.len() > 1).then(|| Box::new(values.remove(1)));
            let lhs = Box::new(values.remove(0));
            let kind = HirExprKind::BuiltinInt { op, lhs, rhs };
            return Ok(hir(kind, ret, span));
        }
        if let Some(op) = float_op(name) {
            let (lhs, rhs) = (Box::new(values.remove(0)), None);
            let kind = HirExprKind::BuiltinFloat { op, lhs, rhs };
            return Ok(hir(kind, ret, span));
        }
        if let Some(op) = unchecked_op(name) {
            let rhs = Box::new(values.remove(1));
            let lhs = Box::new(values.remove(0));
            return Ok(hir(HirExprKind::Binary { op, lhs, rhs }, ret, span));
        }
        let ty = tys.first().copied().unwrap_or(TY_UNIT);
        if matches!(name, "zeroed" | "conjure_zst") {
            self.sema.demand_layout(ret, span)?;
        }
        let types = &self.sema.types;
        let kind = match name {
            "caller_location" => HirExprKind::CallerLocation,
            "panic_impl" => return self.panic_impl(values, span),
            "overflow_checks" => HirExprKind::BoolLit(self.sema.config.overflow_checks),
            "size_of" => HirExprKind::SizeOf(ty),
            "align_of" => HirExprKind::AlignOf(ty),
            "needs_drop" => HirExprKind::BoolLit(self.sema.type_needs_drop(ty)),
            "__clones_trivially" => HirExprKind::BoolLit(self.sema.clones_trivially(ty)),
            "type_name" => HirExprKind::StrLit(types.type_name(ty)),
            "type_id" => {
                let id = hir(HirExprKind::IntLit(i128::from(ty.0)), TY_U64, span);
                return self.aggregate(ret, 0, alloc::vec![(0, id)], span);
            }
            "variant_count" => {
                let decl = self.sema.declaration(ty);
                let variants = decl.map_or(0, |d| match &d.kind {
                    GenericTypeKind::Adt {
                        body: AdtBody::Enum(e),
                        ..
                    } => e.len(),
                    _ => 0,
                });
                HirExprKind::IntLit(variants as i128)
            }
            "size_of_val" | "size_of_val_raw" => return self.size_of_val(values.remove(0), span),
            "align_of_val" | "align_of_val_raw" => {
                return self.align_of_val(values.remove(0), span);
            }
            "discriminant_value" => {
                return self.discriminant(values.remove(0), ty, ret);
            }
            "drop_in_place" => match self.sema.get_or_create_drop_glue(ty, span)? {
                Some(callee) => HirExprKind::CallDirect {
                    callee,
                    args: values,
                },
                None => return Ok(block(alloc::vec![stmt(values.remove(0))], unit(span))),
            },
            "transmute" | "transmute_unchecked" => {
                let v = values.remove(0);
                match (types.get(v.ty), types.get(ret)) {
                    _ if v.ty == ret => return Ok(v),
                    _ if types.is_fat_ptr(v.ty) && types.is_fat_ptr(ret) => {
                        return Ok(cast(v, ret));
                    }
                    (TypeKind::Float(_), TypeKind::Int(_)) => HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::ToBits,
                        lhs: Box::new(v),
                        rhs: None,
                    },
                    (TypeKind::Int(_), TypeKind::Float(_)) => HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::FromBits,
                        lhs: Box::new(v),
                        rhs: None,
                    },
                    _ => HirExprKind::Transmute(Box::new(v)),
                }
            }
            "zeroed" | "conjure_zst" => match types.size_of(ret) {
                0 => HirExprKind::Unit,
                size => HirExprKind::ConstBytes(Box::new(HirConstBytes {
                    bytes: alloc::vec![0; size as usize],
                    align: types.align_of(ret).max(1) as usize,
                    relocs: Vec::new(),
                })),
            },
            "float_to_int_unchecked" => return Ok(cast(values.remove(0), ret)),
            "ptr_add" | "ptr_sub" => {
                let count = cast(values.remove(1), TY_USIZE);
                let ptr = values.remove(0);
                let elem = types.deref_inner(ptr.ty).unwrap_or(TY_UNIT);
                let size = hir(HirExprKind::SizeOf(elem), TY_USIZE, span);
                let bytes = HirExpr::wrapping(BuiltinIntOp::WrappingMul, count, size);
                let op = match name {
                    "ptr_add" => BuiltinIntOp::WrappingAdd,
                    _ => BuiltinIntOp::WrappingSub,
                };
                let addr = HirExpr::wrapping(op, cast(ptr, TY_USIZE), bytes);
                return Ok(cast(addr, ret));
            }
            "read_via_copy" => return self.hir_step(values.remove(0), Step::Deref),
            "write_via_move" | "write_unaligned" => {
                let val = Box::new(values.remove(1));
                let dst = Box::new(values.remove(0));
                let unaligned = name == "write_unaligned";
                HirExprKind::PtrWrite {
                    dst,
                    val,
                    unaligned,
                }
            }
            "slice_from_raw_parts" => {
                let len = Box::new(values.remove(1));
                let ptr = Box::new(values.remove(0));
                HirExprKind::MakeSlice { ptr, len }
            }
            // The word after the address in a wide pointer.
            "ptr_metadata" | "slice_len" => HirExprKind::SliceLen(Box::new(values.remove(0))),
            "slice_ptr" => HirExprKind::SlicePtr(Box::new(values.remove(0))),
            "spin_loop" => {
                return Ok(self.atomic(
                    HirAtomicOp::CpuRelax,
                    HirMemOrder::Relaxed,
                    values,
                    ret,
                    span,
                ));
            }
            _ => {
                let msg = alloc::format!("the intrinsic `{name}` is not known");
                return self.err(span, msg);
            }
        };
        Ok(hir(kind, ret, span))
    }

    /// Calls the `#[panic_handler]` of the program, else the one of the standard library. The
    /// program stops if there is neither.
    fn panic_impl(&mut self, args: Vec<HirExpr>, span: Span) -> Res<HirExpr> {
        let handler = match self.sema.panic_handler {
            None if !self.sema.config.freestanding => {
                self.sema.library_fn("$std_panicking", "panic_handler")?
            }
            own => own,
        };
        let kind = match handler {
            Some(callee) => HirExprKind::CallDirect { callee, args },
            None => HirExprKind::Match(Box::new(HirMatch {
                scrutinee: Box::new(unit(span)),
                arms: Vec::new(),
                drop_before_else: false,
            })),
        };
        Ok(hir(kind, TY_NEVER, span))
    }

    fn atomic(
        &mut self,
        op: HirAtomicOp,
        order: HirMemOrder,
        values: Vec<HirExpr>,
        ret: TypeId,
        span: Span,
    ) -> HirExpr {
        let ptr_ty = values.first().map(|p| p.ty);
        let elem_ty = ptr_ty.and_then(|t| self.sema.types.deref_inner(t));
        let mut values = values.into_iter().map(Box::new);
        let kind = HirExprKind::AtomicOp(Box::new(HirAtomicOpExpr {
            op,
            order,
            ptr: values.next(),
            val: values.next(),
            val2: values.next(),
            elem_ty: elem_ty.unwrap_or(TY_UNIT),
        }));
        hir(kind, ret, span)
    }

    /// The word at `index` of the vtable whose address is `vtable`.
    fn vtable_word(&mut self, vtable: HirExpr, index: i128) -> HirExpr {
        let span = vtable.span;
        let ptr = self.sema.types.intern_ptr(false, TY_USIZE);
        let offset = HirExpr::int(index * 8, TY_USIZE, span);
        let at = HirExpr::wrapping(BuiltinIntOp::WrappingAdd, vtable, offset);
        unary(UnaryOp::Deref, cast(at, ptr), TY_USIZE)
    }

    /// A variable with the value `init`, which `out` declares.
    fn bound(&mut self, init: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let (ty, span) = (init.ty, init.span);
        let id = self.temp("word", ty, span);
        out.push(let_local(id, init));
        local(id, ty, span)
    }

    /// The alignment of a struct whose last field is the object with the vtable `vtable`, and
    /// the alignment of that field; `cap` is the limit of a packed struct.
    fn object_align(
        &mut self,
        vtable: &HirExpr,
        prefix: u64,
        cap: Option<u64>,
        out: &mut Vec<HirStmt>,
    ) -> (HirExpr, HirExpr) {
        let span = vtable.span;
        let int = |v: u64| HirExpr::int(i128::from(v), TY_USIZE, span);
        let word = HirExpr::wrapping;
        let mut own = self.vtable_word(vtable.clone(), 2);
        if let Some(cap) = cap {
            own = word(BuiltinIntOp::Min, own, int(cap));
        }
        let own = self.bound(own, out);
        let whole = word(BuiltinIntOp::Max, own.clone(), int(prefix.max(1)));
        (self.bound(whole, out), own)
    }

    fn align_of_val(&mut self, ptr: HirExpr, span: Span) -> Res<HirExpr> {
        let ty = self.sema.types.deref_inner(ptr.ty).unwrap_or(ptr.ty);
        self.sema.demand_layout(ty, span)?;
        let types = &self.sema.types;
        let Some((_, prefix, cap)) = types.dst_dyn_tail_layout(ty) else {
            let ty = types.fat_ptr_elem(ptr.ty).unwrap_or(ty);
            let align = hir(HirExprKind::AlignOf(ty), TY_USIZE, span);
            return Ok(block(alloc::vec![stmt(ptr)], align));
        };
        let mut stmts = Vec::new();
        let vtable = hir(HirExprKind::SliceLen(Box::new(ptr)), TY_USIZE, span);
        let vtable = self.bound(vtable, &mut stmts);
        let (whole, _) = self.object_align(&vtable, prefix, cap, &mut stmts);
        Ok(block(stmts, whole))
    }

    fn size_of_val(&mut self, ptr: HirExpr, span: Span) -> Res<HirExpr> {
        let ty = self.sema.types.deref_inner(ptr.ty).unwrap_or(ptr.ty);
        self.sema.demand_layout(ty, span)?;
        let types = &self.sema.types;
        let int = |v: u64| HirExpr::int(i128::from(v), TY_USIZE, span);
        let add = |a, b| HirExpr::wrapping(BuiltinIntOp::WrappingAdd, a, b);
        // `size` rounded up to the power of two `align`.
        let round = |size: HirExpr, align: HirExpr| {
            let mask = HirExpr::wrapping(BuiltinIntOp::WrappingSub, align, int(1));
            let sum = Box::new(add(size, mask.clone()));
            let mask = Box::new(unary(UnaryOp::Not, mask, TY_USIZE));
            let kind = HirExprKind::Binary {
                op: BinOpKind::BitAnd,
                lhs: sum,
                rhs: mask,
            };
            hir(kind, TY_USIZE, span)
        };
        if let Some((prefix, elem, align)) = types.dst_slice_tail_layout(ty) {
            let len = hir(HirExprKind::SliceLen(Box::new(ptr)), TY_USIZE, span);
            let elem = hir(HirExprKind::SizeOf(elem), TY_USIZE, span);
            let tail = HirExpr::wrapping(BuiltinIntOp::WrappingMul, len, elem);
            return Ok(match prefix {
                0 => tail,
                _ => round(add(int(prefix), tail), int(align.max(1))),
            });
        }
        let Some((prefix, prefix_align, cap)) = types.dst_dyn_tail_layout(ty) else {
            let size = hir(HirExprKind::SizeOf(ty), TY_USIZE, span);
            return Ok(block(alloc::vec![stmt(ptr)], size));
        };
        let mut stmts = Vec::new();
        let vtable = hir(HirExprKind::SliceLen(Box::new(ptr)), TY_USIZE, span);
        let vtable = self.bound(vtable, &mut stmts);
        let size = self.vtable_word(vtable.clone(), 1);
        if prefix == 0 && prefix_align <= 1 && cap.is_none() {
            return Ok(block(stmts, size));
        }
        let (whole, own) = self.object_align(&vtable, prefix_align, cap, &mut stmts);
        let start = round(int(prefix), own);
        Ok(block(stmts, round(add(start, size), whole)))
    }

    /// The discriminant, as a number of type `of`, of the value of type `ty` that `ptr` points
    /// to.
    fn discriminant(&mut self, ptr: HirExpr, ty: TypeId, of: TypeId) -> Res<HirExpr> {
        let span = ptr.span;
        let int = |v: i128| hir(HirExprKind::IntLit(v), of, span);
        let TypeKind::Enum(e) = self.laid_out(ty, span)? else {
            return Ok(block(alloc::vec![stmt(ptr)], int(0)));
        };
        let load = |s: &mut Self, offset: u64, ty: TypeId| {
            let addr = cast(ptr.clone(), TY_USIZE);
            let offset = HirExpr::int(i128::from(offset), TY_USIZE, span);
            let at = HirExpr::wrapping(BuiltinIntOp::WrappingAdd, addr, offset);
            let to = s.sema.types.intern_ptr(false, ty);
            unary(UnaryOp::Deref, cast(at, to), ty)
        };
        let Some(n) = &e.niche else {
            if e.tag_ty == TY_UNIT {
                let only = e.variants.first().map_or(0, |v| v.discriminant);
                return Ok(block(alloc::vec![stmt(ptr.clone())], int(only)));
            }
            let tag = load(self, 0, e.tag_ty);
            return Ok(match tag.ty == of {
                true => tag,
                false => cast(tag, of),
            });
        };
        let found = load(self, n.niche_offset, n.niche_ty);
        let none = hir(HirExprKind::IntLit(n.niche_val), n.niche_ty, span);
        let cond = Box::new(hir(
            HirExprKind::Binary {
                op: BinOpKind::Eq,
                lhs: Box::new(found),
                rhs: Box::new(none),
            },
            TY_BOOL,
            span,
        ));
        let known = |i: usize| int(e.variants[i].discriminant);
        let then_blk = Box::new(HirBlock {
            stmts: Vec::new(),
            tail: Some(Box::new(known(n.none_idx))),
            ty: of,
            span,
        });
        let else_expr = Some(Box::new(known(n.some_idx)));
        let kind = HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        };
        Ok(hir(kind, of, span))
    }
}

fn int_op(name: &str) -> Option<BuiltinIntOp> {
    Some(match name {
        "wrapping_add" | "unchecked_add" => BuiltinIntOp::WrappingAdd,
        "wrapping_sub" | "unchecked_sub" => BuiltinIntOp::WrappingSub,
        "wrapping_mul" | "unchecked_mul" => BuiltinIntOp::WrappingMul,
        "saturating_add" => BuiltinIntOp::SaturatingAdd,
        "saturating_sub" => BuiltinIntOp::SaturatingSub,
        "count_ones" => BuiltinIntOp::CountOnes,
        "leading_zeros" => BuiltinIntOp::LeadingZeros,
        "trailing_zeros" => BuiltinIntOp::TrailingZeros,
        "swap_bytes" => BuiltinIntOp::SwapBytes,
        "rotate_left" => BuiltinIntOp::RotateLeft,
        "rotate_right" => BuiltinIntOp::RotateRight,
        _ => return None,
    })
}

fn float_op(name: &str) -> Option<BuiltinFloatOp> {
    Some(match name {
        "fabs" => BuiltinFloatOp::Abs,
        "sqrt" => BuiltinFloatOp::Sqrt,
        "floor" => BuiltinFloatOp::Floor,
        "ceil" => BuiltinFloatOp::Ceil,
        "trunc" => BuiltinFloatOp::Trunc,
        _ => return None,
    })
}

fn unchecked_op(name: &str) -> Option<BinOpKind> {
    Some(match name {
        "unchecked_div" | "exact_div" => BinOpKind::Div,
        "unchecked_rem" => BinOpKind::Rem,
        "unchecked_shl" => BinOpKind::Shl,
        "unchecked_shr" => BinOpKind::Shr,
        _ => return None,
    })
}

/// The operation and the ordering in names such as `__atomic_load_acquire`.
pub(in super::super) fn atomic(name: &str) -> Option<(HirAtomicOp, HirMemOrder)> {
    let rest = name.strip_prefix("__atomic_")?;
    if rest == "compiler_fence" {
        return Some((HirAtomicOp::CompilerFence, HirMemOrder::SeqCst));
    }
    let (op, order) = rest.rsplit_once('_')?;
    let order = match order {
        "relaxed" => HirMemOrder::Relaxed,
        "acquire" => HirMemOrder::Acquire,
        "release" => HirMemOrder::Release,
        "acqrel" => HirMemOrder::AcqRel,
        "seqcst" => HirMemOrder::SeqCst,
        _ => return None,
    };
    let op = match op {
        "load" => HirAtomicOp::Load,
        "store" => HirAtomicOp::Store,
        "xchg" => HirAtomicOp::Xchg,
        "add" => HirAtomicOp::Add,
        "sub" => HirAtomicOp::Sub,
        "and" => HirAtomicOp::And,
        "or" => HirAtomicOp::Or,
        "xor" => HirAtomicOp::Xor,
        "cas" => HirAtomicOp::Cas,
        "fence" => HirAtomicOp::Fence,
        _ => return None,
    };
    Some((op, order))
}
