//! The layouts of types: sizes, alignments, the places of fields, and niches.
//!
//! A type gets its layout after the types that it contains by value. If the fields of one of
//! them are not known yet, it waits until they are.

use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

use super::*;

/// How much is known of the layout of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// The fields are not known.
    Declared,
    /// The fields are known, but not their places.
    Open,
    /// The types of the fields are being laid out.
    Active,
    Done,
}

/// A value that the scalar of type `ty` at `offset` never has.
#[derive(Debug, Clone, Copy)]
pub struct Niche {
    pub offset: u64,
    pub ty: TypeId,
    pub value: i128,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Layout {
    progress: Progress,
    is_unsized: bool,
    is_uninhabited: bool,
    niche: Option<Niche>,
}

impl Layout {
    const fn new(progress: Progress) -> Self {
        Self {
            progress,
            is_unsized: false,
            is_uninhabited: false,
            niche: None,
        }
    }

    /// Of the types without fields, whose layout follows from the kind.
    pub(super) const LEAF: Self = Self::new(Progress::Done);
}

/// The fields of a type before they have places.
#[derive(Debug)]
pub enum Parts {
    Fields(Vec<StructFieldInfo>),
    /// The type of the tag, and the variants.
    Variants(TypeId, Vec<EnumVariantInfo>),
}

/// What the state of a coroutine holds after its fields.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub locals: Vec<TypeId>,
    /// The places of `locals`.
    pub offsets: Vec<u64>,
    /// The futures that it waits for, which share one place.
    pub awaited: Vec<TypeId>,
    pub awaited_offset: u64,
}

/// The order in which fields get their places.
#[derive(Clone, Copy)]
enum Order {
    Declared,
    /// From the largest alignment to the smallest, with the last field at the end if it is
    /// `fixed`.
    ByAlign {
        fixed: bool,
    },
    /// The largest alignment that needs no padding first, as after a tag.
    Filling,
}

/// The places of fields, and the end of the last one.
struct Placed {
    offsets: Vec<u64>,
    end: u64,
    align: u64,
}

impl Placed {
    fn apply(self, fields: &mut [StructFieldInfo]) {
        for (f, offset) in fields.iter_mut().zip(self.offsets) {
            f.offset = offset;
        }
    }
}

struct PlacedEnum {
    payload_offset: u64,
    variants: Vec<Placed>,
    size: u64,
    align: u64,
    niche: Option<EnumNiche>,
    tagless_zst: bool,
}

impl TypeTable {
    /// Adds a type whose fields `complete` gives after `expect`, if something needs them.
    pub fn declare(&mut self, kind: TypeKind) -> TypeId {
        self.push(kind, Layout::new(Progress::Declared))
    }

    /// Tells that `complete` follows for the declared type `id`. The types that contain it wait
    /// for their layouts until then.
    pub fn expect(&mut self, id: TypeId) {
        debug_assert!(self.is_declared(id), "the type has its fields");
        self.unknown += 1;
    }

    /// Gives the type `id` its fields.
    pub fn complete(&mut self, id: TypeId, parts: Parts) {
        if self.is_declared(id) {
            self.unknown -= 1;
        }
        match (&mut self.kinds[id.0 as usize], parts) {
            (TypeKind::Struct(s), Parts::Fields(fields)) => Rc::make_mut(s).fields = fields,
            (TypeKind::Union(u), Parts::Fields(fields)) => u.fields = fields,
            (TypeKind::Enum(e), Parts::Variants(tag_ty, variants)) => {
                let e = Rc::make_mut(e);
                e.has_payload = variants.iter().any(|v| !v.fields.is_empty());
                (e.tag_ty, e.variants) = (tag_ty, variants);
            }
            _ => unreachable!("the type was declared as another kind"),
        }
        self.add_open(id);
        if self.unknown == 0 {
            self.lay_out_open();
        }
    }

    /// Leaves the declared type `id` without fields.
    pub fn abandon(&mut self, id: TypeId) {
        let parts = match self.get(id) {
            TypeKind::Enum(_) => Parts::Variants(TY_UNIT, Vec::new()),
            _ => Parts::Fields(Vec::new()),
        };
        self.complete(id, parts);
    }

    /// Adds a struct without a declaration in the source, such as the captures of a closure.
    pub fn add_struct(
        &mut self,
        name: String,
        is_tuple: bool,
        repr: Repr,
        fields: Vec<(String, TypeId)>,
    ) -> TypeId {
        let id = self.declare(TypeKind::empty_struct(name, is_tuple, repr));
        self.expect(id);
        self.complete(id, Parts::Fields(fields.into_iter().map(field).collect()));
        id
    }

    /// Tells the type of the last field of the declared struct `id`, which decides whether
    /// pointers to the struct are wide.
    pub fn set_last_field(&mut self, id: TypeId, ty: TypeId) {
        if let TypeKind::Struct(s) = &mut self.kinds[id.0 as usize] {
            Rc::make_mut(s).fields = vec![field((String::new(), ty))];
        }
    }

    /// The variants of the declared enum `id` that are known so far.
    pub fn known_variants(&mut self, id: TypeId) -> &mut Vec<EnumVariantInfo> {
        match &mut self.kinds[id.0 as usize] {
            TypeKind::Enum(e) => &mut Rc::make_mut(e).variants,
            _ => unreachable!("the type is no enum"),
        }
    }

    /// Whether the fields of the struct, enum, or union `id` are not known yet.
    pub fn is_declared(&self, id: TypeId) -> bool {
        self.layout(id).progress == Progress::Declared
    }

    /// Adds what the coroutine state `id` keeps between its suspension points.
    pub fn set_frame(&mut self, id: TypeId, locals: Vec<TypeId>, awaited: Vec<TypeId>) {
        let frame = Frame {
            locals,
            awaited,
            ..Frame::default()
        };
        self.frames.insert(id, frame);
    }

    pub fn frame(&self, id: TypeId) -> Option<&Frame> {
        self.frames.get(&id)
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
            self.asked_early.set(Some(id));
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

    /// Lays out a type with fields, now or when the types that it contains are known.
    pub(super) fn add_open(&mut self, id: TypeId) {
        self.layouts[id.0 as usize].progress = Progress::Open;
        if !self.lay_out(id) {
            self.open.push(id);
        }
    }

    /// Lays out the types that wait, if the types that they contain are known by now.
    pub fn lay_out_open(&mut self) {
        let mut open = core::mem::take(&mut self.open);
        open.retain(|&id| !self.lay_out(id));
        self.open = open;
    }

    /// Lays out all types with fields again, because of new frames.
    pub fn lay_out_again(&mut self) {
        for i in 0..self.kinds.len() {
            let has_places = matches!(
                self.kinds[i],
                TypeKind::Tuple(_) | TypeKind::Struct(_) | TypeKind::Union(_) | TypeKind::Enum(_)
            );
            if has_places && self.layouts[i].progress == Progress::Done {
                self.layouts[i].progress = Progress::Open;
                self.open.push(TypeId(i as u32));
            }
        }
        self.lay_out_open();
    }

    /// Lays out the type after those that it contains by value. False if the fields of one of
    /// them are not known.
    pub fn lay_out(&mut self, id: TypeId) -> bool {
        match *self.get(id) {
            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => return self.lay_out(elem),
            TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => {
                return self.knows_tail(inner);
            }
            _ => {}
        }
        match self.layout(id).progress {
            Progress::Done => return true,
            Progress::Declared => return false,
            Progress::Active => {
                let start = self.active.iter().rposition(|&ty| ty == id).unwrap_or(0);
                self.endless.push(self.active[start..].to_vec());
                self.clear_fields(id);
                return true;
            }
            Progress::Open => {}
        }
        self.layouts[id.0 as usize].progress = Progress::Active;
        self.active.push(id);
        let is_known = self.parts(id).into_iter().all(|ty| self.lay_out(ty));
        self.active.pop();
        if is_known {
            self.place_fields(id);
        } else {
            self.layouts[id.0 as usize].progress = Progress::Open;
        }
        is_known
    }

    /// A type whose fields are not known although the layout of `id` depends on them.
    pub fn unknown_part(&self, id: TypeId) -> Option<TypeId> {
        let (mut seen, mut left) = (BTreeSet::new(), vec![id]);
        while let Some(id) = left.pop() {
            if !seen.insert(id) {
                continue;
            }
            match *self.get(id) {
                TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => left.push(elem),
                TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => {
                    left.extend(self.open_tail(inner));
                }
                _ if self.is_declared(id) => return Some(id),
                _ if self.layout(id).progress == Progress::Done => {}
                _ => left.extend(self.parts(id)),
            }
        }
        None
    }

    /// Takes the fields of a type that contains itself, so that all types have an end.
    fn clear_fields(&mut self, id: TypeId) {
        self.frames.remove(&id);
        match &mut self.kinds[id.0 as usize] {
            TypeKind::Tuple(t) => t.elems.clear(),
            TypeKind::Struct(s) => Rc::make_mut(s).fields.clear(),
            TypeKind::Union(u) => u.fields.clear(),
            TypeKind::Enum(e) => Rc::make_mut(e).variants.clear(),
            _ => {}
        }
    }

    /// The types that a type contains by value.
    fn parts(&self, id: TypeId) -> Vec<TypeId> {
        let mut parts: Vec<TypeId> = match self.get(id) {
            TypeKind::Tuple(t) => t.elems.clone(),
            TypeKind::Struct(s) => types_of(&s.fields),
            TypeKind::Union(u) => types_of(&u.fields),
            TypeKind::Enum(e) => {
                let fields = e.variants.iter().flat_map(|v| &v.fields);
                fields.map(|f| f.ty).collect()
            }
            _ => Vec::new(),
        };
        if let Some(frame) = self.frames.get(&id) {
            parts.extend(frame.locals.iter().chain(&frame.awaited));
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

    /// Whether it is known if pointers to the type are wide.
    fn knows_tail(&self, id: TypeId) -> bool {
        self.open_tail(id).is_none()
    }

    /// The struct whose last field decides if pointers to the type are wide, but is not known.
    fn open_tail(&self, id: TypeId) -> Option<TypeId> {
        let is_open = |ty: &TypeId| match self.get(*ty) {
            TypeKind::Struct(s) => self.is_declared(*ty) && s.fields.is_empty(),
            _ => false,
        };
        // Types that contain themselves have no end before they are laid out.
        self.tails(id).take(self.kinds.len()).find(is_open)
    }

    pub fn is_unsized(&self, id: TypeId) -> bool {
        let last = match self.get(id) {
            TypeKind::Struct(_) if self.layout(id).progress == Progress::Done => {
                return self.layout(id).is_unsized;
            }
            TypeKind::Struct(_) => self.tails(id).take(self.kinds.len()).last(),
            _ => Some(id),
        };
        last.is_some_and(|ty| {
            use TypeKind::{DynTrait, Slice, Str};
            matches!(self.get(ty), Str | Slice(_) | DynTrait(_))
        })
    }

    pub fn unsized_tail_is_dyn(&self, id: TypeId) -> bool {
        let last = self.tails(id).last();
        last.is_some_and(|ty| matches!(self.get(ty), TypeKind::DynTrait(_)))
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

    pub fn niche(&self, id: TypeId) -> Option<Niche> {
        let (ty, value) = match self.get(id) {
            TypeKind::Ref { .. } | TypeKind::FnPtr(_) => (TY_U64, 0),
            TypeKind::Bool => (TY_U8, 2),
            TypeKind::Char => (TY_U32, 0x11_0000),
            _ => return self.layout(id).niche,
        };
        let offset = 0;
        Some(Niche { offset, ty, value })
    }

    /// Gives the fields of the type their places. The types that it contains have layouts.
    fn place_fields(&mut self, id: TypeId) {
        let i = id.0 as usize;
        let mut is_unsized = false;
        match &self.kinds[i] {
            TypeKind::Tuple(t) => {
                let p = self.place(&t.elems, Order::Declared, 0, None);
                if let TypeKind::Tuple(t) = &mut self.kinds[i] {
                    (t.size, t.align) = (align_up(p.end, p.align), p.align);
                    t.offsets = p.offsets;
                }
            }
            TypeKind::Struct(s) => {
                is_unsized = s.fields.last().is_some_and(|f| self.is_unsized(f.ty));
                let fixed = is_unsized || s.repr.keeps_last;
                let mut p = self.place_struct(&s.fields, s.repr, fixed);
                if let Some(mut frame) = self.frames.remove(&id) {
                    self.place_frame(&mut p, &mut frame);
                    self.frames.insert(id, frame);
                }
                if let TypeKind::Struct(s) = &mut self.kinds[i] {
                    let s = Rc::make_mut(s);
                    (s.size, s.align) = (align_up(p.end, p.align), p.align);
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
                if let TypeKind::Enum(e) = &mut self.kinds[i] {
                    let e = Rc::make_mut(e);
                    e.payload_offset = p.payload_offset;
                    (e.size, e.align) = (p.size, p.align);
                    (e.niche, e.tagless_zst) = (p.niche, p.tagless_zst);
                    for (v, p) in e.variants.iter_mut().zip(p.variants) {
                        p.apply(&mut v.fields);
                    }
                }
            }
            _ => {}
        }
        self.layouts[i] = Layout {
            progress: Progress::Done,
            is_unsized,
            is_uninhabited: self.has_no_value(id),
            niche: self.find_niche(id),
        };
    }

    /// Places fields of the types `tys` after the first `start` bytes.
    fn place(&self, tys: &[TypeId], order: Order, start: u64, packed: Option<u32>) -> Placed {
        let cap = cap(packed);
        let align = |k: usize| self.align_of(tys[k]).clamp(1, cap);
        let mut left: Vec<usize> = (0..tys.len()).collect();
        if let Order::ByAlign { fixed } = order {
            let count = tys.len() - usize::from(fixed && !tys.is_empty());
            left[..count].sort_by_key(|&k| core::cmp::Reverse(align(k)));
        }
        let mut placed = Placed {
            offsets: vec![0; tys.len()],
            end: start,
            align: 1,
        };
        for n in 0..left.len() {
            if matches!(order, Order::Filling) {
                let end = placed.end;
                let size = |k: usize| self.size_of(tys[k]);
                let fits = (n..left.len()).filter(|&i| end.is_multiple_of(align(left[i])));
                let largest = fits.max_by_key(|&i| {
                    let k = left[i];
                    (align(k), size(k), core::cmp::Reverse(i))
                });
                let smallest = || (n..left.len()).min_by_key(|&i| (align(left[i]), size(left[i])));
                let next = largest.or_else(smallest).unwrap_or(n);
                left[n..=next].rotate_right(1);
            }
            let k = left[n];
            placed.offsets[k] = align_up(placed.end, align(k));
            placed.end = placed.offsets[k].saturating_add(self.size_of(tys[k]));
            placed.align = placed.align.max(align(k));
        }
        placed
    }

    fn place_struct(&self, fields: &[StructFieldInfo], repr: Repr, fixed: bool) -> Placed {
        let is_declared =
            repr.is_c || repr.is_transparent || repr.packed == Some(1) || repr.int_tag.is_some();
        let order = match is_declared {
            true => Order::Declared,
            false => Order::ByAlign { fixed },
        };
        let mut p = self.place(&types_of(fields), order, 0, repr.packed);
        p.align = p.align.max(at_least(repr));
        if repr.is_simd {
            p.align = p.align.max(p.end.next_power_of_two());
        }
        p
    }

    /// Adds the frame of a coroutine after its fields.
    fn place_frame(&self, p: &mut Placed, frame: &mut Frame) {
        let locals = self.place(&frame.locals, Order::Declared, p.end, None);
        let largest = |of: fn(&Self, TypeId) -> u64| {
            let tys = frame.awaited.iter();
            tys.map(|&ty| of(self, ty)).max().unwrap_or(0)
        };
        let align = largest(Self::align_of).max(1);
        frame.awaited_offset = align_up(locals.end, align);
        p.end = frame.awaited_offset + largest(Self::size_of);
        p.align = p.align.max(locals.align).max(align);
        frame.offsets = locals.offsets;
    }

    fn place_enum(&self, e: &EnumType) -> PlacedEnum {
        let repr = e.repr;
        let tag_size = self.size_of(e.tag_ty);
        let tag_align = self.align_of(e.tag_ty).max(at_least(repr));
        // The fields of a variant as those of a struct, with the padding at the end.
        let alone = |v: &EnumVariantInfo, order: Order, packed: Option<u32>| {
            let mut p = self.place(&types_of(&v.fields), order, 0, packed);
            p.end = align_up(p.end, p.align);
            p
        };
        let by_align = Order::ByAlign { fixed: false };
        let mut out = PlacedEnum {
            payload_offset: 0,
            variants: Vec::new(),
            size: 0,
            align: 1,
            niche: None,
            tagless_zst: false,
        };
        if !e.has_payload {
            if !e.variants.is_empty() {
                (out.size, out.align) = (align_up(tag_size, tag_align), tag_align);
            }
            return out;
        }
        if repr.is_transparent && e.variants.len() == 1 {
            let p = alone(&e.variants[0], Order::Declared, repr.packed);
            out.align = p.align.max(at_least(repr));
            out.size = align_up(p.end, out.align);
            out.variants.push(p);
            return out;
        }
        let is_plain = !repr.is_c && !repr.is_transparent;
        let is_compact = is_plain && repr.packed.is_none() && repr.int_tag.is_none();
        if is_compact && e.variants.len() > 1 {
            let has_value =
                |v: &&EnumVariantInfo| !v.fields.iter().any(|f| self.is_uninhabited(f.ty));
            let mut possible = e.variants.iter().filter(has_value);
            let is_empty = |v: &EnumVariantInfo| v.fields.iter().all(|f| self.is_zero_sized(f.ty));
            let only = possible.next();
            if possible.next().is_none() && only.is_none_or(is_empty) {
                out.tagless_zst = true;
                out.align = at_least(repr);
                for v in &e.variants {
                    let p = alone(v, by_align, None);
                    if has_value(&v) {
                        out.align = out.align.max(p.align);
                    }
                    out.variants.push(p);
                }
                return out;
            }
        }
        if is_compact && let [a, b] = &e.variants[..] {
            let found = self.place_in_niche(a, b, alone);
            let found = found.map(|(niche, a, b)| (niche, 0, a, b)).or_else(|| {
                let (niche, b, a) = self.place_in_niche(b, a, alone)?;
                Some((niche, 1, a, b))
            });
            if let Some((mut niche, some_idx, a, b)) = found {
                (niche.some_idx, niche.none_idx) = (some_idx, 1 - some_idx);
                out.align = a.align.max(b.align).max(at_least(repr));
                out.size = align_up(if some_idx == 0 { a.end } else { b.end }, out.align);
                out.niche = Some(niche);
                out.variants = vec![a, b];
                return out;
            }
        }
        let has_tag_inside = is_compact || (is_plain && repr.int_tag.is_some());
        let variant = |v: &EnumVariantInfo| match has_tag_inside {
            true if is_compact => self.place(&types_of(&v.fields), Order::Filling, tag_size, None),
            true => self.place(&types_of(&v.fields), Order::Declared, tag_size, repr.packed),
            false => alone(v, Order::Declared, repr.packed),
        };
        out.variants = e.variants.iter().map(variant).collect();
        let end = out.variants.iter().map(|p| p.end).max().unwrap_or(0);
        let align = out.variants.iter().map(|p| p.align).max().unwrap_or(1);
        out.align = tag_align.max(align);
        if has_tag_inside {
            out.size = align_up(end.max(tag_size), out.align);
        } else {
            out.payload_offset = align_up(tag_size, align);
            out.size = align_up(out.payload_offset.saturating_add(end), out.align);
        }
        out
    }

    /// Places `other` where `main` has a niche, or before or after it. The variant's indices
    /// in the result are not set.
    fn place_in_niche(
        &self,
        main: &EnumVariantInfo,
        other: &EnumVariantInfo,
        alone: impl Fn(&EnumVariantInfo, Order, Option<u32>) -> Placed,
    ) -> Option<(EnumNiche, Placed, Placed)> {
        let order = Order::ByAlign { fixed: false };
        let (m, mut o) = (alone(main, order, None), alone(other, order, None));
        if m.end == 0 || (o.end > 0 && o.align > m.align) {
            return None;
        }
        let (niche, start) = main.fields.iter().zip(&m.offsets).find_map(|(f, offset)| {
            if self.is_zero_sized(f.ty) {
                return None;
            }
            let mut niche = self.niche(f.ty)?;
            niche.offset += offset;
            let after = align_up(niche.offset + self.size_of(niche.ty), o.align);
            match o.end <= niche.offset {
                true => Some((niche, 0)),
                false => (after + o.end <= m.end).then_some((niche, after)),
            }
        })?;
        for offset in &mut o.offsets {
            *offset += start;
        }
        let mut sized = main.fields.iter().filter(|f| !self.is_zero_sized(f.ty));
        let payload_ty = match (sized.next(), sized.next()) {
            (Some(f), None) if o.end == 0 => f.ty,
            _ => TY_UNIT,
        };
        let niche = EnumNiche {
            some_idx: 0,
            none_idx: 1,
            payload_ty,
            niche_offset: niche.offset,
            niche_ty: niche.ty,
            niche_val: niche.value,
        };
        Some((niche, m, o))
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

    /// The first niche among the fields of a type, which have places.
    fn find_niche(&self, id: TypeId) -> Option<Niche> {
        let in_field = |ty: TypeId, offset: u64| {
            let mut niche = self.niche(ty).filter(|_| !self.is_zero_sized(ty))?;
            niche.offset += offset;
            Some(niche)
        };
        match self.get(id) {
            TypeKind::Tuple(t) => {
                let mut fields = t.elems.iter().zip(&t.offsets);
                fields.find_map(|(&ty, &offset)| in_field(ty, offset))
            }
            TypeKind::Struct(s) if s.repr.packed.is_none() && !s.repr.hides_niches => {
                let of_scalar = s.repr.hole.and_then(|hole| self.scalar_niche(id, hole));
                of_scalar.or_else(|| s.fields.iter().find_map(|f| in_field(f.ty, f.offset)))
            }
            TypeKind::Enum(e) if e.repr.is_transparent && e.variants.len() == 1 => {
                let mut fields = e.variants[0].fields.iter();
                fields.find_map(|f| in_field(f.ty, f.offset))
            }
            TypeKind::Enum(e) => self.tag_niche(e),
            _ => None,
        }
    }

    /// The niche with the bits `hole` of a struct whose first bytes are a scalar.
    fn scalar_niche(&self, mut id: TypeId, hole: u64) -> Option<Niche> {
        let ty = loop {
            match self.get(id) {
                TypeKind::Struct(s) => {
                    let mut sized = s.fields.iter().filter(|f| !self.is_zero_sized(f.ty));
                    id = sized.next().filter(|f| f.offset == 0)?.ty;
                }
                TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_) => break TY_U64,
                TypeKind::Char => break TY_U32,
                TypeKind::Int(_) => break id,
                _ => return None,
            }
        };
        let bits = self.size_of(ty) * 8;
        let value = match self.is_signed_int(ty) && bits < 64 {
            true => i128::from((hole << (64 - bits)) as i64 >> (64 - bits)),
            false => i128::from(hole),
        };
        let offset = 0;
        Some(Niche { offset, ty, value })
    }

    /// A value that the tag of an enum never has.
    fn tag_niche(&self, e: &EnumType) -> Option<Niche> {
        let has_tag = e.tag_ty != TY_UNIT && e.niche.is_none() && !e.tagless_zst;
        if e.variants.is_empty() || e.repr.is_c || !has_tag || e.payload_offset != 0 {
            return None;
        }
        let kind = self.int_kind(e.tag_ty).filter(|k| k.bits() < 128)?;
        let (low, high) = kind.limits();
        let tags = || e.variants.iter().map(|v| v.discriminant);
        let value = match (tags().min()?, tags().max()?) {
            _ if tags().all(|d| d != 0) => 0,
            (_, max) if max < high => max + 1,
            (min, _) if min > low => min - 1,
            _ => return None,
        };
        let (offset, ty) = (0, e.tag_ty);
        Some(Niche { offset, ty, value })
    }

    /// Whether a value of the type holds an `UnsafeCell` outside of any pointer.
    pub fn has_interior_mutability(&self, id: TypeId) -> bool {
        let any =
            |fields: &[StructFieldInfo]| fields.iter().any(|f| self.has_interior_mutability(f.ty));
        match self.get(id) {
            TypeKind::Struct(s) => s.repr.is_cell || any(&s.fields),
            TypeKind::Union(u) => any(&u.fields),
            TypeKind::Enum(e) => e.variants.iter().any(|v| any(&v.fields)),
            TypeKind::Tuple(t) => t.elems.iter().any(|&ty| self.has_interior_mutability(ty)),
            TypeKind::Array { elem, len } => *len > 0 && self.has_interior_mutability(*elem),
            _ => false,
        }
    }
}

/// The type of the tag of an enum with these variants.
pub fn tag_type(repr: Repr, variants: &[EnumVariantInfo], is_windows: bool) -> TypeId {
    let fits = |k: &IntKind| {
        let (low, high) = k.limits();
        let mut tags = variants.iter().map(|v| v.discriminant);
        tags.all(|d| (low..=high).contains(&d))
    };
    let of = |kinds: &[IntKind], last| {
        let kind = kinds.iter().copied().find(|k| fits(k));
        int_type(kind.unwrap_or(last))
    };
    let has_sign = variants.iter().any(|v| v.discriminant < 0);
    use IntKind::*;
    match repr.int_tag {
        Some(k) => int_type(k),
        None if repr.is_c && is_windows => TY_I32,
        None if repr.is_c && has_sign => of(&[I32], I64),
        None if repr.is_c => of(&[I32, U32], U64),
        None if variants.len() == 1 => TY_UNIT,
        None if has_sign => of(&[I8, I16, I32], I64),
        None => of(&[U8, U16, U32], U64),
    }
}

/// The alignment that `packed` allows.
fn cap(packed: Option<u32>) -> u64 {
    packed.map_or(u64::MAX, |p| u64::from(p.max(1)))
}

/// The alignment that `align(..)` demands.
fn at_least(repr: Repr) -> u64 {
    repr.align.map_or(1, |a| u64::from(a.max(1)))
}

fn types_of(fields: &[StructFieldInfo]) -> Vec<TypeId> {
    fields.iter().map(|f| f.ty).collect()
}

/// A field without a place.
pub fn field((name, ty): (String, TypeId)) -> StructFieldInfo {
    let offset = 0;
    StructFieldInfo { name, ty, offset }
}
