//! Whether the final value of a constant is one that its type has (Reference,
//! `undefined.validity`).

use crate::hash::HashSet;

use super::memory::NUMBER_BYTES;
use super::*;

/// The way from a value to a part of it.
#[derive(Clone, Copy)]
enum Step {
    /// The field of a struct or a tuple.
    Field(TypeId, usize),
    /// A field of a variant.
    VariantField(TypeId, usize, usize),
    Tag,
    Element(u64),
    /// What a pointer points to.
    Target,
    /// The value of an object, which has the type.
    Object(TypeId),
}

/// The pointers that have to point to a value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerKind {
    Reference { mutable: bool },
    Box,
}

impl PointerKind {
    fn name(self) -> &'static str {
        match self {
            Self::Reference { .. } => "reference",
            Self::Box => "box",
        }
    }
}

struct Pointer {
    kind: PointerKind,
    /// The type of what it points to.
    to: TypeId,
    place: Place,
    path: Vec<Step>,
}

/// The part of a value that is being checked.
#[derive(Clone, Copy)]
struct Part<'i> {
    image: &'i Image,
    at: usize,
    ty: TypeId,
    /// What a pointer to the part has if the type has no size.
    meta: Meta,
}

#[derive(Default)]
struct Walk {
    path: Vec<Step>,
    /// The pointers that were found.
    pointers: Vec<Pointer>,
}

/// What is wrong with a part of a value, and which part that is.
struct Invalid {
    path: Vec<Step>,
    message: String,
}

type Check = Result<(), Invalid>;

impl Walk {
    fn invalid(&self, message: impl Into<String>) -> Invalid {
        Invalid {
            path: self.path.clone(),
            message: message.into(),
        }
    }

    /// The same for a part that is not readable where `expected` is.
    fn unreadable(&self, why: Unreadable, expected: &str) -> Invalid {
        self.invalid(match why {
            Unreadable::Unset => {
                format!("encountered uninitialized memory, but expected {expected}")
            }
            Unreadable::Address => format!("encountered a pointer, but expected {expected}"),
            Unreadable::Parts => "encountered a partial pointer or a mix of pointers".into(),
        })
    }

    fn inside(&mut self, step: Step, check: impl FnOnce(&mut Self) -> Check) -> Check {
        self.path.push(step);
        check(self)?;
        self.path.pop();
        Ok(())
    }
}

impl Machine<'_> {
    /// An error unless `value` is one that the type `ty` has, and so is what it refers to.
    pub(super) fn check_valid(&mut self, value: &Image, ty: TypeId, span: Span) -> Eval<()> {
        let mut walk = Walk::default();
        let whole = Part {
            image: value,
            at: 0,
            ty,
            meta: Meta::None,
        };
        let mut checked = self.check_part(&mut walk, whole);
        let mut seen = HashSet::default();
        while checked.is_ok()
            && let Some(pointer) = walk.pointers.pop()
        {
            if seen.insert((pointer.place, pointer.to)) {
                checked = self.check_target(&mut walk, pointer, span)?;
            }
        }
        let Err(Invalid { path, message }) = checked else {
            return Ok(());
        };
        let ty = self.sema.types.type_name(ty);
        let at = match path.is_empty() {
            true => String::new(),
            false => format!("at {}, ", self.path_text(&path)),
        };
        let message = format!("constructing invalid value of type {ty}: {at}{message}");
        self.fail(span, message)
    }

    fn path_text(&self, path: &[Step]) -> String {
        let types = &self.sema.types;
        let field = |f: &StructFieldInfo| format!(".{}", f.name);
        let steps = path.iter().map(|step| match *step {
            Step::Field(ty, i) => match types.get(ty) {
                TypeKind::Struct(s) => field(&s.fields[i]),
                _ => format!(".{i}"),
            },
            Step::VariantField(ty, variant, i) => match types.get(ty) {
                TypeKind::Enum(e) => {
                    let v = &e.variants[variant];
                    format!(".<enum-variant({})>{}", v.name, field(&v.fields[i]))
                }
                _ => format!(".{i}"),
            },
            Step::Tag => ".<enum-tag>".into(),
            Step::Element(i) => format!("[{i}]"),
            Step::Target => ".<deref>".into(),
            Step::Object(ty) => format!(".<dyn-downcast({})>", types.type_name(ty)),
        });
        steps.collect()
    }

    /// Whether all numbers in the bytes of a type are a value of it.
    fn has_all_values(&self, ty: TypeId) -> bool {
        let types = &self.sema.types;
        let all = |fields: &[StructFieldInfo]| fields.iter().all(|f| self.has_all_values(f.ty));
        match types.get(ty) {
            TypeKind::Unit | TypeKind::Int(_) | TypeKind::Float(_) | TypeKind::Union(_) => true,
            TypeKind::Array { elem, .. } => self.has_all_values(*elem),
            TypeKind::Tuple(t) => t.elems.iter().all(|&ty| self.has_all_values(ty)),
            TypeKind::Struct(s) => types.own_range(ty).is_none() && all(&s.fields),
            _ => false,
        }
    }

    /// Checks a part of a value, and notes the pointers in it.
    fn check_part(&self, walk: &mut Walk, part: Part<'_>) -> Check {
        let types = &self.sema.types;
        let Part {
            image,
            at,
            ty,
            meta,
        } = part;
        let number = |walk: &Walk, expected: &str| {
            let size = self.size(ty).min(NUMBER_BYTES);
            let number = image.number_at(at, size, self.word());
            number.map_err(|why| walk.unreadable(why, expected))
        };
        match types.get(ty) {
            TypeKind::Unit | TypeKind::Union(_) => Ok(()),
            TypeKind::Never => Err(walk.invalid("encountered a value of the never type `!`")),
            TypeKind::Bool => match number(walk, "a boolean")? {
                0 | 1 => Ok(()),
                n => Err(walk.invalid(format!("encountered {n:#04x}, but expected a boolean"))),
            },
            TypeKind::Char => {
                let n = number(walk, "a unicode scalar value")?;
                match char::from_u32(n as u32) {
                    Some(_) => Ok(()),
                    None => Err(walk.invalid(format!(
                        "encountered {n:#010x}, but expected a valid unicode scalar value (in \
                         `0..=0x10FFFF` but not in `0xD800..=0xDFFF`)"
                    ))),
                }
            }
            TypeKind::Int(_) => number(walk, "an integer").map(|_| ()),
            TypeKind::Float(_) => number(walk, "a floating point number").map(|_| ()),
            TypeKind::Str => {
                let Meta::Length(len) = meta else {
                    return Ok(());
                };
                let text = image.plain(at, len as usize, self.word());
                text.map_err(|why| walk.unreadable(why, "a string"))?;
                Ok(())
            }
            TypeKind::Slice(elem) => match meta {
                Meta::Length(len) => self.check_elements(walk, part, *elem, len),
                _ => Ok(()),
            },
            TypeKind::Array { elem, len } => self.check_elements(walk, part, *elem, *len),
            TypeKind::Ptr { inner, .. } => {
                self.pointer_at(walk, part, *inner, "a raw pointer")?;
                Ok(())
            }
            TypeKind::Ref { inner, mutable } => {
                let kind = PointerKind::Reference { mutable: *mutable };
                self.note_pointer(walk, part, *inner, kind)
            }
            TypeKind::FnPtr(_) => {
                let what = match image.address_at(at, self.word()) {
                    Ok(address) => match (address.base, address.offset) {
                        (Some(Base::Fn(_) | Base::ExternFn(_)), 0) => return Ok(()),
                        _ => self.show_address(address),
                    },
                    Err(why) => return Err(walk.unreadable(why, "a function pointer")),
                };
                let message = format!("encountered {what}, but expected a function pointer");
                Err(walk.invalid(message))
            }
            TypeKind::DynTrait(_) => {
                let Some(ty) = self.object_ty(meta) else {
                    return Ok(());
                };
                let value = Part {
                    ty,
                    meta: Meta::None,
                    ..part
                };
                walk.inside(Step::Object(ty), |walk| self.check_part(walk, value))
            }
            TypeKind::Tuple(t) => {
                let parts = t.elems.iter().zip(t.offsets.iter()).enumerate();
                for (i, (&elem, &offset)) in parts {
                    let step = Step::Field(ty, i);
                    self.check_field(walk, part, step, elem, offset)?;
                }
                Ok(())
            }
            TypeKind::Struct(s) => {
                let boxed = self.sema.box_inner_ty(ty);
                for (i, f) in s.fields.iter().enumerate() {
                    match boxed {
                        // The first field of a box points to its value.
                        Some(inner) if i == 0 => {
                            let at = at + f.offset as usize;
                            self.note_pointer(walk, Part { at, ..part }, inner, PointerKind::Box)?;
                        }
                        _ => self.check_field(walk, part, Step::Field(ty, i), f.ty, f.offset)?,
                    }
                }
                self.check_range(walk, part)
            }
            TypeKind::Enum(e) => self.check_enum(walk, part, e),
        }
    }

    /// The type of the value of an object.
    fn object_ty(&self, meta: Meta) -> Option<TypeId> {
        match meta {
            Meta::Vtable(Address {
                base: Some(Base::Vtable(id)),
                offset: 0,
            }) => Some(self.sema.vtables[id.0 as usize].ty),
            _ => None,
        }
    }

    fn check_field(
        &self,
        walk: &mut Walk,
        whole: Part<'_>,
        step: Step,
        ty: TypeId,
        offset: u64,
    ) -> Check {
        let types = &self.sema.types;
        let (mut offset, mut meta) = (offset, Meta::None);
        if types.is_unsized(ty) {
            meta = whole.meta;
            if types.unsized_tail_is_dyn(ty)
                && let Some(object) = self.object_ty(meta)
            {
                offset = offset.next_multiple_of(types.align_of(object).max(1));
            }
        }
        let field = Part {
            at: whole.at + offset as usize,
            ty,
            meta,
            ..whole
        };
        walk.inside(step, |walk| self.check_part(walk, field))
    }

    fn check_elements(&self, walk: &mut Walk, whole: Part<'_>, elem: TypeId, len: u64) -> Check {
        let size = self.size(elem);
        let (len, all) = match size {
            // Without a size, all elements are the same.
            0 => (len.min(1), 0),
            _ => (len, len as usize * size),
        };
        let is_plain = || whole.image.plain(whole.at, all, self.word()).is_ok();
        if self.has_all_values(elem) && is_plain() {
            return Ok(());
        }
        for i in 0..len {
            let part = Part {
                at: whole.at + i as usize * size,
                ty: elem,
                meta: Meta::None,
                ..whole
            };
            walk.inside(Step::Element(i), |walk| self.check_part(walk, part))?;
        }
        Ok(())
    }

    /// Checks the scalar at the start of a type that does not have all its values.
    fn check_range(&self, walk: &Walk, part: Part<'_>) -> Check {
        let Some((kind, first, last)) = self.sema.types.own_range(part.ty) else {
            return Ok(());
        };
        let is_not_zero = (first, last) == (1, kind.mask());
        let wanted = match (first, last) {
            _ if first > last => format!("less or equal to {last}, or greater or equal to {first}"),
            (0, _) => format!("less or equal to {last}"),
            _ if last == kind.mask() => format!("greater or equal to {first}"),
            _ => format!("in the range {first}..={last}"),
        };
        let found = match part
            .image
            .number_at(part.at, kind.bytes() as usize, self.word())
        {
            Ok(n) if first <= last && (first..=last).contains(&n) => return Ok(()),
            Ok(n) if first > last && (n >= first || n <= last) => return Ok(()),
            Ok(n) => format!("encountered {n}, but expected something {wanted}"),
            Err(Unreadable::Address) if is_not_zero => {
                match part.image.address_at(part.at, self.word()) {
                    Ok(address) if self.can_be_null(address) => {
                        "encountered a maybe-null pointer, but expected something that is \
                         definitely non-zero"
                            .into()
                    }
                    _ => return Ok(()),
                }
            }
            Err(Unreadable::Address) => format!(
                "encountered a pointer with unknown absolute address, but expected something that \
                 is definitely {wanted}"
            ),
            Err(why) => return Err(walk.unreadable(why, "an integer")),
        };
        Err(walk.invalid(found))
    }

    fn check_enum(&self, walk: &mut Walk, part: Part<'_>, e: &EnumType) -> Check {
        if e.variants.is_empty() {
            let name = self.sema.types.type_name(part.ty);
            let message = format!("encountered a value of zero-variant enum `{name}`");
            return Err(walk.invalid(message));
        }
        let mut at_tag = |message: Result<String, Unreadable>| {
            walk.path.push(Step::Tag);
            match message {
                Ok(message) => walk.invalid(message),
                Err(why) => walk.unreadable(why, "an integer"),
            }
        };
        let tag = e.tag_place().map(|(offset, kind)| {
            let at = part.at + offset as usize;
            part.image.number_at(at, kind.bytes() as usize, self.word())
        });
        let width = e
            .tag_place()
            .map_or(0, |(_, kind)| 2 + 2 * kind.bytes() as usize);
        let bits = match tag {
            None => Some(0),
            Some(Ok(bits)) => Some(bits),
            Some(Err(Unreadable::Address)) => None,
            Some(Err(why)) => return Err(at_tag(Err(why))),
        };
        let Some(index) = e.variant_with(bits) else {
            return Err(at_tag(match (tag, bits) {
                (None, _) => Ok("encountered an uninhabited enum variant".into()),
                (_, Some(bits)) => Ok(format!(
                    "encountered {bits:#0width$x}, but expected a valid enum tag"
                )),
                (_, None) => Err(Unreadable::Address),
            }));
        };
        let fields = &e.variants[index].fields;
        let types = &self.sema.types;
        if fields.iter().any(|f| types.is_uninhabited(f.ty)) {
            return Err(at_tag(Ok("encountered an uninhabited enum variant".into())));
        }
        for (i, f) in fields.iter().enumerate() {
            let step = Step::VariantField(part.ty, index, i);
            self.check_field(walk, part, step, f.ty, f.offset)?;
        }
        Ok(())
    }

    /// The place that the pointer `part` to the type `to` points to.
    fn pointer_at(
        &self,
        walk: &Walk,
        part: Part<'_>,
        to: TypeId,
        expected: &str,
    ) -> Result<Place, Invalid> {
        let unreadable = |why| walk.unreadable(why, expected);
        let address = part
            .image
            .address_at(part.at, self.word())
            .map_err(unreadable)?;
        let word = self.word();
        let second = part.at + word.size();
        let meta = match self.sema.types.metadata(to) {
            Metadata::None => Meta::None,
            Metadata::Length => {
                let len = part.image.number_at(second, word.size(), word);
                let len = len.map_err(unreadable)?;
                Meta::Length(len as u64)
            }
            Metadata::Vtable => {
                let vtable = part.image.address_at(second, word).map_err(unreadable)?;
                if self.object_ty(Meta::Vtable(vtable)).is_none() {
                    let found = self.show_address(vtable);
                    let message = format!("encountered {found}, but expected a vtable pointer");
                    return Err(walk.invalid(message));
                }
                Meta::Vtable(vtable)
            }
        };
        Ok(Place { address, meta })
    }

    fn note_pointer(
        &self,
        walk: &mut Walk,
        part: Part<'_>,
        to: TypeId,
        kind: PointerKind,
    ) -> Check {
        let expected = match kind {
            PointerKind::Reference { .. } => "a reference",
            PointerKind::Box => "a box",
        };
        let place = self.pointer_at(walk, part, to, expected)?;
        let path = walk.path.clone();
        walk.pointers.push(Pointer {
            kind,
            to,
            place,
            path,
        });
        Ok(())
    }

    pub(super) fn show_address(&self, address: Address) -> String {
        match (address.base, address.offset) {
            (None, 0) => "null pointer".into(),
            (None, n) => format!("{n:#x}"),
            (Some(Base::Fn(_) | Base::ExternFn(_)), _) => "a pointer to a function".into(),
            (Some(Base::Vtable(_)), _) => "a pointer to a vtable".into(),
            (Some(Base::Memory(_) | Base::Object(_) | Base::Global(_)), _) => {
                "a pointer to data".into()
            }
        }
    }

    /// The number of bytes that the address can reach, none if that is not known or if the memory
    /// has ended.
    pub(super) fn size_of_base(&self, base: Base) -> Option<usize> {
        match base {
            Base::Memory(id) => self.memory.get(id).map(|a| a.image.len()),
            Base::Object(id) => Some(self.sema.constants.objects.image(id).len()),
            Base::Global(id) => {
                let global = &self.sema.globals[id.0 as usize];
                (!global.is_extern()).then(|| self.size(global.ty))
            }
            Base::Fn(_) | Base::ExternFn(_) | Base::Vtable(_) => Some(0),
        }
    }

    /// Whether the program can have the address 0 here: it is outside of what it belongs to.
    pub(super) fn can_be_null(&self, address: Address) -> bool {
        match address.base {
            None => address.offset == 0,
            Some(base) => {
                let size = self.size_of_base(base);
                size.is_some_and(|size| address.offset > size as u64)
                    && address.offset.is_multiple_of(self.align_of_base(base))
            }
        }
    }

    /// The size and the alignment of the value at `place`, which has the type `ty`; none if it
    /// is larger than a value can be.
    fn extent(&self, place: Place, ty: TypeId) -> Option<(u64, u64)> {
        let types = &self.sema.types;
        let (_, most) = self.word().signed().limits();
        let fits = |size: &u64| i128::from(*size) <= most;
        let padded = |size: u64, align: u64| size.checked_next_multiple_of(align).filter(fits);
        match place.meta {
            Meta::None => Some((types.size_of(ty), types.align_of(ty).max(1))),
            Meta::Length(len) => {
                let (prefix, elem, align) = types.dst_slice_tail_layout(ty)?;
                let elements = len.checked_mul(types.size_of(elem)).filter(fits)?;
                let align = align.max(1);
                Some((padded(prefix.checked_add(elements)?, align)?, align))
            }
            Meta::Vtable(_) => {
                let object = self.object_ty(place.meta)?;
                let (size, own) = (types.size_of(object), types.align_of(object).max(1));
                let Some((prefix, prefix_align, cap)) = types.dst_dyn_tail_layout(ty) else {
                    return Some((size, own));
                };
                let own = cap.map_or(own, |cap| own.min(cap));
                let align = own.max(prefix_align);
                let end = padded(prefix, own)?.checked_add(size)?;
                Some((padded(end, align)?, align))
            }
        }
    }

    /// Checks a pointer that has to point to a value, and the value.
    fn check_target(&mut self, walk: &mut Walk, pointer: Pointer, span: Span) -> Eval<Check> {
        let Pointer {
            kind,
            to,
            place,
            path,
        } = pointer;
        self.demand(to, span)?;
        if let Some(object) = self.object_ty(place.meta) {
            self.demand(object, span)?;
        }
        walk.path = path;
        if let Err(message) = self.check_place(place, to, kind) {
            return Ok(Err(walk.invalid(message)));
        }
        let found = match place.address.base {
            Some(Base::Memory(id)) => Found::Memory(id),
            Some(Base::Object(id)) => Found::Object(id),
            // A static has a value of its type, which is checked on its own.
            Some(Base::Global(id)) => {
                let global = &self.sema.globals[id.0 as usize];
                let is_whole = (global.ty, place.address.offset) == (to, 0);
                if is_whole || global.is_extern() || self.can_change(id) {
                    return Ok(Ok(()));
                }
                if self.sema.is_initializing(id) {
                    return Ok(Ok(()));
                }
                Found::Object(self.global(id, span)?)
            }
            // It has no size.
            _ => return Ok(Ok(())),
        };
        walk.path.push(Step::Target);
        let Some(image) = self.image(found) else {
            return Ok(Ok(()));
        };
        let target = Part {
            image,
            at: place.address.offset as usize,
            ty: to,
            meta: place.meta,
        };
        Ok(self.check_part(walk, target))
    }

    /// What is wrong with the place of the type `to` behind a pointer.
    fn check_place(&self, place: Place, to: TypeId, kind: PointerKind) -> Result<(), String> {
        let (name, address) = (kind.name(), place.address);
        let Some((size, align)) = self.extent(place, to) else {
            let what = match place.meta {
                Meta::Length(_) => "slice",
                _ => "total size",
            };
            return Err(format!(
                "encountered invalid {name} metadata: {what} is bigger than largest supported \
                 object"
            ));
        };
        let dangling = |why: &str| Err(format!("encountered a dangling {name} ({why})"));
        let limit = address.base.map(|base| (base, self.size_of_base(base)));
        match limit {
            None if address.offset == 0 => return Err(format!("encountered a null {name}")),
            None if size > 0 => {
                return dangling(&format!("{:#x} has no provenance", address.offset));
            }
            Some((Base::Memory(_), None)) => return dangling("use-after-free"),
            Some((_, Some(limit))) => {
                let end = address.offset.checked_add(size);
                if size > 0 && end.is_none_or(|end| end > limit as u64) {
                    return dangling("going beyond the bounds of its allocation");
                }
            }
            _ => {}
        }
        if self.can_be_null(address) {
            return Err(format!("encountered a maybe-null {name}"));
        }
        if self.sema.types.is_uninhabited(to) {
            let ty = self.sema.types.type_name(to);
            return Err(format!(
                "encountered a {name} pointing to uninhabited type `{ty}`"
            ));
        }
        let own = address
            .base
            .map_or(1 << 63, |base| self.align_of_base(base));
        let found = match address.offset {
            0 => own,
            offset => own.min(1 << offset.trailing_zeros()),
        };
        if found < align {
            return Err(format!(
                "encountered an unaligned {name} (required {align} byte alignment but found \
                 {found})"
            ));
        }
        let is_mutable = kind != PointerKind::Reference { mutable: false };
        if let Some((base, limit)) = limit
            && is_mutable
            && limit != Some(0)
            && !self.is_writable(base)
        {
            return Err("encountered mutable reference or box pointing to read-only memory".into());
        }
        Ok(())
    }

    /// Whether the program can write to the memory. That of a constant is read-only.
    fn is_writable(&self, base: Base) -> bool {
        match base {
            Base::Memory(id) => {
                let is_mutable = self.memory.get(id).is_some_and(|a| a.is_mutable);
                is_mutable && self.sema.constants.is_of_static()
            }
            Base::Object(id) => {
                let constants = &self.sema.constants;
                constants.objects.get(id).is_mutable && constants.is_of_static()
            }
            Base::Global(id) => self.can_change(id) || self.sema.globals[id.0 as usize].is_extern(),
            Base::Fn(_) | Base::ExternFn(_) | Base::Vtable(_) => false,
        }
    }
}
