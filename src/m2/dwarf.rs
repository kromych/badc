//! The debug description of a Modula-2 program: its record and enumeration
//! types as `StructDef` / `EnumDef`, and its objects' types and variables.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::debug_info::{
    FnShape, ObjectType, Shape, TypeShapes, VOID_PTR, VOID_TAG, int_tag,
};
use crate::badc_codegen::program::VariableInfo;
use crate::badc_codegen::symbol::{Symbol, SymbolClass};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{EnumDef, SetElement, SetInfo, StructDef, StructField};
use crate::badc_codegen::types::{UNSIGNED_BIT, enum_ty, struct_ty_for};

use super::hir::{TypedProc, TypedProgram};
use super::irgen::{LocalStorage, ParamStorage};
use super::types::{IntWidth, M2TypeId, M2TypeKind, RealWidth, RecordField, TypeTable};

/// Nesting depth past which a structural type spelling is cut short.
const MAX_SPELLING_DEPTH: u32 = 4;

pub(crate) struct M2DwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    type_to_struct_id: BTreeMap<M2TypeId, usize>,
    type_to_enum_id: BTreeMap<M2TypeId, usize>,
    results: BTreeMap<M2TypeId, (i64, Option<u32>)>,
    pending_sets: Vec<M2TypeId>,
}

/// A procedure's storage of a parameter or local: its frame slot and the
/// byte offset of the object from the slot's address.
pub(crate) struct VarSlot {
    pub slot: i64,
    pub offset: u32,
}

/// The type table includes the temporary denoters copied into named types.
/// Only publish enumerators reachable from actual objects or signatures,
/// following recursive records and pointers at most once per type.
fn referenced_types(program: &TypedProgram) -> BTreeSet<M2TypeId> {
    let mut pending: Vec<_> = program.globals.iter().map(|g| g.ty).collect();
    for proc in &program.procs {
        pending.extend(proc.return_type);
        pending.extend(proc.params.iter().map(|p| p.ty));
        pending.extend(proc.locals.iter().map(|l| l.ty));
    }
    let mut seen = BTreeSet::new();
    while let Some(ty) = pending.pop() {
        let ty = program.types.base_type(ty);
        if !seen.insert(ty) {
            continue;
        }
        match &program.types.get(ty).kind {
            M2TypeKind::Pointer { target } => pending.push(*target),
            M2TypeKind::Set { base, .. } => pending.push(*base),
            M2TypeKind::Array { elem, .. } | M2TypeKind::OpenArray { elem, .. } => {
                pending.push(*elem);
            }
            M2TypeKind::Record { fields, .. } => pending.extend(fields.iter().map(|f| f.ty)),
            M2TypeKind::Procedure(sig) => {
                pending.extend(sig.return_type);
                pending.extend(sig.params.iter().map(|p| p.ty));
            }
            _ => {}
        }
    }
    seen
}

impl M2DwarfBuilder {
    pub(crate) fn from_program(program: &TypedProgram) -> Self {
        let types = &program.types;
        let referenced = referenced_types(program);
        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
            results: BTreeMap::new(),
            pending_sets: Vec::new(),
        };
        for tid in types.ids() {
            let t = types.get(tid);
            match &t.kind {
                M2TypeKind::Record { .. } => {
                    me.type_to_struct_id.insert(tid, me.structs.len());
                    let mut sd = StructDef::empty(
                        spell(types, tid, 0),
                        t.size as usize,
                        (t.align as usize).clamp(1, 16),
                        false,
                    );
                    (sd.spelled_name, sd.is_anonymous) = (true, types.name_of(tid).is_none());
                    me.structs.push(sd);
                }
                M2TypeKind::Complex(w) => {
                    me.type_to_struct_id.insert(tid, me.structs.len());
                    let (sz, al) = (2 * w.bytes() as usize, w.bytes() as usize);
                    let mut sd = StructDef::empty(spell(types, tid, 0), sz, al, false);
                    sd.spelled_name = true;
                    me.structs.push(sd);
                }
                M2TypeKind::Set { .. } if referenced.contains(&tid) => me.pending_sets.push(tid),
                M2TypeKind::Enum { variants, width } => {
                    let underlying = int_tag(width.bytes(), false);
                    let sid = me.structs.len();
                    let name = spell(types, tid, 0);
                    let mut sd = StructDef::enum_tag(name.clone(), underlying);
                    sd.spelled_name = true;
                    me.structs.push(sd);
                    me.type_to_enum_id.insert(tid, sid);
                    if !referenced.contains(&tid) {
                        continue;
                    }
                    let constants = (variants.iter().enumerate())
                        .map(|(i, n)| (n.clone(), i as i64))
                        .collect();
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
        let reserved: Vec<(M2TypeId, usize)> =
            me.type_to_struct_id.iter().map(|(&t, &s)| (t, s)).collect();
        for (tid, sid) in reserved {
            let fields = me.build_struct_fields(types, tid);
            me.structs[sid].fields = fields;
        }
        me
    }

    /// Add a distinct tag for each set after ABI classification has taken
    /// the integer or word-array representation it needs. A tag follows
    /// the set through arrays, records, and pointer dereferences.
    pub(crate) fn describe_sets(&mut self, types: &TypeTable) {
        if self.pending_sets.is_empty() {
            return;
        }
        for tid in core::mem::take(&mut self.pending_sets) {
            let t = types.get(tid);
            let M2TypeKind::Set {
                base, low, high, ..
            } = t.kind
            else {
                unreachable!()
            };
            let elem = types.base_type(base);
            let element = match types.get(elem).kind {
                M2TypeKind::Enum { .. } => SetElement::Enum(self.type_to_enum_id[&elem]),
                M2TypeKind::Boolean => SetElement::Boolean,
                M2TypeKind::Char => SetElement::Char,
                _ => SetElement::Integer,
            };
            let mut sd = StructDef::empty(
                spell(types, tid, 0),
                t.size as usize,
                t.align as usize,
                false,
            );
            sd.spelled_name = true;
            sd.debug_set = Some(Box::new(SetInfo {
                low,
                count: (high - low + 1) as usize,
                element,
            }));
            let mut bits = StructField::plain(String::from("bits"), 0, 0);
            self.object_type(types, tid).apply_to_field(&mut bits);
            sd.is_array = bits.array_size > 0;
            sd.fields.push(bits);
            self.type_to_struct_id.insert(tid, self.structs.len());
            self.structs.push(sd);
        }
        for (&tid, &sid) in &self.type_to_struct_id {
            if matches!(types.get(tid).kind, M2TypeKind::Record { .. }) {
                self.structs[sid].fields = self.build_struct_fields(types, tid);
            }
        }
    }

    /// The record and complex types with their structures' indices.
    pub(crate) fn struct_ids(&self) -> impl Iterator<Item = (M2TypeId, usize)> + '_ {
        self.type_to_struct_id.iter().map(|(&t, &s)| (t, s))
    }

    /// Record field `f` as a member of a structure starting at byte `base`.
    pub(crate) fn field(&self, types: &TypeTable, f: &RecordField, base: u64) -> StructField {
        let mut sf = StructField::plain(f.name.clone(), (f.offset - base) as usize, 0);
        self.object_type(types, f.ty).apply_to_field(&mut sf);
        sf.align = (types.get(types.resolve_opaque(f.ty)).align as u32).clamp(1, 16);
        if let Some(field) = f.packed {
            sf.bit_offset = u32::from(field.lsb);
            sf.bit_width = u32::from(field.width);
            sf.bit_unit_size = field.bytes();
            sf.align = 1;
        }
        sf
    }

    fn build_struct_fields(&self, types: &TypeTable, tid: M2TypeId) -> Vec<StructField> {
        match &types.get(tid).kind {
            M2TypeKind::Record { fields, .. } => {
                fields.iter().map(|f| self.field(types, f, 0)).collect()
            }
            M2TypeKind::Complex(w) => {
                let (fty, half) = match w {
                    RealWidth::F32 => (Ty::Float as i64, 4usize),
                    RealWidth::F64 => (Ty::Double as i64, 8usize),
                    RealWidth::F80 | RealWidth::F128 => {
                        (crate::badc_codegen::types::long_double_ty(), 16)
                    }
                };
                let mut re = StructField::plain(String::from("re"), 0, fty);
                let mut im = StructField::plain(String::from("im"), half, fty);
                (re.align, im.align) = (half as u32, half as u32);
                alloc::vec![re, im]
            }
            _ => Vec::new(),
        }
    }

    /// The c5 description of an object of type `tid`.
    pub(crate) fn object_type(&self, types: &TypeTable, tid: M2TypeId) -> ObjectType {
        ObjectType::of(&Shapes { types, b: self }, tid)
    }

    fn pointer_to(&self, types: &TypeTable, tid: M2TypeId) -> ObjectType {
        ObjectType::pointer_to(&Shapes { types, b: self }, tid)
    }

    /// A procedure symbol describes the source result, even when the ABI
    /// passes a hidden result address. Arrays and procedure values need a
    /// descriptor to carry the dimensions or signature beyond that one tag.
    pub(crate) fn result_type(
        &mut self,
        types: &TypeTable,
        result: Option<M2TypeId>,
        symbols: &mut Vec<Symbol>,
    ) -> (i64, Option<u32>) {
        let Some(tid) = result else {
            return (VOID_TAG, None);
        };
        if let Some(&result) = self.results.get(&tid) {
            return result;
        }
        let ty = self.object_type(types, tid);
        let result = if ty.array_size != 0 {
            let t = types.get(types.resolve_opaque(tid));
            let mut array = StructDef::empty(
                spell(types, tid, 0),
                t.size as usize,
                (t.align as usize).clamp(1, 16),
                false,
            );
            array.is_array = true;
            let mut field = StructField::plain(String::new(), 0, ty.tag);
            ty.apply_to_field(&mut field);
            array.fields.push(field);
            let tag = struct_ty_for(self.structs.len());
            self.structs.push(array);
            (tag, None)
        } else if ty.fn_ptr_indirection > 0 {
            let mut alias = Symbol::named(spell(types, tid, 0));
            alias.class = SymbolClass::Typedef as i64;
            ty.apply_to_symbol(&mut alias);
            let index = symbols.len() as u32;
            symbols.push(alias);
            (ty.tag, Some(index))
        } else {
            (ty.tag, None)
        };
        self.results.insert(tid, result);
        result
    }

    /// Record the parameters and locals of `proc`, whose storage
    /// `param_slots` and `local_slots` give; a captured one lives in the
    /// capture frame at `capture_frame_slot`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_proc_variables(
        &self,
        types: &TypeTable,
        proc: &TypedProc,
        ent_pc: usize,
        files: &BTreeMap<u32, u32>,
        capture_frame_slot: Option<i64>,
        param_slots: &[ParamStorage],
        local_slots: &[LocalStorage],
        out: &mut Vec<VariableInfo>,
    ) {
        let captured = |off: u64| {
            Some(VarSlot {
                slot: capture_frame_slot?,
                offset: u32::try_from(off).ok()?,
            })
        };
        // An identifier starts with a letter, so a `__` name is the
        // compiler's own temporary.
        let source_name = |name: &str| !name.is_empty() && !name.starts_with("__");
        for (pv, storage) in proc.params.iter().zip(param_slots) {
            if !source_name(&pv.name) {
                continue;
            }
            let at = match storage {
                ParamStorage::Scalar(s) | ParamStorage::Aggregate(s) => VarSlot {
                    slot: *s,
                    offset: 0,
                },
                ParamStorage::OpenArray { ptr_slot, .. } => VarSlot {
                    slot: *ptr_slot,
                    offset: 0,
                },
                ParamStorage::Captured(off) => match captured(*off) {
                    Some(at) => at,
                    None => continue,
                },
            };
            let ty = match types.get(types.resolve_opaque(pv.ty)).kind {
                M2TypeKind::OpenArray { elem, .. } => self.pointer_to(types, elem),
                _ if pv.is_var => self.pointer_to(types, pv.ty),
                _ => self.object_type(types, pv.ty),
            };
            let file = files.get(&pv.span.unit).copied().unwrap_or(0);
            let mut v = variable(ty, ent_pc, &pv.name, at, true, file, pv.decl_line);
            if let M2TypeKind::OpenArray { dims, .. } = types.get(types.resolve_opaque(pv.ty)).kind
            {
                // Each dimension has its own HIGH. Captured bounds follow
                // the pointer in the shared capture frame instead of
                // occupying independent slots.
                let (first, rest) = match storage {
                    ParamStorage::OpenArray { high_slots, .. } => {
                        let Some((&first, rest)) = high_slots.split_first() else {
                            continue;
                        };
                        (first, rest.into())
                    }
                    ParamStorage::Captured(_) => (
                        v.fp_slot,
                        alloc::vec![v.fp_slot; dims.saturating_sub(1) as usize].into_boxed_slice(),
                    ),
                    _ => unreachable!(),
                };
                v.vla_slots = Some((v.fp_slot, first));
                v.vla_high = true;
                v.vla_extra_high_slots = rest;
            }
            out.push(v);
        }
        for (lv, storage) in proc.locals.iter().zip(local_slots) {
            if !source_name(&lv.name) {
                continue;
            }
            let at = match storage {
                LocalStorage::Scalar(s) | LocalStorage::Aggregate(s) => VarSlot {
                    slot: *s,
                    offset: 0,
                },
                LocalStorage::Captured(off) => match captured(*off) {
                    Some(at) => at,
                    None => continue,
                },
            };
            let ty = self.object_type(types, lv.ty);
            let file = files.get(&lv.span.unit).copied().unwrap_or(0);
            out.push(variable(
                ty,
                ent_pc,
                &lv.name,
                at,
                false,
                file,
                lv.decl_line,
            ));
        }
    }
}

fn variable(
    ty: ObjectType,
    ent_pc: usize,
    name: &str,
    at: VarSlot,
    is_parameter: bool,
    decl_file: u32,
    decl_line: u32,
) -> VariableInfo {
    let mut v = ty.variable(ent_pc, name, at.slot, is_parameter);
    v.slot_offset = at.offset;
    v.decl_file = decl_file;
    v.decl_line = decl_line;
    v
}

/// The Modula-2 type table as the c5 tag scheme sees it.
struct Shapes<'a> {
    types: &'a TypeTable,
    b: &'a M2DwarfBuilder,
}

impl TypeShapes for Shapes<'_> {
    type Id = M2TypeId;

    fn shape(&self, id: M2TypeId) -> Shape<M2TypeId> {
        let types = self.types;
        let actual = types.get(types.resolve_opaque(id));
        if let M2TypeKind::Subrange {
            packed: true, low, ..
        } = actual.kind
        {
            return Shape::Leaf(int_tag(actual.size, low < 0));
        }
        let base = types.base_type(id);
        if let Some(&sid) = self.b.type_to_struct_id.get(&base) {
            return Shape::Leaf(struct_ty_for(sid));
        }
        let t = types.get(base);
        if let (Some(&eid), M2TypeKind::Enum { width, .. }) =
            (self.b.type_to_enum_id.get(&base), &t.kind)
        {
            return Shape::Leaf(enum_ty(int_tag(width.bytes(), false), eid));
        }
        let u64_tag = (Ty::LongLong as i64) | UNSIGNED_BIT;
        Shape::Leaf(match &t.kind {
            M2TypeKind::Pointer { target } => return Shape::Pointer(*target),
            M2TypeKind::Array { elem, len, .. } => return Shape::Array(*elem, Some(*len)),
            M2TypeKind::OpenArray { elem, .. } => return Shape::Array(*elem, None),
            M2TypeKind::Set { words, .. } if *words > 1 => {
                return Shape::TagArray(u64_tag, u64::from(*words));
            }
            M2TypeKind::Procedure(sig) => {
                return Shape::FunctionPointer(FnShape {
                    ret: sig.return_type,
                    params: sig.params.iter().map(|p| (p.ty, p.is_var)).collect(),
                    variadic: false,
                });
            }
            M2TypeKind::Set { width, .. } => int_tag(width.bytes(), false),
            M2TypeKind::Boolean if t.size > 1 => int_tag(t.size, false),
            M2TypeKind::Boolean => Ty::Bool as i64,
            M2TypeKind::Char | M2TypeKind::Byte => int_tag(1, false),
            M2TypeKind::Int { width, signed } => int_tag(width.bytes(), *signed),
            M2TypeKind::Real(RealWidth::F32) => Ty::Float as i64,
            M2TypeKind::Real(RealWidth::F64) => Ty::Double as i64,
            M2TypeKind::Real(_) => crate::badc_codegen::types::long_double_ty(),
            M2TypeKind::Word => int_tag(t.size, false),
            M2TypeKind::Address | M2TypeKind::Nil | M2TypeKind::Opaque { .. } => VOID_PTR,
            M2TypeKind::Void => VOID_TAG,
            _ => Ty::LongLong as i64,
        })
    }
}

/// The name of type `tid`: the identifier its declaration gave it, a
/// standard identifier, or its structure spelled as a type denoter.
fn spell(types: &TypeTable, tid: M2TypeId, depth: u32) -> String {
    if let Some(name) = types.name_of(tid) {
        return String::from(name);
    }
    let base = types.resolve_opaque(tid);
    if let Some(name) = types.name_of(base) {
        return String::from(name);
    }
    if depth >= MAX_SPELLING_DEPTH {
        return String::from("...");
    }
    if let Some(name) = types.real_type_name(base) {
        return String::from(name);
    }
    let inner = |id| spell(types, id, depth + 1);
    let t = types.get(base);
    match &t.kind {
        M2TypeKind::Boolean => String::from("BOOLEAN"),
        M2TypeKind::Char => String::from("CHAR"),
        M2TypeKind::Int { width, signed } => String::from(match (width, signed) {
            (IntWidth::I32, true) => "INTEGER",
            (IntWidth::I64, true) => "LONGINT",
            (IntWidth::I32, false) => "CARDINAL",
            (IntWidth::I64, false) => "LONGCARD",
            (w, true) => return format!("INTEGER{}", w.bits()),
            (w, false) => return format!("CARDINAL{}", w.bits()),
        }),
        M2TypeKind::Address => String::from("ADDRESS"),
        M2TypeKind::Word if base == types.ty_word => String::from("WORD"),
        M2TypeKind::Word => format!("WORD{}", t.size * 8),
        M2TypeKind::Byte => String::from("BYTE"),
        M2TypeKind::Enum { variants, .. } => format!("({})", variants.join(", ")),
        M2TypeKind::Subrange { low, high, .. } => format!("[{low}..{high}]"),
        M2TypeKind::Array { low, len, elem, .. } => {
            let high = low.saturating_add(i128::from(*len)) - 1;
            format!("ARRAY [{low}..{high}] OF {}", inner(*elem))
        }
        M2TypeKind::OpenArray { elem, .. } => format!("ARRAY OF {}", inner(*elem)),
        M2TypeKind::Record { fields, .. } => {
            let fields: Vec<String> = (fields.iter())
                .map(|f| format!("{}: {}", f.name, inner(f.ty)))
                .collect();
            format!("RECORD {} END", fields.join("; "))
        }
        M2TypeKind::Set { base, .. } => format!("SET OF {}", inner(*base)),
        M2TypeKind::Pointer { target } => format!("POINTER TO {}", inner(*target)),
        M2TypeKind::Procedure(sig) => {
            let params: Vec<String> = (sig.params.iter())
                .map(|p| format!("{}{}", if p.is_var { "VAR " } else { "" }, inner(p.ty)))
                .collect();
            let ret = sig.return_type.map(|r| format!(": {}", inner(r)));
            format!(
                "PROCEDURE({}){}",
                params.join(", "),
                ret.unwrap_or_default()
            )
        }
        _ => String::from("?"),
    }
}
