//! Pointer coercion: Zig's `coerceExtra` pointer rules and the in-memory
//! coercion (`coerceInMemoryAllowed`) they rest on.

use super::Sema;
use super::comptime_val::one_possible_value;
use crate::zig::ast::PtrSize;
use crate::zig::types::{PtrTypeInfo, TypeId, TypeKind};
use alloc::{format, string::String, vec, vec::Vec};

impl Sema {
    /// Why the pointer type `src` does not coerce to `dst`: it drops `const`
    /// or `volatile`, or its child lies at another bit range of a host
    /// integer. C pointers coerce either way, and a pointer to an empty array
    /// or tuple drops `const`, as Zig's `checkPtrAttributes` allows.
    pub(super) fn ptr_coercion_notes(&self, src: TypeId, dst: TypeId) -> Vec<String> {
        let t = &self.types;
        let unopt = |ty| match t.get(ty) {
            TypeKind::Optional(inner) => *inner,
            _ => ty,
        };
        let (TypeKind::Pointer(s), TypeKind::Pointer(d)) = (t.get(unopt(src)), t.get(unopt(dst)))
        else {
            return Vec::new();
        };
        let empty = match t.get(s.child) {
            TypeKind::Array(a) => {
                a.len == 0
                    && (a.sentinel.is_none()
                        || d.sentinel.is_none() && !matches!(d.size, PtrSize::C | PtrSize::Many))
            }
            // A pointer to a tuple coerced to a slice has its own report.
            TypeKind::Struct(st) => {
                st.is_tuple && (st.fields.is_empty() || d.size == PtrSize::Slice)
            }
            _ => false,
        };
        let (sp, dp) = (s.packed.unwrap_or_default(), d.packed.unwrap_or_default());
        if s.size == PtrSize::C || d.size == PtrSize::C {
            Vec::new()
        } else if s.is_const && !d.is_const && !empty {
            vec![String::from("cast discards const qualifier")]
        } else if s.is_volatile && !d.is_volatile {
            vec![String::from("cast discards volatile qualifier")]
        } else {
            let (sh, dh, so, d_o) = (sp.host_size, dp.host_size, sp.bit_offset, dp.bit_offset);
            let host = (sh != dh).then(|| {
                format!("pointer host size '{sh}' cannot cast into pointer host size '{dh}'")
            });
            let off = (so != d_o).then(|| {
                format!("pointer bit offset '{so}' cannot cast into pointer bit offset '{d_o}'")
            });
            host.into_iter().chain(off).collect()
        }
    }

    /// Whether a value of `src` coerces to `dst` where both are pointers or
    /// pointer-like optionals, by size, element type, sentinel and alignment.
    fn pointer_coercion_ok(&mut self, src: TypeId, dst: TypeId) -> bool {
        if !self.ptr_coercion_notes(src, dst).is_empty() {
            return false;
        }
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
                    && df.noalias_params == sf.noalias_params
                    && df.is_generic(&self.types) == sf.is_generic(&self.types)
                    && df.params.len() == sf.params.len()
                    && (sf.ret == TypeId::GENERIC
                        || sf.ret == TypeId::NORETURN && !dest_is_mut
                        || self.in_memory(df.ret, sf.ret, dest_is_mut))
                    && (df.params.iter().zip(&sf.params))
                        .enumerate()
                        .all(|(i, (&dp, &sp))| {
                            let ct = |bits: u32| i < 32 && bits & (1 << i) != 0;
                            let (src_ct, dst_ct) = (ct(sf.comptime_params), ct(df.comptime_params));
                            (src_ct == dst_ct
                                || !dest_is_mut
                                    && src_ct
                                    && dp != TypeId::GENERIC
                                    && self.types.is_comptime_only(dp))
                                && (sp == TypeId::GENERIC
                                    || dp == TypeId::GENERIC
                                    || self.in_memory(sp, dp, dest_is_mut))
                        })
            }
            _ => false,
        }
    }

    /// Whether a run-time value of the numeric type `src` coerces to `dst`:
    /// an integer to an integer type holding all its values or to a float
    /// whose significand holds its precision, a float to a float at least as
    /// wide, never a float to an integer, as Zig's `coerceExtra`.
    pub(super) fn number_coercion(&self, src: TypeId, dst: TypeId) -> Option<bool> {
        let t = &self.types;
        let number = |ty| t.is_int(ty) || t.is_float(ty);
        if !number(src) || !number(dst) {
            return None;
        }
        Some(
            match (
                t.int_info(src),
                t.int_info(dst),
                t.float_bits(src),
                t.float_bits(dst),
            ) {
                (Some((ss, sb)), Some((ds, db)), _, _) => (ss == ds && db >= sb) || (ds && db > sb),
                (Some((ss, sb)), _, _, Some(db)) => {
                    let significand = match db {
                        16 => 11,
                        32 => 24,
                        64 => 53,
                        80 => 64,
                        _ => 113,
                    };
                    sb.saturating_sub(u16::from(ss)) <= significand
                }
                (_, Some(_), Some(_), _) => false,
                (_, _, Some(sb), Some(db)) => db >= sb,
                _ => {
                    matches!(src, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT)
                        || matches!(dst, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT)
                }
            },
        )
    }

    /// Whether a value of `src` coerces to `dst`, as Zig's `coerceExtra`
    /// decides: in memory, as a number, as the payload of an optional or
    /// error union, as a pointer, between a union and its tag, and element
    /// by element between arrays and vectors. A comptime-known value
    /// (`known`) also coerces to a number it may not fit, which
    /// `coerce_comptime` checks, and from an enum to a union, which
    /// `enum_to_union` decides.
    pub fn coercion_ok(&mut self, src: TypeId, dst: TypeId, known: bool) -> bool {
        if src == dst
            || matches!(src, TypeId::NORETURN | TypeId::UNDEFINED | TypeId::GENERIC)
            || dst == TypeId::GENERIC
            || self.in_memory(dst, src, false)
        {
            return true;
        }
        if let Some(runtime) = self.number_coercion(src, dst) {
            return known || runtime;
        }
        let pointers = self.pointer_of(src).is_some() && self.pointer_of(dst).is_some();
        match (self.types.get(dst).clone(), self.types.get(src).clone()) {
            (TypeKind::Optional(_), TypeKind::Null) => true,
            (TypeKind::Optional(_), TypeKind::Optional(_)) => {
                (pointers && self.pointer_coercion_ok(src, dst))
                    || self.optional_wraps_optional(dst, src)
            }
            (TypeKind::Optional(child), _) => self.coercion_ok(src, child, known),
            (TypeKind::ErrorUnion { err, .. }, TypeKind::ErrorSet(_) | TypeKind::AnyError) => {
                self.in_memory(err, src, false)
            }
            (TypeKind::ErrorUnion { payload, .. }, _) => self.coercion_ok(src, payload, known),
            (TypeKind::Pointer(_), TypeKind::Pointer(_)) => self.pointer_coercion_ok(src, dst),
            (TypeKind::Pointer(p), TypeKind::Null) => p.size == PtrSize::C,
            (TypeKind::Pointer(p), TypeKind::Optional(child)) => {
                p.size == PtrSize::C
                    && matches!(self.types.get(child), TypeKind::Pointer(_))
                    && self.pointer_coerces(child, dst)
            }
            (TypeKind::Pointer(p), TypeKind::Int { signed, .. }) if p.size == PtrSize::C => {
                let addr = if signed { TypeId::ISIZE } else { TypeId::USIZE };
                self.coercion_ok(src, addr, known)
            }
            (TypeKind::Enum(_), TypeKind::Union(u)) => u.tag_ty == Some(dst),
            (TypeKind::Union(u), TypeKind::Enum(e)) => {
                known
                    || !e.non_exhaustive
                        && u.tag_ty == Some(src)
                        && (u.fields.iter())
                            .all(|f| one_possible_value(&self.types, f.ty).is_some())
            }
            (TypeKind::Enum(_) | TypeKind::Union(_), TypeKind::EnumLiteral) => true,
            (TypeKind::Pointer(p), TypeKind::ComptimeInt) => p.size == PtrSize::C,
            // A function's body coerces as a pointer to it.
            (TypeKind::Pointer(_), TypeKind::Fn(_)) => {
                let ptr = self.types.intern_one_ptr(src, true);
                self.pointer_coercion_ok(ptr, dst)
            }
            (TypeKind::Array(d), TypeKind::Array(s)) => {
                d.len == s.len
                    && (d.sentinel.is_none() || d.sentinel == s.sentinel)
                    && self.in_memory(d.child, s.child, false)
            }
            (TypeKind::Array(d), TypeKind::Vector(s)) => {
                d.len == u64::from(s.len) && self.coercion_ok(s.child, d.child, known)
            }
            (TypeKind::Vector(d), TypeKind::Array(s)) => {
                u64::from(d.len) == s.len && self.coercion_ok(s.child, d.child, known)
            }
            (TypeKind::Vector(d), TypeKind::Vector(s)) => {
                d.len == s.len && self.coercion_ok(s.child, d.child, known)
            }
            // Tuple fields are coerced individually, including defaults.
            (TypeKind::Struct(d), TypeKind::Struct(s)) => {
                s.is_tuple && d.is_tuple && s.fields.len() <= d.fields.len()
            }
            (TypeKind::Array(d), TypeKind::Struct(s)) => {
                s.is_tuple && d.len == s.fields.len() as u64
            }
            (TypeKind::Vector(d), TypeKind::Struct(s)) => {
                s.is_tuple && d.len as usize == s.fields.len()
            }
            _ => false,
        }
    }
}
