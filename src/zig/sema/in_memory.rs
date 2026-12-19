//! Pointer coercion: Zig's `coerceExtra` pointer rules and the in-memory
//! coercion (`coerceInMemoryAllowed`) they rest on.

use super::Sema;
use crate::zig::ast::PtrSize;
use crate::zig::types::{PtrTypeInfo, TypeId, TypeKind};

impl Sema {
    /// Whether a value of `src` coerces to `dst` where both are pointers or
    /// pointer-like optionals, by size, element type, sentinel and alignment.
    /// Qualifiers and bit ranges are reported by the caller.
    pub fn pointer_coercion_ok(&mut self, src: TypeId, dst: TypeId) -> bool {
        let optional = |t: TypeId| matches!(self.types.get(t), TypeKind::Optional(_));
        if !(optional(src) && optional(dst)) {
            return self.pointer_coerces(src, dst);
        }
        match (self.pointer_of(src), self.pointer_of(dst)) {
            (Some(s), Some(d)) if self.is_pointer_like(src) && self.is_pointer_like(dst) => {
                // `?*T` to `?*anyopaque`.
                let opaque = d.child == TypeId::ANYOPAQUE && !self.is_pointer_like(s.child);
                opaque || self.in_memory(dst, src, false)
            }
            _ => true,
        }
    }

    fn pointer_coerces(&mut self, src: TypeId, dst: TypeId) -> bool {
        let (TypeKind::Pointer(s), TypeKind::Pointer(d)) =
            (self.types.get(src).clone(), self.types.get(dst).clone())
        else {
            return true;
        };
        let mutable = !d.is_const;
        let (one, many, slice, c) = (PtrSize::One, PtrSize::Many, PtrSize::Slice, PtrSize::C);
        let src_elem = self.types.get(s.child).clone();
        let dst_elem = self.types.get(d.child).clone();
        // `*T` to `*[1]T`.
        if s.size == one
            && d.size == one
            && let TypeKind::Array(a) = &dst_elem
            && a.len == 1
            && self.in_memory(a.child, s.child, mutable)
        {
            return true;
        }
        // `*[N]T` to `[]T`, `[*]T` and `[*c]T`.
        if s.size == one
            && d.size != one
            && let TypeKind::Array(a) = &src_elem
        {
            let sentinel_ok = d.sentinel.is_none_or(|ds| a.sentinel == Some(ds));
            if sentinel_ok && self.in_memory(d.child, a.child, mutable) {
                return true;
            }
        }
        if s.size == c || d.size == c {
            let opaque = d.child == TypeId::ANYOPAQUE || s.child == TypeId::ANYOPAQUE;
            return opaque || self.in_memory(d.child, s.child, mutable);
        }
        if d.child == TypeId::ANYOPAQUE && d.size != slice {
            return s.size != slice && !self.is_pointer_like(s.child);
        }
        // A pointer to a tuple coerces to a slice of its elements' type.
        if s.size == one
            && d.size == slice
            && matches!(&src_elem, TypeKind::Struct(st) if st.is_tuple)
        {
            return true;
        }
        if s.size == slice && d.size == many {
            let sentinel_ok = d.sentinel.is_some() && d.sentinel == s.sentinel;
            return sentinel_ok && self.in_memory(d.child, s.child, mutable);
        }
        self.ptrs_in_memory((src, &s), (dst, &d), false)
    }

    /// Whether `ty` is a pointer or an optional whose null is the zero
    /// address.
    fn is_pointer_like(&self, ty: TypeId) -> bool {
        match self.types.get(ty) {
            TypeKind::Pointer(_) => true,
            TypeKind::Optional(child) => matches!(
                self.types.get(*child),
                TypeKind::Pointer(p) if p.size != PtrSize::Slice && p.size != PtrSize::C && !p.is_allowzero
            ),
            _ => false,
        }
    }

    /// The pointer type of `ty`, a pointer or a pointer-like optional.
    fn pointer_of(&self, ty: TypeId) -> Option<PtrTypeInfo> {
        let ptr = match self.types.get(ty) {
            TypeKind::Optional(child) if self.is_pointer_like(ty) => *child,
            _ => ty,
        };
        match self.types.get(ptr) {
            TypeKind::Pointer(p) => Some(p.clone()),
            _ => None,
        }
    }

    fn allows_zero(&self, ty: TypeId, p: &PtrTypeInfo) -> bool {
        p.is_allowzero
            || p.size == PtrSize::C
            || matches!(self.types.get(ty), TypeKind::Optional(_))
    }

    /// Zig's `coerceInMemoryAllowedPtrs`: the pointer `src` (of type
    /// `src_ty`, a pointer or pointer-like optional) reinterpreted as `dst`.
    /// When `dest_is_mut`, the coercion must hold both ways.
    fn ptrs_in_memory(
        &mut self,
        (src_ty, s): (TypeId, &PtrTypeInfo),
        (dst_ty, d): (TypeId, &PtrTypeInfo),
        dest_is_mut: bool,
    ) -> bool {
        let c = s.size == PtrSize::C || d.size == PtrSize::C;
        let weaker = |sv: bool, dv: bool| sv == dv || (!dest_is_mut && dv);
        if (s.size != d.size && !c)
            || !weaker(s.is_const, d.is_const)
            || !weaker(s.is_volatile, d.is_volatile)
            || !weaker(self.allows_zero(src_ty, s), self.allows_zero(dst_ty, d))
            || s.packed != d.packed
        {
            return false;
        }
        if !self.in_memory(d.child, s.child, dest_is_mut || !d.is_const) {
            // `*[n:s]T` drops its sentinel to `*[n]T`.
            let drops_sentinel = match (self.types.get(s.child), self.types.get(d.child)) {
                (TypeKind::Array(sa), TypeKind::Array(da)) => {
                    let (sa, da) = (sa.clone(), da.clone());
                    sa.len == da.len
                        && sa.sentinel.is_some()
                        && da.sentinel.is_none()
                        && self.in_memory(da.child, sa.child, !d.is_const)
                }
                _ => false,
            };
            if dest_is_mut || !drops_sentinel {
                return false;
            }
        }
        let sentinel_ok = s.sentinel == d.sentinel
            || s.size == PtrSize::C
            || (!dest_is_mut && d.sentinel.is_none());
        if !sentinel_ok {
            return false;
        }
        if s.align.is_none() && d.align.is_none() && s.child == d.child {
            return true;
        }
        let mut align = |p: &PtrTypeInfo| match p.align {
            Some(a) => u64::from(a),
            None => {
                self.ensure_type_laid_out(p.child);
                self.align_of(p.child)
            }
        };
        let (sa, da) = (align(s), align(d));
        if dest_is_mut { da == sa } else { da <= sa }
    }

    /// Whether the optional `src` coerces to the optional `dst` as its
    /// payload (`?T` to `??T`): Sema's `coerceExtra` tries the in-memory
    /// coercion (`?*T` to `?*const T`) first.
    /// Whether a value of type `src` coerces to `dst` as its payload: an
    /// optional's or an error union's, which is then non-null or no error.
    pub(super) fn wraps_payload(&mut self, src: TypeId, dst: TypeId) -> bool {
        match (self.types.get(dst), self.types.get(src)) {
            (_, TypeKind::Undefined | TypeKind::NoReturn) => false,
            (TypeKind::Optional(_), TypeKind::Optional(_)) => {
                self.optional_wraps_optional(dst, src)
            }
            (TypeKind::Optional(_), TypeKind::Null) => false,
            (TypeKind::Optional(_), _) => true,
            (TypeKind::ErrorUnion { .. }, k) => !matches!(
                k,
                TypeKind::ErrorUnion { .. } | TypeKind::ErrorSet(_) | TypeKind::AnyError
            ),
            _ => false,
        }
    }

    pub(super) fn optional_wraps_optional(&mut self, dst: TypeId, src: TypeId) -> bool {
        let TypeKind::Optional(inner) = *self.types.get(dst) else {
            return false;
        };
        matches!(self.types.get(src), TypeKind::Optional(_))
            && !self.in_memory(dst, src, false)
            && self.in_memory(inner, src, false)
    }

    /// Zig's `coerceInMemoryAllowed`: whether a value of `src` is one of
    /// `dst` with the same bits. When `dest_is_mut`, it must hold both ways.
    pub(super) fn in_memory(&mut self, dst: TypeId, src: TypeId, dest_is_mut: bool) -> bool {
        if dst == src {
            return true;
        }
        if let (Some(dp), Some(sp)) = (self.pointer_of(dst), self.pointer_of(src)) {
            return self.ptrs_in_memory((src, &sp), (dst, &dp), dest_is_mut);
        }
        match (self.types.get(dst).clone(), self.types.get(src).clone()) {
            (
                TypeKind::Int {
                    signed: ds,
                    bits: db,
                },
                TypeKind::Int {
                    signed: ss,
                    bits: sb,
                },
            ) => ds == ss && db == sb,
            (TypeKind::Float { bits: db }, TypeKind::Float { bits: sb }) => db == sb,
            // Zig's `optional_shape`: a pointer-like optional and another differ.
            (TypeKind::Optional(dc), TypeKind::Optional(sc)) => {
                self.is_pointer_like(dst) == self.is_pointer_like(src)
                    && self.in_memory(dc, sc, dest_is_mut)
            }
            (
                TypeKind::ErrorUnion {
                    err: de,
                    payload: dp,
                },
                TypeKind::ErrorUnion {
                    err: se,
                    payload: sp,
                },
            ) => self.in_memory(dp, sp, dest_is_mut) && self.in_memory(de, se, dest_is_mut),
            (
                TypeKind::ErrorSet(_) | TypeKind::AnyError,
                TypeKind::ErrorSet(_) | TypeKind::AnyError,
            ) => {
                // An inferred set still being collected takes the other's errors.
                let holds = |this: &mut Self, outer: TypeId, inner: TypeId| {
                    if matches!(this.types.get(outer), TypeKind::AnyError)
                        || this.collecting(outer)
                        || this.collecting(inner)
                    {
                        return true;
                    }
                    match (this.error_set_members(outer), this.error_set_members(inner)) {
                        (Some(o), Some(i)) => i.iter().all(|n| o.contains(n)),
                        (Some(_), None) => !matches!(this.types.get(inner), TypeKind::AnyError),
                        (None, _) => true,
                    }
                };
                holds(self, dst, src) && (!dest_is_mut || holds(self, src, dst))
            }
            (TypeKind::Array(da), TypeKind::Array(sa)) => {
                da.len == sa.len
                    && da.sentinel == sa.sentinel
                    && self.in_memory(da.child, sa.child, dest_is_mut)
            }
            (TypeKind::Vector(dv), TypeKind::Vector(sv)) => {
                dv.len == sv.len && self.in_memory(dv.child, sv.child, dest_is_mut)
            }
            (TypeKind::Fn(df), TypeKind::Fn(sf)) => {
                (df.callconv, df.stack_align) == (sf.callconv, sf.stack_align)
                    && df.is_varargs == sf.is_varargs
                    && df.comptime_params == sf.comptime_params
                    && df.params.len() == sf.params.len()
                    && (sf.ret == TypeId::NORETURN && !dest_is_mut
                        || self.in_memory(df.ret, sf.ret, dest_is_mut))
                    && (df.params.iter().zip(&sf.params))
                        .all(|(&dp, &sp)| self.in_memory(sp, dp, dest_is_mut))
            }
            _ => false,
        }
    }
}
