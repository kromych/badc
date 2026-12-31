//! C17 6.7.3 qualifiers, indexed by absolute derivation level. Adding a
//! pointer level leaves the bits in place. Removing one clears its bits.
//! The base and first four pointer levels fit directly in the tag. A
//! qualification further out replaces the pointer field with an index
//! into this translation unit's table, as does an alignment that a type
//! name lowers. Always use the inline form when possible so ordinary tag
//! equality still compares all qualifiers.

use super::*;
use alloc::collections::BTreeMap;

const C: u8 = 1;
const V: u8 = 2;
const R: u8 = 4;
const A: u8 = 8;
/// The alignment that a type name gives its type below the natural one (GCC,
/// Common Type Attributes): its logarithm and one. Types that differ in it are
/// compatible.
const ALIGN: u8 = 0xF0;
const ALIGN_SHIFT: u32 = 4;
const BASE: u32 = 34;
const POINTERS: u32 = 44;
const INLINE: usize = 4;
const EXTENDED: i64 = 1 << 33;
const INDEX: i64 = 0x1ffff << POINTERS;
const POINTER_MASK: i64 = EXTENDED | INDEX;
pub(super) const LEVEL_MASK: i64 = POINTER_MASK | (15 << BASE);
pub(super) const BASE_VOLATILE: i64 = (V as i64) << BASE;

// Requests from the lexer. A volatile request also marks accesses.
pub const CONST_BIT: i64 = (C as i64) << BASE;
pub const RESTRICT_BIT: i64 = (R as i64) << BASE;
pub const ATOMIC_BIT: i64 = (A as i64) << BASE;

/// The qualifiers and the alignment at each derivation level. The base comes
/// first, whose qualifiers are always in the tag.
type Levels = [u8; MAX_PTR_LEVELS as usize + 1];

const NO_LEVELS: Levels = [0; MAX_PTR_LEVELS as usize + 1];

#[derive(Debug, Default, Clone)]
struct Entries {
    values: Vec<Levels>,
    indices: BTreeMap<Levels, usize>,
    exhausted: bool,
}

/// Type queries can derive new tags, and parallel code generation
/// shares the finished unit. Only extended tags need a table lookup.
#[derive(Debug, Default)]
pub struct QualifierTable {
    /// The first direct typedef of each untagged type. Keep the registry
    /// keys intact for type identity, layout and cross-unit compatibility.
    pub(super) tag_typedefs: BTreeMap<usize, alloc::string::String>,
    pub(super) tag_sites: BTreeMap<usize, alloc::string::String>,
    #[cfg(feature = "std")]
    entries: std::sync::Mutex<Entries>,
    #[cfg(not(feature = "std"))]
    entries: core::cell::RefCell<Entries>,
}

impl Clone for QualifierTable {
    fn clone(&self) -> Self {
        Self {
            tag_typedefs: self.tag_typedefs.clone(),
            tag_sites: self.tag_sites.clone(),
            entries: self.entries().clone().into(),
        }
    }
}

impl QualifierTable {
    pub fn name_untagged_type(&mut self, id: usize, name: &str) {
        self.tag_typedefs.entry(id).or_insert_with(|| name.into());
        self.tag_sites.remove(&id);
    }

    pub fn locate_untagged_type(&mut self, id: usize, at: alloc::string::String) {
        self.tag_sites.insert(id, at);
    }

    fn entries(&self) -> impl core::ops::DerefMut<Target = Entries> + '_ {
        #[cfg(feature = "std")]
        {
            self.entries.lock().unwrap_or_else(|e| e.into_inner())
        }
        #[cfg(not(feature = "std"))]
        {
            self.entries.borrow_mut()
        }
    }

    pub fn limit_error(&self) -> Option<&'static str> {
        self.entries()
            .exhausted
            .then_some("more than 131072 distinct deep pointer qualifications")
    }

    fn levels(&self, ty: i64) -> Levels {
        if ty & EXTENDED != 0 && ty >= 0 {
            let index = ((ty & INDEX) >> POINTERS) as usize;
            // A debugger expansion request may carry an invalid type tag.
            let entries = self.entries();
            return entries.values.get(index).copied().unwrap_or(NO_LEVELS);
        }
        let mut levels = NO_LEVELS;
        for (i, level) in levels[1..=INLINE].iter_mut().enumerate() {
            *level = ((ty >> (POINTERS as usize + i * 4)) & 15) as u8;
        }
        levels
    }

    fn encode(&self, ty: i64, levels: Levels) -> i64 {
        let ty = ty & !POINTER_MASK;
        let (inline, further) = levels.split_at(INLINE + 1);
        if further.iter().all(|&q| q == 0) && inline.iter().all(|&q| q & ALIGN == 0) {
            return inline[1..].iter().enumerate().fold(ty, |tag, (i, &q)| {
                tag | (i64::from(q) << (POINTERS as usize + i * 4))
            });
        }
        let mut entries = self.entries();
        let index = if let Some(&i) = entries.indices.get(&levels) {
            i
        } else {
            let i = entries.values.len();
            if i > (INDEX >> POINTERS) as usize {
                // The caller must reject the unit before emitting it.
                entries.exhausted = true;
                return ty;
            }
            entries.values.push(levels);
            entries.indices.insert(levels, i);
            i
        };
        ty | EXTENDED | ((index as i64) << POINTERS)
    }

    fn inline_shift(ty: i64, level: i64) -> Option<u32> {
        if level == 0 {
            Some(BASE)
        } else if ty & EXTENDED == 0 && (1..=INLINE as i64).contains(&level) {
            Some(POINTERS + 4 * (level as u32 - 1))
        } else {
            None
        }
    }

    /// The qualifiers at `level`: `const`, `volatile`, `restrict`, and `_Atomic` from bit 0 on.
    pub(super) fn qualifiers_at(&self, ty: i64, level: i64) -> u8 {
        self.at(ty, level) & !ALIGN
    }

    fn at(&self, ty: i64, level: i64) -> u8 {
        if ty < 0 || !(0..=MAX_PTR_LEVELS).contains(&level) {
            return 0;
        }
        let inline = Self::inline_shift(ty, level).map_or(0, |shift| ((ty >> shift) & 15) as u8);
        if ty & EXTENDED == 0 {
            return inline;
        }
        inline | self.levels(ty)[level as usize]
    }

    fn change(&self, mut ty: i64, level: i64, mut remove: u8, mut add: u8) -> i64 {
        if ty < 0 || !(0..=MAX_PTR_LEVELS).contains(&level) {
            return ty;
        }
        if let Some(shift) = Self::inline_shift(ty, level) {
            let bits = |q: u8| i64::from(q & !ALIGN) << shift;
            ty = (ty & !bits(remove)) | bits(add);
            (remove, add) = (remove & ALIGN, add & ALIGN);
        }
        if add == 0 && (remove == 0 || ty & EXTENDED == 0) {
            return ty;
        }
        let mut levels = self.levels(ty);
        let q = &mut levels[level as usize];
        *q = (*q & !remove) | add;
        self.encode(ty, levels)
    }

    fn without(&self, ty: i64, mask: u8) -> i64 {
        let inline = i64::from(mask & !ALIGN);
        let ty = ty & !(inline << BASE);
        if ty & EXTENDED == 0 {
            return ty & !((inline * 0x1111) << POINTERS);
        }
        let mut levels = self.levels(ty);
        for q in &mut levels {
            *q &= !mask;
        }
        self.encode(ty, levels)
    }

    /// `ty` with the alignment `align` of a type name, a power of two below
    /// that of the type.
    pub fn with_lowered_align(&self, ty: i64, align: u32) -> i64 {
        let code = (align.trailing_zeros() as u8 + 1) << ALIGN_SHIFT;
        self.change(ty, ptr_depth_of(ty), ALIGN, code)
    }

    /// `ty` as aligned as it is without the name that lowers it.
    pub fn naturally_aligned(&self, ty: i64) -> i64 {
        self.change(ty, ptr_depth_of(ty), ALIGN, 0)
    }

    /// `ty` without the alignment that a name gives any of its levels, by which compatible
    /// types can differ.
    pub fn without_aligns(&self, ty: i64) -> i64 {
        self.without(ty, ALIGN)
    }

    /// The alignment of an object of the type, in bytes, if a type name lowers it.
    pub fn lowered_align(&self, ty: i64) -> Option<u32> {
        if ty & EXTENDED == 0 {
            return None;
        }
        let code = self.at(ty, ptr_depth_of(ty)) >> ALIGN_SHIFT;
        (code != 0).then(|| 1 << (code - 1))
    }

    pub fn has_volatile_marker(&self, ty: i64) -> bool {
        is_volatile_ty(ty) || self.has_volatile_level(ty)
    }

    fn has_volatile_level(&self, ty: i64) -> bool {
        if ty & EXTENDED == 0 {
            return ty & (BASE_VOLATILE | (0x2222 << POINTERS)) != 0;
        }
        ty & BASE_VOLATILE != 0 || self.levels(ty).iter().any(|q| q & V != 0)
    }

    pub fn without_level_qual_bits(&self, ty: i64) -> i64 {
        self.without(ty, C | V | R | ALIGN)
    }

    pub fn is_volatile_object_ty(&self, ty: i64) -> bool {
        self.at(ty, ptr_depth_of(ty)) & V != 0
    }

    pub fn is_const_object_ty(&self, ty: i64) -> bool {
        self.at(ty, ptr_depth_of(ty)) & C != 0
    }

    pub fn is_atomic_object_ty(&self, ty: i64) -> bool {
        self.at(ty, ptr_depth_of(ty)) & A != 0
    }

    pub fn non_atomic_ty(&self, ty: i64) -> i64 {
        self.change(ty, ptr_depth_of(ty), A, 0)
    }

    pub fn add_object_const(&self, ty: i64) -> i64 {
        self.change(ty, ptr_depth_of(ty), 0, C)
    }

    pub fn pointer_to_const(&self, elem: i64) -> i64 {
        add_ptr_level(self.add_object_const(elem))
    }

    pub fn level_qualifiers(&self, ty: i64, level: i64) -> (bool, bool, bool) {
        let q = self.at(ty, level);
        (q & C != 0, q & V != 0, q & A != 0)
    }

    /// The prototype dump omits a parameter's own `restrict`, which
    /// governs accesses in the definition (C17 6.7.3.1). A pointee's
    /// `restrict` is part of the type the probe must check.
    pub(super) fn prototype_param_ty(&self, ty: i64) -> i64 {
        self.change(ty, ptr_depth_of(ty), R, 0)
    }

    pub fn unqualified_at_level(&self, ty: i64, level: i64) -> i64 {
        self.change(ty, level, C | V | R | A | ALIGN, 0)
    }

    /// Lvalue conversion, retaining volatility for accesses through the value.
    pub fn strip_object_const(&self, ty: i64) -> i64 {
        self.change(ty, ptr_depth_of(ty), C | R | A | ALIGN, 0)
    }

    /// C23 typeof_unqual and C17 type compatibility ignore the qualifiers
    /// of the object itself, keeping all levels below it. No level has an
    /// alignment of its own.
    pub fn unqualified_version_ty(&self, ty: i64) -> i64 {
        let ty = self.without(ty, ALIGN);
        self.exact_volatile_ty(self.unqualified_at_level(ty, ptr_depth_of(ty)))
    }

    pub fn unqualified_pointee_ty(&self, ty: i64) -> i64 {
        let ty = self.without(ty, ALIGN);
        let ty = self.unqualified_at_level(ty, ptr_depth_of(ty));
        self.exact_volatile_ty(self.change(ty, ptr_depth_of(ty) - 1, C | V | R, 0))
    }

    /// Drop the conservative access marker left by dereferencing a
    /// volatile pointer when no remaining level is volatile.
    pub fn exact_volatile_ty(&self, ty: i64) -> i64 {
        if is_volatile_ty(ty) && !self.has_volatile_level(ty) {
            without_volatile_bit(ty)
        } else {
            ty
        }
    }

    /// C17 6.5.15p6 combines both arms' pointed-to qualifications.
    pub fn with_pointee_quals(&self, to: i64, from: i64) -> i64 {
        let q = self.at(from, ptr_depth_of(from) - 1) & (C | V | R);
        self.change(with_volatile_bit_of(to, from), ptr_depth_of(to) - 1, 0, q)
    }

    fn pointee_quals(&self, ty: i64, structs: &[StructDef]) -> u8 {
        let depth = ptr_depth_of(ty);
        if depth == 1
            && is_struct_ty(ty)
            && let Some(s) = structs.get(struct_id_of(ty)).filter(|s| s.is_array)
        {
            let elem = s.fields[0].ty;
            return self.at(elem, ptr_depth_of(elem));
        }
        self.at(ty, depth - 1)
    }

    /// C17 6.5.16.1p1 requires the target pointee to keep these qualifiers.
    pub fn discarded_pointee_quals(
        &self,
        to: i64,
        from: i64,
        structs: &[StructDef],
    ) -> (bool, bool, bool) {
        if !is_pointer_ty(to) || !is_pointer_ty(from) {
            return (false, false, false);
        }
        let lost = self.pointee_quals(from, structs) & !self.pointee_quals(to, structs);
        (lost & C != 0, lost & V != 0, lost & R != 0)
    }

    /// Compare pointers without their own qualifiers or their pointees'
    /// CVR qualifiers. Each deeper level must match exactly.
    pub fn pointer_conversion_key(&self, ty: i64) -> i64 {
        let ty = without_volatile_bit(self.unqualified_pointee_ty(ty));
        if segment_of_object_ty(ty).is_some() || is_ptr32_ty(ty) {
            ty & !(SEG_MASK | SEG_LVL_MASK)
        } else {
            ty
        }
    }

    /// Drop assignment-irrelevant qualifiers. Pointer conversions check
    /// the pointed-to qualifications separately.
    pub fn unqualified_object_ty(&self, ty: i64) -> i64 {
        without_object_markers(self.without_level_qual_bits(self.non_atomic_ty(ty)))
    }

    /// Dereference drops only the removed level's qualifiers. The
    /// conservative volatile access marker stays.
    pub fn pointee_ty(&self, ty: i64) -> i64 {
        let mut ty = self.unqualified_at_level(ty, ptr_depth_of(ty));
        if segment_of_object_ty(ty).is_some() || is_ptr32_ty(ty) {
            ty &= !(SEG_MASK | SEG_LVL_MASK);
        }
        remove_ptr_level(ty)
    }

    /// Absorb the first pointer applied to a function typedef. Its return
    /// type keeps its levels and those above the function move down one.
    pub fn absorb_function_level(&self, ty: i64, level: i64) -> i64 {
        let mut out = remove_ptr_level(ty);
        if ty & EXTENDED != 0 && (1..=MAX_PTR_LEVELS).contains(&level) {
            let mut levels = self.levels(ty);
            levels.copy_within(level as usize + 1.., level as usize);
            levels[MAX_PTR_LEVELS as usize] = 0;
            out = self.encode(out, levels);
        } else if (1..=INLINE as i64).contains(&level) {
            let shift = POINTERS + 4 * (level as u32 - 1);
            let above = INDEX & (-1 << shift);
            out = (out & !above) | (((ty & INDEX) >> 4) & above);
        }
        let seg_level = (ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT;
        if ty & SEG_MASK != 0 && seg_level > level && seg_level < PTR32_CONFLICT {
            out = (out & !SEG_LVL_MASK) | ((seg_level - 1) << SEG_LVL_SHIFT);
        }
        out
    }

    /// Record each requested qualifier at the current pointer depth.
    pub fn apply_qual_bits(&self, ty: i64, bits: i64) -> i64 {
        if bits == 0 {
            return ty;
        }
        let mut flags = ((bits >> BASE) & 15) as u8;
        if bits & VOLATILE_BIT != 0 {
            flags |= V;
        }
        let depth = ptr_depth_of(ty);
        let ty = self.change(with_volatile_bit_of(ty, bits), depth, 0, flags);
        let space = bits & SEG_MASK;
        let prior = ty & SEG_MASK;
        let level = match (space, prior) {
            (0, _) => return ty,
            // TODO: a named address space past the field's levels.
            _ if depth >= PTR32_CONFLICT => return ty,
            (PTR32_SPACE, 0) if depth == 0 => PTR32_MISPLACED,
            (PTR32_SPACE, 0) => depth - 1,
            (PTR32_SPACE, _) | (_, PTR32_SPACE) => PTR32_CONFLICT,
            (_, 0) => depth,
            // The first segment keyword of a tag stands.
            _ => return ty,
        };
        let space = if level == PTR32_CONFLICT {
            PTR32_SPACE
        } else {
            space
        };
        (ty & !(SEG_MASK | SEG_LVL_MASK)) | space | (level << SEG_LVL_SHIFT)
    }

    /// The qualifiers of the pointer derivations `ty` adds over an array
    /// element of `elem_depth` levels, numbered from level 1 as the
    /// aggregate-backed pointer-to-array tag counts them; the element's own
    /// levels stay in the aggregate. A named address space moves with the
    /// pointer it qualifies: a segment on a pointer object above the
    /// element, a `__ptr32` on the pointer to the array or above. One at
    /// the element's own level rides in the element type.
    pub fn ptr_quals_over_array(&self, ty: i64, elem_depth: i64) -> i64 {
        let space = ty & SEG_MASK;
        let level = (ty & SEG_LVL_MASK) >> SEG_LVL_SHIFT;
        let first = if space == PTR32_SPACE {
            elem_depth
        } else {
            elem_depth + 1
        };
        let segment = match level {
            _ if space == 0 => 0,
            // A misplaced or conflicting `__ptr32` keeps its marker for the report.
            PTR32_CONFLICT.. => ty & (SEG_MASK | SEG_LVL_MASK),
            _ if level < first => 0,
            _ => space | ((level - elem_depth) << SEG_LVL_SHIFT),
        };

        let depth = elem_depth.clamp(0, MAX_PTR_LEVELS) as usize;
        let markers = (ty & VOLATILE_BIT) | segment;
        if ty & EXTENDED == 0 {
            return markers | (((ty & INDEX) >> (4 * depth.min(INLINE))) & INDEX);
        }
        let mut levels = self.levels(ty);
        levels.copy_within(depth.., 0);
        levels[0] = 0;
        levels[MAX_PTR_LEVELS as usize + 1 - depth..].fill(0);
        self.encode(markers, levels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_qualifiers_rebase_across_inline_boundary() {
        let q = QualifierTable::default();
        let int = Ty::Int as i64;
        let plain = add_ptr_levels(int, 4);
        let fourth = q.apply_qual_bits(plain, RESTRICT_BIT);
        let fifth = q.apply_qual_bits(add_ptr_level(fourth), ATOMIC_BIT | VOLATILE_BIT);
        assert_eq!(q.pointee_ty(fifth), fourth | VOLATILE_BIT);
        assert_eq!(q.unqualified_version_ty(fifth), add_ptr_level(fourth));
        let rebased = q.apply_qual_bits(plain, ATOMIC_BIT | VOLATILE_BIT);
        assert_eq!(q.absorb_function_level(fifth, 4), rebased);
        let over_array = q.ptr_quals_over_array(fifth, 4);
        assert_eq!(
            over_array | add_ptr_level(int),
            q.apply_qual_bits(add_ptr_level(int), ATOMIC_BIT | VOLATILE_BIT)
        );
        assert_eq!(
            q.ptr_quals_over_array(fourth, 3) | add_ptr_level(int),
            q.apply_qual_bits(add_ptr_level(int), RESTRICT_BIT)
        );
    }

    /// An alignment stays at its level under more pointers and goes with it, beside the
    /// qualifiers. Compatible types do not have it.
    #[test]
    fn an_alignment_stays_at_its_level() {
        let q = QualifierTable::default();
        let int = Ty::Int as i64;
        let low = q.with_lowered_align(int, 1);
        assert_eq!(
            (q.lowered_align(int), q.lowered_align(low)),
            (None, Some(1))
        );
        let pointer = q.apply_qual_bits(add_ptr_level(low), CONST_BIT);
        assert_eq!(q.lowered_align(pointer), None);
        assert!(q.is_const_object_ty(pointer));
        assert_eq!(q.pointee_ty(pointer), low);
        assert_eq!(q.strip_object_const(low), int);
        assert_eq!(q.unqualified_version_ty(pointer), add_ptr_level(int));
        assert_eq!(q.pointer_conversion_key(pointer), add_ptr_level(int));

        // A pointer at an address of any parity, to a constant.
        let to_const = q.pointer_to_const(int);
        let low_pointer = q.with_lowered_align(to_const, 2);
        assert_eq!(q.lowered_align(low_pointer), Some(2));
        assert_eq!(q.strip_object_const(low_pointer), to_const);
        assert_eq!(q.pointee_ty(low_pointer), q.add_object_const(int));
        let above = q.apply_qual_bits(add_ptr_levels(low_pointer, 4), VOLATILE_BIT);
        assert_eq!(q.lowered_align(remove_ptr_level(above)), None);
        assert_eq!(
            q.lowered_align(remove_ptr_level(above) - 3 * Ty::Ptr as i64),
            Some(2)
        );
        assert_eq!(strip_unsigned(above), add_ptr_levels(int, 5));

        // The element of an array has its own levels, and those of a pointer to it move down.
        assert_eq!(q.ptr_quals_over_array(add_ptr_level(low), 0), 0);
        let row = q.apply_qual_bits(add_ptr_level(low_pointer), CONST_BIT);
        assert_eq!(
            q.ptr_quals_over_array(row, 1),
            CONST_BIT << (POINTERS - BASE)
        );
    }

    #[test]
    fn pointer_qualifiers_reject_an_unrepresentable_index() {
        let q = QualifierTable::default();
        // Populate just the forward table to reach the limit without
        // constructing a translation unit with 131072 distinct types.
        q.entries().values.resize(1 << 17, NO_LEVELS);
        let plain = add_ptr_levels(Ty::Int as i64, MAX_PTR_LEVELS);
        q.apply_qual_bits(plain, CONST_BIT);
        assert!(q.limit_error().is_some());
    }
}
