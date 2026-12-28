//! How the values of an enum tell their variant.

use alloc::vec::Vec;

use super::layout::{Around, Placed, at_least, types_of};
use super::niche::shortest_range;
use super::*;

/// What tells the variant of a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    /// Only this variant has values, if one has.
    Only(Option<usize>),
    /// The discriminant, which is at the start as an integer of this type.
    Direct(FixedInt),
    Niche(TagNiche),
}

/// An integer among the fields of the variant `main`. The variants from `first` to `last`
/// give it values that it never has there: `start` and the following ones, where 0 comes after
/// the largest number. If `main` is one of these variants, its value stays unused. The
/// discriminants of such an enum are the indices of its variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagNiche {
    pub offset: u64,
    pub kind: FixedInt,
    pub main: usize,
    pub first: usize,
    pub last: usize,
    pub start: u128,
}

impl TagNiche {
    /// The number of variants from `first` to `last`.
    pub fn count(&self) -> u128 {
        (self.last - self.first) as u128 + 1
    }

    /// The bits of the integer in the variant `index`, unless they belong to its fields or it
    /// has no values.
    pub fn bits(&self, index: usize) -> Option<u128> {
        let is_one = index != self.main && (self.first..=self.last).contains(&index);
        let after = |distance: usize| self.start.wrapping_add(distance as u128);
        is_one.then(|| after(index - self.first) & self.kind.mask())
    }
}

impl EnumType {
    /// The place and the type of the integer that tells the variant.
    pub fn tag_place(&self) -> Option<(u64, FixedInt)> {
        match *self.tag {
            Tag::Only(_) => None,
            Tag::Direct(kind) => Some((0, kind)),
            Tag::Niche(n) => Some((n.offset, n.kind)),
        }
    }

    /// The bits that this integer gets in the variant `index`, if they are not those of its
    /// fields.
    pub fn tag_bits(&self, index: usize) -> Option<u128> {
        match *self.tag {
            Tag::Only(_) => None,
            Tag::Direct(kind) => Some(self.variants[index].discriminant as u128 & kind.mask()),
            Tag::Niche(n) => n.bits(index),
        }
    }

    /// The variant of the values in which this integer has these bits. None stands for the
    /// address of an object, which is not a value that a niche has for other variants.
    pub fn variant_with(&self, bits: Option<u128>) -> Option<usize> {
        match *self.tag {
            Tag::Only(only) => only,
            Tag::Direct(_) => {
                let mut all = 0..self.variants.len();
                bits.and_then(|_| all.find(|&i| self.tag_bits(i) == bits))
            }
            Tag::Niche(n) => {
                let distance = bits.map(|bits| bits.wrapping_sub(n.start) & n.kind.mask());
                Some(match distance.filter(|&d| d < n.count()) {
                    Some(distance) => n.first + distance as usize,
                    None => n.main,
                })
            }
        }
    }

    /// The type of the integer if it is the whole value and fits a register.
    pub fn scalar(&self) -> Option<FixedInt> {
        let (offset, kind) = self.tag_place()?;
        (offset == 0 && kind.bytes() == self.size && kind.bits() <= 64).then_some(kind)
    }
}

pub(super) struct PlacedEnum {
    pub tag: Tag,
    pub variants: Vec<Placed>,
    pub size: u64,
    pub align: u64,
    pub niche: Option<Niche>,
}

impl PlacedEnum {
    /// The number of values that no variant has.
    fn available(&self) -> u128 {
        self.niche.map_or(0, |n| n.available())
    }
}

impl TypeTable {
    pub(super) fn place_enum(&self, e: &EnumType) -> PlacedEnum {
        let repr = e.repr;
        let tys: Vec<Vec<TypeId>> = e.variants.iter().map(|v| types_of(&v.fields)).collect();
        let is_fixed = repr.is_c || repr.int_tag.is_some();
        let mut present = (0..tys.len()).filter(|&i| is_fixed || !self.is_absent(&tys[i]));
        let only = match (present.next(), present.next()) {
            (Some(only), None) if !is_fixed => Some(only),
            (Some(_), _) => {
                let tagged = self.place_after_tag(e, &tys);
                let found = (!is_fixed).then(|| self.place_in_niche(repr, &tys));
                let is_better = |n: &PlacedEnum| {
                    n.size < tagged.size
                        || n.size == tagged.size && n.available() > tagged.available()
                };
                return found.flatten().filter(is_better).unwrap_or(tagged);
            }
            (None, _) => None,
        };
        let place = |(i, tys): (usize, &Vec<TypeId>)| match only == Some(i) {
            true => self.place(tys, repr, Around::Nothing),
            false => Placed::nowhere(tys.len()),
        };
        let variants: Vec<Placed> = tys.iter().enumerate().map(place).collect();
        // An enum without values has the alignment that it asks for, as a struct around it would.
        let (size, align, niche) = only.map_or((0, at_least(repr), None), |i| {
            (variants[i].size, variants[i].align, variants[i].niche)
        });
        PlacedEnum {
            tag: Tag::Only(only),
            variants,
            size,
            align,
            niche,
        }
    }

    /// Whether a variant with fields of these types has no values and takes no room.
    fn is_absent(&self, tys: &[TypeId]) -> bool {
        tys.iter().any(|&ty| self.is_uninhabited(ty)) && tys.iter().all(|&ty| self.is_nothing(ty))
    }

    fn place_after_tag(&self, e: &EnumType, tys: &[Vec<TypeId>]) -> PlacedEnum {
        let repr = e.repr;
        let has_values = |v: &&EnumVariantInfo| !v.fields.iter().any(|f| self.is_uninhabited(f.ty));
        let possible = e.variants.iter().filter(|v| repr.is_c || has_values(v));
        let discriminants: Vec<i128> = possible.map(|v| v.discriminant).collect();
        let mut kind = self.tag_kind(repr, &discriminants);
        let mut tag_align = kind.bytes();
        if repr.is_c {
            let fields = tys.iter().flatten();
            tag_align = fields
                .map(|&ty| self.align_of(ty))
                .fold(tag_align, u64::max);
        }
        let around = Around::Before {
            size: kind.bytes(),
            align: tag_align,
        };
        let mut variants: Vec<Placed> = (tys.iter())
            .map(|tys| self.place(tys, repr, around))
            .collect();
        // Without a fixed type, the tag takes the room before the first field.
        if !repr.is_c && repr.int_tag.is_none() {
            let first = |(p, tys): (&Placed, &Vec<TypeId>)| {
                let mut in_order = p.order.iter().map(|&k| tys[k]);
                let first = in_order.find(|&ty| !self.is_nothing(ty))?;
                Some(self.align_of(first))
            };
            let room = variants.iter().zip(tys).filter_map(first).min();
            if let Some(wide) = room.and_then(|align| kind.with_bytes(align))
                && wide.bytes() > kind.bytes()
            {
                for offset in variants.iter_mut().flat_map(|p| &mut p.offsets) {
                    *offset = (*offset).max(wide.bytes());
                }
                kind = wide;
            }
        }
        let bits = discriminants.iter().map(|&d| d as u128 & kind.mask());
        let (first, last) = shortest_range(bits.collect(), kind);
        let align = variants.iter().map(|p| p.align).max().unwrap_or(1);
        let size = variants.iter().map(|p| p.size).max().unwrap_or(0);
        PlacedEnum {
            tag: Tag::Direct(kind),
            variants,
            size: align_up(size, align),
            align,
            niche: Niche::new(kind, first, last),
        }
    }

    /// Places all variants but the largest one before or after a niche of that one.
    fn place_in_niche(&self, repr: Repr, tys: &[Vec<TypeId>]) -> Option<PlacedEnum> {
        let alone = |tys: &Vec<TypeId>| self.place(tys, repr, Around::Nothing);
        let mut variants: Vec<Placed> = tys.iter().map(alone).collect();
        let align = variants.iter().map(|p| p.align).max()?;
        let main = (0..variants.len()).max_by_key(|&i| variants[i].size)?;
        let mut others = (0..tys.len()).filter(|&i| i != main && !self.is_absent(&tys[i]));
        let first = others.next()?;
        let last = others.next_back().unwrap_or(first);
        let size = align_up(variants[main].size, align);
        let niche = variants[main].niche?;
        let mut tag = TagNiche {
            offset: niche.offset,
            kind: niche.kind,
            main,
            first,
            last,
            start: 0,
        };
        let left;
        (tag.start, left) = niche.reserve(tag.count())?;
        for (i, p) in variants.iter_mut().enumerate() {
            if i == main || p.size <= niche.offset {
                continue;
            }
            let start = align_up(niche.offset + niche.size(), p.align);
            if start + p.size > size {
                return None;
            }
            p.offsets.iter_mut().for_each(|offset| *offset += start);
        }
        Some(PlacedEnum {
            tag: Tag::Niche(tag),
            variants,
            size,
            align,
            niche: left,
        })
    }

    /// The type of the tag of an enum with these discriminants before it takes more room.
    fn tag_kind(&self, repr: Repr, discriminants: &[i128]) -> FixedInt {
        use FixedInt::*;
        if let Some(kind) = repr.int_tag {
            return kind.fixed(self.word);
        }
        let has_sign = discriminants.iter().any(|&d| d < 0);
        let kinds = match has_sign {
            true => [I8, I16, I32, I64],
            false => [U8, U16, U32, U64],
        };
        let least = if repr.is_c { 32 } else { 8 };
        let fits = |kind: &FixedInt| {
            let (low, high) = kind.limits();
            kind.bits() >= least && discriminants.iter().all(|d| (low..=high).contains(d))
        };
        kinds.into_iter().find(fits).unwrap_or(kinds[3])
    }
}
