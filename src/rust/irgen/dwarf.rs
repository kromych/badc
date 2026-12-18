//! DWARF debug information translation for Rust structs, unions, enums,
//! tuples, slices, and local variables.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::compiler::types::{UNSIGNED_BIT, enum_ty, struct_ty_for};
use crate::c5::compiler::{EnumDef, StructDef, StructField};
use crate::c5::debug_info::{FnShape, ObjectType, Shape, TypeShapes, VOID_TAG, int_tag};
use crate::c5::program::{TypedefLayout, VariableInfo};
use crate::c5::token::Ty;

use crate::rust::hir::HirFn;
use crate::rust::span::LineMap;
use crate::rust::types::{FloatKind, IntKind, TY_U8, TY_UNIT, TypeId, TypeKind, TypeTable};

pub(crate) struct DwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    pub(crate) typedefs: Vec<TypedefLayout>,
    type_to_struct_id: BTreeMap<TypeId, usize>,
    type_to_enum_id: BTreeMap<TypeId, usize>,
}

impl DwarfBuilder {
    pub(crate) fn empty() -> Self {
        Self {
            structs: Vec::new(),
            enums: Vec::new(),
            typedefs: Vec::new(),
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
        }
    }

    pub(crate) fn from_types(types: &TypeTable) -> Self {
        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            typedefs: Vec::new(),
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
        };

        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            let size = types.size_of(tid) as usize;
            let align = types.align_of(tid).clamp(1, 8) as usize;
            match types.get(tid) {
                TypeKind::Struct(s) => {
                    let sid = me.structs.len();
                    let mut sd = StructDef::empty(s.name.clone(), size.max(1), align, false);
                    sd.spelled_name = true;
                    sd.cast_named = true;
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Union(u) => {
                    let sid = me.structs.len();
                    let mut sd = StructDef::empty(u.name.clone(), size.max(1), align, true);
                    sd.spelled_name = true;
                    sd.cast_named = true;
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Tuple(_) => {
                    let sid = me.structs.len();
                    let mut sd = StructDef::empty(types.type_name(tid), size.max(1), align, false);
                    sd.is_anonymous = true;
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Ref { .. } | TypeKind::Ptr { .. } if types.is_fat_ptr(tid) => {
                    let sid = me.structs.len();
                    let mut sd = StructDef::empty(types.type_name(tid), 16, 8, false);
                    sd.is_anonymous = true;
                    if types.is_str_ref(tid) {
                        sd.string_view = true;
                    }
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Int(IntKind::I128 | IntKind::U128) => {
                    let sid = me.structs.len();
                    let sd = StructDef::empty(types.type_name(tid), 16, 8, false);
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(sd);
                }
                TypeKind::Enum(e) => {
                    if !e.has_payload {
                        let constants: Vec<(String, i64)> = e
                            .variants
                            .iter()
                            .map(|v| (v.name.clone(), v.discriminant as i64))
                            .collect();
                        let underlying = scalar_tag(types, e.tag_ty);
                        let sid = me.structs.len();
                        let mut sd = StructDef::enum_tag(e.name.clone(), underlying);
                        sd.spelled_name = true;
                        me.structs.push(sd);
                        me.type_to_enum_id.insert(tid, sid);
                        me.enums.push(EnumDef {
                            name: e.name.clone(),
                            constants,
                            underlying_ty: underlying,
                            tag_id: Some(sid),
                        });
                    } else {
                        let sid = me.structs.len();
                        let mut sd = StructDef::empty(e.name.clone(), size.max(1), align, false);
                        sd.spelled_name = true;
                        sd.cast_named = true;
                        me.type_to_struct_id.insert(tid, sid);
                        me.structs.push(sd);
                    }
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

    fn field(&self, types: &TypeTable, name: String, offset: usize, ty: TypeId) -> StructField {
        let mut sf = StructField::plain(name, offset, 0);
        self.object_type(types, ty).apply_to_field(&mut sf);
        sf
    }

    fn build_struct_fields(&self, types: &TypeTable, tid: TypeId) -> Vec<StructField> {
        match types.get(tid) {
            TypeKind::Struct(s) => s
                .fields
                .iter()
                .map(|f| self.field(types, f.name.clone(), f.offset as usize, f.ty))
                .collect(),
            TypeKind::Union(u) => u
                .fields
                .iter()
                .map(|f| self.field(types, f.name.clone(), 0, f.ty))
                .collect(),
            TypeKind::Tuple(t) => t
                .elems
                .iter()
                .zip(t.offsets.iter())
                .enumerate()
                .map(|(i, (&et, &off))| self.field(types, format!("_{i}"), off as usize, et))
                .collect(),
            TypeKind::Ref { .. } | TypeKind::Ptr { .. } if types.is_fat_ptr(tid) => {
                let elem = types.fat_ptr_elem(tid).unwrap_or(TY_U8);
                let mut ptr_field = StructField::plain(String::from("ptr"), 0, 0);
                ObjectType::pointer_to(&RustShapes { dwarf: self, types }, elem)
                    .apply_to_field(&mut ptr_field);
                let len_field = StructField::plain(
                    String::from("len"),
                    8,
                    (Ty::LongLong as i64) | UNSIGNED_BIT,
                );
                alloc::vec![ptr_field, len_field]
            }
            TypeKind::Int(IntKind::I128 | IntKind::U128) => {
                let u64_tag = (Ty::LongLong as i64) | UNSIGNED_BIT;
                alloc::vec![
                    StructField::plain(String::from("lo"), 0, u64_tag),
                    StructField::plain(String::from("hi"), 8, u64_tag),
                ]
            }
            TypeKind::Enum(e) if e.has_payload => {
                if let Some(niche) = e.niche
                    && let Some(fi) = e.variants[niche.some_idx]
                        .fields
                        .iter()
                        .find(|f| !types.is_zero_sized(f.ty))
                {
                    alloc::vec![self.field(types, String::from("payload"), 0, fi.ty)]
                } else if e.tag_ty == TY_UNIT {
                    if let Some(fi) = e
                        .variants
                        .first()
                        .and_then(|v| v.fields.iter().find(|f| !types.is_zero_sized(f.ty)))
                    {
                        alloc::vec![self.field(
                            types,
                            String::from("payload"),
                            fi.offset as usize,
                            fi.ty,
                        )]
                    } else {
                        Vec::new()
                    }
                } else {
                    alloc::vec![self.field(types, String::from("tag"), 0, e.tag_ty)]
                }
            }
            _ => Vec::new(),
        }
    }

    pub(crate) fn object_type(&self, types: &TypeTable, tid: TypeId) -> ObjectType {
        ObjectType::of(&RustShapes { dwarf: self, types }, tid)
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
        for (idx, loc) in f.locals.iter().enumerate() {
            if loc.name.starts_with("__") || types.is_zero_sized(loc.ty) {
                continue;
            }
            let slot = local_slots[idx];
            if slot == 0 {
                continue;
            }
            let ot = self.object_type(types, loc.ty);
            let mut v = ot.variable(ent_pc, &loc.name, slot, loc.is_param);
            v.decl_file = file_idx;
            if let Some(lm) = line_map {
                v.decl_line = lm.line_col(loc.span.start).line;
            }
            out.push(v);
        }
    }
}

struct RustShapes<'a> {
    dwarf: &'a DwarfBuilder,
    types: &'a TypeTable,
}

impl TypeShapes for RustShapes<'_> {
    type Id = TypeId;

    fn shape(&self, id: TypeId) -> Shape<TypeId> {
        match self.types.get(id) {
            TypeKind::Unit | TypeKind::Never => Shape::Leaf(VOID_TAG),
            TypeKind::Bool => Shape::Leaf(int_tag(1, false)),
            TypeKind::Char => Shape::Leaf(int_tag(4, false)),
            TypeKind::Int(IntKind::I128 | IntKind::U128) => self
                .dwarf
                .type_to_struct_id
                .get(&id)
                .map_or(Shape::Leaf(int_tag(8, false)), |&sid| {
                    Shape::Leaf(struct_ty_for(sid))
                }),
            TypeKind::Int(k) => Shape::Leaf(int_tag(k.bytes(), k.signed())),
            TypeKind::Float(FloatKind::F32) => Shape::Leaf(Ty::Float as i64),
            TypeKind::Float(FloatKind::F64) => Shape::Leaf(Ty::Double as i64),
            TypeKind::Array { elem, len } => Shape::Array(*elem, Some(*len)),
            TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => {
                if self.types.is_fat_ptr(id) {
                    self.dwarf
                        .type_to_struct_id
                        .get(&id)
                        .map_or(Shape::Leaf(int_tag(8, false)), |&sid| {
                            Shape::Leaf(struct_ty_for(sid))
                        })
                } else {
                    Shape::Pointer(*inner)
                }
            }
            TypeKind::Struct(_) | TypeKind::Union(_) | TypeKind::Tuple(_) => self
                .dwarf
                .type_to_struct_id
                .get(&id)
                .map_or(Shape::Leaf(VOID_TAG), |&sid| {
                    Shape::Leaf(struct_ty_for(sid))
                }),
            TypeKind::Enum(e) => {
                if !e.has_payload {
                    let under = scalar_tag(self.types, e.tag_ty);
                    self.dwarf
                        .type_to_enum_id
                        .get(&id)
                        .map_or(Shape::Leaf(under), |&sid| Shape::Leaf(enum_ty(under, sid)))
                } else {
                    self.dwarf
                        .type_to_struct_id
                        .get(&id)
                        .map_or(Shape::Leaf(VOID_TAG), |&sid| {
                            Shape::Leaf(struct_ty_for(sid))
                        })
                }
            }
            TypeKind::FnPtr(fp) => Shape::FunctionPointer(FnShape {
                ret: if self.types.is_zero_sized(fp.ret) {
                    None
                } else {
                    Some(fp.ret)
                },
                params: fp.params.iter().map(|&p| (p, false)).collect(),
                variadic: fp.is_variadic,
            }),
            TypeKind::Str | TypeKind::Slice(_) | TypeKind::DynTrait(_) => {
                Shape::Leaf(int_tag(1, false))
            }
        }
    }
}

fn scalar_tag(types: &TypeTable, tid: TypeId) -> i64 {
    match types.get(tid) {
        TypeKind::Int(k) => int_tag(k.bytes(), k.signed()),
        _ => Ty::Int as i64,
    }
}
