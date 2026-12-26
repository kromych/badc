//! The debug description of a C3 program: its aggregates as `StructDef`,
//! its enumerations as `EnumDef`, its distinct and primitive type names as
//! typedefs, the layouts of its distinct types as `TypedefLayout`, and its
//! objects' types and locals.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::debug_info::{
    FnShape, ObjectType, Shape, TypeShapes, VOID_PTR, VOID_TAG, int_tag,
};
use crate::badc_codegen::program::{TypedefLayout, VariableInfo};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{EnumDef, StructDef, StructField};
use crate::badc_codegen::types::{UNSIGNED_BIT, enum_ty, struct_ty_for};

use crate::c3::hir::{TypedFn, TypedProgram};
use crate::c3::types::{TypeId, TypeKind, TypeTable};

use super::dce::ReachableSet;

/// Registry translating C3 `TypeTable` entries into `c5` DWARF type/variable tables.
pub(crate) struct DwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    pub(crate) typedefs: Vec<TypedefLayout>,
    type_ids: Vec<TypeId>,
    type_to_struct_id: BTreeMap<TypeId, usize>,
    type_to_enum_id: BTreeMap<TypeId, usize>,
    /// The symbol of the typedef naming each type that is spelled by one.
    typedef_syms: BTreeMap<TypeId, u32>,
}

/// Follow the types of emitted declarations so another input's imports
/// cannot contribute unrelated structures or typedefs to this object's DWARF.
fn object_types(typed: &TypedProgram, live: &ReachableSet) -> Vec<TypeId> {
    let mut pending = Vec::new();
    for f in &typed.fns {
        if live.fns.contains(&f.id) {
            pending.push(f.ret);
            pending.extend(f.locals.iter().map(|l| l.ty));
        }
    }
    for g in &typed.globals {
        if live.globals.contains(&g.id) && !g.is_extern && !live.external_globals.contains(&g.id) {
            pending.push(g.ty);
        }
    }
    let mut seen = alloc::vec![false; typed.types.len()];
    while let Some(ty) = pending.pop() {
        if core::mem::replace(&mut seen[ty.0 as usize], true) {
            continue;
        }
        match &typed.types.get(ty).kind {
            TypeKind::Ptr(t)
            | TypeKind::Slice(t)
            | TypeKind::Optional(t)
            | TypeKind::Array { elem: t, .. }
            | TypeKind::Vector { elem: t, .. }
            | TypeKind::Distinct { inner: t, .. } => pending.push(*t),
            TypeKind::Struct(s) => pending.extend(s.fields.iter().map(|f| f.ty)),
            TypeKind::Bitstruct(b) => pending.extend(b.fields.iter().map(|f| f.1)),
            TypeKind::FnPtr { ret, params, .. } => {
                pending.push(*ret);
                pending.extend_from_slice(params);
            }
            _ => {}
        }
    }
    seen.into_iter()
        .enumerate()
        .filter_map(|(i, used)| used.then_some(TypeId(i as u32)))
        .collect()
}

/// Where a local's scope starts and ends, as source lines.
pub(crate) struct LocalLines {
    pub decl_line: u32,
    pub scope_end_line: u32,
}

impl DwarfBuilder {
    pub(crate) fn from_types(typed: &TypedProgram, live: Option<&ReachableSet>) -> Self {
        let types = &typed.types;
        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            typedefs: Vec::new(),
            type_ids: match live {
                Some(live) => object_types(typed, live),
                None => (0..types.len()).map(|i| TypeId(i as u32)).collect(),
            },
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
            typedef_syms: BTreeMap::new(),
        };
        // Pass 1: reserve struct ids for all aggregate types and emit enums.
        for &tid in &me.type_ids {
            let size = types.size_of(tid) as usize;
            let align = types.align_of(tid).clamp(1, 8) as usize;
            // (name, size, is a union, declared by name, spelled by structure)
            let psz = types.ptr_size() as usize;
            let (name, size, is_union, named, anonymous) = match &types.get(tid).kind {
                TypeKind::Struct(s) => (s.name.clone(), size, s.is_union, true, false),
                TypeKind::Bitstruct(b) => (b.name.clone(), size, false, true, false),
                TypeKind::Interface(il) => (il.name.clone(), 2 * psz, false, true, false),
                TypeKind::Any => (String::from("any"), 2 * psz, false, false, false),
                TypeKind::Slice(_) => (types.type_name(tid), 2 * psz, false, false, true),
                TypeKind::Optional(_) if types.is_aggregate(tid) => {
                    (types.type_name(tid), size.max(psz), false, false, true)
                }
                TypeKind::Int { bits: 128, .. } => {
                    (String::from("__int128"), 16, false, false, false)
                }
                TypeKind::Enum(el) => {
                    let constants = (el.variants.iter())
                        .map(|v| (v.name.clone(), v.value as i64))
                        .collect();
                    let underlying = scalar_tag(types, el.backing);
                    let sid = me.structs.len();
                    let mut sd = StructDef::enum_tag(el.name.clone(), underlying);
                    sd.spelled_name = true;
                    me.structs.push(sd);
                    me.type_to_enum_id.insert(tid, sid);
                    me.enums.push(EnumDef {
                        name: el.name.clone(),
                        constants,
                        underlying_ty: underlying,
                        tag_id: Some(sid),
                    });
                    continue;
                }
                _ => continue,
            };
            me.type_to_struct_id.insert(tid, me.structs.len());
            let mut sd = StructDef::empty(name, size, align, is_union);
            // `__int128` is the C spelling the 128-bit integer is decoded by.
            sd.spelled_name = !matches!(types.get(tid).kind, TypeKind::Int { .. });
            sd.is_anonymous = anonymous;
            sd.cast_named = named;
            if let TypeKind::Slice(elem) = types.get(tid).kind {
                let elem = &types.get(types.unwrap_distinct(elem)).kind;
                sd.string_view = tid == TypeId::STRING
                    || matches!(
                        elem,
                        TypeKind::Int {
                            bits: 8,
                            signed: false
                        }
                    );
            }
            me.structs.push(sd);
        }

        // Pass 2: populate member fields now that every struct id exists.
        let reserved: Vec<(TypeId, usize)> =
            me.type_to_struct_id.iter().map(|(&t, &s)| (t, s)).collect();
        for (tid, sid) in reserved {
            let fields = me.build_struct_fields(types, tid);
            me.structs[sid].fields = fields;
        }

        // Pass 3: populate distinct typedefs.
        for &tid in &me.type_ids {
            if let TypeKind::Distinct { name, inner, .. } = &types.get(tid).kind {
                let base = types.unwrap_distinct(*inner);
                let signed = types.int_info(base).map(|(_, s)| s);
                me.typedefs.push(TypedefLayout {
                    name: name.clone(),
                    size: types.size_of(tid).max(1) as usize,
                    align: types.align_of(tid).clamp(1, 8) as usize,
                    record: me.type_to_struct_id.get(&base).copied(),
                    signed,
                });
            }
        }
        me
    }

    /// The typedefs naming the program's types a tag does not name: the
    /// distinct types, and the primitives C spells otherwise.
    pub(crate) fn typedefs_to_declare(
        &self,
        types: &TypeTable,
    ) -> Vec<(TypeId, String, ObjectType)> {
        let mut out = Vec::new();
        for &tid in &self.type_ids {
            let name = match &types.get(tid).kind {
                TypeKind::Distinct { name, .. } => name.clone(),
                TypeKind::Bool | TypeKind::Fault | TypeKind::Typeid => types.type_name(tid),
                TypeKind::Int { bits, .. } if *bits != 128 => types.type_name(tid),
                TypeKind::Float { .. } => types.type_name(tid),
                _ => continue,
            };
            if name == "int" || name == "float" || name == "double" {
                continue;
            }
            let target = match types.get(tid).kind {
                TypeKind::Distinct { inner, .. } => inner,
                _ => tid,
            };
            out.push((tid, name, self.object_type(types, target)));
        }
        out
    }

    /// Record that the symbol at `sym` is the typedef naming `tid`.
    pub(crate) fn bind_typedef(&mut self, tid: TypeId, sym: u32) {
        self.typedef_syms.insert(tid, sym);
    }

    /// The typedef naming the type below the array and pointer
    /// derivations of `tid`, which a declarator's base type spells.
    pub(crate) fn spelling_typedef(&self, types: &TypeTable, mut tid: TypeId) -> Option<u32> {
        for _ in 0..64 {
            if let Some(&sym) = self.typedef_syms.get(&tid) {
                return Some(sym);
            }
            match types.get(tid).kind {
                TypeKind::Array { elem, .. } | TypeKind::Vector { elem, .. } => tid = elem,
                TypeKind::Ptr(inner) => tid = inner,
                _ => return None,
            }
        }
        None
    }

    fn field(&self, types: &TypeTable, name: String, offset: usize, ty: TypeId) -> StructField {
        let mut sf = StructField::plain(name, offset, 0);
        self.object_type(types, ty).apply_to_field(&mut sf);
        sf.decl_spelling.typedef = self.spelling_typedef(types, ty);
        sf.align = types.align_of(ty).clamp(1, 8) as u32;
        sf
    }

    fn build_struct_fields(&self, types: &TypeTable, tid: TypeId) -> Vec<StructField> {
        let psz = types.ptr_size() as usize;
        let uptr_tag = int_tag(types.ptr_size(), false);
        match &types.get(tid).kind {
            TypeKind::Struct(s) => (s.fields.iter())
                .map(|f| {
                    let mut sf = self.field(types, f.name.clone(), f.offset as usize, f.ty);
                    if let Some(bf) = f.bitfield {
                        let bsz = types.size_of(bf.backing);
                        if bsz <= 8 && !bf.is_bigendian {
                            sf.bit_offset = bf.bit_lo;
                            sf.bit_width = bf.bit_width;
                            sf.bit_unit_size = bsz as u8;
                        }
                    }
                    sf
                })
                .collect(),
            TypeKind::Bitstruct(b) => {
                let bsz = types.size_of(b.backing);
                if bsz <= 8 && !b.is_bigendian {
                    (b.fields.iter())
                        .map(|(fname, fty, lo, width)| {
                            let mut sf = self.field(types, fname.clone(), 0, *fty);
                            sf.bit_offset = *lo;
                            sf.bit_width = *width;
                            sf.bit_unit_size = bsz.max(1) as u8;
                            sf.align = bsz.clamp(1, 8) as u32;
                            sf
                        })
                        .collect()
                } else {
                    let mut sf = StructField::plain(String::from("bits"), 0, int_tag(1, false));
                    sf.array_size = bsz as i64;
                    sf.align = 1;
                    alloc::vec![sf]
                }
            }
            TypeKind::Slice(elem) => {
                let mut ptr = StructField::plain(String::from("ptr"), 0, 0);
                ObjectType::pointer_to(&Shapes { types, b: self }, *elem).apply_to_field(&mut ptr);
                alloc::vec![ptr, StructField::plain(String::from("len"), psz, uptr_tag)]
            }
            TypeKind::Any | TypeKind::Interface(_) => alloc::vec![
                StructField::plain(String::from("ptr"), 0, VOID_PTR),
                StructField::plain(String::from("type"), psz, uptr_tag),
            ],
            TypeKind::Optional(inner) => {
                let mut out = Vec::new();
                if *inner != TypeId::VOID {
                    out.push(self.field(types, String::from("value"), 0, *inner));
                }
                let foff = types.optional_fault_offset(tid) as usize;
                out.push(StructField::plain(String::from("fault"), foff, uptr_tag));
                out
            }
            _ => Vec::new(),
        }
    }

    /// The c5 description of an object of type `tid`.
    pub(crate) fn object_type(&self, types: &TypeTable, tid: TypeId) -> ObjectType {
        ObjectType::of(&Shapes { types, b: self }, tid)
    }

    /// Record the parameters and locals of `f`, whose frame slots
    /// `local_slots` gives; `lines` maps a local to its scope's lines.
    pub(crate) fn record_fn_variables(
        &self,
        types: &TypeTable,
        f: &TypedFn,
        ent_pc: usize,
        local_slots: &[i64],
        lines: &dyn Fn(&crate::c3::hir::LocalInfo) -> LocalLines,
        out: &mut Vec<VariableInfo>,
    ) {
        for (idx, loc) in f.locals.iter().enumerate() {
            if loc.name.starts_with("__") {
                continue;
            }
            let Some(&fp_slot) = local_slots.get(idx) else {
                continue;
            };
            let ty = self.object_type(types, loc.ty);
            let mut v = ty.variable(ent_pc, &loc.name, fp_slot, loc.is_param);
            v.decl_spelling.typedef = self.spelling_typedef(types, loc.ty);
            v.decl_file = f.source_file;
            let at = lines(loc);
            (v.decl_line, v.scope_end_line) = (at.decl_line, at.scope_end_line);
            out.push(v);
        }
    }
}

/// The C3 type table as the c5 tag scheme sees it.
struct Shapes<'a> {
    types: &'a TypeTable,
    b: &'a DwarfBuilder,
}

impl TypeShapes for Shapes<'_> {
    type Id = TypeId;

    fn shape(&self, tid: TypeId) -> Shape<TypeId> {
        let types = self.types;
        let base = types.unwrap_distinct(tid);
        if let Some(&sid) = self.b.type_to_struct_id.get(&base) {
            let signed = types.int_info(base).is_none_or(|(_, s)| s);
            let unsigned = if signed { 0 } else { UNSIGNED_BIT };
            return Shape::Leaf(struct_ty_for(sid) | unsigned);
        }
        if let Some(&eid) = self.b.type_to_enum_id.get(&base) {
            return Shape::Leaf(enum_ty(scalar_tag(types, base), eid));
        }
        match &types.get(base).kind {
            TypeKind::Ptr(inner) => Shape::Pointer(*inner),
            TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } => {
                Shape::Array(*elem, Some(*len))
            }
            TypeKind::FnPtr {
                ret,
                params,
                variadic,
            } => Shape::FunctionPointer(FnShape {
                ret: (types.unwrap_distinct(*ret) != TypeId::VOID).then_some(*ret),
                params: params.iter().map(|&p| (p, false)).collect(),
                variadic: *variadic,
            }),
            _ => Shape::Leaf(scalar_tag(types, base)),
        }
    }
}

fn scalar_tag(types: &TypeTable, tid: TypeId) -> i64 {
    match types.get(types.underlying_repr(tid)).kind {
        TypeKind::Void => VOID_TAG,
        TypeKind::Bool => Ty::Bool as i64,
        TypeKind::Int { bits, signed } => int_tag(u64::from(bits / 8), signed),
        TypeKind::Float { bits: 16, .. } => int_tag(2, false),
        TypeKind::Float { bits: 32, .. } => Ty::Float as i64,
        TypeKind::Float { bits: 64, .. } => Ty::Double as i64,
        TypeKind::Fault | TypeKind::Typeid | TypeKind::Optional(_) => {
            int_tag(types.ptr_size(), false)
        }
        _ => Ty::LongLong as i64,
    }
}
