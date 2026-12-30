//! Peer type resolution, and the types of `@min` and `@max`.

use super::super::ast::*;
use super::super::span::Span;
use super::super::types::*;
use super::comptime_val::{ComptimeVal, TypedComptime};
use super::{Sema, comptime_val};
use crate::badc_codegen::bigint::BigInt;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A peer of a peer type resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub ty: TypeId,
    /// Where the peer comes from, for a note.
    pub at: Option<Span>,
    /// Whether its value is comptime-known: an integer then joins types that
    /// not every value of its own type coerces to.
    pub known: bool,
}

impl Peer {
    /// A peer of which the type alone counts.
    pub fn typed(ty: TypeId, at: Option<Span>) -> Self {
        let known = matches!(ty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT);
        Peer { ty, at, known }
    }

    /// The peer with the value `v`. The payload that a null or an error does
    /// not hold is not known.
    pub fn valued(v: &TypedComptime, at: Option<Span>) -> Self {
        let known = !matches!(
            v.val,
            ComptimeVal::RuntimeValue
                | ComptimeVal::Null
                | ComptimeVal::Optional(None)
                | ComptimeVal::ErrorUnion(Err(_))
        );
        let typed = Self::typed(v.ty, at);
        Peer {
            known: known || typed.known,
            ..typed
        }
    }
}

/// How a set of peers joins, as Zig's `PeerResolveStrategy`, in its order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strategy {
    Unknown,
    ErrorSet,
    ErrorUnion,
    Nullable,
    Optional,
    Array,
    Vector,
    CPtr,
    Ptr,
    Func,
    EnumOrUnion,
    ComptimeInt,
    ComptimeFloat,
    FixedInt,
    FixedFloat,
    Tuple,
    Exact,
}

impl Strategy {
    fn of(kind: &TypeKind) -> Self {
        match kind {
            TypeKind::NoReturn | TypeKind::Undefined => Self::Unknown,
            TypeKind::ErrorSet(_) | TypeKind::AnyError => Self::ErrorSet,
            TypeKind::ErrorUnion { .. } => Self::ErrorUnion,
            TypeKind::Null => Self::Nullable,
            TypeKind::Optional(_) => Self::Optional,
            TypeKind::Array(_) => Self::Array,
            TypeKind::Vector(_) => Self::Vector,
            TypeKind::Pointer(p) if p.size == PtrSize::C => Self::CPtr,
            TypeKind::Pointer(_) => Self::Ptr,
            TypeKind::Fn(_) => Self::Func,
            TypeKind::EnumLiteral | TypeKind::Enum(_) | TypeKind::Union(_) => Self::EnumOrUnion,
            TypeKind::ComptimeInt => Self::ComptimeInt,
            TypeKind::ComptimeFloat => Self::ComptimeFloat,
            TypeKind::Int { .. } => Self::FixedInt,
            TypeKind::Float { .. } => Self::FixedFloat,
            TypeKind::Struct(s) if s.is_tuple => Self::Tuple,
            _ => Self::Exact,
        }
    }

    /// The strategy for peers of both, and which of the two asks for it.
    fn merge(self, other: Self) -> (Self, Self) {
        use Strategy::*;
        let (lo, hi) = (self.min(other), self.max(other));
        match (lo, hi) {
            _ if lo == hi => (lo, lo),
            (ErrorSet | ErrorUnion, _) => (ErrorUnion, lo),
            (Nullable | Optional, CPtr) | (Array, Vector) => (hi, hi),
            (Nullable | Optional, _) => (Optional, lo),
            (Array | Vector | CPtr | Ptr | EnumOrUnion, _) => (lo, lo),
            _ => (hi, hi),
        }
    }
}

/// Peers that do not join.
enum Conflict {
    /// Those at two positions.
    Between(usize, usize),
    /// Tuples, by the field at the index, of these types.
    Field(usize, Vec<TypeId>, Box<Conflict>),
}

/// A peer that still counts at some depth: its type there, and whether the
/// value there is known.
type Slot = Option<(TypeId, bool)>;

/// The peers that count, with their positions.
fn counted(peers: &[Slot]) -> impl Iterator<Item = (usize, TypeId, bool)> + '_ {
    (peers.iter().enumerate()).filter_map(|(i, p)| p.map(|(ty, known)| (i, ty, known)))
}

impl Sema {
    /// The peer type of `peers`, whatever their order, which Zig resolves all
    /// at once. When no rule joins them, reports Zig's "incompatible types"
    /// at `at`, with a note at each peer's location known, and gives the
    /// first peer's type.
    pub fn peer_types_at(&mut self, file: FileId, at: Span, peers: &[Peer]) -> TypeId {
        self.peer_types_in(file, at, peers, false)
    }

    /// As [`Self::peer_types_at`], of two peers.
    pub fn peer_type_at(&mut self, file: FileId, at: Span, a: Peer, b: Peer) -> TypeId {
        self.peer_types_in(file, at, &[a, b], false)
    }

    /// As [`Self::peer_types_at`]. With `elems` the peers are the values of a
    /// destructuring, which Zig stores element by element: a tuple's elements
    /// join as values of their own.
    pub fn peer_types_in(&mut self, file: FileId, at: Span, peers: &[Peer], elems: bool) -> TypeId {
        self.resolve_peers((file, at), peers, elems)
            .unwrap_or_else(|(first, mut lines)| {
                let (_, msg) = lines.remove(0);
                self.err_with_notes(file, at, &msg, lines);
                first
            })
    }

    /// The peer type of the payloads that a capture at `at` takes, or with
    /// `by_ref` of the pointers to them.
    pub fn capture_peers(
        &mut self,
        (file, at): (FileId, Span),
        peers: &[Peer],
        by_ref: bool,
    ) -> Option<TypeId> {
        let (_, mut lines) = match self.resolve_peers((file, at), peers, false) {
            Ok(ty) => return Some(ty),
            Err(conflict) => conflict,
        };
        if by_ref {
            let note = "this coercion is only possible when capturing by value";
            lines.push((at, String::from(note)));
        }
        self.err_with_notes(file, at, "capture group with incompatible types", lines);
        None
    }

    /// The peer type of `peers`, or the first one's type and the lines that
    /// tell of the conflict.
    fn resolve_peers(
        &mut self,
        (file, at): (FileId, Span),
        peers: &[Peer],
        elems: bool,
    ) -> Result<TypeId, (TypeId, Vec<(Span, String)>)> {
        // A branch that does not complete is no peer.
        let mut live = peers.iter().filter(|p| p.ty != TypeId::NORETURN);
        let Some(first) = live.next() else {
            return Ok(TypeId::NORETURN);
        };
        if live.all(|p| p.ty == first.ty) {
            return Ok(first.ty);
        }
        let slots: Vec<Slot> = (peers.iter())
            .map(|p| (p.ty != TypeId::NORETURN).then_some((p.ty, p.known)))
            .collect();
        (self.join_peers((file, at), slots, elems))
            .map_err(|conflict| (first.ty, self.conflict_lines(at, peers, conflict)))
    }

    fn conflict_lines(&self, at: Span, peers: &[Peer], conflict: Conflict) -> Vec<(Span, String)> {
        let mut types: Vec<TypeId> = peers.iter().map(|p| p.ty).collect();
        let mut lines: Vec<(Span, String)> = Vec::new();
        let mut conflict = conflict;
        let (a, b) = loop {
            match conflict {
                Conflict::Between(a, b) => break (a.min(b), a.max(b)),
                Conflict::Field(i, fields, inner) => {
                    lines.push((at, format!("struct field `{i}` has conflicting types")));
                    (types, conflict) = (fields, *inner);
                }
            }
        };
        let names = [a, b].map(|i| (i, self.types.type_name(types[i])));
        let [(_, na), (_, nb)] = &names;
        lines.push((at, format!("incompatible types: `{na}` and `{nb}`")));
        for (i, name) in &names {
            lines.extend(peers[*i].at.map(|at| (at, format!("type `{name}` here"))));
        }
        lines
    }

    fn strategy_of(&self, ty: TypeId) -> Strategy {
        Strategy::of(self.types.get(ty))
    }

    /// Zig's `resolvePeerTypesInner`.
    fn join_peers(
        &mut self,
        site: (FileId, Span),
        mut peers: Vec<Slot>,
        elems: bool,
    ) -> Result<TypeId, Conflict> {
        // The first peer that asked for the strategy is one side of a conflict.
        let (mut strategy, mut reason) = (Strategy::Unknown, 0);
        for (i, ty, _) in counted(&peers) {
            let (merged, asked) = strategy.merge(self.strategy_of(ty));
            if asked != strategy {
                reason = i;
            }
            strategy = merged;
        }
        if strategy != Strategy::Unknown {
            for p in &mut peers {
                *p = p.filter(|&(ty, _)| self.strategy_of(ty) != Strategy::Unknown);
            }
        }
        let other = |s: &Self, joins: &dyn Fn(Strategy) -> bool| {
            let stray = counted(&peers).find(|&(_, ty, _)| !joins(s.strategy_of(ty)));
            stray.map_or(Ok(()), |(i, ..)| Err(Conflict::Between(reason, i)))
        };
        match strategy {
            Strategy::ErrorSet => Ok(self.join_error_sets(&mut peers)),
            Strategy::ErrorUnion => {
                let set = self.join_error_sets(&mut peers);
                let payload = self.join_peers(site, peers, elems)?;
                Ok(self.types.intern_error_union(set, payload))
            }
            Strategy::Nullable => Ok(TypeId::NULL),
            Strategy::Optional => {
                for p in &mut peers {
                    *p = p.and_then(|(ty, known)| match self.types.get(ty) {
                        TypeKind::Null => None,
                        TypeKind::Optional(c) => Some((*c, known)),
                        _ => Some((ty, known)),
                    });
                }
                let child = self.join_peers(site, peers, elems)?;
                Ok(self.types.intern_optional(child))
            }
            Strategy::Array => self.join_arrays(&peers, reason),
            Strategy::Vector => self.join_vectors(site, peers, reason),
            Strategy::CPtr => self.join_c_ptrs(&peers, reason),
            Strategy::Ptr => self.join_ptrs(&peers, reason),
            Strategy::EnumOrUnion => {
                other(self, &|s| s == Strategy::EnumOrUnion)?;
                self.join_enums(&peers)
            }
            Strategy::ComptimeInt => {
                other(self, &|s| s == Strategy::ComptimeInt)?;
                Ok(TypeId::COMPTIME_INT)
            }
            Strategy::ComptimeFloat => {
                other(self, &|s| {
                    matches!(s, Strategy::ComptimeInt | Strategy::ComptimeFloat)
                })?;
                Ok(TypeId::COMPTIME_FLOAT)
            }
            Strategy::FixedInt => {
                other(self, &|s| {
                    matches!(s, Strategy::ComptimeInt | Strategy::FixedInt)
                })?;
                self.join_ints(&peers, reason)
            }
            Strategy::FixedFloat => {
                other(self, &|s| {
                    matches!(
                        s,
                        Strategy::ComptimeInt
                            | Strategy::ComptimeFloat
                            | Strategy::FixedInt
                            | Strategy::FixedFloat
                    )
                })?;
                self.join_floats(&peers, reason)
            }
            Strategy::Tuple => {
                other(self, &|s| s == Strategy::Tuple)?;
                self.join_tuples(site, &peers, elems)
            }
            Strategy::Func => {
                other(self, &|s| s == Strategy::Func)?;
                self.join_first(&peers, Self::in_memory_pair)
            }
            Strategy::Unknown | Strategy::Exact => {
                self.join_first(&peers, |_, a, b| (a == b).then_some(a))
            }
        }
    }

    /// The type that `join` makes of the peers in turn. The type so far keeps
    /// the position of the first peer, which a conflict names.
    fn join_first(
        &mut self,
        peers: &[Slot],
        join: impl Fn(&mut Self, TypeId, TypeId) -> Option<TypeId>,
    ) -> Result<TypeId, Conflict> {
        let mut rest = counted(peers);
        let (first, mut ty, _) = rest.next().expect("a strategy has a peer");
        for (i, next, _) in rest {
            ty = join(self, ty, next).ok_or(Conflict::Between(first, i))?;
        }
        Ok(ty)
    }

    /// Whichever of `a` and `b` the other one coerces to in memory.
    fn in_memory_pair(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        let to = |s: &mut Self, dst, src| s.in_memory(dst, src, false).then_some(dst);
        to(self, a, b).or_else(|| to(self, b, a))
    }

    /// The union of the error sets of `peers`, whose payloads stay.
    fn join_error_sets(&mut self, peers: &mut [Slot]) -> TypeId {
        let mut set = None;
        for p in peers {
            let Some((ty, known)) = *p else { continue };
            let err = match self.types.get(ty) {
                TypeKind::ErrorSet(_) | TypeKind::AnyError => {
                    *p = None;
                    ty
                }
                TypeKind::ErrorUnion { err, payload } => {
                    *p = Some((*payload, known));
                    *err
                }
                _ => continue,
            };
            set = Some(set.map_or(err, |set| self.merge_error_sets(set, err)));
        }
        set.expect("a peer has an error set")
    }

    /// Arrays of one length whose elements coerce in memory, and tuples of as
    /// many elements, which coercion checks.
    fn join_arrays(&mut self, peers: &[Slot], reason: usize) -> Result<TypeId, Conflict> {
        let mut first: Option<(usize, u64)> = None;
        let mut array: Option<(usize, TypeId)> = None;
        let mut sentinel = None;
        for (i, ty, _) in counted(peers) {
            let info = match self.types.get(ty) {
                TypeKind::Array(a) => Some((a.len, a.child, a.sentinel)),
                _ => None,
            };
            let tuple = match info {
                Some(_) => None,
                None => self.tuple_array_like(ty),
            };
            let len =
                (info.map(|a| a.0).or(tuple.map(|t| t.0))).ok_or(Conflict::Between(reason, i))?;
            // An array names the first array in a conflict, a tuple any peer.
            let beside = array.filter(|_| info.is_some()).map(|(j, _)| j);
            match first {
                Some((j, n)) if n != len => {
                    return Err(Conflict::Between(beside.unwrap_or(j), i));
                }
                Some(_) => sentinel = sentinel.filter(|_| info.map(|a| a.2) == Some(sentinel)),
                None => {
                    first = Some((i, len));
                    sentinel = info.and_then(|a| a.2);
                }
            }
            let Some((_, child, _)) = info else { continue };
            array = Some(match array {
                None => (i, child),
                Some((j, elem)) => {
                    let elem = self.in_memory_pair(elem, child);
                    (j, elem.ok_or(Conflict::Between(j, i))?)
                }
            });
        }
        let ((_, len), (_, elem)) = first.zip(array).expect("a peer is an array");
        Ok(self.types.intern_array(len, elem, sentinel))
    }

    /// Vectors, arrays and tuples of one length: a vector of the peer type of
    /// the elements, tuples aside, which coercion checks.
    fn join_vectors(
        &mut self,
        site: (FileId, Span),
        mut peers: Vec<Slot>,
        reason: usize,
    ) -> Result<TypeId, Conflict> {
        let mut first: Option<(usize, u64)> = None;
        for (i, p) in peers.iter_mut().enumerate() {
            let Some((ty, _)) = *p else { continue };
            let (len, child) = match self.types.get(ty) {
                TypeKind::Vector(v) => (u64::from(v.len), Some(v.child)),
                TypeKind::Array(a) => (a.len, Some(a.child)),
                _ => match self.tuple_array_like(ty) {
                    Some((len, _)) => (len, None),
                    None => return Err(Conflict::Between(reason, i)),
                },
            };
            match first {
                Some((j, n)) if n != len => return Err(Conflict::Between(j, i)),
                Some(_) => {}
                None => first = Some((i, len)),
            }
            *p = child.map(|c| (c, false));
        }
        let (_, len) = first.expect("a peer is a vector");
        let child = self.join_peers(site, peers, false)?;
        Ok(self.types.intern_vector(len as u32, child))
    }

    /// The qualifiers and the alignment that pointers `a` and `b` share, on
    /// `a`; `None` when they point to different bits of a host.
    fn join_ptr_attrs(&mut self, a: &PtrTypeInfo, b: &PtrTypeInfo) -> Option<PtrTypeInfo> {
        match (a.align, b.align) {
            (None, Some(_)) => self.ensure_type_laid_out(a.child),
            (Some(_), None) => self.ensure_type_laid_out(b.child),
            _ => {}
        }
        (a.packed == b.packed).then(|| PtrTypeInfo {
            align: self.types.peer_ptr_align(a, b),
            is_const: a.is_const || b.is_const,
            is_volatile: a.is_volatile || b.is_volatile,
            is_allowzero: a.is_allowzero || b.is_allowzero,
            ..a.clone()
        })
    }

    /// A C pointer to the child that the others coerce to in memory, beside
    /// `null` and integers no wider than an address.
    fn join_c_ptrs(&mut self, peers: &[Slot], reason: usize) -> Result<TypeId, Conflict> {
        let ptr_bits = 8 * self.types.target.ptr_width_bytes();
        let mut res: Option<(usize, PtrTypeInfo)> = None;
        for (i, ty, known) in counted(peers) {
            let ptr = match self.types.get(ty) {
                TypeKind::Null | TypeKind::ComptimeInt => continue,
                TypeKind::Int { bits, .. } if known || usize::from(*bits) <= ptr_bits => continue,
                TypeKind::Pointer(p) => Some(p.clone()),
                TypeKind::Optional(c) => match self.types.get(*c) {
                    TypeKind::Pointer(p) if p.size != PtrSize::C && !p.is_allowzero => {
                        Some(p.clone())
                    }
                    _ => None,
                },
                _ => None,
            };
            let ptr = ptr.filter(|p| p.size != PtrSize::Slice);
            let ptr = ptr.ok_or(Conflict::Between(reason, i))?;
            let Some((first, cur)) = &res else {
                let size = PtrSize::C;
                res = Some((i, PtrTypeInfo { size, ..ptr }));
                continue;
            };
            let conflict = Conflict::Between(*first, i);
            let (first, cur) = (*first, cur.clone());
            let joined = (self.in_memory_pair(cur.child, ptr.child))
                .zip(self.join_ptr_attrs(&cur, &ptr))
                .map(|(child, attrs)| PtrTypeInfo {
                    child,
                    sentinel: cur.sentinel.filter(|_| cur.sentinel == ptr.sentinel),
                    ..attrs
                });
            res = Some((first, joined.ok_or(conflict)?));
        }
        let (_, ptr) = res.expect("a peer is a C pointer");
        Ok(self.types.intern_ptr(ptr))
    }

    /// Pointers and functions: equal sizes keep theirs, and a pointer to an
    /// array, or to a tuple as one, joins a slice, a many-item pointer, or a
    /// pointer to an array of another length, with which it is a slice.
    fn join_ptrs(&mut self, peers: &[Slot], reason: usize) -> Result<TypeId, Conflict> {
        let mut slice = None;
        let mut res: Option<(usize, PtrTypeInfo)> = None;
        let mut last = reason;
        for (i, ty, _) in counted(peers) {
            let ptr = match self.types.get(ty) {
                TypeKind::Pointer(p) if p.size != PtrSize::C => p.clone(),
                TypeKind::Fn(_) => PtrTypeInfo {
                    size: PtrSize::One,
                    is_const: false,
                    is_volatile: false,
                    is_allowzero: false,
                    align: None,
                    sentinel: None,
                    child: ty,
                    packed: None,
                },
                _ => return Err(Conflict::Between(reason, i)),
            };
            if ptr.size == PtrSize::Slice {
                slice = Some(i);
            }
            last = i;
            res = Some(match res {
                None => (i, ptr),
                Some((first, cur)) => {
                    // Pointers to arrays make a slice that yields to a
                    // many-item pointer; a peer that is one does not.
                    match (cur.size, ptr.size) {
                        (PtrSize::Slice, PtrSize::Many) if let Some(slice) = slice => {
                            return Err(Conflict::Between(slice, i));
                        }
                        (PtrSize::Many, PtrSize::Slice) => {
                            return Err(Conflict::Between(first, i));
                        }
                        _ => {}
                    }
                    let joined = self.join_ptr_pair(&cur, &ptr);
                    (first, joined.ok_or(Conflict::Between(first, i))?)
                }
            });
        }
        let (first, ptr) = res.expect("a peer is a pointer");
        // Pointers to empty tuples name no element type.
        let untyped = match self.types.get(ptr.child) {
            TypeKind::NoReturn => true,
            TypeKind::Array(a) => a.child == TypeId::NORETURN,
            _ => false,
        };
        if untyped {
            return Err(Conflict::Between(first, last));
        }
        Ok(self.types.intern_ptr(ptr))
    }

    /// The pointer that `a`, of the peers so far, and `b` make.
    fn join_ptr_pair(&mut self, a: &PtrTypeInfo, b: &PtrTypeInfo) -> Option<PtrTypeInfo> {
        let attrs = self.join_ptr_attrs(a, b)?;
        let sentinel_of = |s: &Self, p: &PtrTypeInfo| match (p.size, s.types.get(p.child)) {
            (PtrSize::One, TypeKind::Array(a)) => a.sentinel,
            (PtrSize::One, _) => None,
            _ => p.sentinel,
        };
        let sentinel = sentinel_of(self, a).filter(|&s| sentinel_of(self, b) == Some(s));
        // A pointer to an array or a tuple as its length and element, any
        // other pointer as its child.
        let view = |s: &mut Self, p: &PtrTypeInfo| match (p.size, s.types.get(p.child)) {
            (PtrSize::One, TypeKind::Array(a)) => Some((Some(a.len), a.child)),
            (PtrSize::One, _) => s.tuple_array_like(p.child).map(|(n, e)| (Some(n), e)),
            _ => Some((None, p.child)),
        };
        if a.size == PtrSize::One
            && b.size == PtrSize::One
            && let Some(child) = self.in_memory_pair(a.child, b.child)
        {
            let child = match self.types.get(child).clone() {
                TypeKind::Array(a) => self.types.intern_array(a.len, a.child, sentinel),
                _ => child,
            };
            return Some(PtrTypeInfo {
                child,
                sentinel: None,
                ..attrs
            });
        }
        let ((la, ea), (lb, eb)) = (view(self, a)?, view(self, b)?);
        let elem = match (ea, eb) {
            (TypeId::NORETURN, e) | (e, TypeId::NORETURN) => e,
            _ => self.in_memory_pair(ea, eb)?,
        };
        let size = match (la, lb) {
            (Some(n), Some(m)) if n == m && ea != TypeId::NORETURN && eb != TypeId::NORETURN => {
                return Some(PtrTypeInfo {
                    child: self.types.intern_array(n, elem, sentinel),
                    sentinel: None,
                    ..attrs
                });
            }
            _ if a.size == PtrSize::Many || b.size == PtrSize::Many => PtrSize::Many,
            _ => PtrSize::Slice,
        };
        Some(PtrTypeInfo {
            size,
            child: elem,
            sentinel,
            ..attrs
        })
    }

    /// Enum literals, an enum, and a union whose tag type it is.
    fn join_enums(&mut self, peers: &[Slot]) -> Result<TypeId, Conflict> {
        let mut cur: Option<(usize, TypeId)> = None;
        for (i, ty, _) in counted(peers) {
            let Some((j, joined)) = cur else {
                cur = Some((i, ty));
                continue;
            };
            let tag = |t: TypeId| match self.types.get(t) {
                TypeKind::Union(u) => u.tag_ty,
                _ => None,
            };
            if joined == TypeId::ENUM_LITERAL || tag(ty) == Some(joined) {
                cur = Some((i, ty));
            } else if ty != TypeId::ENUM_LITERAL && ty != joined && tag(joined) != Some(ty) {
                return Err(Conflict::Between(j, i));
            }
        }
        Ok(cur.expect("a peer is an enum").1)
    }

    /// The widest integer. One of the other signedness has to be narrower
    /// than a signed one, unless a peer's value is known: Zig then takes the
    /// wider, or of two equally wide the first, and coercion checks the value.
    fn join_ints(&mut self, peers: &[Slot], reason: usize) -> Result<TypeId, Conflict> {
        let mut widest: [Option<(usize, u16, TypeId)>; 2] = [None, None];
        let mut any_known = false;
        for (i, ty, known) in counted(peers) {
            any_known |= known;
            let Some((signed, bits)) = self.types.int_info(ty) else {
                // An element of a run-time tuple: `comptime_int` with no value.
                if !known {
                    return Err(Conflict::Between(reason, i));
                }
                continue;
            };
            let w = &mut widest[usize::from(signed)];
            if w.is_none_or(|(_, b, _)| bits > b) {
                *w = Some((i, bits, ty));
            }
        }
        match widest {
            [Some((_, _, ty)), None] | [None, Some((_, _, ty))] => Ok(ty),
            [Some((_, ub, _)), Some((_, sb, ty))] if sb > ub => Ok(ty),
            [Some((_, ub, ty)), Some((_, sb, _))] if any_known && ub > sb => Ok(ty),
            [Some(u), Some(s)] if any_known => Ok(if u.0 < s.0 { u.2 } else { s.2 }),
            [Some(u), Some(s)] => Err(Conflict::Between(u.0, s.0)),
            [None, None] => unreachable!("a peer is an integer"),
        }
    }

    /// The widest float, which holds each value of the integers beside it
    /// that are not known.
    fn join_floats(&mut self, peers: &[Slot], reason: usize) -> Result<TypeId, Conflict> {
        let floats = counted(peers).filter_map(|(_, ty, _)| {
            let bits = self.types.float_bits(ty)?;
            Some((bits, ty))
        });
        // Of different types, one may be `c_longdouble`, which `fN` replaces.
        let (bits, joined) = floats
            .map(|(bits, ty)| (bits, Some(ty)))
            .reduce(|a, b| (a.0.max(b.0), a.1.filter(|_| a.1 == b.1)))
            .expect("a peer is a float");
        let (significand, plain) = match bits {
            16 => (11, TypeId::F16),
            32 => (24, TypeId::F32),
            64 => (53, TypeId::F64),
            80 => (64, TypeId::F80),
            _ => (113, TypeId::F128),
        };
        let ty = joined.unwrap_or(plain);
        let lossy = counted(peers).find(|&(_, ty, known)| {
            !known
                && (self.types.int_info(ty))
                    .is_some_and(|(signed, bits)| bits - u16::from(signed) > significand)
        });
        lossy.map_or(Ok(ty), |(i, ..)| Err(Conflict::Between(reason, i)))
    }

    /// Tuples of as many fields, field by field. A field's value is known in
    /// a comptime-known tuple, or with `elems` when it is a `comptime` field.
    fn join_tuples(
        &mut self,
        site: (FileId, Span),
        peers: &[Slot],
        elems: bool,
    ) -> Result<TypeId, Conflict> {
        let mut tuples: Vec<Option<(Vec<StructFieldInfo>, bool)>> = Vec::with_capacity(peers.len());
        let mut first: Option<(usize, usize)> = None;
        for (i, p) in peers.iter().enumerate() {
            tuples.push(p.map(|(ty, known)| {
                self.ensure_fields(ty);
                match self.types.get(ty) {
                    TypeKind::Struct(s) => (s.fields.clone(), known),
                    _ => unreachable!("the strategy is for tuples"),
                }
            }));
            let Some((fields, _)) = &tuples[i] else {
                continue;
            };
            match first {
                Some((j, n)) if n != fields.len() => return Err(Conflict::Between(j, i)),
                Some(_) => {}
                None => first = Some((i, fields.len())),
            }
        }
        let (at, count) = first.expect("a peer is a tuple");
        let mut joined = Vec::with_capacity(count);
        for i in 0..count {
            let field = |t: &Option<(Vec<StructFieldInfo>, bool)>| {
                (t.as_ref()).map(|(fields, known)| (fields[i].clone(), *known))
            };
            let fields: Vec<_> = tuples.iter().map(field).collect();
            let slots = (fields.iter())
                .map(|f| (f.as_ref()).map(|(f, known)| (f.ty, *known || elems && f.is_comptime)))
                .collect();
            let ty = self.join_peers(site, slots, false).map_err(|inner| {
                let types = (fields.iter())
                    .map(|f| f.as_ref().map_or(TypeId::NORETURN, |(f, _)| f.ty))
                    .collect();
                Conflict::Field(i, types, Box::new(inner))
            })?;
            let value = self.shared_field_value(site, fields.iter().flatten().map(|(f, _)| f), ty);
            let (f, _) = fields[at].clone().expect("the first tuple has its fields");
            joined.push(StructFieldInfo {
                ty,
                is_comptime: value.is_some(),
                comptime_val_idx: value,
                ..f
            });
        }
        Ok(self.intern_tuple(joined))
    }

    /// The value, as type `ty`, that a field has when it is a `comptime`
    /// field of one value in each tuple.
    fn shared_field_value<'f>(
        &mut self,
        (file, at): (FileId, Span),
        fields: impl Iterator<Item = &'f StructFieldInfo>,
        ty: TypeId,
    ) -> Option<usize> {
        let mut shared: Option<TypedComptime> = None;
        for f in fields {
            let value =
                self.comptime_defaults[f.comptime_val_idx.filter(|_| f.is_comptime)?].clone();
            let cp = self.checkpoint();
            let value = self.coerce_comptime(file, at, value, ty);
            if self.reported_since(cp) {
                self.rollback(cp);
                return None;
            }
            match &shared {
                Some(s) if !self.same_value(ty, &s.val, &value.val) => return None,
                Some(_) => {}
                None => shared = Some(value),
            }
        }
        self.comptime_defaults.push(shared?);
        Some(self.comptime_defaults.len() - 1)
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
