//! Values of enums: what tells their variant, and their fields.

use super::super::int128::{cmp128, imm_i128, load_pair, store_pair, sub128};
use super::super::{load_kind_for, store_kind_for};
use super::{AggDst, FnIrGen, IrVal};
use crate::badc_codegen::ir::{BinOp, LoadKind, ValueId};
use crate::rust::ast::BinOpKind;
use crate::rust::hir::{Check, HirEnumInit, HirExpr};
use crate::rust::types::{EnumType, FixedInt, Tag, TagNiche, TypeId, TypeKind, int_type};
use alloc::sync::Arc;
use alloc::vec::Vec;

/// The outcome of a test of a value.
pub(crate) enum Test {
    Always,
    Never,
    If(ValueId),
}

/// The value that a field of a new variant gets.
pub(super) enum FieldValue<'a> {
    Of(&'a HirExpr),
    Is(IrVal),
}

/// The bits of an integer: with its sign or zeros in a register, or as two halves.
#[derive(Clone, Copy)]
enum Bits {
    One(ValueId),
    Two(ValueId, ValueId),
}

impl FnIrGen<'_, '_> {
    pub(in crate::rust::irgen) fn enum_type(&self, ty: TypeId) -> Arc<EnumType> {
        match self.types().get(ty) {
            TypeKind::Enum(e) => e.clone(),
            _ => panic!("`{}` is not an enum", self.types().type_name(ty)),
        }
    }

    /// The address `offset` bytes after `base`.
    pub(in crate::rust::irgen) fn after(&mut self, base: ValueId, offset: u64) -> ValueId {
        match offset {
            0 => base,
            _ => self.b.binop_imm(BinOp::Add, base, offset as i64),
        }
    }

    /// The integer that tells the variant of the value `val`.
    fn tag(&mut self, val: IrVal, ty: TypeId, e: &EnumType) -> Option<Bits> {
        let (offset, kind) = e.tag_place()?;
        if let (IrVal::Scalar(v), Some(_)) = (val, e.scalar()) {
            return Some(Bits::One(v));
        }
        if let (IrVal::Unaligned(_), true) = (val, kind.bits() == 128) {
            let own = IrVal::Addr(self.materialize_addr(val, ty));
            return self.tag(own, ty, e);
        }
        let base = self.source_addr(val, ty).0;
        let at = self.after(base, offset);
        Some(if kind.bits() < 128 {
            let kind = load_kind_for(self.types(), int_type(kind));
            Bits::One(self.b.load_at(at, kind, false, val.stated_align()))
        } else if has_low_half(e) {
            Bits::One(self.b.load(at, LoadKind::I64))
        } else {
            let (low, high) = load_pair(&mut self.b, at);
            Bits::Two(low, high)
        })
    }

    /// Whether `tag` has these bits of an integer of the type `kind`.
    fn has_bits(&mut self, tag: Bits, bits: u128, kind: FixedInt, op: BinOpKind) -> ValueId {
        match tag {
            Bits::One(v) => {
                let c = self.b.imm(extended(bits, kind));
                let op = if op == BinOpKind::Eq {
                    BinOp::Eq
                } else {
                    BinOp::Ne
                };
                self.b.binop(op, v, c)
            }
            Bits::Two(low, high) => {
                let (l, h) = imm_i128(&mut self.b, bits as i128);
                cmp128(&mut self.b, op, low, high, l, h, false)
            }
        }
    }

    /// The distance of `tag` from the first value of the niche `n`, and whether it is one of
    /// the values that tell a variant.
    fn distance(&mut self, tag: Bits, n: TagNiche) -> (ValueId, ValueId) {
        let count = n.count() as i64;
        match tag {
            Bits::One(v) => {
                let start = extended(n.start, n.kind);
                let distance = self.b.binop_imm(BinOp::Sub, v, start);
                let distance = match n.kind.bits() {
                    64 => distance,
                    _ => self.b.binop_imm(BinOp::And, distance, n.kind.mask() as i64),
                };
                (distance, self.b.binop_imm(BinOp::Ult, distance, count))
            }
            Bits::Two(low, high) => {
                let (l, h) = imm_i128(&mut self.b, n.start as i128);
                let (low, high) = sub128(&mut self.b, low, high, l, h);
                let (l, h) = imm_i128(&mut self.b, i128::from(count));
                let is_one = cmp128(&mut self.b, BinOpKind::Lt, low, high, l, h, false);
                (low, is_one)
            }
        }
    }

    /// Whether the value `val` is the variant `index`.
    pub(crate) fn test_variant(&mut self, val: IrVal, ty: TypeId, index: usize) -> Test {
        let e = self.enum_type(ty);
        let Some(tag) = self.tag(val, ty, &e) else {
            return match *e.tag == Tag::Only(Some(index)) {
                true => Test::Always,
                false => Test::Never,
            };
        };
        Test::If(match (*e.tag, e.tag_bits(index)) {
            (Tag::Only(_), _) => return Test::Never,
            (Tag::Direct(kind) | Tag::Niche(TagNiche { kind, .. }), Some(bits)) => {
                self.has_bits(tag, bits, kind, BinOpKind::Eq)
            }
            (Tag::Direct(_), None) => return Test::Never,
            (Tag::Niche(n), None) if n.main != index => return Test::Never,
            (Tag::Niche(n), None) if n.count() == 1 => {
                self.has_bits(tag, n.start, n.kind, BinOpKind::Ne)
            }
            (Tag::Niche(n), None) => {
                let (_, is_other) = self.distance(tag, n);
                self.b.binop_imm(BinOp::Eq, is_other, 0)
            }
        })
    }

    /// What a switch over the variants of the value compares: the tag, or for a niche the
    /// distance from its first value and whether it is one of the values for a variant.
    pub(crate) fn switch_value(
        &mut self,
        val: IrVal,
        ty: TypeId,
    ) -> (ValueId, Option<(TagNiche, ValueId)>) {
        let e = self.enum_type(ty);
        let tag = self.tag(val, ty, &e);
        match (*e.tag, tag) {
            (Tag::Niche(n), Some(tag)) => {
                let (distance, is_one) = self.distance(tag, n);
                (distance, Some((n, is_one)))
            }
            (_, Some(Bits::One(tag))) => (tag, None),
            _ => unreachable!("the variants have keys"),
        }
    }

    /// The field number `field` of the variant `index`, which `val` is.
    pub(crate) fn variant_field(
        &mut self,
        val: IrVal,
        ty: TypeId,
        index: usize,
        field: usize,
    ) -> IrVal {
        let e = self.enum_type(ty);
        let f = &e.variants[index].fields[field];
        if self.types().is_zero_sized(f.ty) {
            return IrVal::Void;
        }
        if let (IrVal::Scalar(_), Some(_)) = (val, e.scalar())
            && !self.types().is_aggregate(f.ty)
        {
            return val;
        }
        let base = self.materialize_addr(val, ty);
        let at = self.after(base, f.offset);
        self.load_irval_from_addr(at, f.ty, false)
    }

    pub(super) fn eval_enum_init(
        &mut self,
        init: &HirEnumInit,
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let fields = init
            .fields
            .iter()
            .map(|(i, value)| (*i, FieldValue::Of(value)));
        let fields: Vec<_> = fields.collect();
        self.make_variant(ty, init.variant_idx, &fields, dst)
    }

    /// The variant `index` with these values of its fields.
    pub(super) fn make_variant(
        &mut self,
        ty: TypeId,
        index: usize,
        fields: &[(usize, FieldValue<'_>)],
        dst: Option<AggDst>,
    ) -> IrVal {
        let e = self.enum_type(ty);
        let (size, scalar) = (e.size, e.scalar());
        let bits = e.tag_bits(index);
        if size == 0 || scalar.is_some() {
            let mut result = IrVal::Void;
            for (i, value) in fields {
                let v = self.field_value(value);
                if self.terminated {
                    return IrVal::Void;
                }
                if !self.types().is_zero_sized(e.variants[index].fields[*i].ty) {
                    result = v;
                }
            }
            return match (scalar, bits, result) {
                (None, ..) => IrVal::Void,
                (Some(kind), Some(bits), _) => IrVal::Scalar(self.b.imm(extended(bits, kind))),
                (Some(kind), None, result) => {
                    let v = self.as_scalar(result, int_type(kind));
                    // The field never has the value that tells another variant.
                    let is_zero_other = |n: TagNiche| n.start == 0 && n.count() == 1;
                    IrVal::Scalar(match *e.tag {
                        Tag::Niche(n) if is_zero_other(n) && kind.bits() == n.kind.bits() => {
                            self.b.nonzero(v)
                        }
                        _ => v,
                    })
                }
            };
        }
        let addr = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        if let (Some((offset, kind)), Some(bits)) = (e.tag_place(), bits) {
            let at = self.after(addr, offset);
            if kind.bits() < 128 {
                let tag = self.b.imm(extended(bits, kind));
                let kind = store_kind_for(self.types(), int_type(kind));
                self.b.store(at, tag, kind);
            } else {
                let (low, high) = imm_i128(&mut self.b, bits as i128);
                store_pair(&mut self.b, at, low, high);
            }
        }
        for (i, value) in fields {
            let f = &e.variants[index].fields[*i];
            let at = self.after(addr, f.offset);
            match value {
                FieldValue::Of(value) => {
                    self.eval_part(value, at, f.ty, false);
                }
                FieldValue::Is(value) => self.store_irval_to_addr(at, *value, f.ty, false),
            }
            if self.terminated {
                return IrVal::Void;
            }
        }
        self.end_moved(fields.iter().filter_map(|(_, value)| match value {
            FieldValue::Of(value) => Some(*value),
            FieldValue::Is(_) => None,
        }));
        IrVal::Addr(addr)
    }

    fn field_value(&mut self, value: &FieldValue<'_>) -> IrVal {
        match value {
            FieldValue::Of(value) => self.eval_expr(value),
            FieldValue::Is(value) => *value,
        }
    }

    /// Ends the program if an enum in the value `val` of the type `ty`, which has the bits of
    /// another type, has a tag that it never has.
    pub(super) fn check_tags(&mut self, val: IrVal, ty: TypeId) {
        let parts: Vec<(u64, TypeId)> = match self.types().get(ty) {
            TypeKind::Enum(e) if *e.tag == Tag::Only(None) => {
                let (bad, tag) = (self.b.imm(1), self.b.imm(0));
                return self.trap_if(bad, Check::InvalidEnum, &[tag]);
            }
            TypeKind::Enum(_) => return self.check_tag(val, ty),
            TypeKind::Struct(s) => {
                let offsets = (0..s.fields.len()).map(|i| self.types().field_offset(ty, i));
                offsets.zip(s.fields.iter().map(|f| f.ty)).collect()
            }
            TypeKind::Tuple(t) => {
                let offsets = t.offsets.iter().copied();
                offsets.zip(t.elems.iter().copied()).collect()
            }
            _ => return,
        };
        let (addr, _) = self.source_addr(val, ty);
        let is_packed = val.stated_align() > 0 || self.types().packed_align(ty).is_some();
        for (offset, part) in parts {
            let at = self.after(addr, offset);
            self.check_tags(IrVal::at(at, is_packed), part);
        }
    }

    fn check_tag(&mut self, val: IrVal, ty: TypeId) {
        let Some(niche) = self.types().niche(ty) else {
            return;
        };
        let e = self.enum_type(ty);
        // TODO: tags of 128 bits.
        if e.tag_place() != Some((niche.offset, niche.kind)) || niche.kind.bits() > 64 {
            return;
        }
        let (first, last) = niche.range();
        let mask = niche.kind.mask();
        let (addr, _) = self.source_addr(val, ty);
        let at = self.after(addr, niche.offset);
        let kind = load_kind_for(self.types(), int_type(niche.kind));
        let mut tag = self.b.load_at(at, kind, false, val.stated_align());
        if niche.kind.bits() < 64 {
            tag = self.b.binop_imm(BinOp::And, tag, mask as i64);
        }
        let mut distance = self.b.binop_imm(BinOp::Sub, tag, first as i64);
        if niche.kind.bits() < 64 {
            distance = self.b.binop_imm(BinOp::And, distance, mask as i64);
        }
        let span = last.wrapping_sub(first) & mask;
        let bad = self.b.binop_imm(BinOp::Ugt, distance, span as i64);
        self.trap_if(bad, Check::InvalidEnum, &[tag]);
        if !matches!(*e.tag, Tag::Direct(_)) || e.variants.len() as u128 > span {
            return;
        }
        // Not all numbers in the range are discriminants.
        let mut is_one = self.b.imm(0);
        for i in 0..e.variants.len() {
            let bits = e.tag_bits(i).unwrap_or(0);
            let is_this = self.b.binop_imm(BinOp::Eq, tag, bits as i64);
            is_one = self.b.binop(BinOp::Or, is_one, is_this);
        }
        let bad = self.b.binop_imm(BinOp::Eq, is_one, 0);
        self.trap_if(bad, Check::InvalidEnum, &[tag]);
    }

    /// The discriminant of the enum `val` as an integer of the type `to`.
    pub(super) fn discriminant(&mut self, val: IrVal, ty: TypeId, to: TypeId) -> IrVal {
        let e = self.enum_type(ty);
        let tag = self.tag(val, ty, &e);
        match (*e.tag, tag) {
            (Tag::Direct(kind), Some(Bits::Two(low, high))) => {
                let from = int_type(kind);
                let at = self.alloc_temp_addr(from);
                store_pair(&mut self.b, at, low, high);
                self.convert(IrVal::Addr(at), from, to)
            }
            (Tag::Direct(kind), Some(Bits::One(v))) => {
                // Of a wide tag, only the low half was read.
                let kind = match (kind.bits(), kind.signed()) {
                    (128, true) => FixedInt::I64,
                    (128, false) => FixedInt::U64,
                    _ => kind,
                };
                self.convert(IrVal::Scalar(v), int_type(kind), to)
            }
            (Tag::Niche(n), Some(tag)) => {
                // The discriminants are the indices: that of `main`, changed to that of
                // another variant if the tag has one of their values.
                let main = n.main as i64;
                let index = if n.count() == 1 {
                    let is_other = self.has_bits(tag, n.start, n.kind, BinOpKind::Eq);
                    let change = self
                        .b
                        .binop_imm(BinOp::Mul, is_other, n.first as i64 - main);
                    self.b.binop_imm(BinOp::Add, change, main)
                } else {
                    let (distance, is_other) = self.distance(tag, n);
                    let other = self.b.binop_imm(BinOp::Add, distance, n.first as i64);
                    let change = self.b.binop_imm(BinOp::Xor, other, main);
                    let zero = self.b.imm(0);
                    let mask = self.b.binop(BinOp::Sub, zero, is_other);
                    let change = self.b.binop(BinOp::And, change, mask);
                    self.b.binop_imm(BinOp::Xor, change, main)
                };
                self.convert(IrVal::Scalar(index), int_type(FixedInt::I64), to)
            }
            (tag, _) => {
                let only = match tag {
                    Tag::Only(Some(only)) => e.variants[only].discriminant,
                    _ => 0,
                };
                let (low, high) = imm_i128(&mut self.b, only);
                if !self.types().is_aggregate(to) {
                    return IrVal::Scalar(self.normalize_int(low, to));
                }
                let at = self.alloc_temp_addr(to);
                store_pair(&mut self.b, at, low, high);
                IrVal::Addr(at)
            }
        }
    }
}

/// Whether the low half of a 128-bit tag tells the variant. Such a tag has this size only
/// because of the room before the first field, and the discriminants have fewer bits.
fn has_low_half(e: &EnumType) -> bool {
    matches!(*e.tag, Tag::Direct(_)) && e.repr.int_tag.is_none()
}

/// The number by which a switch knows the variant `index`: its tag, or for a niche the index
/// itself. None if the tag does not fit a register.
pub(crate) fn switch_key(e: &EnumType, index: usize) -> Option<i64> {
    match *e.tag {
        Tag::Only(_) => None,
        Tag::Niche(n) => (n.kind.bits() < 128).then_some(index as i64),
        Tag::Direct(kind) if kind.bits() < 128 => Some(extended(e.tag_bits(index)?, kind)),
        Tag::Direct(_) => has_low_half(e).then(|| e.variants[index].discriminant as i64),
    }
}

/// The register with an integer of the type `kind` that has these bits.
fn extended(bits: u128, kind: FixedInt) -> i64 {
    let unused = 64 - u32::from(kind.bits().min(64));
    let bits = (bits as u64) << unused;
    match kind.signed() {
        true => bits as i64 >> unused,
        false => (bits >> unused) as i64,
    }
}
