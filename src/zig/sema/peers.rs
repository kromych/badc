//! Peer types of pointers, tuples, and branch operands.

use super::super::ast::*;
use super::super::span::Span;
use super::super::types::*;
use super::comptime_val::ComptimeVal;
use super::{Peer, Sema, comptime_val};
use crate::badc_codegen::bigint::BigInt;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

impl Sema {
    /// The alignment of the peer type of pointers `a` and `b`, reading the
    /// pointee of one without an alignment when the other states one,
    /// resolved first.
    fn peer_ptr_align(&mut self, a: &PtrTypeInfo, b: &PtrTypeInfo) -> Option<u32> {
        match (a.align, b.align) {
            (None, Some(_)) => self.ensure_type_laid_out(a.child),
            (Some(_), None) => self.ensure_type_laid_out(b.child),
            _ => {}
        }
        self.types.peer_ptr_align(a, b)
    }

    /// A C pointer and a pointer other than a slice, as Zig's `c_ptr`
    /// strategy: a C pointer to the child one coerces to in memory, with the
    /// qualifiers of both and the sentinel they share.
    fn peer_c_ptr(&mut self, a: &PtrTypeInfo, b: &PtrTypeInfo) -> Option<TypeId> {
        let (c, o) = match (a.size, b.size) {
            (PtrSize::C, s) if s != PtrSize::Slice => (a, b),
            (s, PtrSize::C) if s != PtrSize::Slice => (b, a),
            _ => return None,
        };
        let child = if c.child == o.child || self.in_memory(c.child, o.child, false) {
            c.child
        } else if self.in_memory(o.child, c.child, false) {
            o.child
        } else {
            return None;
        };
        let align = self.peer_ptr_align(c, o);
        Some(self.types.intern_ptr(PtrTypeInfo {
            child,
            is_const: c.is_const || o.is_const,
            is_volatile: c.is_volatile || o.is_volatile,
            align,
            sentinel: c.sentinel.filter(|_| c.sentinel == o.sentinel),
            ..*c
        }))
    }

    /// The length and common element of a homogeneous tuple, as Zig's
    /// `typeIsArrayLike`. The empty tuple can coerce to any element type.
    fn tuple_array_like(&mut self, ty: TypeId) -> Option<(u64, TypeId)> {
        self.ensure_fields(ty);
        let TypeKind::Struct(s) = self.types.get(ty) else {
            return None;
        };
        let first = match s.fields.first() {
            _ if !s.is_tuple => return None,
            None => return Some((0, TypeId::NORETURN)),
            Some(f) => f.ty,
        };
        (s.fields.iter().all(|f| f.ty == first)).then_some((s.fields.len() as u64, first))
    }

    /// The peer type of two pointers where one points to a tuple, which
    /// joins as a pointer to an array of its fields' type: a pointer to an
    /// array of a shared length, else a slice, or a many-item pointer with
    /// one.
    fn peer_tuple_ptr(&mut self, pa: &PtrTypeInfo, pb: &PtrTypeInfo) -> Option<TypeId> {
        let mut tuple = |p: &PtrTypeInfo| match p.size {
            PtrSize::One => self.tuple_array_like(p.child),
            _ => None,
        };
        let (ta, tb) = (tuple(pa), tuple(pb));
        if ta.is_none() && tb.is_none() {
            return None;
        }
        let view = |s: &Self, p: &PtrTypeInfo, t: Option<(u64, TypeId)>| match (p.size, t) {
            (PtrSize::One, Some((n, e))) => Some((Some(n), e)),
            (PtrSize::One, None) => match s.types.get(p.child) {
                TypeKind::Array(a) => Some((Some(a.len), a.child)),
                _ => None,
            },
            (PtrSize::Slice | PtrSize::Many, _) => Some((None, p.child)),
            (PtrSize::C, _) => None,
        };
        let ((la, ea), (lb, eb)) = (view(self, pa, ta)?, view(self, pb, tb)?);
        let elem = match (ea, eb) {
            _ if ea == eb => ea,
            (TypeId::NORETURN, _) => eb,
            (_, TypeId::NORETURN) => ea,
            _ => return None,
        };
        let many = pa.size == PtrSize::Many || pb.size == PtrSize::Many;
        let (size, child) = match (la, lb) {
            (Some(n), Some(m)) if n == m && ea == eb => {
                (PtrSize::One, self.types.intern_array(n, elem, None))
            }
            _ if many => (PtrSize::Many, elem),
            _ => (PtrSize::Slice, elem),
        };
        let align = self.peer_ptr_align(pa, pb);
        Some(self.types.intern_ptr(PtrTypeInfo {
            size,
            is_const: pa.is_const || pb.is_const,
            is_volatile: pa.is_volatile || pb.is_volatile,
            is_allowzero: pa.is_allowzero || pb.is_allowzero,
            align,
            sentinel: None,
            child,
            packed: None,
        }))
    }

    /// The slice of `child` that pointers `a` and `b` resolve to as peers,
    /// aligned by [`Self::peer_ptr_align`].
    fn peer_slice(
        &mut self,
        child: TypeId,
        a: &PtrTypeInfo,
        b: &PtrTypeInfo,
        sentinel: Option<Sentinel>,
    ) -> TypeId {
        self.peer_ptr_align(a, b);
        self.types.peer_slice(child, a, b, sentinel)
    }

    /// The peer type of `peers`, whatever their order. Zig resolves all
    /// peers at once, so a many-item or C pointer joins pointers to arrays of
    /// any lengths; it is taken first, before two such pointers meet as a
    /// slice. Reports as [`Self::peer_type_at`] does.
    pub fn peer_types_at(&mut self, file: FileId, at: Span, peers: &[Peer]) -> TypeId {
        self.peer_types_in(file, at, peers, false)
    }

    /// Resolve a whole merge, joining destructured values by element.
    pub fn peer_types_in(&mut self, file: FileId, at: Span, peers: &[Peer], elems: bool) -> TypeId {
        if let [p] = peers {
            return p.0;
        }
        let many = |s: &Self, t: TypeId| matches!(s.types.get(t), TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C));
        let (first, rest): (Vec<Peer>, Vec<Peer>) = peers.iter().partition(|p| many(self, p.0));
        let mut res: Peer = (TypeId::NORETURN, None);
        for p in first.into_iter().chain(rest) {
            let ty = self.peer_type_in(file, at, res, p, elems);
            res = (ty, res.1.or(p.1).filter(|_| ty != TypeId::NORETURN));
        }
        res.0
    }

    /// The peer type of `a` and `b`. When no rule joins them, reports Zig's
    /// "incompatible types" at `at`, with a note at each peer's location
    /// known, and gives `a`'s type.
    pub fn peer_type_at(&mut self, file: FileId, at: Span, a: Peer, b: Peer) -> TypeId {
        self.peer_type_in(file, at, a, b, false)
    }

    /// `peer_type_at`, of the values of a destructuring when `elems`.
    pub fn peer_type_in(
        &mut self,
        file: FileId,
        at: Span,
        a: Peer,
        b: Peer,
        elems: bool,
    ) -> TypeId {
        if let Some(ty) = self.peer_join_in(a.0, b.0, elems) {
            return ty;
        }
        if let Some((sa, sb)) = self.tuple_pair(a.0, b.0) {
            for i in 0..sa.fields.len() {
                if self
                    .tuple_field_join((a.0, &sa), (b.0, &sb), i, elems)
                    .is_none()
                {
                    let fa = self.types.type_name(sa.fields[i].ty);
                    let fb = self.types.type_name(sb.fields[i].ty);
                    let note = (at, format!("incompatible types: `{fa}` and `{fb}`"));
                    let msg = format!("struct field `{i}` has conflicting types");
                    self.err_with_notes(file, at, &msg, vec![note]);
                    return a.0;
                }
            }
        }
        let (na, nb) = (self.types.type_name(a.0), self.types.type_name(b.0));
        let notes = [(a.1, &na), (b.1, &nb)]
            .into_iter()
            .filter_map(|(at, n)| Some((at?, format!("type `{n}` here"))))
            .collect();
        let msg = format!("incompatible types: `{na}` and `{nb}`");
        self.err_with_notes(file, at, &msg, notes);
        a.0
    }

    /// The type two integers of different types compare in, as Zig's
    /// `cmpNumeric`: one that holds both, signed and one bit wider than an
    /// unsigned operand when either is signed.
    pub fn int_cmp_type(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        let (Some((sa, ba)), Some((sb, bb))) = (self.types.int_info(a), self.types.int_info(b))
        else {
            return None;
        };
        if a == b {
            return None;
        }
        let signed = sa || sb;
        let bits = |s: bool, n: u16| n + u16::from(!s && signed);
        Some(
            self.types
                .intern_int(signed, bits(sa, ba).max(bits(sb, bb))),
        )
    }

    /// The peer type of `a` and `b` as Zig's `resolvePeerTypes` gives it;
    /// `None` when no rule joins them.
    pub fn peer_join(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        self.peer_join_in(a, b, false)
    }

    /// `peer_join` of a destructuring's values when `elems`: Zig stores
    /// each element into its own result.
    pub fn peer_join_in(&mut self, a: TypeId, b: TypeId, elems: bool) -> Option<TypeId> {
        if a == b {
            return Some(a);
        }
        if a == TypeId::NORETURN || a == TypeId::UNDEFINED {
            return Some(b);
        }
        if b == TypeId::NORETURN || b == TypeId::UNDEFINED {
            return Some(a);
        }
        if a == TypeId::COMPTIME_INT && (self.types.is_int(b) || self.types.is_float(b)) {
            return Some(b);
        }
        if b == TypeId::COMPTIME_INT && (self.types.is_int(a) || self.types.is_float(a)) {
            return Some(a);
        }
        if a == TypeId::COMPTIME_FLOAT && self.types.is_float(b) {
            return Some(b);
        }
        if b == TypeId::COMPTIME_FLOAT && self.types.is_float(a) {
            return Some(a);
        }
        if a == TypeId::ENUM_LITERAL
            && matches!(self.types.get(b), TypeKind::Enum(_) | TypeKind::Union(_))
        {
            return Some(b);
        }
        if b == TypeId::ENUM_LITERAL
            && matches!(self.types.get(a), TypeKind::Enum(_) | TypeKind::Union(_))
        {
            return Some(a);
        }
        // An enum joins a union whose tag type it is, as the union.
        let tagged_by = |s: &Self, u: TypeId, e: TypeId| {
            matches!(s.types.get(e), TypeKind::Enum(_))
                && matches!(s.types.get(u), TypeKind::Union(info) if info.tag_ty == Some(e))
        };
        if tagged_by(self, b, a) {
            return Some(b);
        }
        if tagged_by(self, a, b) {
            return Some(a);
        }
        // Error sets merge; an error set and a payload make an error union,
        // which holds any optional, as `E!?T`.
        let (ka, kb) = (self.types.get(a).clone(), self.types.get(b).clone());
        let is_set = |k: &TypeKind| matches!(k, TypeKind::ErrorSet(_) | TypeKind::AnyError);
        match (ka, kb) {
            (ka, kb) if is_set(&ka) && is_set(&kb) => return Some(self.merge_error_sets(a, b)),
            (ka, TypeKind::ErrorUnion { err, payload }) if is_set(&ka) => {
                let e = self.merge_error_sets(a, err);
                return Some(self.types.intern_error_union(e, payload));
            }
            (TypeKind::ErrorUnion { err, payload }, kb) if is_set(&kb) => {
                let e = self.merge_error_sets(err, b);
                return Some(self.types.intern_error_union(e, payload));
            }
            (ka, _) if is_set(&ka) => return Some(self.types.intern_error_union(a, b)),
            (_, kb) if is_set(&kb) => return Some(self.types.intern_error_union(b, a)),
            (TypeKind::ErrorUnion { err, payload }, kb) => {
                let (e, p) = match kb {
                    TypeKind::ErrorUnion {
                        err: eb,
                        payload: pb,
                    } => (self.merge_error_sets(err, eb), self.peer_join(payload, pb)?),
                    _ => (err, self.peer_join(payload, b)?),
                };
                return Some(self.types.intern_error_union(e, p));
            }
            (_, TypeKind::ErrorUnion { err, payload }) => {
                let p = self.peer_join(a, payload)?;
                return Some(self.types.intern_error_union(err, p));
            }
            _ => {}
        }
        // `null` + `T` -> `?T` (or if `T` is already `?U`, `?U`); a C pointer
        // takes `null` and an optional as it is (Sema.PeerResolveStrategy).
        if a == TypeId::NULL {
            return Some(
                if matches!(self.types.get(b), TypeKind::Optional(_)) || self.types.is_c_ptr(b) {
                    b
                } else {
                    self.types.intern_optional(b)
                },
            );
        }
        if b == TypeId::NULL {
            return Some(
                if matches!(self.types.get(a), TypeKind::Optional(_)) || self.types.is_c_ptr(a) {
                    a
                } else {
                    self.types.intern_optional(a)
                },
            );
        }
        match (self.types.get(a).clone(), self.types.get(b).clone()) {
            (TypeKind::Optional(inner), _) if self.types.is_c_ptr(b) => {
                return self.peer_join(inner, b);
            }
            (_, TypeKind::Optional(inner)) if self.types.is_c_ptr(a) => {
                return self.peer_join(a, inner);
            }
            _ => {}
        }
        // `?T` + `U` or `?U` -> `?peer(T, U)`
        if let TypeKind::Optional(inner) = self.types.get(a).clone() {
            let b_inner = match self.types.get(b) {
                TypeKind::Optional(c) => *c,
                _ => b,
            };
            let p = self.peer_join(inner, b_inner)?;
            return Some(self.types.intern_optional(p));
        }
        if let TypeKind::Optional(inner) = self.types.get(b).clone() {
            let p = self.peer_join(a, inner)?;
            return Some(self.types.intern_optional(p));
        }
        // Integer widening: two ints -> larger bit width (preferring signed if mixed).
        if let (Some((sa, ba)), Some((sb, bb))) = (self.types.int_info(a), self.types.int_info(b)) {
            if sa == sb {
                return Some(if ba >= bb { a } else { b });
            }
            let bits = ba.max(bb);
            return Some(self.types.intern_int(true, bits));
        }
        if let (Some(fa), Some(fb)) = (self.types.float_bits(a), self.types.float_bits(b)) {
            return Some(if fa >= fb { a } else { b });
        }
        // A float and an integer of at most its significand's precision.
        for (f, i) in [(a, b), (b, a)] {
            if let (Some(fbits), Some((signed, bits))) =
                (self.types.float_bits(f), self.types.int_info(i))
            {
                let significand = match fbits {
                    16 => 11,
                    32 => 24,
                    64 => 53,
                    80 => 64,
                    _ => 113,
                };
                return (bits - u16::from(signed) <= significand).then_some(f);
            }
        }
        for (ptr, other) in [(a, b), (b, a)] {
            if let TypeKind::Pointer(p) = self.types.get(ptr).clone() {
                if p.size == PtrSize::C
                    && (other == TypeId::COMPTIME_INT
                        || self.types.int_info(other).is_some_and(|(_, bits)| {
                            usize::from(bits) <= 8 * self.types.target.ptr_width_bytes()
                        }))
                {
                    return Some(ptr);
                }
                if p.size == PtrSize::One
                    && p.is_const
                    && matches!(self.types.get(other), TypeKind::Fn(_))
                    && self.in_memory(p.child, other, false)
                {
                    return Some(ptr);
                }
            }
        }
        // `*const [N:0]u8` + `*const [M:0]u8` or `[]const u8` -> `[]const u8`
        if let (TypeKind::Pointer(pa), TypeKind::Pointer(pb)) =
            (self.types.get(a).clone(), self.types.get(b).clone())
        {
            if let Some(t) = self.peer_tuple_ptr(&pa, &pb) {
                return Some(t);
            }
            if let Some(t) = self.peer_c_ptr(&pa, &pb) {
                return Some(t);
            }
            // Equal array types keep the length when only the pointers'
            // qualifiers or alignments differ.
            if pa.size == PtrSize::One
                && pb.size == PtrSize::One
                && pa.child != pb.child
                && let (TypeKind::Array(aa), TypeKind::Array(ab)) = (
                    self.types.get(pa.child).clone(),
                    self.types.get(pb.child).clone(),
                )
                && aa.child == ab.child
            {
                let sent = aa.sentinel.filter(|_| aa.sentinel == ab.sentinel);
                return Some(self.peer_slice(aa.child, &pa, &pb, sent));
            }
            // Slice + pointer to array -> slice.
            if pa.size == PtrSize::Slice {
                if pb.size == PtrSize::One {
                    if let TypeKind::Array(ab) = self.types.get(pb.child).clone()
                        && ab.child == pa.child
                    {
                        let sent = pa.sentinel.filter(|_| pa.sentinel == ab.sentinel);
                        return Some(self.peer_slice(pa.child, &pa, &pb, sent));
                    }
                } else if pb.size == PtrSize::Slice && pa.child == pb.child {
                    let sent = pa.sentinel.filter(|_| pa.sentinel == pb.sentinel);
                    return Some(self.peer_slice(pa.child, &pa, &pb, sent));
                }
            }
            if pb.size == PtrSize::Slice
                && pa.size == PtrSize::One
                && let TypeKind::Array(aa) = self.types.get(pa.child).clone()
                && aa.child == pb.child
            {
                let sent = pb.sentinel.filter(|_| pb.sentinel == aa.sentinel);
                return Some(self.peer_slice(pb.child, &pb, &pa, sent));
            }
            // A many-item pointer and a pointer to an array of its element.
            for (m, o) in [(&pa, &pb), (&pb, &pa)] {
                if m.size == PtrSize::Many
                    && o.size == PtrSize::One
                    && let TypeKind::Array(arr) = self.types.get(o.child)
                    && arr.child == m.child
                {
                    let sentinel = m.sentinel.filter(|_| m.sentinel == arr.sentinel);
                    let align = self.peer_ptr_align(m, o);
                    return Some(self.types.intern_ptr(PtrTypeInfo {
                        is_const: m.is_const || o.is_const,
                        is_volatile: m.is_volatile || o.is_volatile,
                        align,
                        sentinel,
                        ..*m
                    }));
                }
            }
            // Const widening on pointers of same child, size, and bit range.
            if pa.size == pb.size && pa.child == pb.child && pa.packed == pb.packed {
                let align = self.peer_ptr_align(&pa, &pb);
                return Some(self.types.intern_ptr(PtrTypeInfo {
                    align,
                    is_const: pa.is_const || pb.is_const,
                    is_volatile: pa.is_volatile || pb.is_volatile,
                    is_allowzero: pa.is_allowzero || pb.is_allowzero,
                    sentinel: if pa.sentinel == pb.sentinel {
                        pa.sentinel
                    } else {
                        None
                    },
                    ..pa
                }));
            }
            // Nested pointers can have different types with compatible
            // representations, including an explicit ABI alignment.
            if self.in_memory(a, b, false) {
                return Some(a);
            }
            if self.in_memory(b, a, false) {
                return Some(b);
            }
        }
        if let (TypeKind::Array(aa), TypeKind::Array(ab)) =
            (self.types.get(a).clone(), self.types.get(b).clone())
            && aa.len == ab.len
        {
            let child = if self.in_memory(aa.child, ab.child, false) {
                aa.child
            } else if self.in_memory(ab.child, aa.child, false) {
                ab.child
            } else {
                return None;
            };
            let sentinel = aa.sentinel.filter(|_| aa.sentinel == ab.sentinel);
            return Some(self.types.intern_array(aa.len, child, sentinel));
        }
        // A vector and a vector or array of its length: a vector of the
        // elements' peer type.
        let len_child = |k: &TypeKind| match k {
            TypeKind::Vector(v) => Some((true, u64::from(v.len), v.child)),
            TypeKind::Array(a) => Some((false, a.len, a.child)),
            _ => None,
        };
        if let (Some((va, la, ca)), Some((vb, lb, cb))) =
            (len_child(self.types.get(a)), len_child(self.types.get(b)))
            && (va || vb)
            && la == lb
            && let Ok(len) = u32::try_from(la)
        {
            let child = self.peer_join(ca, cb)?;
            return Some(self.types.intern_vector(len, child));
        }
        // A tuple supplies the length. Coercion checks each of its elements.
        for (seq, tuple) in [(a, b), (b, a)] {
            if let Some((_, len, _)) = len_child(self.types.get(seq))
                && matches!(self.types.get(tuple), TypeKind::Struct(s) if s.is_tuple)
                && let Some((n, _)) = self.tuple_array_like(tuple)
                && len == n
            {
                return Some(seq);
            }
        }
        // Tuples of as many fields, field by field.
        if let Some((sa, sb)) = self.tuple_pair(a, b) {
            let mut fields = Vec::with_capacity(sa.fields.len());
            for i in 0..sa.fields.len() {
                fields.push(self.tuple_field_join((a, &sa), (b, &sb), i, elems)?);
            }
            return Some(self.intern_tuple(fields));
        }
        None
    }

    /// The tuples `a` and `b` when they have as many fields.
    fn tuple_pair(&self, a: TypeId, b: TypeId) -> Option<(StructInfo, StructInfo)> {
        match (self.types.get(a), self.types.get(b)) {
            (TypeKind::Struct(sa), TypeKind::Struct(sb))
                if sa.is_tuple && sb.is_tuple && sa.fields.len() == sb.fields.len() =>
            {
                Some((sa.clone(), sb.clone()))
            }
            _ => None,
        }
    }

    /// Field `i` of the peer type of the tuples `a` and `b`. As Zig's
    /// `resolvePeerTypes`, a field's value joins only from a comptime-known
    /// tuple, so a comptime number field of a run-time tuple has no type to
    /// take, unless `elems`: a destructuring joins each field as a value.
    fn tuple_field_join(
        &mut self,
        (a, sa): (TypeId, &StructInfo),
        (b, sb): (TypeId, &StructInfo),
        i: usize,
        elems: bool,
    ) -> Option<StructFieldInfo> {
        let (fa, fb) = (&sa.fields[i], &sb.fields[i]);
        let key = |s: &Self, f: &StructFieldInfo| {
            (f.comptime_val_idx).map(|ci| s.comptime_defaults[ci].val.to_key())
        };
        if fa.ty == fb.ty && fa.is_comptime == fb.is_comptime && key(self, fa) == key(self, fb) {
            return Some(fa.clone());
        }
        let valueless = |s: &mut Self, t: TypeId, st: &StructInfo, f: &StructFieldInfo| {
            matches!(f.ty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT)
                && !st.fields.iter().all(|f| f.is_comptime)
                && !s.comptime_only(t)
        };
        if fa.ty != fb.ty && !elems && (valueless(self, a, sa, fa) || valueless(self, b, sb, fb)) {
            return None;
        }
        let mut f = fa.clone();
        (f.ty, f.is_comptime, f.comptime_val_idx) = (self.peer_join(fa.ty, fb.ty)?, false, None);
        Some(f)
    }

    /// Coerce a `TypedComptime` value to target type `dst_ty` (handles `comptime_int`,
    /// `null` -> `?T`, `T` -> `?T`, `T` -> `E!T`, `E` -> `E!T`, `.lit` -> Enum/Union,
    /// `*[N]T` -> `[]T`, `*const [N:0]u8` -> `[]const u8`, array -> vector, etc.).
    /// The result and operation types of `@min` (`@max` when `is_max`) over
    /// operands of the given types and comptime values, as Zig refines them:
    /// the result type fits every value the result can take, the operation
    /// type every operand. `None` leaves floats to peer type resolution.
    pub fn min_max_types(
        &mut self,
        ops: &[(TypeId, Option<&ComptimeVal>)],
        is_max: bool,
    ) -> Option<(TypeId, TypeId)> {
        let mut len = None;
        let mut all: Option<(BigInt, BigInt)> = None;
        let mut res: Option<(BigInt, BigInt)> = None;
        let mut all_comptime_int = true;
        for &(ty, val) in ops {
            let elem = match self.types.get(ty) {
                TypeKind::Vector(v) => {
                    len = Some(v.len);
                    v.child
                }
                _ => ty,
            };
            let int = |v: &ComptimeVal| comptime_val::int_value(&self.types, v, elem);
            let known = match val {
                Some(ComptimeVal::Vector(es)) => {
                    let vs: Option<Vec<BigInt>> = es.iter().map(int).collect();
                    vs.and_then(|vs| Some((vs.iter().min()?.clone(), vs.iter().max()?.clone())))
                }
                Some(v) => int(v).map(|v| (v.clone(), v)),
                None => None,
            };
            let (lo, hi) = if elem == TypeId::COMPTIME_INT {
                known?
            } else {
                all_comptime_int = false;
                let (signed, bits) = self.types.int_info(elem)?;
                known.unwrap_or_else(|| BigInt::int_range(signed, bits))
            };
            all = Some(match all {
                None => (lo.clone(), hi.clone()),
                Some((al, ah)) => (al.min(lo.clone()), ah.max(hi.clone())),
            });
            res = Some(match res {
                None => (lo, hi),
                Some((rl, rh)) if is_max => (rl.max(lo), rh.max(hi)),
                Some((rl, rh)) => (rl.min(lo), rh.min(hi)),
            });
        }
        if all_comptime_int {
            return Some((TypeId::COMPTIME_INT, TypeId::COMPTIME_INT));
        }
        let ((rl, rh), (al, ah)) = (res?, all?);
        let mut fit = |lo: &BigInt, hi: &BigInt| {
            let (signed, bits) = comptime_val::int_fitting_range(lo, hi);
            let t = self.types.intern_int(signed, bits);
            len.map_or(t, |n| self.types.intern_vector(n, t))
        };
        Some((fit(&rl, &rh), fit(&al, &ah)))
    }
}
