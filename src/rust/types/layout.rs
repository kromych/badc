//! The layouts of types: sizes, alignments, the places of fields, and niches.
//!
//! A type gets its layout when something asks for it, after the types that it contains by
//! value. `lay_out` tells what has to be known for that, so that nothing else is computed: the
//! layout of a type does not depend on those of the types to which it only points.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use super::*;

/// How much is known of the layout of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Progress {
    /// Only the name is known.
    Declared,
    /// The fields are known, but not their places.
    Open,
    /// The types of the fields are being laid out.
    Active,
    Done,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Layout {
    progress: Progress,
    /// Of pointers to a struct, if that is known. Those of other types follow from the kind.
    metadata: Option<Metadata>,
    is_uninhabited: bool,
    niche: Option<Niche>,
    /// A coroutine whose frame the layout needs, if only frames were missing for it.
    lacks: Option<TypeId>,
}

impl Layout {
    pub(super) const fn new(progress: Progress) -> Self {
        Self {
            progress,
            metadata: None,
            is_uninhabited: false,
            niche: None,
            lacks: None,
        }
    }

    /// Of the types without fields, whose layout follows from the kind.
    pub(super) const LEAF: Self = Self::new(Progress::Done);
}

/// What has to be known before a type has a layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The parts of this type.
    Parts(TypeId),
    /// The metadata of pointers to this struct.
    Metadata(TypeId),
    /// What the coroutine with this state keeps while it waits.
    Frame(TypeId),
}

/// The fields of a type before they have places.
#[derive(Debug)]
pub enum Parts {
    Fields(Vec<StructFieldInfo>),
    /// The same for a struct whose last field can have no size in another instance.
    OpenEnded(Vec<StructFieldInfo>),
    Variants(Vec<EnumVariantInfo>),
}

/// Parts of the body of a coroutine by numbers in the order of the text, each from its first
/// place to its last one. They neither overlap nor touch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places(Vec<(u32, u32)>);

impl From<Vec<(u32, u32)>> for Places {
    fn from(mut parts: Vec<(u32, u32)>) -> Self {
        parts.sort_unstable();
        parts.dedup_by(|next, part| {
            let touches = next.0 <= part.1.saturating_add(1);
            if touches {
                part.1 = part.1.max(next.1);
            }
            touches
        });
        Self(parts)
    }
}

impl Places {
    pub fn parts(&self) -> &[(u32, u32)] {
        &self.0
    }

    fn meet(&self, other: &Places) -> bool {
        let (mut i, mut j) = (0, 0);
        while let (Some(a), Some(b)) = (self.0.get(i), other.0.get(j)) {
            if a.0 <= b.1 && b.0 <= a.1 {
                return true;
            }
            match a.1 < b.1 {
                true => i += 1,
                false => j += 1,
            }
        }
        false
    }
}

/// What the state of a coroutine holds after its fields.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// The parts of the body that need the fields after the number.
    pub captured: Vec<Places>,
    /// The variables and the futures, with the parts of the body that need them.
    pub kept: Vec<(TypeId, Places)>,
    /// The places of `kept`. What is never needed at the same time can share memory.
    pub offsets: Vec<u64>,
}

/// What the places of fields depend on besides their types.
#[derive(Clone, Copy)]
pub(super) enum Around {
    Nothing,
    /// The last field stays at the end because it can have no size.
    FixedEnd,
    /// Something of this size and alignment is before the fields.
    Before {
        size: u64,
        align: u64,
    },
}

/// The end of the type to which its niche goes, so that other variants of an enum have room
/// on the other side.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NicheTo {
    Start,
    End,
}

/// The places of fields.
pub(super) struct Placed {
    pub offsets: Vec<u64>,
    /// The indices of the fields in the order of their places.
    pub order: Vec<usize>,
    /// The end of the last field, without the padding after it.
    end: u64,
    pub size: u64,
    pub align: u64,
    pub niche: Option<Niche>,
}

impl Placed {
    /// The places of `count` fields that never have values.
    pub(super) fn nowhere(count: usize) -> Self {
        Self {
            offsets: vec![0; count],
            order: (0..count).collect(),
            end: 0,
            size: 0,
            align: 1,
            niche: None,
        }
    }

    fn apply(&self, fields: &mut [StructFieldInfo]) {
        for (f, offset) in fields.iter_mut().zip(&self.offsets) {
            f.offset = *offset;
        }
    }

    /// The room before and after the niche.
    fn around_niche(&self) -> Option<(u64, u64)> {
        let niche = self.niche?;
        Some((niche.offset, self.size - niche.offset - niche.size()))
    }
}

impl TypeTable {
    /// Adds a type that is only named.
    pub fn declare(&mut self, kind: TypeKind) -> TypeId {
        self.push(kind, Layout::new(Progress::Declared))
    }

    /// Adds the state of a coroutine. Its function finds the captures at the places that they
    /// have in this order.
    pub fn declare_state(&mut self, name: String) -> TypeId {
        let repr = Repr {
            is_c: true,
            ..Repr::default()
        };
        let id = self.declare(TypeKind::named_struct(name, true, repr));
        self.frames.insert(id, None);
        id
    }

    /// Whether the type is the state of a coroutine.
    pub fn is_state(&self, id: TypeId) -> bool {
        self.frames.contains_key(&id)
    }

    /// Whether values of the type hold the state of a coroutine.
    pub fn holds_state(&self, id: TypeId) -> bool {
        !self.frames.is_empty() && self.holds(id, |ty| self.is_state(ty))
    }

    /// Whether it is not known of a coroutine what it keeps.
    pub fn lacks_frames(&self) -> bool {
        self.frames.values().any(Option::is_none)
    }

    /// Gives the named type `id` its parts.
    pub fn complete(&mut self, id: TypeId, parts: Parts) {
        match (&mut self.kinds[id.0 as usize], parts) {
            (TypeKind::Struct(s), Parts::Fields(fields)) => {
                Arc::make_mut(s).fields = fields.into();
            }
            (TypeKind::Struct(s), Parts::OpenEnded(fields)) => {
                let s = Arc::make_mut(s);
                (s.fields, s.has_open_end) = (fields.into(), true);
            }
            (TypeKind::Union(u), Parts::Fields(fields)) => u.fields = fields.into(),
            (TypeKind::Enum(e), Parts::Variants(variants)) => {
                Arc::make_mut(e).variants = variants.into();
            }
            _ => unreachable!("the type was declared as another kind"),
        }
        self.layouts[id.0 as usize].progress = Progress::Open;
    }

    /// Tells the metadata of pointers to the struct `id`.
    pub fn set_metadata(&mut self, id: TypeId, metadata: Metadata) {
        self.layouts[id.0 as usize].metadata = Some(metadata);
    }

    /// Tells what the coroutine with the state `id` keeps while it waits.
    pub fn set_frame(&mut self, id: TypeId, captured: Vec<Places>, kept: Vec<(TypeId, Places)>) {
        let offsets = Vec::new();
        let frame = Frame {
            captured,
            kept,
            offsets,
        };
        self.frames.insert(id, Some(frame));
    }

    pub fn frame(&self, id: TypeId) -> Option<&Frame> {
        self.frames.get(&id)?.as_ref()
    }

    /// The circles of types that contain one another by value which were found since the last
    /// call. Each type contains the next one, and the last one the first.
    pub fn take_endless(&mut self) -> Vec<Vec<TypeId>> {
        core::mem::take(&mut self.endless)
    }

    /// The type `id` with its layout. If that is not known yet, `take_asked_early` tells.
    pub(super) fn laid_out(&self, id: TypeId) -> &TypeKind {
        if matches!(
            self.layout(id).progress,
            Progress::Declared | Progress::Open
        ) {
            self.asked_early.note(id);
        }
        self.get(id)
    }

    /// A type whose size or alignment was asked for since the last call although it is not
    /// known. What was computed with it is wrong.
    pub fn take_asked_early(&self) -> Option<TypeId> {
        self.asked_early.take()
    }

    fn layout(&self, id: TypeId) -> &Layout {
        &self.layouts[id.0 as usize]
    }

    /// Whether the parts of the type are known, and those of the types that it contains by value.
    pub fn has_parts(&self, id: TypeId) -> bool {
        match *self.get(id) {
            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => self.has_parts(elem),
            // The metadata can be missing.
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } => false,
            _ => self.layout(id).lacks.is_some() || self.is_laid_out(id),
        }
    }

    pub fn is_laid_out(&self, id: TypeId) -> bool {
        self.layout(id).progress == Progress::Done
    }

    /// Whether the size of the type is known, and no value of it can be in memory. The largest
    /// value of `isize` is only the theoretical limit (Reference, `type.numeric.int.size.isize`).
    /// The one here also leaves room to count bits, as that of the reference compiler does.
    pub fn is_too_big(&self, id: TypeId) -> bool {
        let limit = match self.word {
            Word::Four => 1 << 31,
            Word::Eight => 1 << 61,
        };
        let mut part = id;
        loop {
            match *self.get(part) {
                TypeKind::Array { elem, .. } => part = elem,
                TypeKind::Tuple(_)
                | TypeKind::Struct(_)
                | TypeKind::Union(_)
                | TypeKind::Enum(_) => {
                    return self.is_laid_out(part) && self.size_of(id) >= limit;
                }
                _ => return part != id && self.size_of(id) >= limit,
            }
        }
    }

    /// Lays out the type after those that it contains by value.
    pub fn lay_out(&mut self, id: TypeId) -> Result<(), Missing> {
        match *self.get(id) {
            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => return self.lay_out(elem),
            TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => {
                let is_open = matches!(self.get(inner), TypeKind::Struct(_))
                    && self.layout(inner).metadata.is_none();
                return match is_open {
                    true => Err(Missing::Metadata(inner)),
                    false => Ok(()),
                };
            }
            _ => {}
        }
        match self.layout(id).progress {
            Progress::Done => return Ok(()),
            Progress::Declared => return Err(Missing::Parts(id)),
            Progress::Active => {
                let start = self.active.iter().rposition(|&ty| ty == id).unwrap_or(0);
                self.endless.push(self.active[start..].to_vec());
                self.clear_fields(id);
                return Ok(());
            }
            Progress::Open => {}
        }
        if let Some(of) = self.layout(id).lacks
            && self.frame(of).is_none()
        {
            return Err(Missing::Frame(of));
        }
        self.layouts[id.0 as usize].progress = Progress::Active;
        self.active.push(id);
        let mut result = Ok(());
        for ty in self.parts(id) {
            match self.lay_out(ty) {
                Ok(()) => {}
                // The other parts can be known without it.
                Err(Missing::Frame(of)) => result = result.and(Err(Missing::Frame(of))),
                Err(missing) => {
                    result = Err(missing);
                    break;
                }
            }
        }
        if let Some(None) = self.frames.get(&id) {
            result = result.and(Err(Missing::Frame(id)));
        }
        self.active.pop();
        match result {
            Ok(()) => self.place_fields(id),
            Err(missing) => {
                let lacks = match missing {
                    Missing::Frame(of) => Some(of),
                    _ => None,
                };
                let metadata = lacks.and_then(|_| self.metadata_by_end(id));
                let layout = &mut self.layouts[id.0 as usize];
                (layout.progress, layout.lacks) = (Progress::Open, lacks);
                layout.metadata = metadata.or(layout.metadata);
            }
        }
        result
    }

    /// The metadata of pointers to a struct, which follows from its last field.
    fn metadata_by_end(&self, id: TypeId) -> Option<Metadata> {
        let TypeKind::Struct(s) = self.get(id) else {
            return None;
        };
        let last = s.fields.last();
        Some(last.map_or(Metadata::None, |f| self.metadata(f.ty)))
    }

    /// Takes the fields of a type that contains itself, so that all types have an end.
    fn clear_fields(&mut self, id: TypeId) {
        if let Some(frame) = self.frames.get_mut(&id) {
            *frame = Some(Frame::default());
        }
        match &mut self.kinds[id.0 as usize] {
            TypeKind::Tuple(t) => t.elems.clear(),
            TypeKind::Struct(s) => Arc::make_mut(s).fields.clear(),
            TypeKind::Union(u) => u.fields.clear(),
            TypeKind::Enum(e) => Arc::make_mut(e).variants.clear(),
            _ => {}
        }
    }

    /// The types that a type contains by value. None if it is only named.
    pub fn parts(&self, id: TypeId) -> Vec<TypeId> {
        if self.layout(id).progress == Progress::Declared {
            return Vec::new();
        }
        let mut parts: Vec<TypeId> = match self.get(id) {
            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => vec![*elem],
            TypeKind::Tuple(t) => t.elems.clone(),
            TypeKind::Struct(s) => types_of(&s.fields),
            TypeKind::Union(u) => types_of(&u.fields),
            TypeKind::Enum(e) => {
                let fields = e.variants.iter().flat_map(|v| &v.fields);
                fields.map(|f| f.ty).collect()
            }
            _ => Vec::new(),
        };
        if let Some(frame) = self.frame(id) {
            parts.extend(frame.kept.iter().map(|k| k.0));
        }
        parts
    }

    /// The type, its last field if it is a struct, the last field of that one, and so on.
    fn tails(&self, id: TypeId) -> impl Iterator<Item = TypeId> + '_ {
        core::iter::successors(Some(id), |&id| match self.get(id) {
            TypeKind::Struct(s) => s.fields.last().map(|f| f.ty),
            _ => None,
        })
    }

    /// What pointers to the type hold besides the address.
    pub fn metadata(&self, id: TypeId) -> Metadata {
        match self.get(id) {
            TypeKind::Str | TypeKind::Slice(_) => Metadata::Length,
            TypeKind::DynTrait(_) => Metadata::Vtable,
            TypeKind::Struct(_) => self.layout(id).metadata.unwrap_or_else(|| {
                self.asked_early.note(id);
                Metadata::None
            }),
            _ => Metadata::None,
        }
    }

    /// Whether pointers to the type are wide.
    pub fn is_unsized(&self, id: TypeId) -> bool {
        self.metadata(id) != Metadata::None
    }

    pub fn unsized_tail_is_dyn(&self, id: TypeId) -> bool {
        self.metadata(id) == Metadata::Vtable
    }

    /// The offset of the elements of a type that ends in a slice or a `str`, their type, and
    /// the alignment of the whole.
    pub fn dst_slice_tail_layout(&self, id: TypeId) -> Option<(u64, TypeId, u64)> {
        let elem = match *self.get(self.tails(id).last()?) {
            TypeKind::Slice(elem) => elem,
            TypeKind::Str => TY_U8,
            _ => return None,
        };
        let offset = self.tails(id).map(|ty| self.last_offset(ty)).sum();
        Some((offset, elem, self.align_of(id)))
    }

    /// The size and the alignment of what comes before the object at the end of a type, and
    /// the alignment that `packed` allows the object.
    pub fn dst_dyn_tail_layout(&self, id: TypeId) -> Option<(u64, u64, Option<u64>)> {
        if !self.unsized_tail_is_dyn(id) {
            return None;
        }
        let offset = self.tails(id).map(|ty| self.last_offset(ty)).sum();
        let align = self.tails(id).map(|ty| self.align_of(ty)).max()?;
        let packed = self.tails(id).filter_map(|ty| match self.get(ty) {
            TypeKind::Struct(s) => s.repr.packed.map(|_| cap(s.repr.packed)),
            _ => None,
        });
        Some((offset, align, packed.min()))
    }

    fn last_offset(&self, id: TypeId) -> u64 {
        match self.get(id) {
            TypeKind::Struct(s) => s.fields.last().map_or(0, |f| f.offset),
            _ => 0,
        }
    }

    /// The type as which a `repr(transparent)` type is passed.
    pub fn unwrap_transparent_abi(&self, mut id: TypeId) -> TypeId {
        loop {
            let fields = match self.get(id) {
                TypeKind::Struct(s) if s.repr.is_transparent => &s.fields,
                TypeKind::Union(u) if u.repr.is_transparent => &u.fields,
                TypeKind::Enum(e) if e.repr.is_transparent && e.variants.len() == 1 => {
                    &e.variants[0].fields
                }
                _ => return id,
            };
            let mut sized = fields.iter().filter(|f| !self.is_zero_sized(f.ty));
            match (sized.next(), sized.next()) {
                (Some(f), None) if f.offset == 0 => id = f.ty,
                _ => return id,
            }
        }
    }

    /// The type inside structs with one field.
    pub fn peel_single_field_wrappers(&self, mut id: TypeId) -> TypeId {
        while let TypeKind::Struct(s) = self.get(id)
            && let [f] = &s.fields[..]
        {
            id = f.ty;
        }
        id
    }

    pub fn is_uninhabited(&self, id: TypeId) -> bool {
        match *self.get(id) {
            TypeKind::Never => true,
            TypeKind::Array { elem, len } => len > 0 && self.is_uninhabited(elem),
            _ => self.layout(id).is_uninhabited,
        }
    }

    /// The largest niche of the type.
    pub fn niche(&self, id: TypeId) -> Option<Niche> {
        match *self.get(id) {
            // The pointer to the vtable.
            TypeKind::Ptr { inner, .. } if self.metadata(inner) == Metadata::Vtable => {
                let address = self.word.unsigned();
                Some(Niche::new(address, 1, address.mask())?.after(self.word.bytes()))
            }
            TypeKind::Array { elem, len } if len > 0 => self.niche(elem),
            TypeKind::Bool | TypeKind::Char | TypeKind::Ref { .. } | TypeKind::FnPtr(_) => {
                let (kind, first, last) = self.scalar(id)?;
                Niche::new(kind, first, last)
            }
            _ => self.layout(id).niche,
        }
    }

    /// The scalar of which the type consists: its type, and the first and the last value.
    fn scalar(&self, id: TypeId) -> Option<(FixedInt, u128, u128)> {
        let all_from = |first, kind: FixedInt| (kind, first, kind.mask());
        let address = |first| all_from(first, self.word.unsigned());
        Some(match self.get(id) {
            TypeKind::Bool => (FixedInt::U8, 0, 1),
            TypeKind::Char => (FixedInt::U32, 0, 0x10_FFFF),
            TypeKind::Int(kind) => all_from(0, kind.fixed(self.word)),
            TypeKind::Ptr { .. } => address(0),
            TypeKind::Ref { .. } | TypeKind::FnPtr(_) => address(1),
            TypeKind::Struct(s) => {
                let mut sized = s.fields.iter().filter(|f| !self.is_zero_sized(f.ty));
                match (sized.next(), sized.next()) {
                    (Some(f), None) => self.scalar_in(f.ty, s.repr)?,
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// The scalar in the first field, of the type `ty`, of a type with `repr`.
    fn scalar_in(&self, ty: TypeId, repr: Repr) -> Option<(FixedInt, u128, u128)> {
        let (kind, first, last) = self.scalar(ty)?;
        let own = |value: Option<u128>| value.map(|bits| bits & kind.mask());
        let first = own(repr.first_value).unwrap_or(first);
        Some((kind, first, own(repr.last_value).unwrap_or(last)))
    }

    /// The type, the first, and the last value of the scalar of which a struct consists that has
    /// not all the values of the scalar.
    pub fn own_range(&self, id: TypeId) -> Option<(FixedInt, u128, u128)> {
        match self.get(id) {
            TypeKind::Struct(s) if s.repr.first_value.or(s.repr.last_value).is_some() => {
                self.scalar(id)
            }
            _ => None,
        }
    }

    /// Whether the type has neither a size nor an alignment.
    pub(super) fn is_nothing(&self, id: TypeId) -> bool {
        self.is_zero_sized(id) && self.align_of(id) <= 1
    }

    /// Gives the fields of the type their places. The types that it contains have layouts.
    fn place_fields(&mut self, id: TypeId) {
        let i = id.0 as usize;
        let (mut metadata, mut niche) = (None, None);
        match &self.kinds[i] {
            TypeKind::Tuple(t) => {
                let p = self.place(&t.elems, Repr::default(), Around::FixedEnd);
                niche = p.niche;
                if let TypeKind::Tuple(t) = &mut self.kinds[i] {
                    (t.size, t.align) = (p.size, p.align);
                    t.offsets = p.offsets;
                }
            }
            TypeKind::Struct(s) => {
                metadata = self.metadata_by_end(id);
                let around = match metadata != Some(Metadata::None) || s.has_open_end {
                    true => Around::FixedEnd,
                    false => Around::Nothing,
                };
                let mut p = self.place(&types_of(&s.fields), s.repr, around);
                niche = p.niche.filter(|_| !s.repr.is_cell);
                if let Some(mut frame) = self.frames.get_mut(&id).and_then(Option::take) {
                    self.place_frame(&types_of(&s.fields), &mut p, &mut frame);
                    self.frames.insert(id, Some(frame));
                    niche = None;
                }
                if let TypeKind::Struct(s) = &mut self.kinds[i] {
                    let s = Arc::make_mut(s);
                    (s.size, s.align) = (p.size, p.align);
                    p.apply(&mut s.fields);
                }
            }
            TypeKind::Union(u) => {
                let cap = cap(u.repr.packed);
                let align = |f: &StructFieldInfo| self.align_of(f.ty).clamp(1, cap);
                let largest = u.fields.iter().map(align).max().unwrap_or(1);
                let align = largest.max(at_least(u.repr));
                let size = u.fields.iter().map(|f| self.size_of(f.ty)).max();
                let size = align_up(size.unwrap_or(0), align);
                if let TypeKind::Union(u) = &mut self.kinds[i] {
                    (u.size, u.align) = (size, align);
                }
            }
            TypeKind::Enum(e) => {
                let p = self.place_enum(e);
                niche = p.niche;
                if let TypeKind::Enum(e) = &mut self.kinds[i] {
                    let e = Arc::make_mut(e);
                    (e.tag, e.size, e.align) = (p.tag.into(), p.size, p.align);
                    for (v, p) in e.variants.iter_mut().zip(p.variants) {
                        p.apply(&mut v.fields);
                    }
                }
            }
            _ => {}
        }
        self.layouts[i] = Layout {
            progress: Progress::Done,
            metadata,
            is_uninhabited: self.has_no_value(id),
            niche,
            lacks: None,
        };
    }

    /// The places of fields of the types `tys`. A niche in the middle goes to the end if it
    /// has more room before it there than on any side in the middle.
    pub(super) fn place(&self, tys: &[TypeId], repr: Repr, around: Around) -> Placed {
        let placed = self.place_with(tys, repr, around, NicheTo::Start);
        if tys.len() > 1
            && !matches!(around, Around::FixedEnd)
            && let Some((before, after)) = placed.around_niche()
            && before > 0
            && after > 0
        {
            let other = self.place_with(tys, repr, around, NicheTo::End);
            let room = other.around_niche().map_or(0, |(before, _)| before);
            if room > before.max(after) {
                return other;
            }
        }
        placed
    }

    fn place_with(&self, tys: &[TypeId], repr: Repr, around: Around, to: NicheTo) -> Placed {
        let cap = cap(repr.packed);
        let mut niches: Vec<Option<Niche>> = tys.iter().map(|&ty| self.niche(ty)).collect();
        if repr.first_value.or(repr.last_value).is_some()
            && let Some(k) = tys.iter().position(|&ty| !self.is_zero_sized(ty))
        {
            let scalar = self.scalar_in(tys[k], repr);
            niches[k] = scalar.and_then(|(kind, first, last)| Niche::new(kind, first, last));
        }
        let free = |k: usize| niches[k].map_or(0, |n| n.available());
        let align = |k: usize| self.align_of(tys[k]).max(1);
        let mut order: Vec<usize> = (0..tys.len()).collect();
        let keeps_order = repr.is_c || repr.is_simd || repr.int_tag.is_some();
        if !keeps_order && tys.len() > 1 {
            let count = tys.len() - usize::from(matches!(around, Around::FixedEnd));
            let largest_align = (0..count).map(align).max().unwrap_or(1);
            let most_free = (0..count).map(free).max().unwrap_or(0);
            // Fields come in the order of the alignments that their sizes allow.
            let group = |k: usize| {
                if repr.packed.is_some() {
                    return align(k).min(cap);
                }
                let of_size = align(k).max(self.size_of(tys[k])).trailing_zeros();
                u64::from(match to {
                    _ if most_free == 0 => of_size,
                    NicheTo::Start => of_size.min(largest_align.trailing_zeros()),
                    NicheTo::End if free(k) == most_free => align(k).trailing_zeros(),
                    NicheTo::End => of_size,
                })
            };
            // The distance of the niche of a field from the wanted end.
            let distance = |k: usize| {
                let Some(niche) = niches[k] else {
                    return 0;
                };
                match to {
                    NicheTo::Start => niche.offset,
                    NicheTo::End => !(self.size_of(tys[k]) - niche.size() - niche.offset),
                }
            };
            let rank = |k: usize| match to {
                NicheTo::Start => !free(k),
                NicheTo::End => free(k),
            };
            match around {
                Around::Before { .. } => order.sort_by_key(|&k| (group(k), free(k))),
                Around::Nothing | Around::FixedEnd => {
                    let key = |&k: &usize| (Reverse(group(k)), rank(k), distance(k));
                    order[..count].sort_by_key(key);
                }
            }
        }
        let mut placed = Placed {
            offsets: vec![0; tys.len()],
            ..Placed::nowhere(0)
        };
        if let Around::Before { size, align } = around {
            placed.align = align.min(cap);
            placed.end = align_up(size, placed.align);
        }
        let mut most_free = 0;
        for &k in &order {
            let align = align(k).min(cap);
            let offset = align_up(placed.end, align);
            placed.offsets[k] = offset;
            placed.align = placed.align.max(align);
            placed.end = offset.saturating_add(self.size_of(tys[k]));
            let is_better = match to {
                NicheTo::Start => free(k) > most_free,
                NicheTo::End => free(k) >= most_free,
            };
            if let (true, Some(niche)) = (is_better, niches[k]) {
                most_free = free(k);
                placed.niche = Some(niche.after(offset));
            }
        }
        placed.order = order;
        placed.align = placed.align.max(at_least(repr));
        if repr.is_simd {
            placed.align = placed.align.max(placed.end.next_power_of_two());
        }
        placed.size = align_up(placed.end, placed.align);
        placed
    }

    /// Adds the frame of a coroutine to its `fields`. The large things come first, each at the
    /// lowest place that is free in all of the part that needs it.
    fn place_frame(&self, fields: &[TypeId], p: &mut Placed, frame: &mut Frame) {
        let whole = Places(alloc::vec![(0, u32::MAX)]);
        let needed = core::iter::once(&whole).chain(&frame.captured);
        let needed = needed.chain(core::iter::repeat(&whole));
        let of_field = |((&ty, &at), needed)| (at, at + self.size_of(ty), needed);
        let fields = fields.iter().zip(&p.offsets).zip(needed);
        let mut placed: Vec<_> = fields.map(of_field).collect();
        placed.retain(|(from, to, _)| from != to);
        placed.sort_by_key(|part| part.0);
        let mut offsets = alloc::vec![0; frame.kept.len()];
        let size = |i: usize| self.size_of(frame.kept[i].0);
        let align = |i: usize| self.align_of(frame.kept[i].0);
        let mut order: Vec<usize> = (0..frame.kept.len()).collect();
        order.sort_by_key(|&i| (Reverse(size(i)), Reverse(align(i))));
        for i in order {
            p.align = p.align.max(align(i));
            let (size, needed) = (size(i), &frame.kept[i].1);
            let mut at = 0u64;
            for &(from, to, other) in &placed {
                if at.saturating_add(size) <= from {
                    break;
                }
                if to > at && needed.meet(other) {
                    at = align_up(to, align(i));
                }
            }
            offsets[i] = at;
            let end = at.saturating_add(size);
            p.end = p.end.max(end);
            if size != 0 {
                let after = placed.partition_point(|other| other.0 <= at);
                placed.insert(after, (at, end, needed));
            }
        }
        p.size = align_up(p.end, p.align);
        frame.offsets = offsets;
    }

    /// Whether the type, whose fields have layouts, has no value.
    fn has_no_value(&self, id: TypeId) -> bool {
        let any = |fields: &[StructFieldInfo]| fields.iter().any(|f| self.is_uninhabited(f.ty));
        match self.get(id) {
            TypeKind::Tuple(t) => t.elems.iter().any(|&ty| self.is_uninhabited(ty)),
            TypeKind::Struct(s) => any(&s.fields),
            TypeKind::Enum(e) => e.variants.iter().all(|v| any(&v.fields)),
            _ => false,
        }
    }

    /// Whether `is_it` holds for the type or for one that its values hold outside of pointers.
    pub fn holds(&self, id: TypeId, is_it: impl Fn(TypeId) -> bool) -> bool {
        let (mut seen, mut left) = (BTreeSet::new(), vec![id]);
        while let Some(id) = left.pop() {
            if !seen.insert(id) {
                continue;
            }
            if is_it(id) {
                return true;
            }
            if !matches!(self.get(id), TypeKind::Array { len: 0, .. }) {
                left.extend(self.parts(id));
            }
        }
        false
    }

    /// Whether a value of the type holds an `UnsafeCell` outside of any pointer.
    pub fn has_interior_mutability(&self, id: TypeId) -> bool {
        self.holds(
            id,
            |id| matches!(self.get(id), TypeKind::Struct(s) if s.repr.is_cell),
        )
    }
}

/// The alignment that `packed` allows.
fn cap(packed: Option<u32>) -> u64 {
    packed.map_or(u64::MAX, |p| u64::from(p.max(1)))
}

/// The alignment that `align(..)` demands.
pub(super) fn at_least(repr: Repr) -> u64 {
    repr.align.map_or(1, |a| u64::from(a.max(1)))
}

pub(super) fn types_of(fields: &[StructFieldInfo]) -> Vec<TypeId> {
    fields.iter().map(|f| f.ty).collect()
}

/// A field without a place.
pub fn field((name, ty): (String, TypeId)) -> StructFieldInfo {
    let offset = 0;
    StructFieldInfo { name, ty, offset }
}
