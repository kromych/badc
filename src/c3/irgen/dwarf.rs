//! DWARF type (`StructDef`, `EnumDef`, `TypedefLayout`) and local/parameter
//! (`VariableInfo`) metadata builder for C3 programs.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::compiler::types::{
    STRUCT_BASE, STRUCT_STRIDE, UNSIGNED_BIT, VOID_BIT, add_ptr_levels_clamped, enum_ty,
    pack_array_dims, pack_local_array,
};
use crate::c5::compiler::{EnumDef, StructDef, StructField};
use crate::c5::program::{TypedefLayout, VariableInfo};
use crate::c5::symbol::DeclSpelling;
use crate::c5::token::Ty;

use crate::c3::hir::TypedFn;
use crate::c3::types::{TypeId, TypeKind, TypeTable};

/// Registry translating C3 `TypeTable` entries into `c5` DWARF type/variable tables.
pub(crate) struct DwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    pub(crate) typedefs: Vec<TypedefLayout>,
    type_to_struct_id: BTreeMap<TypeId, usize>,
    type_to_enum_id: BTreeMap<TypeId, usize>,
}

impl DwarfBuilder {
    pub(crate) fn from_types(types: &TypeTable) -> Self {
        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            typedefs: Vec::new(),
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
        };
        // Pass 1: reserve struct ids for all aggregate types and emit enums.
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            match &types.get(tid).kind {
                TypeKind::Struct(s) => {
                    let sz = types.size_of(tid).max(1) as usize;
                    let al = types.align_of(tid).clamp(1, 8) as usize;
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let mut sd = StructDef::empty(s.name.clone(), sz, al, s.is_union);
                    sd.cast_named = true;
                    me.structs.push(sd);
                }
                TypeKind::Bitstruct(b) => {
                    let sz = types.size_of(tid).max(1) as usize;
                    let al = types.align_of(tid).clamp(1, 8) as usize;
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let mut sd = StructDef::empty(b.name.clone(), sz, al, false);
                    sd.cast_named = true;
                    me.structs.push(sd);
                }
                TypeKind::Slice(_) => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let name = if tid == TypeId::STRING {
                        String::from("String")
                    } else {
                        types.type_name(tid)
                    };
                    me.structs.push(StructDef::empty(name, 16, 8, false));
                }
                TypeKind::Any => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs
                        .push(StructDef::empty(String::from("any"), 16, 8, false));
                }
                TypeKind::Interface(il) => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let mut sd = StructDef::empty(il.name.clone(), 16, 8, false);
                    sd.cast_named = true;
                    me.structs.push(sd);
                }
                TypeKind::Optional(_) if types.is_aggregate(tid) => {
                    let sz = types.size_of(tid).max(8) as usize;
                    let al = types.align_of(tid).clamp(1, 8) as usize;
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs
                        .push(StructDef::empty(types.type_name(tid), sz, al, false));
                }
                TypeKind::Enum(el) => {
                    let constants = el
                        .variants
                        .iter()
                        .map(|v| (v.name.clone(), v.value as i64))
                        .collect();
                    let underlying = scalar_tag_for(types, el.backing);
                    let sid = me.structs.len();
                    me.structs
                        .push(StructDef::enum_tag(el.name.clone(), underlying));
                    me.type_to_enum_id.insert(tid, sid);
                    me.enums.push(EnumDef {
                        name: el.name.clone(),
                        constants,
                        underlying_ty: underlying,
                        tag_id: Some(sid),
                    });
                }
                _ => {}
            }
        }

        // Pass 2: populate member fields now that every struct id exists.
        let reserved: Vec<(TypeId, usize)> = me
            .type_to_struct_id
            .iter()
            .map(|(&tid, &sid)| (tid, sid))
            .collect();
        for (tid, sid) in reserved {
            let fields = me.build_struct_fields(types, tid);
            me.structs[sid].fields = fields;
        }

        // Pass 3: populate distinct typedefs.
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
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

    fn build_struct_fields(&self, types: &TypeTable, tid: TypeId) -> Vec<StructField> {
        match &types.get(tid).kind {
            TypeKind::Struct(s) => s
                .fields
                .iter()
                .map(|f| {
                    let (fty, arr_sz, inner_sz, dims) = self.field_type_info(types, f.ty);
                    let (bit_offset, bit_width, bit_unit_size) = if let Some(bf) = f.bitfield {
                        let bsz = types.size_of(bf.backing);
                        if bsz <= 8 && !bf.is_bigendian {
                            (bf.bit_lo, bf.bit_width, bsz as u8)
                        } else {
                            (0, 0, 0)
                        }
                    } else {
                        (0, 0, 0)
                    };
                    let mut sf = StructField::plain(f.name.clone(), f.offset as usize, fty);
                    sf.array_size = arr_sz;
                    sf.inner_array_size = inner_sz;
                    sf.array_dims = dims;
                    sf.bit_offset = bit_offset;
                    sf.bit_width = bit_width;
                    sf.bit_unit_size = bit_unit_size;
                    sf.align = types.align_of(f.ty).clamp(1, 8) as u32;
                    sf
                })
                .collect(),
            TypeKind::Bitstruct(b) => {
                let bsz = types.size_of(b.backing);
                if bsz <= 8 && !b.is_bigendian {
                    b.fields
                        .iter()
                        .map(|(fname, fty, lo, width)| {
                            let mut sf =
                                StructField::plain(fname.clone(), 0, self.type_tag(types, *fty));
                            sf.bit_offset = *lo;
                            sf.bit_width = *width;
                            sf.bit_unit_size = bsz.max(1) as u8;
                            sf.align = bsz.clamp(1, 8) as u32;
                            sf
                        })
                        .collect()
                } else {
                    let mut sf = StructField::plain(
                        String::from("bits"),
                        0,
                        (Ty::Char as i64) | UNSIGNED_BIT,
                    );
                    sf.array_size = bsz as i64;
                    sf.align = 1;
                    alloc::vec![sf]
                }
            }
            TypeKind::Slice(elem) => {
                let elem_ptr = self.ptr_tag(types, *elem, 1);
                alloc::vec![
                    StructField::plain(String::from("ptr"), 0, elem_ptr),
                    StructField::plain(
                        String::from("len"),
                        8,
                        (Ty::LongLong as i64) | UNSIGNED_BIT
                    ),
                ]
            }
            TypeKind::Any | TypeKind::Interface(_) => {
                let void_ptr = ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64;
                alloc::vec![
                    StructField::plain(String::from("ptr"), 0, void_ptr),
                    StructField::plain(
                        String::from("type"),
                        8,
                        (Ty::LongLong as i64) | UNSIGNED_BIT,
                    ),
                ]
            }
            TypeKind::Optional(inner) => {
                let mut out = Vec::new();
                if *inner != TypeId::VOID {
                    let (fty, arr_sz, inner_sz, dims) = self.field_type_info(types, *inner);
                    let mut sf = StructField::plain(String::from("value"), 0, fty);
                    sf.array_size = arr_sz;
                    sf.inner_array_size = inner_sz;
                    sf.array_dims = dims;
                    out.push(sf);
                }
                let foff = types.optional_fault_offset(tid) as usize;
                out.push(StructField::plain(
                    String::from("fault"),
                    foff,
                    (Ty::LongLong as i64) | UNSIGNED_BIT,
                ));
                out
            }
            _ => Vec::new(),
        }
    }

    pub(crate) fn type_tag(&self, types: &TypeTable, tid: TypeId) -> i64 {
        self.type_tag_rec(types, tid, 0)
    }

    fn type_tag_rec(&self, types: &TypeTable, tid: TypeId, rec: u32) -> i64 {
        if rec >= 32 {
            return (Ty::Char as i64) | VOID_BIT;
        }
        let base = types.unwrap_distinct(tid);
        if let Some(&sid) = self.type_to_struct_id.get(&base) {
            return STRUCT_BASE + (sid as i64) * STRUCT_STRIDE;
        }
        if let Some(&eid) = self.type_to_enum_id.get(&base) {
            return enum_ty(scalar_tag_for(types, base), eid);
        }
        match &types.get(base).kind {
            TypeKind::Ptr(inner) => self.ptr_tag_rec(types, *inner, 1, rec + 1),
            TypeKind::Array { elem, .. } | TypeKind::Vector { elem, .. } => {
                self.type_tag_rec(types, *elem, rec + 1)
            }
            TypeKind::FnPtr { .. } => ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64,
            _ => scalar_tag_for(types, base),
        }
    }

    fn ptr_tag(&self, types: &TypeTable, cur: TypeId, depth: i64) -> i64 {
        self.ptr_tag_rec(types, cur, depth, 0)
    }

    fn ptr_tag_rec(&self, types: &TypeTable, mut cur: TypeId, mut depth: i64, rec: u32) -> i64 {
        const VOID_PTR: i64 = ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64;
        if rec >= 32 {
            return VOID_PTR;
        }
        let mut steps = 0u32;
        while steps < 64 {
            cur = types.unwrap_distinct(cur);
            if let TypeKind::Ptr(next) = types.get(cur).kind {
                cur = next;
                depth += 1;
                steps += 1;
            } else {
                break;
            }
        }
        if steps >= 64 {
            return VOID_PTR;
        }
        let leaf = self.type_tag_rec(types, cur, rec + 1);
        add_ptr_levels_clamped(leaf, depth)
    }

    pub(crate) fn field_type_info(
        &self,
        types: &TypeTable,
        tid: TypeId,
    ) -> (i64, i64, i64, Vec<i64>) {
        let mut dims = Vec::new();
        let mut cur = types.unwrap_distinct(tid);
        let mut steps = 0u32;
        while steps < 64
            && let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
                types.get(cur).kind
        {
            steps += 1;
            dims.push(i64::try_from(len).unwrap_or(0));
            cur = types.unwrap_distinct(elem);
        }
        let elem_tag = self.type_tag(types, cur);
        let (total, inner, dims) = pack_array_dims(dims);
        (elem_tag, total, inner, dims)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_fn_variables(
        &self,
        types: &TypeTable,
        f: &TypedFn,
        ent_pc: usize,
        local_slots: &[i64],
        decl_file: u32,
        decl_line: u32,
        out: &mut Vec<VariableInfo>,
    ) {
        for (idx, loc) in f.locals.iter().enumerate() {
            if loc.name.starts_with("__") {
                continue;
            }
            let Some(&fp_slot) = local_slots.get(idx) else {
                continue;
            };
            let base = types.unwrap_distinct(loc.ty);
            let (type_tag, array_size, array_dims, fn_ptr_indirection, params, is_variadic) =
                match &types.get(base).kind {
                    TypeKind::FnPtr {
                        ret,
                        params: fp_params,
                        variadic,
                    } => {
                        let ptags = fp_params.iter().map(|&p| self.type_tag(types, p)).collect();
                        (
                            self.type_tag(types, *ret),
                            0,
                            Vec::new(),
                            1,
                            ptags,
                            *variadic,
                        )
                    }
                    TypeKind::Array { .. } | TypeKind::Vector { .. } => {
                        let (etag, total, _, dims) = self.field_type_info(types, base);
                        let (capped, dims) = pack_local_array(total, dims);
                        (etag, capped, dims, 0, Vec::new(), false)
                    }
                    _ => (
                        self.type_tag(types, loc.ty),
                        0,
                        Vec::new(),
                        0,
                        Vec::new(),
                        false,
                    ),
                };
            out.push(VariableInfo {
                function_bc_pc: ent_pc as u64,
                name: loc.name.clone(),
                type_tag,
                fp_slot,
                is_parameter: loc.is_param,
                decl_line,
                array_size,
                decl_file,
                fn_ptr_indirection,
                params,
                is_variadic,
                prototyped: true,
                array_dims,
                decl_spelling: DeclSpelling::default(),
                scope_end_line: 0,
                vla_slots: None,
            });
        }
    }
}

fn scalar_tag_for(types: &TypeTable, tid: TypeId) -> i64 {
    let ut = types.underlying_repr(tid);
    match types.get(ut).kind {
        TypeKind::Void => (Ty::Char as i64) | VOID_BIT,
        TypeKind::Bool => Ty::Bool as i64,
        TypeKind::Int { bits, signed } => {
            let base = match bits {
                8 => Ty::Char as i64,
                16 => Ty::Short as i64,
                32 => Ty::Int as i64,
                _ => Ty::LongLong as i64,
            };
            if signed { base } else { base | UNSIGNED_BIT }
        }
        TypeKind::Float { bits: 16, .. } => (Ty::Short as i64) | UNSIGNED_BIT,
        TypeKind::Float { bits: 32, .. } => Ty::Float as i64,
        TypeKind::Float { bits: 64, .. } => Ty::Double as i64,
        TypeKind::Fault | TypeKind::Typeid => (Ty::LongLong as i64) | UNSIGNED_BIT,
        TypeKind::Optional(_) => (Ty::LongLong as i64) | UNSIGNED_BIT,
        _ => Ty::LongLong as i64,
    }
}
