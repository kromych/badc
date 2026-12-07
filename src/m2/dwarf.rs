//! DWARF type (`StructDef`, `EnumDef`) and local/parameter (`VariableInfo`)
//! metadata builder for Modula-2 programs.

use alloc::collections::BTreeMap;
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

use super::hir::TypedProc;
use super::irgen::{LocalStorage, ParamStorage};
use super::types::{IntWidth, M2TypeId, M2TypeKind, RealWidth, TypeTable};

pub(crate) struct M2DwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    type_to_struct_id: BTreeMap<M2TypeId, usize>,
    type_to_enum_id: BTreeMap<M2TypeId, usize>,
}

impl M2DwarfBuilder {
    pub(crate) fn from_types(types: &TypeTable) -> Self {
        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
        };
        for idx in 0..types.len() {
            let tid = M2TypeId(idx as u32);
            let t = types.get(tid);
            match &t.kind {
                M2TypeKind::Record { .. } => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    me.structs.push(StructDef::empty(
                        String::from("RECORD"),
                        (t.size as usize).max(1),
                        (t.align as usize).clamp(1, 8),
                        false,
                    ));
                }
                M2TypeKind::Complex(w) => {
                    let sid = me.structs.len();
                    me.type_to_struct_id.insert(tid, sid);
                    let (name, sz, al) = match w {
                        RealWidth::F32 => ("COMPLEX", 8, 4),
                        RealWidth::F64 => ("LONGCOMPLEX", 16, 8),
                    };
                    me.structs
                        .push(StructDef::empty(String::from(name), sz, al, false));
                }
                M2TypeKind::Enum { variants, width } => {
                    let underlying = int_width_tag(*width, false);
                    let sid = me.structs.len();
                    me.structs
                        .push(StructDef::enum_tag(String::from("ENUM"), underlying));
                    me.type_to_enum_id.insert(tid, sid);
                    let constants = variants
                        .iter()
                        .enumerate()
                        .map(|(i, n)| (n.clone(), i as i64))
                        .collect();
                    me.enums.push(EnumDef {
                        name: String::new(),
                        constants,
                        underlying_ty: underlying,
                        tag_id: Some(sid),
                    });
                }
                _ => {}
            }
        }

        let reserved: Vec<(M2TypeId, usize)> = me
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

    fn build_struct_fields(&self, types: &TypeTable, tid: M2TypeId) -> Vec<StructField> {
        match &types.get(tid).kind {
            M2TypeKind::Record { fields } => fields
                .iter()
                .map(|f| {
                    let (fty, arr_sz, inner_sz, dims, fn_ind) = self.field_type_info(types, f.ty);
                    let mut sf = StructField::plain(f.name.clone(), f.offset as usize, fty);
                    sf.array_size = arr_sz;
                    sf.inner_array_size = inner_sz;
                    sf.array_dims = dims;
                    sf.fn_ptr_indirection = fn_ind;
                    sf.align = (types.get(types.resolve_opaque(f.ty)).align as u32).clamp(1, 8);
                    sf
                })
                .collect(),
            M2TypeKind::Complex(w) => {
                let (fty, half, al) = match w {
                    RealWidth::F32 => (Ty::Float as i64, 4usize, 4u32),
                    RealWidth::F64 => (Ty::Double as i64, 8usize, 8u32),
                };
                let mut re = StructField::plain(String::from("re"), 0, fty);
                re.align = al;
                let mut im = StructField::plain(String::from("im"), half, fty);
                im.align = al;
                alloc::vec![re, im]
            }
            _ => Vec::new(),
        }
    }

    fn type_tag(&self, types: &TypeTable, tid: M2TypeId) -> i64 {
        self.type_tag_rec(types, tid, 0)
    }

    fn type_tag_rec(&self, types: &TypeTable, tid: M2TypeId, rec: u32) -> i64 {
        if rec >= 32 {
            return (Ty::Char as i64) | VOID_BIT;
        }
        let base = types.resolve_opaque(tid);
        if let Some(&sid) = self.type_to_struct_id.get(&base) {
            return STRUCT_BASE + (sid as i64) * STRUCT_STRIDE;
        }
        if let Some(&eid) = self.type_to_enum_id.get(&base) {
            let width = match types.get(base).kind {
                M2TypeKind::Enum { width, .. } => width,
                _ => IntWidth::I32,
            };
            return enum_ty(int_width_tag(width, false), eid);
        }
        let t = types.get(base);
        match &t.kind {
            M2TypeKind::Subrange { base: inner, .. } => self.type_tag_rec(types, *inner, rec + 1),
            M2TypeKind::Pointer { target } => self.ptr_tag_rec(types, *target, 1, rec + 1),
            M2TypeKind::Array { elem, .. } | M2TypeKind::OpenArray { elem, .. } => {
                self.type_tag_rec(types, *elem, rec + 1)
            }
            M2TypeKind::Address | M2TypeKind::Procedure(_) => {
                ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64
            }
            M2TypeKind::Boolean => match t.size {
                2 => (Ty::Short as i64) | UNSIGNED_BIT,
                4 => (Ty::Int as i64) | UNSIGNED_BIT,
                _ => Ty::Bool as i64,
            },
            M2TypeKind::Char => (Ty::Char as i64) | UNSIGNED_BIT,
            M2TypeKind::Int { width, signed } => int_width_tag(*width, *signed),
            M2TypeKind::Real(RealWidth::F32) => Ty::Float as i64,
            M2TypeKind::Real(RealWidth::F64) => Ty::Double as i64,
            M2TypeKind::Byte => (Ty::Char as i64) | UNSIGNED_BIT,
            M2TypeKind::Word => match t.size {
                4 => (Ty::Int as i64) | UNSIGNED_BIT,
                _ => (Ty::LongLong as i64) | UNSIGNED_BIT,
            },
            M2TypeKind::Set { width, words, .. } => {
                if *words <= 1 {
                    int_width_tag(*width, false)
                } else {
                    (Ty::LongLong as i64) | UNSIGNED_BIT
                }
            }
            M2TypeKind::Void => (Ty::Char as i64) | VOID_BIT,
            _ => Ty::LongLong as i64,
        }
    }

    fn ptr_tag(&self, types: &TypeTable, tid: M2TypeId, depth: i64) -> i64 {
        self.ptr_tag_rec(types, tid, depth, 0)
    }

    fn ptr_tag_rec(&self, types: &TypeTable, mut cur: M2TypeId, mut depth: i64, rec: u32) -> i64 {
        const VOID_PTR: i64 = ((Ty::Char as i64) | VOID_BIT) + Ty::Ptr as i64;
        if rec >= 32 {
            return VOID_PTR;
        }
        let mut steps = 0u32;
        while steps < 64 {
            cur = types.resolve_opaque(cur);
            if let M2TypeKind::Pointer { target } = types.get(cur).kind {
                cur = target;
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
        tid: M2TypeId,
    ) -> (i64, i64, i64, Vec<i64>, i64) {
        let mut dims = Vec::new();
        let mut cur = types.resolve_opaque(tid);
        let mut steps = 0u32;
        while steps < 64 {
            steps += 1;
            match types.get(cur).kind {
                M2TypeKind::Array { elem, len, .. } => {
                    dims.push(i64::try_from(len).unwrap_or(0));
                    cur = types.resolve_opaque(elem);
                }
                M2TypeKind::Set { words, .. } if words > 1 => {
                    dims.push(i64::from(words));
                    let elem_tag = (Ty::LongLong as i64) | UNSIGNED_BIT;
                    let (total, inner, dims) = pack_array_dims(dims);
                    return (elem_tag, total, inner, dims, 0);
                }
                _ => break,
            }
        }
        let fn_ind = if matches!(types.get(cur).kind, M2TypeKind::Procedure(_)) {
            1
        } else {
            0
        };
        let elem_tag = self.type_tag(types, cur);
        let (total, inner, dims) = pack_array_dims(dims);
        (elem_tag, total, inner, dims, fn_ind)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_proc_variables(
        &self,
        types: &TypeTable,
        proc: &TypedProc,
        ent_pc: usize,
        decl_file: u32,
        capture_frame_slot: Option<i64>,
        param_slots: &[ParamStorage],
        local_slots: &[LocalStorage],
        out: &mut Vec<VariableInfo>,
    ) {
        let push_var = |out: &mut Vec<VariableInfo>,
                        name: &str,
                        fp_slot: i64,
                        is_parameter: bool,
                        (type_tag, array_size, array_dims, fn_ptr_indirection): (
            i64,
            u32,
            Vec<i64>,
            i64,
        )| {
            out.push(VariableInfo {
                function_bc_pc: ent_pc as u64,
                name: String::from(name),
                type_tag,
                fp_slot,
                is_parameter,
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
        };

        for (pv, storage) in proc.params.iter().zip(param_slots) {
            if pv.name.is_empty() || pv.name.starts_with("__") {
                continue;
            }
            let fp_slot = match storage {
                ParamStorage::Scalar(s) | ParamStorage::Aggregate(s) => *s,
                ParamStorage::OpenArray { ptr_slot, .. } => *ptr_slot,
                ParamStorage::Captured(off) => {
                    let Some(slot) = captured_slot(capture_frame_slot, *off) else {
                        continue;
                    };
                    slot
                }
            };
            let resolved = types.resolve_opaque(pv.ty);
            let info = match types.get(resolved).kind {
                M2TypeKind::OpenArray { elem, .. } => {
                    (self.ptr_tag(types, elem, 1), 0, Vec::new(), 0)
                }
                _ if pv.is_var => (self.ptr_tag(types, pv.ty, 1), 0, Vec::new(), 0),
                _ => {
                    let (tag, total, _, dims, fn_ind) = self.field_type_info(types, pv.ty);
                    let (arr_sz, dims) = pack_local_array(total, dims);
                    (tag, arr_sz, dims, fn_ind)
                }
            };
            push_var(out, &pv.name, fp_slot, true, info);
        }

        for (lv, storage) in proc.locals.iter().zip(local_slots) {
            if lv.name.is_empty() || lv.name.starts_with("__") {
                continue;
            }
            let fp_slot = match storage {
                LocalStorage::Scalar(s) | LocalStorage::Aggregate(s) => *s,
                LocalStorage::Captured(off) => {
                    let Some(slot) = captured_slot(capture_frame_slot, *off) else {
                        continue;
                    };
                    slot
                }
            };
            let (tag, total, _, dims, fn_ind) = self.field_type_info(types, lv.ty);
            let (arr_sz, dims) = pack_local_array(total, dims);
            push_var(out, &lv.name, fp_slot, false, (tag, arr_sz, dims, fn_ind));
        }
    }
}

fn captured_slot(capture_frame_slot: Option<i64>, off: u64) -> Option<i64> {
    let cf = capture_frame_slot?;
    off.is_multiple_of(8).then_some(cf + (off / 8) as i64)
}

fn int_width_tag(width: IntWidth, signed: bool) -> i64 {
    let base = match width {
        IntWidth::I8 => Ty::Char as i64,
        IntWidth::I16 => Ty::Short as i64,
        IntWidth::I32 => Ty::Int as i64,
        IntWidth::I64 => Ty::LongLong as i64,
    };
    if signed { base } else { base | UNSIGNED_BIT }
}
