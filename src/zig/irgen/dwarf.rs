//! DWARF debug information translation for Zig types, structs, unions, enums,
//! slices, optionals, error unions, and local variables.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::debug_info::{FnShape, ObjectType, Shape, TypeShapes, VOID_TAG, int_tag};
use crate::badc_codegen::program::{TypedefLayout, VariableInfo};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{EnumDef, StructDef, StructField};
use crate::badc_codegen::types::{UNSIGNED_BIT, enum_ty, struct_ty_for};

use crate::zig::ast::{ContainerLayout, PtrSize};
use crate::zig::hir::HirFn;
use crate::zig::sema::comptime_val::tag_value;
use crate::zig::span::LineMap;
use crate::zig::types::{TypeId, TypeKind, TypeTable};

/// Registry translating Zig `TypeTable` entries into `c5` DWARF tables.
pub(crate) struct DwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    pub(crate) typedefs: Vec<TypedefLayout>,
    type_to_struct_id: BTreeMap<TypeId, usize>,
    type_to_enum_id: BTreeMap<TypeId, usize>,
    typedef_syms: BTreeMap<TypeId, u32>,
}

impl DwarfBuilder {
    pub(crate) fn from_types(types: &TypeTable) -> Self {
        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            typedefs: Vec::new(),
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
            typedef_syms: BTreeMap::new(),
        };

        // Pass 1: reserve struct/union/enum descriptors for all aggregate and enum types.
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            // A type holding a container analysis left unresolved has no
            // layout to describe.
            let laid_out = types.has_layout(tid);
            let (size, align) = match laid_out {
                false => (0, 1),
                true => (
                    types.size_of(tid) as usize,
                    types.align_of(tid).clamp(1, 8) as usize,
                ),
            };
            match types.get(tid) {
                TypeKind::Struct(s) => {
                    let sid = me.structs.len();
                    let named = !s.name.is_empty();
                    let name = if named {
                        s.name.clone()
                    } else {
                        types.type_name(tid)
                    };
                    let mut sd = StructDef::empty(name, size, align, false);
                    sd.spelled_name = named;
                    sd.is_anonymous = !named;
                    sd.cast_named = named;
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Union(u) => {
                    let sid = me.structs.len();
                    let named = !u.name.is_empty();
                    let name = if named {
                        u.name.clone()
                    } else {
                        types.type_name(tid)
                    };
                    let is_bare = u.tag_ty.is_none();
                    let mut sd = StructDef::empty(name, size, align, is_bare);
                    sd.spelled_name = named;
                    sd.is_anonymous = !named;
                    sd.cast_named = named;
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                    let psz = types.target.ptr_width_bytes();
                    let sid = me.structs.len();
                    let mut sd = StructDef::empty(types.type_name(tid), 2 * psz, psz, false);
                    sd.is_anonymous = true;
                    if matches!(
                        types.get(p.child),
                        TypeKind::Int {
                            signed: false,
                            bits: 8
                        }
                    ) {
                        sd.string_view = true;
                    }
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Optional(_) if laid_out && types.is_aggregate(tid) => {
                    let sid = me.structs.len();
                    let mut sd = StructDef::empty(types.type_name(tid), size.max(1), align, false);
                    sd.is_anonymous = true;
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::ErrorUnion { .. } if laid_out && types.is_aggregate(tid) => {
                    let sid = me.structs.len();
                    let mut sd = StructDef::empty(types.type_name(tid), size.max(2), align, false);
                    sd.is_anonymous = true;
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Int { bits, .. } if *bits > 64 => {
                    let sid = me.structs.len();
                    let sd = StructDef::empty(types.type_name(tid), size, align, false);
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Enum(e) => {
                    let constants: Vec<(String, i64)> = e
                        .fields
                        .iter()
                        .map(|f| {
                            (
                                f.name.clone(),
                                tag_value(types, tid, f.value()).low_u128() as i64,
                            )
                        })
                        .collect();
                    let underlying = scalar_tag(types, e.backing_ty);
                    let named = !e.name.is_empty();
                    let name = if named {
                        e.name.clone()
                    } else {
                        types.type_name(tid)
                    };
                    let sid = me.structs.len();
                    let mut sd = StructDef::enum_tag(name.clone(), underlying);
                    sd.spelled_name = named;
                    me.structs.push(sd);
                    me.type_to_enum_id.insert(tid, sid);
                    me.enums.push(EnumDef {
                        name,
                        constants,
                        underlying_ty: underlying,
                        tag_id: Some(sid),
                    });
                }
                _ => {}
            }
        }

        me
    }

    pub(crate) fn populate_struct_fields(&mut self, types: &TypeTable) {
        let reserved: Vec<(TypeId, usize)> = self
            .type_to_struct_id
            .iter()
            .map(|(&t, &s)| (t, s))
            .collect();
        for (tid, sid) in reserved {
            let fields = self.build_struct_fields(types, tid);
            self.structs[sid].fields = fields;
        }
    }

    pub(crate) fn typedefs_to_declare(
        &self,
        types: &TypeTable,
    ) -> Vec<(TypeId, String, ObjectType)> {
        let mut out = Vec::new();
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            let include = matches!(
                types.get(tid),
                TypeKind::Bool
                    | TypeKind::Float { bits: 32 | 64 }
                    | TypeKind::Int { bits: 1..=64, .. }
            );
            if !include {
                continue;
            }
            let name = types.type_name(tid);
            out.push((tid, name, self.object_type(types, tid)));
        }
        out
    }

    pub(crate) fn bind_typedef(&mut self, tid: TypeId, sym: u32) {
        self.typedef_syms.insert(tid, sym);
    }

    pub(crate) fn spelling_typedef(&self, types: &TypeTable, mut tid: TypeId) -> Option<u32> {
        for _ in 0..64 {
            if let Some(&sym) = self.typedef_syms.get(&tid) {
                return Some(sym);
            }
            match types.get(tid) {
                TypeKind::Array(a) => tid = a.child,
                TypeKind::Vector(_) if types.packed_lanes(tid).is_some() => return None,
                TypeKind::Vector(v) => tid = v.child,
                TypeKind::Pointer(p) if p.size != PtrSize::Slice => tid = p.child,
                TypeKind::Optional(c) if types.optional_null_is_zero(*c) => tid = *c,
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
        let psz = types.target.ptr_width_bytes();
        let uptr_tag = int_tag(psz as u64, false);
        let u16_tag = int_tag(2, false);
        let u8_tag = int_tag(1, false);
        if !types.has_layout(tid) {
            return Vec::new();
        }
        match types.get(tid) {
            TypeKind::Struct(s) => {
                if s.layout == ContainerLayout::Packed {
                    let bsz = types.size_of(tid).clamp(1, 8) as u8;
                    s.fields
                        .iter()
                        .filter(|f| !f.is_comptime)
                        .map(|f| {
                            let mut sf = self.field(types, f.name.clone(), 0, f.ty);
                            sf.bit_offset = f.bit_offset;
                            sf.bit_width = f.bit_width;
                            sf.bit_unit_size = bsz;
                            sf.align = u32::from(bsz);
                            sf
                        })
                        .collect()
                } else {
                    s.fields
                        .iter()
                        .filter(|f| !f.is_comptime && !types.is_zero_sized(f.ty))
                        .map(|f| self.field(types, f.name.clone(), f.offset as usize, f.ty))
                        .collect()
                }
            }
            TypeKind::Union(u) => {
                let mut out = Vec::new();
                for f in &u.fields {
                    if !types.is_zero_sized(f.ty) {
                        out.push(self.field(
                            types,
                            f.name.clone(),
                            u.payload_offset as usize,
                            f.ty,
                        ));
                    }
                }
                if let Some((tty, offset)) = u.stored_tag() {
                    out.push(self.field(types, String::from("tag"), offset as usize, tty));
                }
                out
            }
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                let mut ptr = StructField::plain(String::from("ptr"), 0, 0);
                ObjectType::pointer_to(&Shapes { types, b: self }, p.child)
                    .apply_to_field(&mut ptr);
                alloc::vec![ptr, StructField::plain(String::from("len"), psz, uptr_tag)]
            }
            TypeKind::Optional(child) => {
                let mut out = Vec::new();
                if !types.is_zero_sized(*child) {
                    out.push(self.field(types, String::from("value"), 0, *child));
                }
                if !types.optional_null_is_zero(*child) {
                    let foff = types.optional_flag_offset(*child) as usize;
                    out.push(StructField::plain(String::from("has_value"), foff, u8_tag));
                }
                out
            }
            TypeKind::ErrorUnion { payload, .. } => {
                let mut out = alloc::vec![StructField::plain(String::from("err"), 0, u16_tag)];
                if !types.is_zero_sized(*payload) {
                    let poff = types.error_union_payload_offset(*payload) as usize;
                    out.push(self.field(types, String::from("value"), poff, *payload));
                }
                out
            }
            _ => Vec::new(),
        }
    }

    pub(crate) fn object_type(&self, types: &TypeTable, tid: TypeId) -> ObjectType {
        ObjectType::of(&Shapes { types, b: self }, tid)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_fn_variables(
        &self,
        types: &TypeTable,
        f: &HirFn,
        ent_pc: usize,
        local_slots: &[i64],
        file_idx: u32,
        line_map: Option<&LineMap>,
        out: &mut Vec<VariableInfo>,
    ) {
        let fn_end_line = line_map.map(|lm| lm.line_col(f.span.end).line).unwrap_or(0);
        for (idx, loc) in f.locals.iter().enumerate() {
            if loc.name.starts_with("__") || loc.name == "_" || types.is_zero_sized(loc.ty) {
                continue;
            }
            let Some(&fp_slot) = local_slots.get(idx) else {
                continue;
            };
            let ty = self.object_type(types, loc.ty);
            let mut v = ty.variable(ent_pc, &loc.name, fp_slot, loc.is_param);
            v.decl_spelling.typedef = self.spelling_typedef(types, loc.ty);
            v.decl_file = file_idx;
            v.decl_line = line_map
                .map(|lm| lm.line_col(loc.span.start).line)
                .unwrap_or(0);
            v.scope_end_line = fn_end_line;
            out.push(v);
        }
    }
}

struct Shapes<'a> {
    types: &'a TypeTable,
    b: &'a DwarfBuilder,
}

impl TypeShapes for Shapes<'_> {
    type Id = TypeId;

    fn shape(&self, tid: TypeId) -> Shape<TypeId> {
        let types = self.types;
        if let Some(&sid) = self.b.type_to_struct_id.get(&tid) {
            let unsigned = match types.get(tid) {
                TypeKind::Int { signed: false, .. } => UNSIGNED_BIT,
                _ => 0,
            };
            return Shape::Leaf(struct_ty_for(sid) | unsigned);
        }
        if let Some(&eid) = self.b.type_to_enum_id.get(&tid) {
            return Shape::Leaf(enum_ty(scalar_tag(types, tid), eid));
        }
        match types.get(tid) {
            TypeKind::Pointer(p) if p.size != PtrSize::Slice => {
                if let TypeKind::Fn(fi) = types.get(p.child) {
                    // No call may have resolved the types that it names.
                    let passed = |&t: &TypeId| !types.has_layout(t) || !types.is_zero_sized(t);
                    Shape::FunctionPointer(FnShape {
                        ret: Some(fi.ret).filter(passed),
                        params: fi
                            .params
                            .iter()
                            .copied()
                            .filter(passed)
                            .map(|pt| (pt, false))
                            .collect(),
                        variadic: fi.is_varargs,
                    })
                } else {
                    Shape::Pointer(p.child)
                }
            }
            TypeKind::Array(a) => Shape::Array(a.child, Some(a.len)),
            // Packed lanes are described as the bytes that hold them.
            TypeKind::Vector(_) if types.packed_lanes(tid).is_some() => {
                Shape::Array(TypeId::U8, Some(types.size_of(tid)))
            }
            TypeKind::Vector(v) => Shape::Array(v.child, Some(u64::from(v.len))),
            TypeKind::Optional(child) if types.optional_null_is_zero(*child) => self.shape(*child),
            _ => Shape::Leaf(scalar_tag(types, tid)),
        }
    }
}

fn scalar_tag(types: &TypeTable, tid: TypeId) -> i64 {
    match types.get(tid) {
        TypeKind::Void | TypeKind::NoReturn => VOID_TAG,
        TypeKind::Bool => Ty::Bool as i64,
        TypeKind::Int { signed, bits } => {
            let bytes = (*bits).div_ceil(8).next_power_of_two().clamp(1, 8) as u64;
            int_tag(bytes, *signed)
        }
        TypeKind::Float { bits: 16 } => int_tag(2, false),
        TypeKind::Float { bits: 32 } => Ty::Float as i64,
        TypeKind::Float { bits: 64 } => Ty::Double as i64,
        // TODO(#2554): `f80` and `f128` need a 16-byte float base type.
        TypeKind::Enum(e) => scalar_tag(types, e.backing_ty),
        TypeKind::AnyError | TypeKind::ErrorSet(_) | TypeKind::ErrorUnion { .. } => {
            int_tag(2, false)
        }
        _ => Ty::LongLong as i64,
    }
}
