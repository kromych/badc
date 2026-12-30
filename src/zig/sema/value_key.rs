//! The identity of comptime values: what the memos of calls, types, and
//! constants compare. The evaluator can hold one value in several forms; its
//! key follows its type, as Zig's `InternPool` has one index for it.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::zig::ast::PtrSize;
use crate::zig::types::*;

use super::Sema;
use super::comptime_val::{
    ComptimeKey, ComptimePathStep, ComptimePtr, ComptimeVal, Shared, one_possible_value,
    serialize_comptime,
};

/// The bytes of the array `vals` of `child`, when it is one of known bytes.
fn bytes_of(child: TypeId, vals: &[ComptimeVal]) -> Option<Shared<u8>> {
    let byte = |v: &ComptimeVal| match v {
        ComptimeVal::Int(i) => u8::try_from(*i).ok(),
        _ => None,
    };
    let vals = (child == TypeId::U8).then_some(vals)?;
    vals.iter().map(byte).collect()
}

impl Sema {
    /// The key of `val`, a value of type `ty`. Two values of one type have
    /// the same key when they are the same.
    pub(super) fn value_key(&mut self, ty: TypeId, val: &ComptimeVal) -> ComptimeKey {
        match (val, self.types.get(ty)) {
            (ComptimeVal::RuntimeValue, _) => ComptimeKey::RuntimeValue,
            (ComptimeVal::Undef, _) => match one_possible_value(&self.types, ty) {
                Some(only) => self.value_key(ty, &only),
                None => ComptimeKey::Undef,
            },
            (ComptimeVal::Null | ComptimeVal::Optional(None), _) => ComptimeKey::Null,
            (ComptimeVal::Int(0), _) if self.zero_is_null(ty) => ComptimeKey::Null,
            (ComptimeVal::Error(e) | ComptimeVal::ErrorUnion(Err(e)), _) => ComptimeKey::Error(*e),
            (ComptimeVal::Optional(Some(v)), &TypeKind::Optional(child)) => {
                ComptimeKey::Optional(Box::new(self.value_key(child, v)))
            }
            (v, &TypeKind::Optional(child)) => {
                ComptimeKey::Optional(Box::new(self.value_key(child, v)))
            }
            (ComptimeVal::ErrorUnion(Ok(v)), &TypeKind::ErrorUnion { payload, .. }) => {
                ComptimeKey::Payload(Box::new(self.value_key(payload, v)))
            }
            (v, &TypeKind::ErrorUnion { payload, .. }) => {
                ComptimeKey::Payload(Box::new(self.value_key(payload, v)))
            }
            (
                ComptimeVal::Array(vals) | ComptimeVal::Vector(vals) | ComptimeVal::Struct(vals),
                kind,
            ) => match kind {
                TypeKind::Struct(s) => {
                    let tys: Vec<TypeId> = s.fields.iter().map(|f| f.ty).collect();
                    self.parts_key(ComptimeKey::Struct, |i| tys.get(i).copied(), vals)
                }
                &TypeKind::Vector(VectorTypeInfo { child, .. }) => {
                    self.parts_key(ComptimeKey::Vector, |_| Some(child), vals)
                }
                &TypeKind::Array(ArrayTypeInfo { child, .. }) => match bytes_of(child, vals) {
                    Some(bytes) => ComptimeKey::Bytes(bytes),
                    None => self.parts_key(ComptimeKey::Array, |_| Some(child), vals),
                },
                _ => self.parts_key(ComptimeKey::Array, |_| None, vals),
            },
            (ComptimeVal::Union { field_idx, payload }, TypeKind::Union(u)) => {
                let field = u.fields.get(*field_idx).map_or(TypeId::VOID, |f| f.ty);
                match self.packed_image(ty, val) {
                    Some(bits) => ComptimeKey::Bits(bits),
                    None => {
                        ComptimeKey::Union(*field_idx, Box::new(self.value_key(field, payload)))
                    }
                }
            }
            (ComptimeVal::Union { field_idx, payload }, _) => {
                ComptimeKey::Union(*field_idx, Box::new(self.value_key(ty, payload)))
            }
            (ComptimeVal::Optional(Some(v)) | ComptimeVal::ErrorUnion(Ok(v)), _) => {
                self.value_key(ty, v)
            }
            (ComptimeVal::Ptr(ptr), _) => self.pointer_key(ptr),
            (ComptimeVal::Slice { ptr, len }, _) => {
                ComptimeKey::Slice(Box::new(self.pointer_key(ptr)), *len)
            }
            (ComptimeVal::Bytes(b), _) => ComptimeKey::Bytes(b.clone()),
            (ComptimeVal::Void, _) => ComptimeKey::Void,
            (ComptimeVal::Bool(b), _) => ComptimeKey::Bool(*b),
            (ComptimeVal::Int(i), _) => ComptimeKey::Int(*i),
            (ComptimeVal::BigInt(b), _) => ComptimeKey::BigInt((**b).clone()),
            (ComptimeVal::Float(f), _) => ComptimeKey::FloatBits(f.to_bits()),
            (ComptimeVal::Type(t), _) => ComptimeKey::Type(*t),
            (ComptimeVal::EnumLiteral(s), _) => ComptimeKey::EnumLiteral(s.clone()),
            (ComptimeVal::FnTemplate(k), _) => ComptimeKey::FnTemplate(k.clone()),
            (ComptimeVal::FnConcrete(id), _) => ComptimeKey::FnConcrete(*id),
            (ComptimeVal::ExternFn(id), _) => ComptimeKey::ExternFn(*id),
        }
    }

    /// Whether the address 0 is the `null` of `ty`: a C pointer, or an
    /// optional pointer that has no other address 0.
    fn zero_is_null(&self, ty: TypeId) -> bool {
        match self.types.get(ty) {
            TypeKind::Pointer(p) => p.size == PtrSize::C,
            TypeKind::Optional(child) => matches!(self.types.get(*child), TypeKind::Pointer(p)
                if matches!(p.size, PtrSize::One | PtrSize::Many) && !p.is_allowzero),
            _ => false,
        }
    }

    /// Whether `a` and `b` are the same value of type `ty`.
    pub(super) fn same_value(&mut self, ty: TypeId, a: &ComptimeVal, b: &ComptimeVal) -> bool {
        self.value_key(ty, a) == self.value_key(ty, b)
    }

    /// The key `of` the parts `vals`, whose types `ty` gives.
    fn parts_key(
        &mut self,
        of: fn(Vec<ComptimeKey>) -> ComptimeKey,
        ty: impl Fn(usize) -> Option<TypeId>,
        vals: &[ComptimeVal],
    ) -> ComptimeKey {
        let mut keys = Vec::with_capacity(vals.len());
        for (i, v) in vals.iter().enumerate() {
            keys.push(self.value_key(ty(i).unwrap_or(TypeId::TYPE), v));
        }
        match !keys.is_empty() && keys.iter().all(|k| *k == ComptimeKey::Undef) {
            true => ComptimeKey::Undef,
            false => of(keys),
        }
    }

    /// A pointer to a constant without a name has the slot of its value.
    fn pointer_key(&mut self, ptr: &ComptimePtr) -> ComptimeKey {
        match ptr {
            ComptimePtr::Address(at) => ComptimeKey::Int(*at),
            ComptimePtr::Null => ComptimeKey::Null,
            ComptimePtr::Global { id, offset } => ComptimeKey::Global(*id, *offset),
            ComptimePtr::Fn(id) => ComptimeKey::FnConcrete(*id),
            ComptimePtr::ExternFn(id) => ComptimeKey::ExternFn(*id),
            ComptimePtr::Const { val, ty } if val.holds_runtime() => {
                ComptimeKey::ConstPtr(*ty, Box::new(self.value_key(*ty, val)))
            }
            _ => match self.pointed_slot(ptr) {
                Some((slot, path, offset)) => ComptimeKey::Slot(slot, path, offset),
                None => ComptimeKey::Undef,
            },
        }
    }

    /// The slot that `ptr` points into, with the place in it. A constant
    /// without a name gets the slot of its value.
    pub(super) fn pointed_slot(
        &mut self,
        ptr: &ComptimePtr,
    ) -> Option<(u32, Vec<ComptimePathStep>, usize)> {
        Some(match ptr {
            ComptimePtr::Slot { slot, path, offset } => (*slot, path.clone(), *offset),
            ComptimePtr::Const { val, ty } => {
                (self.intern_const(*ty, (**val).clone()), Vec::new(), 0)
            }
            ComptimePtr::Bytes {
                bytes,
                offset,
                nul_terminated,
                within,
            } => {
                let (whole, at, nul) = match within.as_deref() {
                    Some(w) => (&w.bytes, w.start + offset, w.nul_terminated),
                    None => (bytes, *offset, *nul_terminated),
                };
                let sentinel = nul.then_some(Sentinel::ZERO);
                let ty = (self.types).intern_array(whole.len() as u64, TypeId::U8, sentinel);
                let slot = self.intern_const(ty, ComptimeVal::Bytes(whole.clone()));
                (slot, Vec::new(), at)
            }
            _ => return None,
        })
    }

    /// The slot that `ptr` points into, and the byte in it.
    pub(super) fn pointer_place(&mut self, ptr: &ComptimePtr) -> Option<(u32, i64)> {
        let (slot, path, offset) = self.pointed_slot(ptr)?;
        Some((
            slot,
            self.heap.place_offset(&self.types, slot, &path, offset)?,
        ))
    }

    /// The constant slot holding `val` of type `ty`, one per type and value.
    pub(super) fn intern_const(&mut self, ty: TypeId, val: ComptimeVal) -> u32 {
        let key = self.value_key(ty, &val);
        self.heap.intern_const((ty, key), val)
    }

    /// The sentinel `val` of a sequence of `child`.
    pub(super) fn intern_sentinel(&mut self, val: ComptimeVal, child: TypeId) -> Sentinel {
        let key = self.value_key(child, &val);
        self.types.intern_sentinel(val, key)
    }

    /// The bits of `val`, a value of the packed type `ty`, or `None` for a
    /// value with a part that has none, and for another type.
    pub(super) fn packed_image(&self, ty: TypeId, val: &ComptimeVal) -> Option<Vec<u8>> {
        if !self.types.is_packed(ty) || val.holds_undef() {
            return None;
        }
        let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
        serialize_comptime(&self.types, &self.heap, ty, val, &mut bytes, &mut relocs)?;
        let n = self.types.bit_size_of(ty) as usize;
        bytes.truncate(n.div_ceil(8));
        if !n.is_multiple_of(8)
            && let Some(last) = bytes.last_mut()
        {
            *last &= (1 << (n % 8)) - 1;
        }
        relocs.is_empty().then_some(bytes)
    }
}
