//! C11 7.17 atomic operations and the read-modify-write place a
//! `++` / `--` / `op=` lvalue resolves to.

use super::access::{load_kind_for, load_place, store_kind_for, store_place};
use super::bitfield::{extract_bitfield, merge_into_bitfield};
use super::types::{is_float_ty, is_floating_scalar, type_size_bytes};
use super::*;
use crate::c5::ast::expr_ty;

impl<'a> Walker<'a> {
    /// Lower a C11 7.17 atomic operation to `Inst::AtomicLoad`,
    /// `Inst::AtomicStore`, `Inst::AtomicRmw` or `Inst::AtomicCas`, each
    /// carrying `order`.
    pub(super) fn walk_atomic(
        &mut self,
        b: &mut SsaBuilder,
        kind: AtomicKind,
        args: &[ExprId],
        elem_ty: i64,
        order: MemOrder,
    ) -> Result<ValueId, WalkError> {
        if kind == AtomicKind::IsLockFree {
            let size = self.walk_expr_rvalue(b, args[0])?;
            let below = b.binop_imm(BinOp::Sub, size, 1);
            let in_range = b.binop_imm(BinOp::Ult, below, 16);
            let rest = b.binop(BinOp::And, size, below);
            let single = b.binop_imm(BinOp::Eq, rest, 0);
            return Ok(b.binop(BinOp::And, in_range, single));
        }
        if kind == AtomicKind::Init {
            return self.walk_atomic_init(b, args, elem_ty);
        }
        // A generic GCC operation also accepts an ordinary structure. Its
        // layout is the declared layout, without C11 padding or a lock word.
        if (self.quals.is_atomic_object_ty(elem_ty)
            || self.wide_ld(elem_ty)
            || (is_struct_value_ty(elem_ty) && !self.is_int128_value_ty(elem_ty)))
            && self.atomic_builtin_takes_object_path(elem_ty)
        {
            return self.walk_atomic_object_builtin(b, kind, args, elem_ty, order);
        }
        let load_kind = load_kind_for(elem_ty, self.target);
        let store_kind = store_kind_for(elem_ty, self.target);
        let width = type_size_bytes(elem_ty, self.target) as u8;
        // An atomic form acts on a 1/2/4/8-byte scalar object, or on a
        // 16-byte integer through the paired compare-exchange.
        if self.is_int128_value_ty(elem_ty) && segment_of_object_ty(elem_ty).is_none() {
            return self.walk_atomic16(b, kind, args, elem_ty, order);
        }
        // The generic forms on any other size call the runtime's generic
        // functions with the size.
        if matches!(kind, AtomicKind::LoadInto | AtomicKind::StoreFrom)
            && !matches!(width, 1 | 2 | 4 | 8)
            && !self.target.is_windows()
            && !self.target.is_wasm()
        {
            let obj = self.walk_expr_rvalue(b, args[0])?;
            let other = self.walk_expr_rvalue(b, args[1])?;
            let name = match kind {
                AtomicKind::LoadInto => "__atomic_load",
                _ => "__atomic_store",
            };
            let size = self.value_size_align(elem_ty).0 as i64;
            let args = alloc::vec![b.imm(size), obj, other, b.imm(order.to_c11())];
            self.atomic_libcall(b, name, args)?;
            return Ok(b.imm(0));
        }
        if !matches!(width, 1 | 2 | 4 | 8) {
            return Err(WalkError::UnsupportedExpr {
                id: args[0],
                kind: "atomic operation requires a 1/2/4/8-byte scalar object",
            });
        }
        // The atomic instructions carry no segment operand; an atomic
        // object in a named address space is rejected rather than
        // accessed through the generic space.
        if segment_of_object_ty(elem_ty).is_some() {
            return Err(WalkError::UnsupportedExpr {
                id: args[0],
                kind: "atomic access in a named address space",
            });
        }
        let addr = self.walk_expr_rvalue(b, args[0])?;
        if is_floating_scalar(elem_ty)
            && matches!(
                kind,
                AtomicKind::FetchAdd
                    | AtomicKind::FetchSub
                    | AtomicKind::AddFetch
                    | AtomicKind::SubFetch
                    | AtomicKind::FetchMin
                    | AtomicKind::MinFetch
                    | AtomicKind::FetchMax
                    | AtomicKind::MaxFetch
            )
        {
            let value = self.walk_expr_rvalue(b, args[1])?;
            let (old, new) = self.cas_retry(b, addr, width, order, elem_ty, |b, bits| {
                let old = self.atomic_value_from_bits(b, bits, elem_ty);
                let op = match kind {
                    AtomicKind::FetchAdd | AtomicKind::AddFetch => BinOp::Fadd,
                    AtomicKind::FetchSub | AtomicKind::SubFetch => BinOp::Fsub,
                    _ => {
                        // A numeric operand wins over NaN. Compare as floats
                        // but copy the winning representation bit for bit.
                        let lt = if matches!(kind, AtomicKind::FetchMin | AtomicKind::MinFetch) {
                            BinOp::FltQuiet
                        } else {
                            BinOp::FgtQuiet
                        };
                        let better = self.walk_fp_binop(b, lt, value, old);
                        let nan = self.walk_fp_binop(b, BinOp::Fne, old, old);
                        let take = b.binop(BinOp::Or, better, nan);
                        let other = self.atomic_bits_of(b, value, elem_ty);
                        return Self::atomic_select(b, take, bits, other);
                    }
                };
                let new = self.walk_fp_binop(b, op, old, value);
                self.atomic_bits_of(b, new, elem_ty)
            });
            let result = if kind.returns_new() { new } else { old };
            return Ok(self.atomic_value_from_bits(b, result, elem_ty));
        }
        match kind {
            AtomicKind::Init | AtomicKind::IsLockFree => unreachable!("lowered ahead of the match"),
            AtomicKind::Load => {
                let bits = b.atomic_load(addr, width, order);
                Ok(self.atomic_value_from_bits(b, bits, elem_ty))
            }
            AtomicKind::Store => {
                let value = self.walk_expr_rvalue(b, args[1])?;
                let bits = self.atomic_bits_of(b, value, elem_ty);
                b.atomic_store(addr, bits, width, order);
                // Used in statement position; the value is discarded.
                Ok(b.imm(0))
            }
            // Generic `__atomic_load(p, ret, mo)`: load `*p`, write it
            // through `ret`. `__atomic_store(p, val, mo)`: load `*val`,
            // write it to `*p`. Both move the bits through a pointer, so
            // the element type's register class is not involved.
            AtomicKind::LoadInto => {
                let value = b.atomic_load(addr, width, order);
                let ret = self.walk_expr_rvalue(b, args[1])?;
                b.store(ret, value, StoreKind::int_of_width(width));
                Ok(b.imm(0))
            }
            AtomicKind::StoreFrom => {
                let val_addr = self.walk_expr_rvalue(b, args[1])?;
                let value = b.load(val_addr, LoadKind::int_of_width(width));
                b.atomic_store(addr, value, width, order);
                Ok(b.imm(0))
            }
            AtomicKind::Exchange
            | AtomicKind::FetchAdd
            | AtomicKind::FetchSub
            | AtomicKind::FetchAnd
            | AtomicKind::FetchOr
            | AtomicKind::FetchXor => {
                let value = self.walk_expr_rvalue(b, args[1])?;
                let op = match kind {
                    AtomicKind::Exchange => AtomicRmwOp::Xchg,
                    AtomicKind::FetchAdd => AtomicRmwOp::Add,
                    AtomicKind::FetchSub => AtomicRmwOp::Sub,
                    AtomicKind::FetchAnd => AtomicRmwOp::And,
                    AtomicKind::FetchOr => AtomicRmwOp::Or,
                    AtomicKind::FetchXor => AtomicRmwOp::Xor,
                    _ => unreachable!(),
                };
                // C11 7.17.7p2: the prior value of the object. The atomic
                // instruction sets only the low `width` bytes; normalize
                // to the element type's representation (C99 6.3.1.3), the
                // same sign / zero extension a load of `elem_ty` performs.
                let bits = self.atomic_bits_of(b, value, elem_ty);
                let old = b.atomic_rmw(op, addr, bits, width, order);
                Ok(self.atomic_value_from_bits(b, old, elem_ty))
            }
            AtomicKind::FetchNand
            | AtomicKind::FetchMax
            | AtomicKind::FetchMin
            | AtomicKind::NandFetch
            | AtomicKind::MaxFetch
            | AtomicKind::MinFetch => {
                let value = self.walk_expr_rvalue(b, args[1])?;
                let value = self.extend_atomic_result(b, value, elem_ty);
                let signed = !is_unsigned_ty(elem_ty);
                let nand = matches!(kind, AtomicKind::FetchNand | AtomicKind::NandFetch);
                let max = matches!(kind, AtomicKind::FetchMax | AtomicKind::MaxFetch);
                let next = |b: &mut SsaBuilder, old| {
                    if nand {
                        let both = b.binop(BinOp::And, old, value);
                        return b.binop_imm(BinOp::Xor, both, -1);
                    }
                    let lt = if signed { BinOp::Lt } else { BinOp::Ult };
                    let (l, r) = if max { (old, value) } else { (value, old) };
                    let take = b.binop(lt, l, r);
                    Self::atomic_select(b, take, old, value)
                };
                // LSE returns the previous bits. The *_fetch forms compute
                // the new value from them without rereading the object.
                if self.target.is_aarch64() && !nand && !is_pointer_ty(elem_ty) {
                    let op = match (signed, max) {
                        (true, true) => AtomicRmwOp::Smax,
                        (true, false) => AtomicRmwOp::Smin,
                        (false, true) => AtomicRmwOp::Umax,
                        (false, false) => AtomicRmwOp::Umin,
                    };
                    let raw = b.atomic_rmw(op, addr, value, width, order);
                    let old = self.extend_atomic_result(b, raw, elem_ty);
                    return Ok(if kind.returns_new() {
                        next(b, old)
                    } else {
                        old
                    });
                }
                let (prior, new) = self.cas_retry(b, addr, width, order, elem_ty, next);
                Ok(if kind.returns_new() {
                    self.extend_atomic_result(b, new, elem_ty)
                } else {
                    prior
                })
            }
            AtomicKind::CompareExchangeStrong => {
                // C11 7.17.7.4: on a match store `desired` and yield 1,
                // else write the prior contents into `*expected` and yield
                // 0. The exchange takes the comparand by value; the
                // write-back is a branch, as the abstract machine leaves
                // `*expected` alone on a match.
                let float = is_floating_scalar(elem_ty);
                let (lk, sk) = if float {
                    (
                        LoadKind::int_of_width(width),
                        StoreKind::int_of_width(width),
                    )
                } else {
                    (load_kind, store_kind)
                };
                let (place, vol) = self.cas_expected(b, args[1], elem_ty)?;
                let expected = place.load(b, lk, vol);
                let desired = self.walk_expr_rvalue(b, args[2])?;
                let desired = self.atomic_bits_of(b, desired, elem_ty);
                let old = b.atomic_cas(addr, expected, desired, width, order);
                let ok = self.cas_matched(b, old, expected, width);
                let write_back = b.new_block();
                let done = b.new_block();
                b.branch_zero(ok, write_back, done);
                b.switch_to(write_back);
                place.store(b, old, sk, vol);
                b.jmp(done);
                b.switch_to(done);
                Ok(ok)
            }
            AtomicKind::AddFetch
            | AtomicKind::SubFetch
            | AtomicKind::AndFetch
            | AtomicKind::OrFetch
            | AtomicKind::XorFetch => {
                // `__sync_*_and_fetch`: the read-modify-write yields the
                // prior value; recompute the post-operation value in plain
                // IR so a value with side effects is evaluated once.
                let value = self.walk_expr_rvalue(b, args[1])?;
                let (rmw, bin) = match kind {
                    AtomicKind::AddFetch => (AtomicRmwOp::Add, BinOp::Add),
                    AtomicKind::SubFetch => (AtomicRmwOp::Sub, BinOp::Sub),
                    AtomicKind::AndFetch => (AtomicRmwOp::And, BinOp::And),
                    AtomicKind::OrFetch => (AtomicRmwOp::Or, BinOp::Or),
                    AtomicKind::XorFetch => (AtomicRmwOp::Xor, BinOp::Xor),
                    _ => unreachable!(),
                };
                let old = b.atomic_rmw(rmw, addr, value, width, order);
                let old = self.extend_atomic_result(b, old, elem_ty);
                let new = b.binop(bin, old, value);
                Ok(self.extend_atomic_result(b, new, elem_ty))
            }
            AtomicKind::SyncCasVal | AtomicKind::SyncCasBool => {
                // `__sync_val/bool_compare_and_swap(p, old, new)`: the
                // prior `*p`, or whether it matched `old`.
                let old_val = self.walk_expr_rvalue(b, args[1])?;
                let old_val = self.atomic_bits_of(b, old_val, elem_ty);
                let new_val = self.walk_expr_rvalue(b, args[2])?;
                let new_val = self.atomic_bits_of(b, new_val, elem_ty);
                let prior = b.atomic_cas(addr, old_val, new_val, width, order);
                if matches!(kind, AtomicKind::SyncCasBool) {
                    Ok(self.cas_matched(b, prior, old_val, width))
                } else {
                    Ok(self.atomic_value_from_bits(b, prior, elem_ty))
                }
            }
        }
    }

    /// C11 7.17.7 on a 16-byte integer object, through the 16-byte
    /// compare-exchange: a load is the exchange of zero for zero, which
    /// leaves the object as it was; a store, an exchange and the
    /// read-modify-writes retry until the exchange of the prior contents
    /// for the new value matches. Each value is a 16-byte object's address.
    fn walk_atomic16(
        &mut self,
        b: &mut SsaBuilder,
        kind: AtomicKind,
        args: &[ExprId],
        elem_ty: i64,
        order: MemOrder,
    ) -> Result<ValueId, WalkError> {
        let addr = self.walk_expr_rvalue(b, args[0])?;
        let zero = |b: &mut SsaBuilder| (b.imm(0), b.imm(0));
        match kind {
            AtomicKind::Init | AtomicKind::IsLockFree => unreachable!("lowered by walk_atomic"),
            AtomicKind::FetchNand
            | AtomicKind::FetchMax
            | AtomicKind::FetchMin
            | AtomicKind::NandFetch
            | AtomicKind::MaxFetch
            | AtomicKind::MinFetch => {
                let value = self.int128_operand(b, args[1])?;
                let (prior, new) = self.cas16_retry(b, addr, order, |_, b, old| {
                    Self::atomic_extreme_or_nand_128(b, kind, elem_ty, old, value)
                });
                Ok(if kind.returns_new() { new } else { prior })
            }
            AtomicKind::Load | AtomicKind::LoadInto => {
                let prior = if matches!(kind, AtomicKind::Load) {
                    let z = zero(b);
                    self.int128_materialize(b, z)
                } else {
                    let ret = self.walk_expr_rvalue(b, args[1])?;
                    let z = zero(b);
                    self.int128_store(b, ret, z);
                    ret
                };
                let z = zero(b);
                let desired = self.int128_materialize(b, z);
                b.atomic_cas16(addr, prior, desired, order);
                Ok(if matches!(kind, AtomicKind::Load) {
                    prior
                } else {
                    b.imm(0)
                })
            }
            AtomicKind::Store | AtomicKind::StoreFrom | AtomicKind::Exchange => {
                let value = if matches!(kind, AtomicKind::StoreFrom) {
                    let at = self.walk_expr_rvalue(b, args[1])?;
                    self.int128_load(b, at)
                } else {
                    self.int128_operand(b, args[1])?
                };
                let (prior, _) = self.cas16_retry(b, addr, order, |_, _, _| value);
                Ok(if matches!(kind, AtomicKind::Exchange) {
                    prior
                } else {
                    b.imm(0)
                })
            }
            AtomicKind::FetchAdd
            | AtomicKind::FetchSub
            | AtomicKind::FetchAnd
            | AtomicKind::FetchOr
            | AtomicKind::FetchXor
            | AtomicKind::AddFetch
            | AtomicKind::SubFetch
            | AtomicKind::AndFetch
            | AtomicKind::OrFetch
            | AtomicKind::XorFetch => {
                let value = self.int128_operand(b, args[1])?;
                let halves = |b: &mut SsaBuilder, op, x: Halves, y: Halves| {
                    (b.binop(op, x.0, y.0), b.binop(op, x.1, y.1))
                };
                let (prior, new) = self.cas16_retry(b, addr, order, |_, b, old| match kind {
                    AtomicKind::FetchAdd | AtomicKind::AddFetch => Self::int128_add(b, old, value),
                    AtomicKind::FetchSub | AtomicKind::SubFetch => Self::int128_sub(b, old, value),
                    AtomicKind::FetchAnd | AtomicKind::AndFetch => {
                        halves(b, BinOp::And, old, value)
                    }
                    AtomicKind::FetchOr | AtomicKind::OrFetch => halves(b, BinOp::Or, old, value),
                    _ => halves(b, BinOp::Xor, old, value),
                });
                Ok(if kind.returns_new() { new } else { prior })
            }
            AtomicKind::CompareExchangeStrong => {
                let expected = self.walk_expr_rvalue(b, args[1])?;
                let desired = self.int128_operand(b, args[2])?;
                let desired = self.int128_materialize(b, desired);
                Ok(b.atomic_cas16(addr, expected, desired, order))
            }
            AtomicKind::SyncCasVal | AtomicKind::SyncCasBool => {
                let old = self.int128_operand(b, args[1])?;
                let prior = self.int128_materialize(b, old);
                let new = self.int128_operand(b, args[2])?;
                let desired = self.int128_materialize(b, new);
                let ok = b.atomic_cas16(addr, prior, desired, order);
                Ok(if matches!(kind, AtomicKind::SyncCasBool) {
                    ok
                } else {
                    prior
                })
            }
        }
    }

    /// Select a word without branching inside the compare-exchange loop.
    fn atomic_select(b: &mut SsaBuilder, take: ValueId, old: ValueId, value: ValueId) -> ValueId {
        let zero = b.imm(0);
        let mask = b.binop(BinOp::Sub, zero, take);
        let diff = b.binop(BinOp::Xor, old, value);
        let pick = b.binop(BinOp::And, diff, mask);
        b.binop(BinOp::Xor, old, pick)
    }

    pub(super) fn atomic_extreme_or_nand_128(
        b: &mut SsaBuilder,
        kind: AtomicKind,
        ty: i64,
        old: Halves,
        value: Halves,
    ) -> Halves {
        if matches!(kind, AtomicKind::FetchNand | AtomicKind::NandFetch) {
            let lo = b.binop(BinOp::And, old.0, value.0);
            let hi = b.binop(BinOp::And, old.1, value.1);
            return (
                b.binop_imm(BinOp::Xor, lo, -1),
                b.binop_imm(BinOp::Xor, hi, -1),
            );
        }
        let lt = if is_unsigned_ty(ty) {
            BinOp::Ult
        } else {
            BinOp::Lt
        };
        let (l, r) = if matches!(kind, AtomicKind::FetchMax | AtomicKind::MaxFetch) {
            (old, value)
        } else {
            (value, old)
        };
        let take = Self::int128_cmp(b, lt, l, r);
        (
            Self::atomic_select(b, take, old.0, value.0),
            Self::atomic_select(b, take, old.1, value.1),
        )
    }

    /// Exchange the 16-byte object at `addr` for `next(prior)`, retrying
    /// until the exchange matches; the prior contents and the value stored,
    /// as 16-byte objects. The first comparand is an unsynchronised read,
    /// which the exchange checks.
    pub(super) fn cas16_retry(
        &mut self,
        b: &mut SsaBuilder,
        addr: ValueId,
        order: MemOrder,
        next: impl Fn(&mut Self, &mut SsaBuilder, Halves) -> Halves,
    ) -> (ValueId, ValueId) {
        let first = self.int128_load(b, addr);
        let prior = self.int128_materialize(b, first);
        let slot = b.alloc_synthetic_struct(16, 16);
        let desired = b.local_addr(slot);
        let (retry, done) = (b.new_block(), b.new_block());
        b.jmp(retry);
        b.switch_to(retry);
        let old = self.int128_load(b, prior);
        let new = next(self, b, old);
        self.int128_store(b, desired, new);
        let ok = b.atomic_cas16(addr, prior, desired, order);
        b.branch_zero(ok, retry, done);
        b.switch_to(done);
        (prior, desired)
    }

    /// A read-modify-write as a compare-exchange retry: `next` maps the
    /// object's value, normalized to `elem_ty`, to the value to store, and
    /// the loop repeats while another writer changed the object between the
    /// read and the exchange. The normalized prior value and the raw stored value.
    fn cas_retry(
        &self,
        b: &mut SsaBuilder,
        addr: ValueId,
        width: u8,
        order: MemOrder,
        elem_ty: i64,
        next: impl Fn(&mut SsaBuilder, ValueId) -> ValueId,
    ) -> (ValueId, ValueId) {
        let slot = b.alloc_synthetic_local();
        let first = b.load(addr, LoadKind::int_of_width(width));
        let seen_at = b.local_addr(slot);
        b.store(seen_at, first, StoreKind::I64);
        let (retry, done) = (b.new_block(), b.new_block());
        b.jmp(retry);
        b.switch_to(retry);
        let seen_at = b.local_addr(slot);
        let raw = b.load(seen_at, LoadKind::I64);
        let old = self.extend_atomic_result(b, raw, elem_ty);
        let new = next(b, old);
        let prior = b.atomic_cas(addr, raw, new, width, order);
        let seen_at = b.local_addr(slot);
        b.store(seen_at, prior, StoreKind::I64);
        let ok = self.cas_matched(b, prior, raw, width);
        b.branch_zero(ok, retry, done);
        b.switch_to(done);
        (old, new)
    }

    /// The object a compare-exchange's `expected` operand points to, as a
    /// read-modify-write place, and whether its accesses are volatile.
    /// `&x` of an integer local of the object's width names the slot, so
    /// an `x` whose address goes nowhere else stays promotable.
    fn cas_expected(
        &mut self,
        b: &mut SsaBuilder,
        expected: ExprId,
        elem_ty: i64,
    ) -> Result<(RmwPlace, bool), WalkError> {
        let width = type_size_bytes(elem_ty, self.target);
        if let Expr::Unary {
            op: UnOp::AddrOf,
            child,
            ..
        } = self.ast.expr(expected)
            && let Expr::Ident {
                ty,
                class,
                is_thread_local: false,
                array_size: 0,
                ..
            } = self.ast.expr(*child)
            && *class == Token::Loc as i64
            && !is_floating_scalar(elem_ty)
            && !is_floating_scalar(*ty)
            && !is_struct_value_ty(*ty)
            && type_size_bytes(*ty, self.target) == width
        {
            let (child, ty) = (*child, *ty);
            let place = self.rmw_place(b, child, ty)?;
            let vol = self.rmw_is_volatile(&place, ty, child);
            return Ok((place, vol));
        }
        let vol =
            expr_ty(self.ast.expr(expected)).is_some_and(|t| is_pointer_ty(t) && is_volatile_ty(t));
        let addr = self.walk_expr_rvalue(b, expected)?;
        Ok((
            RmwPlace::Addr {
                addr,
                seg: AsmSeg::None,
                align: width as u8,
            },
            vol,
        ))
    }

    /// Whether a compare-exchange's zero-extended prior contents `prior`
    /// match the low `width` bytes of the comparand, the bytes it compared.
    pub(super) fn cas_matched(
        &self,
        b: &mut SsaBuilder,
        prior: ValueId,
        comparand: ValueId,
        width: u8,
    ) -> ValueId {
        let comparand = if width < 8 {
            b.binop_imm(BinOp::And, comparand, (1i64 << (8 * width)) - 1)
        } else {
            comparand
        };
        b.binop(BinOp::Eq, prior, comparand)
    }

    /// Narrow an integer value of type `src_ty` to `to_ty`'s storage
    /// width per C99 6.3.1.3: an unsigned target masks to width, and a
    /// signed narrowing (or a same-width signed view of an unsigned
    /// source) sign-extends the truncated value through the shift pair.
    /// A wider-or-equal signed conversion, a non-integer target and a
    /// target of 8 bytes or more need no op. The assignment, compound
    /// assignment and increment expressions share it with the cast
    /// path: their value has the left operand's converted type
    /// (6.5.16p3 / 6.5.16.2 / 6.5.2.4 / 6.5.3.1).
    pub(super) fn narrow_int_to_ty(
        &self,
        b: &mut SsaBuilder,
        v: ValueId,
        src_ty: i64,
        to_ty: i64,
    ) -> ValueId {
        if is_floating_scalar(to_ty) || is_struct_value_ty(to_ty) {
            return v;
        }
        let target_size = type_size_bytes(to_ty, self.target);
        let source_size = type_size_bytes(src_ty, self.target);
        // A 32-bit pointer converts to a wider integer as its 32 bits.
        if crate::badc_codegen::types::is_ptr32_ty(src_ty)
            && !is_pointer_ty(to_ty)
            && target_size >= 8
        {
            return b.binop_imm(BinOp::And, v, 0xffff_ffff);
        }
        if target_size == 0 || target_size >= 8 {
            return v;
        }
        let source_unsigned = is_unsigned_ty(src_ty)
            || (is_pointer_ty(src_ty) && !crate::badc_codegen::types::is_ptr32_ty(src_ty));
        let target_unsigned = is_unsigned_ty(to_ty)
            || (is_pointer_ty(to_ty) && !crate::badc_codegen::types::is_ptr32_ty(to_ty));
        if target_unsigned {
            let mask: i64 = match target_size {
                1 => 0xff,
                2 => 0xffff,
                4 => 0xffff_ffff,
                _ => return v,
            };
            b.binop_imm(BinOp::And, v, mask)
        } else {
            let needs_extend =
                target_size < source_size || (target_size == source_size && source_unsigned);
            if needs_extend {
                b.extend(v, super::types::sign_extend_kind(target_size))
            } else {
                v
            }
        }
    }

    /// The bits an atomic store of a value of type `elem_ty` writes. An
    /// integer or pointer is its own bits; a floating value has no
    /// register-class move in the IR, so it is written to a frame slot
    /// at its own width and read back as an integer.
    pub(super) fn atomic_bits_of(
        &self,
        b: &mut SsaBuilder,
        value: ValueId,
        elem_ty: i64,
    ) -> ValueId {
        if !is_floating_scalar(elem_ty) {
            return value;
        }
        let width = type_size_bytes(elem_ty, self.target) as u8;
        let slot = b.alloc_synthetic_local();
        let slot_addr = b.local_addr(slot);
        b.store(slot_addr, value, store_kind_for(elem_ty, self.target));
        b.load(slot_addr, LoadKind::int_of_width(width))
    }

    /// The value of type `elem_ty` the zero-extended bits of an atomic
    /// load represent: the element type's own representation for an
    /// integer (C99 6.3.1.3), and for a floating type the pattern read
    /// back through a frame slot, the inverse of [`Self::atomic_bits_of`].
    pub(super) fn atomic_value_from_bits(
        &self,
        b: &mut SsaBuilder,
        bits: ValueId,
        elem_ty: i64,
    ) -> ValueId {
        if !is_floating_scalar(elem_ty) {
            return self.extend_atomic_result(b, bits, elem_ty);
        }
        let width = type_size_bytes(elem_ty, self.target) as u8;
        let slot = b.alloc_synthetic_local();
        let slot_addr = b.local_addr(slot);
        b.store(slot_addr, bits, StoreKind::int_of_width(width));
        b.load(slot_addr, load_kind_for(elem_ty, self.target))
    }

    /// Normalize a sub-`int` atomic read-modify-write result to its
    /// element type's representation (C99 6.3.1.3): zero-extend an
    /// unsigned narrow type, sign-extend a signed one. A 4- or 8-byte
    /// type and a pointer ride the register at full width unchanged.
    pub(super) fn extend_atomic_result(
        &self,
        b: &mut SsaBuilder,
        v: ValueId,
        elem_ty: i64,
    ) -> ValueId {
        if is_pointer_ty(elem_ty) {
            return v;
        }
        let rs = type_size_bytes(elem_ty, self.target);
        if rs >= 8 {
            return v;
        }
        // The atomic instruction defines only the low `rs` bytes of the
        // prior value; canonicalize the rest per C99 6.3.1.3. `int` and
        // `long` are 4 bytes on LLP64, so every sub-8-byte width needs this.
        if is_unsigned_ty(elem_ty) {
            let mask: i64 = (1i64 << (rs as i64 * 8)) - 1;
            b.binop_imm(BinOp::And, v, mask)
        } else {
            let bits = 64i64 - (rs as i64) * 8;
            let shifted = b.binop_imm(BinOp::Shl, v, bits);
            b.binop_imm(BinOp::Shr, shifted, bits)
        }
    }

    /// Add `by` (+1 / -1) to a loaded scalar for `++` / `--`. Integer
    /// lvalues take the immediate-form add; a real floating lvalue (C99
    /// 6.5.3.1 / 6.5.2.4) adds `1.0` of its own precision through the FP
    /// path, since `BinOp::Add` would operate on the bit pattern.
    pub(super) fn increment_value(
        &mut self,
        b: &mut SsaBuilder,
        old: ValueId,
        by: i64,
        ty: i64,
    ) -> ValueId {
        if !is_floating_scalar(ty) {
            return b.binop_imm(BinOp::Add, old, by);
        }
        // Run in double and narrow back for a `float`, matching the
        // compound-assign path (C99 6.3.1.5). A direct single-precision
        // `fadd` is correct on the native targets but the SSA interpreter
        // does not lower it, so route both precisions through the f64 add.
        let one = b.imm((by as f64).to_bits() as i64);
        if is_float_ty(ty) {
            let wide = b.fp_widen_to_f64(old);
            let res = b.binop(BinOp::Fadd, wide, one);
            b.fp_narrow_to_f32(res)
        } else {
            b.binop(BinOp::Fadd, old, one)
        }
    }

    /// Resolve a read-modify-write target and read its current value.
    /// The lvalue is evaluated once (C99 6.5.2.4p2 / 6.5.16.2p3).
    pub(super) fn rmw_open(
        &mut self,
        b: &mut SsaBuilder,
        lvalue: ExprId,
        ty: i64,
    ) -> Result<RmwOpen, WalkError> {
        let load_kind = load_kind_for(ty, self.target);
        let store_kind = store_kind_for(ty, self.target);
        let place = self.rmw_place(b, lvalue, ty)?;
        let vol = self.rmw_is_volatile(&place, ty, lvalue);
        let old = place.load(b, load_kind, vol);
        Ok(RmwOpen {
            place,
            load_kind,
            store_kind,
            vol,
            old,
        })
    }

    /// Resolve where a read-modify-write operator targets its lvalue.
    /// A non-thread-local `Token::Loc` Ident keeps its frame slot so
    /// mem2reg can promote it, as the `Expr::Assign` shortcut does, and
    /// every other lvalue materializes an address.
    pub(super) fn rmw_place(
        &mut self,
        b: &mut SsaBuilder,
        lvalue: ExprId,
        ty: i64,
    ) -> Result<RmwPlace, WalkError> {
        // A bitfield member: compute the storage unit's address once so
        // the read and the write target the same unit (the object is
        // evaluated a single time per C99 6.5.2.4 / 6.5.16.2).
        if let Expr::Member {
            obj,
            field_off,
            bitfield: Some(bf),
            ty: member_ty,
            ..
        } = self.ast.expr(lvalue)
        {
            let bf = *bf;
            let seg = self.bitfield_access_seg(lvalue, *member_ty, bf)?;
            let obj = *obj;
            let field_off = *field_off;
            let base = self.walk_expr_rvalue(b, obj)?;
            let addr = if field_off != 0 {
                b.binop_imm(BinOp::Add, base, field_off)
            } else {
                base
            };
            let align = self.member_align(obj, field_off, bf.unit_size as u32);
            return Ok(RmwPlace::Bitfield {
                addr,
                bf,
                seg,
                align,
            });
        }
        let seg = self.access_seg(lvalue, ty)?;
        if let Expr::Ident {
            class,
            val,
            is_thread_local: false,
            ..
        } = self.ast.expr(lvalue)
            && *class == Token::Loc as i64
        {
            // A frame slot has no named address space; the parser
            // rejects such declarations.
            if seg != AsmSeg::None {
                return Err(WalkError::InvalidExpr {
                    id: lvalue,
                    kind: "named address space on automatic storage",
                });
            }
            return Ok(RmwPlace::Slot(*val));
        }
        let addr = self.walk_expr_lvalue(b, lvalue)?;
        let align = self.lvalue_align(
            lvalue,
            u32::from((store_kind_for(ty, self.target)).object_bytes()),
        );
        Ok(RmwPlace::Addr { addr, seg, align })
    }
}

/// A read-modify-write target with its access kinds and the value read
/// from it.
pub(super) struct RmwOpen {
    pub(super) place: RmwPlace,
    pub(super) load_kind: LoadKind,
    pub(super) store_kind: StoreKind,
    pub(super) vol: bool,
    pub(super) old: ValueId,
}

/// Where a read-modify-write operator (`++` / `--` / `op=`) reads and
/// writes its lvalue. A plain non-thread-local local of integer-class
/// storage width uses its frame slot directly and takes no `LocalAddr`,
/// so the slot stays promotable; every other lvalue routes through a
/// materialized address, which pins the object to memory.
pub(super) enum RmwPlace {
    Slot(i64),
    /// A materialized address, with the segment override every access
    /// to the lvalue rides (`AsmSeg::None` for the generic space).
    Addr {
        addr: ValueId,
        seg: AsmSeg,
        align: u8,
    },
    /// A bitfield read-modify-write target: the storage unit's address
    /// and the field descriptor. `load` extracts the field value;
    /// `store` merges the new value back into the unit, preserving the
    /// other bits. The passed `LoadKind` / `StoreKind` are ignored; the
    /// unit width comes from the descriptor.
    Bitfield {
        addr: ValueId,
        bf: BitfieldDesc,
        seg: AsmSeg,
        align: u8,
    },
}

impl RmwPlace {
    pub(super) fn load(&self, b: &mut SsaBuilder, kind: LoadKind, vol: bool) -> ValueId {
        match *self {
            RmwPlace::Slot(off) => b.load_local_vol(off, kind, vol),
            RmwPlace::Addr { addr, seg, align } => load_place(b, addr, kind, seg, vol, align),
            RmwPlace::Bitfield {
                addr,
                bf,
                seg,
                align,
            } => {
                // A 128-bit value never reaches here: its operators route
                // through the walker's 128-bit read-modify-write.
                extract_bitfield(b, addr, bf, seg, vol, align)
            }
        }
    }

    pub(super) fn store(&self, b: &mut SsaBuilder, value: ValueId, kind: StoreKind, vol: bool) {
        self.store_marked(b, value, kind, vol, false);
    }

    /// [`Self::store`] of a value whose overflow is undefined when `nsw`,
    /// which a local slot records (see [`Inst::StoreLocal`](crate::badc_codegen::ir::Inst::StoreLocal)).
    pub(super) fn store_marked(
        &self,
        b: &mut SsaBuilder,
        value: ValueId,
        kind: StoreKind,
        vol: bool,
        nsw: bool,
    ) {
        match *self {
            RmwPlace::Slot(off) => {
                b.store_local_marked(off, value, kind, vol, nsw);
            }
            RmwPlace::Addr { addr, seg, align } => {
                store_place(b, addr, value, kind, seg, vol, align);
            }
            RmwPlace::Bitfield {
                addr,
                bf,
                seg,
                align,
            } => {
                merge_into_bitfield(b, addr, bf, value, seg, vol, align);
            }
        }
    }
}
