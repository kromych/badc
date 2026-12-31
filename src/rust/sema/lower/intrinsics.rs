//! The functions with the attribute `rustc_intrinsic`, which the compiler expands at the call.

use super::super::generics::GenericTypeKind;
use super::super::scope::ValueName;
use super::super::typeck::repr::OTHER_SIZE;
use super::super::typeck::ty::{Arg, Const};
use super::*;
use crate::badc_codegen::ir::{AtomicRmwOp, MemOrder};
use crate::rust::ast::AdtBody;
use crate::rust::span::Origin;

/// Ends the program with an instruction that is not valid.
fn stop(span: Span) -> HirExprKind {
    HirExprKind::Match(Box::new(HirMatch {
        scrutinee: Box::new(unit(span)),
        arms: Vec::new(),
        drop_before_else: false,
    }))
}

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
        if let Some(kind) = self.atomic(name, args, &mut values, span)? {
            return Ok(hir(kind, ret, span));
        }
        if let Some(op) = int_op(name) {
            let rhs = (values.len() > 1).then(|| Box::new(values.remove(1)));
            let lhs = Box::new(values.remove(0));
            let kind = HirExprKind::BuiltinInt { op, lhs, rhs };
            return Ok(hir(kind, ret, span));
        }
        if let Some(op) = float_op(name) {
            let value = Box::new(values.remove(0));
            let kind = HirExprKind::BuiltinFloat { op, value };
            return Ok(hir(kind, ret, span));
        }
        if let Some(op) = unchecked_op(name) {
            let rhs = Box::new(values.remove(1));
            let lhs = Box::new(values.remove(0));
            return Ok(hir(HirExprKind::Binary { op, lhs, rhs }, ret, span));
        }
        if let Some(method) = name.strip_prefix("__global_") {
            return self.allocator_call(method, values, ret, span);
        }
        let ty = tys.first().copied().unwrap_or(TY_UNIT);
        if matches!(name, "zeroed" | "conjure_zst" | "transmute") {
            self.sema.demand_layout(ret, span)?;
            for v in &values {
                self.sema.demand_layout(v.ty, span)?;
            }
        }
        if name == "size_of" {
            self.sema.check_size(ty, span)?;
        }
        let types = &self.sema.types;
        let kind = match name {
            "caller_location" => HirExprKind::CallerLocation,
            "va_arg" => HirExprKind::VaArg(Box::new(values.remove(0))),
            "panic_impl" => return self.panic_impl(values, span),
            "overflow_checks" => HirExprKind::BoolLit(self.sema.config.overflow_checks),
            "__is_checked" => HirExprKind::BoolLit(self.checked.is_some()),
            "size_of" => HirExprKind::SizeOf(ty),
            "align_of" => HirExprKind::AlignOf(ty),
            "needs_drop" => HirExprKind::BoolLit(self.sema.type_needs_drop(ty)),
            "__clones_trivially" => HirExprKind::BoolLit(self.sema.clones_trivially(ty)),
            "type_name" => {
                let of = args
                    .first()
                    .and_then(|a| a.ty())
                    .unwrap_or(self.sema.tys.unit);
                HirExprKind::StrLit(self.sema.complete_name(of)?)
            }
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
                // The size of a closure is known here, and not where its body is checked.
                if name == "transmute" && types.size_of(v.ty) != types.size_of(ret) {
                    return Err(RustError::new(Phase::Sema, span, OTHER_SIZE));
                }
                match (types.get(v.ty), types.get(ret)) {
                    _ if v.ty == ret => return Ok(v),
                    _ if types.is_fat_ptr(v.ty) && types.is_fat_ptr(ret) => {
                        return Ok(cast(v, ret));
                    }
                    (TypeKind::Float(_), TypeKind::Int(_)) => HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::ToBits,
                        value: Box::new(v),
                    },
                    (TypeKind::Int(_), TypeKind::Float(_)) => HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::FromBits,
                        value: Box::new(v),
                    },
                    _ => HirExprKind::Transmute(Box::new(v)),
                }
            }
            "zeroed" | "conjure_zst" => match types.size_of(ret) {
                0 => HirExprKind::Unit,
                size => {
                    let data = HirData::zero(size as usize);
                    HirExprKind::Value(HirObject::fixed(types, ret, data))
                }
            },
            "float_to_int_unchecked" => return Ok(cast(values.remove(0), ret)),
            "ptr_add" | "ptr_sub" | "wrapping_ptr_add" | "wrapping_ptr_sub" => {
                let count = values.remove(1);
                let ptr = values.remove(0);
                let (by, op) = match name {
                    "ptr_add" => (BuiltinIntOp::OffsetMul, BuiltinIntOp::OffsetAdd),
                    "ptr_sub" => (BuiltinIntOp::OffsetMul, BuiltinIntOp::OffsetSub),
                    "wrapping_ptr_add" => (BuiltinIntOp::WrappingMul, BuiltinIntOp::WrappingAdd),
                    _ => (BuiltinIntOp::WrappingMul, BuiltinIntOp::WrappingSub),
                };
                let elem = types.deref_inner(ptr.ty).unwrap_or(TY_UNIT);
                let size = hir(HirExprKind::SizeOf(elem), count.ty, span);
                let bytes = HirExpr::wrapping(by, count, size);
                let addr = HirExpr::wrapping(op, cast(ptr, TY_USIZE), bytes);
                return Ok(cast(HirExpr { span, ..addr }, ret));
            }
            "read_via_copy" => {
                let ptr = values.remove(0);
                // Only `*ptr` itself needs an aligned pointer, which a debug build checks.
                let ty = self.reference(true, ret);
                return self.hir_step(cast(ptr, ty), Step::Deref);
            }
            "read_unaligned" | "volatile_load" => HirExprKind::PtrRead {
                src: Box::new(values.remove(0)),
                how: match name {
                    "read_unaligned" => ReadBy::Unaligned,
                    _ => ReadBy::Volatile,
                },
            },
            "write_via_move" | "write_unaligned" | "volatile_store" | "__construct" => {
                let val = Box::new(values.remove(1));
                let dst = Box::new(values.remove(0));
                let how = match name {
                    "write_unaligned" => WriteBy::Unaligned,
                    "volatile_store" => WriteBy::Volatile,
                    "__construct" => WriteBy::Parts,
                    _ => WriteBy::Copy,
                };
                HirExprKind::PtrWrite { dst, val, how }
            }
            "__from_array" => return self.vector(values.remove(0), args),
            "slice_from_raw_parts" => {
                let len = Box::new(values.remove(1));
                let ptr = Box::new(values.remove(0));
                HirExprKind::MakeSlice { ptr, len }
            }
            // The word after the address in a wide pointer.
            "ptr_metadata" | "slice_len" => HirExprKind::SliceLen(Box::new(values.remove(0))),
            "slice_ptr" => HirExprKind::SlicePtr(Box::new(values.remove(0))),
            "catch_panic" => {
                let args = values.split_off(1);
                let callee = Box::new(values.remove(0));
                HirExprKind::Catch(Box::new(HirCallIndirect { callee, args }))
            }
            "abort" | "unreachable" => stop(span),
            "__compiler_fence" => HirExprKind::CompilerFence,
            "__observe" => HirExprKind::Observe(Box::new(values.remove(0))),
            "compare_bytes" => {
                let len = values.remove(2);
                let right = values.remove(1);
                HirExprKind::CompareBytes(Box::new([values.remove(0), right, len]))
            }
            "spin_loop" => HirExprKind::SpinLoop,
            "__memory_pages" => HirExprKind::MemoryPages(values.pop().map(Box::new)),
            _ => {
                let msg = alloc::format!("the intrinsic `{name}` is not known");
                return self.err(span, msg);
            }
        };
        Ok(hir(kind, ret, span))
    }

    /// The vector with the elements of the array `elems`, which are written to its memory.
    fn vector(&mut self, elems: HirExpr, args: &Args) -> Res<HirExpr> {
        let span = elems.span;
        let mut stmts = Vec::new();
        let vector = self.library_call("$with_room", args, Vec::new(), span)?;
        let vector = self.bound(vector, &mut stmts);
        let first = self.addr_of(vector.clone(), true);
        let first = self.library_call("$room", args, alloc::vec![first], span)?;
        let write = HirExprKind::PtrWrite {
            dst: Box::new(first),
            val: Box::new(elems),
            how: WriteBy::Parts,
        };
        // An operand, so that the temporaries of the elements live as long as those of the
        // expression around.
        let write = hir(write, TY_UNIT, span);
        let full = self.library_call("$full", args, alloc::vec![write, vector], span)?;
        Ok(block(stmts, full))
    }

    /// Calls the function `name` of the module `vec` of the library.
    fn library_call(
        &mut self,
        name: &str,
        args: &Args,
        values: Vec<HirExpr>,
        span: Span,
    ) -> Res<HirExpr> {
        let Some(ValueName::Fn(def)) = self.sema.library_name("vec", name) else {
            return self.err(span, alloc::format!("missing `core::vec::{name}`"));
        };
        let def = self.sema.def_id(def);
        self.call_fn(def, args, values, span)
    }

    /// Calls the method `name` of the static with `#[global_allocator]`.
    fn allocator_call(
        &mut self,
        name: &str,
        mut args: Vec<HirExpr>,
        ret: TypeId,
        span: Span,
    ) -> Res<HirExpr> {
        let Some(id) = self.sema.allocator else {
            return self.err(span, "the library has no allocator");
        };
        self.sema.use_static(id)?;
        let HirGlobal { ty, span: at, .. } = self.sema.globals[id.0 as usize];
        if self.sema.config.freestanding && self.sema.sources.origin(at) == Origin::Library {
            let message = "no global memory allocator found but one is required; link to std or \
                           add `#[global_allocator]` to a static item that implements the \
                           GlobalAlloc trait";
            return Err(RustError::new(Phase::Sema, Span::DUMMY, message));
        }
        let allocator = hir(HirExprKind::Global(id), ty, span);
        args.insert(0, self.addr_of(allocator, false));
        let callee = self
            .sema
            .core_method_of(("alloc", "GlobalAlloc", name), ty)?;
        Ok(hir(HirExprKind::CallDirect { callee, args }, ret, span))
    }

    /// Calls the `#[panic_handler]` of the program, else the one of the standard library. The
    /// program stops if there is neither.
    fn panic_impl(&mut self, args: Vec<HirExpr>, span: Span) -> Res<HirExpr> {
        let handler = match self.sema.panic_handler {
            None if !self.sema.config.freestanding => self
                .sema
                .library_fn("$std_panicking", "rust_begin_unwind")?,
            own => own,
        };
        let kind = match handler {
            Some(callee) => HirExprKind::CallDirect { callee, args },
            None => stop(span),
        };
        Ok(hir(kind, TY_NEVER, span))
    }

    /// The atomic operation `name` with the ordering that is the last of `args`, if it is one.
    fn atomic(
        &mut self,
        name: &str,
        args: &Args,
        values: &mut Vec<HirExpr>,
        span: Span,
    ) -> Res<Option<HirExprKind>> {
        let Some(name) = name.strip_prefix("__atomic_") else {
            return Ok(None);
        };
        let orders = [
            MemOrder::Relaxed,
            MemOrder::Release,
            MemOrder::Acquire,
            MemOrder::AcqRel,
            MemOrder::SeqCst,
        ];
        let order = match args.last() {
            Some(Arg::Const(Const::Value(n))) => usize::try_from(*n).ok(),
            _ => None,
        };
        let Some(&order) = order.and_then(|n| orders.get(n)) else {
            return self.err(span, "the atomic operation has no ordering");
        };
        let mut next = || Box::new(values.remove(0));
        let update = |op, ptr, value| HirAtomic::Update { op, ptr, value };
        let kind = match name {
            "fence" => HirAtomic::Fence,
            "load" => HirAtomic::Load { ptr: next() },
            "store" => HirAtomic::Store {
                ptr: next(),
                value: next(),
            },
            "cas" => HirAtomic::CompareExchange {
                ptr: next(),
                old: next(),
                new: next(),
            },
            "swap" => update(AtomicRmwOp::Xchg, next(), next()),
            "add" => update(AtomicRmwOp::Add, next(), next()),
            "sub" => update(AtomicRmwOp::Sub, next(), next()),
            "and" => update(AtomicRmwOp::And, next(), next()),
            "or" => update(AtomicRmwOp::Or, next(), next()),
            "xor" => update(AtomicRmwOp::Xor, next(), next()),
            _ => return Ok(None),
        };
        let kind = Box::new(kind);
        Ok(Some(HirExprKind::Atomic { kind, order }))
    }

    /// The word at `index` of the vtable whose address is `vtable`.
    fn vtable_word(&mut self, vtable: HirExpr, index: i128) -> HirExpr {
        let span = vtable.span;
        let ptr = self.sema.types.intern_ptr(false, TY_USIZE);
        let word = i128::from(self.sema.types.word().bytes());
        let offset = HirExpr::int(index * word, TY_USIZE, span);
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

    /// Makes sure that the layout of what comes before the end of the type `ty` is known if
    /// the end has no size.
    fn demand_prefix(&mut self, ty: TypeId, span: Span) -> Res<()> {
        self.sema.demand_parts(ty, span)?;
        match self.sema.types.is_unsized(ty) {
            true => self.sema.demand_layout(ty, span),
            false => Ok(()),
        }
    }

    fn align_of_val(&mut self, ptr: HirExpr, span: Span) -> Res<HirExpr> {
        let ty = self.sema.types.deref_inner(ptr.ty).unwrap_or(ptr.ty);
        self.demand_prefix(ty, span)?;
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
        self.demand_prefix(ty, span)?;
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
        if let TypeKind::Enum(_) = self.with_parts(ty, span)? {
            return Ok(hir(HirExprKind::Discriminant(Box::new(ptr)), of, span));
        }
        let zero = hir(HirExprKind::IntLit(0), of, span);
        Ok(block(alloc::vec![stmt(ptr)], zero))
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
