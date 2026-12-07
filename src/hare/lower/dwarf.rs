//! DWARF type (`StructDef`, `EnumDef`) and local/parameter (`VariableInfo`)
//! metadata builder for Hare programs.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::compiler::types::{
    STRUCT_BASE, STRUCT_STRIDE, UNSIGNED_BIT, VOID_BIT, add_ptr_levels_clamped, enum_ty,
    pack_array_dims, pack_local_array,
};
use crate::c5::compiler::{EnumDef, StructDef, StructField};
use crate::c5::program::VariableInfo;
use crate::c5::symbol::DeclSpelling;
use crate::c5::token::Ty;

use super::super::ast::PrimType;
use super::super::hir::{HirFunc, LocalId};
use super::super::types::{ArrayKind, SIZE_UNDEFINED, TyKind, TypeId, TypeStore};
use super::LocalStorage;

pub(crate) struct HareDwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    alias_names: BTreeMap<TypeId, String>,
    type_to_struct_id: BTreeMap<TypeId, usize>,
    type_to_enum_id: BTreeMap<TypeId, usize>,
    tagged_tag_enums: BTreeMap<TypeId, usize>,
}

impl HareDwarfBuilder {
    pub(crate) fn from_types(types: &TypeStore) -> Self {
        let mut alias_names: BTreeMap<TypeId, String> = BTreeMap::new();
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            if let TyKind::Alias {
                ident,
                target: Some(target),
                ..
            } = &types.get(tid).kind
            {
                let underlying = types.dealias(*target);
                alias_names
                    .entry(underlying)
                    .or_insert_with(|| ident.unparse());
            }
        }

        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            alias_names,
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
            tagged_tag_enums: BTreeMap::new(),
        };

        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            let entry = types.get(tid);
            let sz = if entry.size == SIZE_UNDEFINED {
                1
            } else {
                (entry.size as usize).max(1)
            };
            let al = (entry.align as usize).clamp(1, 8);
            match &entry.kind {
                TyKind::Prim(PrimType::Str) => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs
                        .push(StructDef::empty(String::from("str"), 24, 8, false));
                }
                TyKind::Slice(elem) => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let name = format!("[]{}", me.short_name(types, *elem, 0));
                    me.structs.push(StructDef::empty(name, 24, 8, false));
                }
                TyKind::Struct { .. } => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let name = me
                        .alias_names
                        .get(&tid)
                        .cloned()
                        .unwrap_or_else(|| String::from("struct"));
                    me.structs.push(StructDef::empty(name, sz, al, false));
                }
                TyKind::Union { .. } => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let name = me
                        .alias_names
                        .get(&tid)
                        .cloned()
                        .unwrap_or_else(|| String::from("union"));
                    me.structs.push(StructDef::empty(name, sz, al, true));
                }
                TyKind::Tuple(_) => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let name = me
                        .alias_names
                        .get(&tid)
                        .cloned()
                        .unwrap_or_else(|| String::from("tuple"));
                    me.structs.push(StructDef::empty(name, sz, al, false));
                }
                TyKind::Tagged(members) => {
                    let tag_sid = me.structs.len();
                    let tag_underlying = (Ty::Int as i64) | UNSIGNED_BIT;
                    me.structs
                        .push(StructDef::enum_tag(String::from("tag"), tag_underlying));
                    let constants = members
                        .iter()
                        .map(|&m| (me.short_name(types, m, 0), i64::from(types.hash_of(m))))
                        .collect();
                    me.enums.push(EnumDef {
                        name: String::new(),
                        constants,
                        underlying_ty: tag_underlying,
                        tag_id: Some(tag_sid),
                    });
                    me.tagged_tag_enums.insert(tid, tag_sid);

                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let name = me
                        .alias_names
                        .get(&tid)
                        .cloned()
                        .unwrap_or_else(|| String::from("tagged"));
                    me.structs.push(StructDef::empty(name, sz, al, false));
                }
                TyKind::Enum {
                    ident,
                    storage,
                    variants,
                    ..
                } => {
                    let underlying = scalar_tag_for(types, *storage);
                    let sid = me.structs.len();
                    let ename = ident.unparse();
                    me.structs
                        .push(StructDef::enum_tag(ename.clone(), underlying));
                    me.type_to_enum_id.insert(tid, sid);
                    let constants = variants
                        .iter()
                        .map(|(n, &v)| (n.clone(), v as i64))
                        .collect();
                    me.enums.push(EnumDef {
                        name: ename,
                        constants,
                        underlying_ty: underlying,
                        tag_id: Some(sid),
                    });
                }
                _ => {}
            }
        }

        let reserved: Vec<(TypeId, usize)> = me
            .type_to_struct_id
            .iter()
            .map(|(&tid, &sid)| (tid, sid))
            .collect();
        for (tid, sid) in reserved {
            let fields = me.build_struct_fields(types, tid);
            me.structs[sid].fields = fields;
        }
        me
    }

    fn short_name(&self, types: &TypeStore, tid: TypeId, rec: u32) -> String {
        if rec >= 8 {
            return String::from("...");
        }
        if let TyKind::Alias { ident, .. } = &types.get(tid).kind {
            return ident.unparse();
        }
        if let TyKind::Error(inner) = types.get(tid).kind {
            return format!("!{}", self.short_name(types, inner, rec + 1));
        }
        let base = types.dealias(tid);
        if let Some(name) = self.alias_names.get(&base) {
            return name.clone();
        }
        match &types.get(base).kind {
            TyKind::Prim(p) => String::from(p.as_str()),
            TyKind::Enum { ident, .. } => ident.unparse(),
            TyKind::Pointer { nullable, referent } => {
                let pfx = if *nullable { "nullable *" } else { "*" };
                format!("{pfx}{}", self.short_name(types, *referent, rec + 1))
            }
            TyKind::Slice(elem) => format!("[]{}", self.short_name(types, *elem, rec + 1)),
            TyKind::Array { elem, kind } => match kind {
                ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => {
                    format!("[{n}]{}", self.short_name(types, *elem, rec + 1))
                }
                ArrayKind::Unbounded => format!("[*]{}", self.short_name(types, *elem, rec + 1)),
            },
            TyKind::Struct { .. } => String::from("struct"),
            TyKind::Union { .. } => String::from("union"),
            TyKind::Tuple(_) => String::from("tuple"),
            TyKind::Tagged(_) => String::from("tagged"),
            TyKind::Func(_) => String::from("fn"),
            _ => String::from("val"),
        }
    }

    fn typed_field(
        &self,
        types: &TypeStore,
        name: String,
        offset: usize,
        ty: TypeId,
    ) -> StructField {
        let (fty, arr_sz, inner_sz, dims, fn_ind) = self.field_type_info(types, ty);
        let mut sf = StructField::plain(name, offset, fty);
        sf.array_size = arr_sz;
        sf.inner_array_size = inner_sz;
        sf.array_dims = dims;
        sf.fn_ptr_indirection = fn_ind;
        sf.align = (types.align_of(ty) as u32).clamp(1, 8);
        sf
    }

    fn build_struct_fields(&self, types: &TypeStore, tid: TypeId) -> Vec<StructField> {
        let u64_tag = (Ty::LongLong as i64) | UNSIGNED_BIT;
        match &types.get(tid).kind {
            TyKind::Prim(PrimType::Str) => {
                let u8_ptr = ((Ty::Char as i64) | UNSIGNED_BIT) + Ty::Ptr as i64;
                alloc::vec![
                    StructField::plain(String::from("data"), 0, u8_ptr),
                    StructField::plain(String::from("length"), 8, u64_tag),
                    StructField::plain(String::from("capacity"), 16, u64_tag),
                ]
            }
            TyKind::Slice(elem) => {
                let elem_ptr = self.ptr_tag(types, *elem, 1);
                alloc::vec![
                    StructField::plain(String::from("data"), 0, elem_ptr),
                    StructField::plain(String::from("length"), 8, u64_tag),
                    StructField::plain(String::from("capacity"), 16, u64_tag),
                ]
            }
            TyKind::Struct { fields, .. } | TyKind::Union { fields } => fields
                .iter()
                .enumerate()
                .filter(|(_, f)| {
                    let sz = types.size_of(f.ty);
                    sz > 0 && sz != SIZE_UNDEFINED
                })
                .map(|(i, f)| {
                    let fname = f.name.clone().unwrap_or_else(|| format!("_{i}"));
                    self.typed_field(types, fname, f.offset as usize, f.ty)
                })
                .collect(),
            TyKind::Tuple(elems) => elems
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    let sz = types.size_of(e.ty);
                    sz > 0 && sz != SIZE_UNDEFINED
                })
                .map(|(i, e)| self.typed_field(types, format!("{i}"), e.offset as usize, e.ty))
                .collect(),
            TyKind::Tagged(members) => {
                let tag_ty = match self.tagged_tag_enums.get(&tid) {
                    Some(&eid) => enum_ty((Ty::Int as i64) | UNSIGNED_BIT, eid),
                    None => (Ty::Int as i64) | UNSIGNED_BIT,
                };
                let mut tag_field = StructField::plain(String::from("tag"), 0, tag_ty);
                tag_field.align = 4;
                let mut out = alloc::vec![tag_field];
                for (i, &m) in members.iter().enumerate() {
                    let sz = types.size_of(m);
                    if sz == 0 || sz == SIZE_UNDEFINED {
                        continue;
                    }
                    let poff = types.tagged_payload_offset(m) as usize;
                    let label = self.short_name(types, m, 0);
                    let fname = if out.iter().any(|f| f.name == label) {
                        format!("{label}_{i}")
                    } else {
                        label
                    };
                    out.push(self.typed_field(types, fname, poff, m));
                }
                out
            }
            _ => Vec::new(),
        }
    }

    fn type_tag(&self, types: &TypeStore, tid: TypeId) -> i64 {
        self.type_tag_rec(types, tid, 0)
    }

    fn type_tag_rec(&self, types: &TypeStore, tid: TypeId, rec: u32) -> i64 {
        if rec >= 32 {
            return (Ty::Char as i64) | VOID_BIT;
        }
        let base = types.dealias(tid);
        if let Some(&sid) = self.type_to_struct_id.get(&base) {
            return STRUCT_BASE + (sid as i64) * STRUCT_STRIDE;
        }
        if let Some(&eid) = self.type_to_enum_id.get(&base) {
            let storage = types.enum_storage(base);
            return enum_ty(scalar_tag_for(types, storage), eid);
        }
        match &types.get(base).kind {
            TyKind::Pointer { referent, .. } => self.ptr_tag_rec(types, *referent, 1, rec + 1),
            TyKind::Array { elem, .. } => self.type_tag_rec(types, *elem, rec + 1),
            TyKind::Func(_) => ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64,
            _ => scalar_tag_for(types, base),
        }
    }

    fn ptr_tag(&self, types: &TypeStore, cur: TypeId, depth: i64) -> i64 {
        self.ptr_tag_rec(types, cur, depth, 0)
    }

    fn ptr_tag_rec(&self, types: &TypeStore, mut cur: TypeId, mut depth: i64, rec: u32) -> i64 {
        const VOID_PTR: i64 = ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64;
        if rec >= 32 {
            return VOID_PTR;
        }
        let mut steps = 0u32;
        while steps < 64 {
            cur = types.dealias(cur);
            if let TyKind::Pointer { referent, .. } = types.get(cur).kind {
                cur = referent;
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
        types: &TypeStore,
        tid: TypeId,
    ) -> (i64, i64, i64, Vec<i64>, i64) {
        let mut dims = Vec::new();
        let mut cur = types.dealias(tid);
        let mut steps = 0u32;
        while steps < 64 {
            steps += 1;
            match types.get(cur).kind {
                TyKind::Array {
                    elem,
                    kind: ArrayKind::Bounded(len) | ArrayKind::Expandable(len),
                } => {
                    dims.push(i64::try_from(len).unwrap_or(0));
                    cur = types.dealias(elem);
                }
                _ => break,
            }
        }
        let fn_ind = if matches!(types.get(cur).kind, TyKind::Func(_)) {
            1
        } else {
            0
        };
        let elem_tag = self.type_tag(types, cur);
        let (total, inner, dims) = pack_array_dims(dims);
        (elem_tag, total, inner, dims, fn_ind)
    }

    pub(crate) fn record_fn_variables(
        &self,
        types: &TypeStore,
        hf: &HirFunc,
        ent_pc: usize,
        locals: &[LocalStorage],
        out: &mut Vec<VariableInfo>,
    ) {
        let param_ids: BTreeSet<LocalId> = hf.params.iter().copied().collect();
        let decl_file = hf.body.loc.file as u32;
        for (lv, storage) in hf.locals.iter().zip(locals) {
            if lv.name.is_empty() || lv.name == "_" || lv.name.starts_with("__") {
                continue;
            }
            let fp_slot = match *storage {
                LocalStorage::ZeroSized => continue,
                LocalStorage::Scalar { slot, .. } | LocalStorage::Aggregate { slot, .. } => slot,
            };
            let (type_tag, total, _, dims, fn_ptr_indirection) = self.field_type_info(types, lv.ty);
            let (array_size, array_dims) = pack_local_array(total, dims);
            out.push(VariableInfo {
                function_bc_pc: ent_pc as u64,
                name: lv.name.clone(),
                type_tag,
                fp_slot,
                is_parameter: param_ids.contains(&lv.id),
                decl_line: 0,
                array_size,
                decl_file,
                fn_ptr_indirection,
                params: Vec::new(),
                is_variadic: false,
                prototyped: true,
                array_dims,
                decl_spelling: DeclSpelling::default(),
                scope_end_line: 0,
                vla_slots: None,
            });
        }
    }
}

fn scalar_tag_for(types: &TypeStore, tid: TypeId) -> i64 {
    let base = types.dealias(tid);
    match types.get(base).kind {
        TyKind::Prim(PrimType::Bool) => Ty::Bool as i64,
        TyKind::Prim(PrimType::I8) => Ty::Char as i64,
        TyKind::Prim(PrimType::U8) => (Ty::Char as i64) | UNSIGNED_BIT,
        TyKind::Prim(PrimType::I16) => Ty::Short as i64,
        TyKind::Prim(PrimType::U16) => (Ty::Short as i64) | UNSIGNED_BIT,
        TyKind::Prim(PrimType::I32 | PrimType::Int) => Ty::Int as i64,
        TyKind::Prim(PrimType::U32 | PrimType::Uint | PrimType::Rune) => {
            (Ty::Int as i64) | UNSIGNED_BIT
        }
        TyKind::Prim(PrimType::I64) => Ty::LongLong as i64,
        TyKind::Prim(PrimType::U64 | PrimType::Size | PrimType::Uintptr) => {
            (Ty::LongLong as i64) | UNSIGNED_BIT
        }
        TyKind::Prim(PrimType::F32) => Ty::Float as i64,
        TyKind::Prim(PrimType::F64) => Ty::Double as i64,
        TyKind::Prim(PrimType::Null) => ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64,
        TyKind::Prim(
            PrimType::Void | PrimType::Done | PrimType::Nomem | PrimType::Never | PrimType::Opaque,
        ) => (Ty::Char as i64) | VOID_BIT,
        _ => Ty::LongLong as i64,
    }
}
