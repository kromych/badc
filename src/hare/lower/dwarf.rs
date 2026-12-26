//! The debug description of a Hare unit: its aggregates as `StructDef`,
//! its enumerations and tagged-union tags as `EnumDef`, the names of its
//! aliases and primitives as typedefs, and its objects' types and locals.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::debug_info::{
    FnShape, ObjectType, Shape, TypeShapes, VOID_PTR, VOID_TAG, int_tag,
};
use crate::badc_codegen::program::VariableInfo;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{EnumDef, StructDef, StructField};
use crate::badc_codegen::types::{UNSIGNED_BIT, enum_ty, struct_ty_for};

use super::super::ast::{PrimType, Variadism};
use super::super::hir::{HirFunc, LocalId};
use super::super::types::{ArrayKind, SIZE_UNDEFINED, TyKind, TypeId, TypeStore};
use super::LocalStorage;

/// Nesting depth past which a structural type spelling is cut short.
const MAX_SPELLING_DEPTH: u32 = 4;

pub(crate) struct HareDwarfBuilder {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) enums: Vec<EnumDef>,
    type_to_struct_id: BTreeMap<TypeId, usize>,
    type_to_enum_id: BTreeMap<TypeId, usize>,
    tagged_tag_enums: BTreeMap<TypeId, usize>,
    /// The symbol of the typedef naming each type that is spelled by one.
    typedefs: BTreeMap<TypeId, u32>,
}

impl HareDwarfBuilder {
    pub(crate) fn from_types(types: &TypeStore) -> Self {
        let mut me = Self {
            structs: Vec::new(),
            enums: Vec::new(),
            type_to_struct_id: BTreeMap::new(),
            type_to_enum_id: BTreeMap::new(),
            tagged_tag_enums: BTreeMap::new(),
            typedefs: BTreeMap::new(),
        };
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            let entry = types.get(tid);
            let size = if entry.size == SIZE_UNDEFINED {
                0
            } else {
                entry.size as usize
            };
            let align = (entry.align as usize).clamp(1, 8);
            let aggregate = |me: &mut Self, size, is_union| {
                me.type_to_struct_id.insert(tid, me.structs.len());
                let mut sd = StructDef::empty(spell(types, tid, 0), size, align, is_union);
                sd.spelled_name = true;
                sd.is_anonymous = true;
                me.structs.push(sd);
            };
            match &entry.kind {
                TyKind::Prim(PrimType::Str) => {
                    aggregate(&mut me, size, false);
                    let sd = me.structs.last_mut().expect("pushed");
                    (sd.string_view, sd.is_anonymous) = (true, false);
                }
                TyKind::Slice(_) => aggregate(&mut me, size, false),
                TyKind::Struct { .. } | TyKind::Tuple(_) => aggregate(&mut me, size, false),
                TyKind::Union { .. } => aggregate(&mut me, size, true),
                TyKind::Tagged(members) => {
                    let tag_sid = me.structs.len();
                    let tag_underlying = (Ty::Int as i64) | UNSIGNED_BIT;
                    let mut tag = StructDef::enum_tag(String::from("tag"), tag_underlying);
                    tag.spelled_name = true;
                    me.structs.push(tag);
                    let constants = (members.iter())
                        .map(|&m| (spell(types, m, 0), i64::from(types.hash_of(m))))
                        .collect();
                    me.enums.push(EnumDef {
                        name: String::new(),
                        constants,
                        underlying_ty: tag_underlying,
                        tag_id: Some(tag_sid),
                    });
                    me.tagged_tag_enums.insert(tid, tag_sid);
                    aggregate(&mut me, size, false);
                    me.structs.last_mut().expect("pushed").tagged = true;
                }
                TyKind::Enum {
                    ident,
                    storage,
                    variants,
                    ..
                } => {
                    let underlying = scalar_tag(types, *storage);
                    let sid = me.structs.len();
                    let name = ident.unparse();
                    let mut sd = StructDef::enum_tag(name.clone(), underlying);
                    sd.spelled_name = true;
                    me.structs.push(sd);
                    me.type_to_enum_id.insert(tid, sid);
                    let constants = (variants.iter())
                        .map(|(n, &v)| (n.clone(), v as i64))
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
        // An alias of an aggregate is a description of its own, so that a
        // value is named by the alias its declaration wrote.
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            let TyKind::Alias { ident, .. } = &types.get(tid).kind else {
                continue;
            };
            let Some(&target) = me.type_to_struct_id.get(&types.dealias(tid)) else {
                continue;
            };
            let mut sd = me.structs[target].clone();
            (sd.name, sd.is_anonymous) = (ident.unparse(), false);
            me.type_to_struct_id.insert(tid, me.structs.len());
            me.structs.push(sd);
        }
        let reserved: Vec<(TypeId, usize)> =
            me.type_to_struct_id.iter().map(|(&t, &s)| (t, s)).collect();
        for (tid, sid) in reserved {
            let fields = me.build_struct_fields(types, types.dealias(tid));
            me.structs[sid].fields = fields;
        }
        me
    }

    /// The typedefs naming the unit's types a tag does not name: aliases of
    /// non-aggregate types, primitives C spells otherwise, and function
    /// pointer results whose signatures the return tag alone cannot carry.
    pub(crate) fn typedefs_to_declare(
        &self,
        types: &TypeStore,
    ) -> Vec<(TypeId, String, ObjectType)> {
        let mut out = Vec::new();
        let mut callbacks = BTreeSet::new();
        for idx in 0..types.len() {
            let tid = TypeId(idx as u32);
            let name = match &types.get(tid).kind {
                TyKind::Alias {
                    ident,
                    target: Some(_),
                    ..
                } if !self.type_to_struct_id.contains_key(&tid) => ident.unparse(),
                TyKind::Prim(p) if prim_spelled_by_typedef(*p) => String::from(p.as_str()),
                TyKind::Func(sig)
                    if matches!(types.get(sig.result).kind, TyKind::Pointer { .. }) =>
                {
                    if callbacks.insert(sig.result) {
                        let ty = self.object_type_without_typedef(types, sig.result);
                        if ty.fn_ptr_indirection > 0 {
                            out.push((sig.result, spell(types, sig.result, 0), ty));
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            let target = match types.get(tid).kind {
                TyKind::Alias {
                    target: Some(t), ..
                } => t,
                _ => tid,
            };
            let ty = self.object_type_without_typedef(types, target);
            out.push((tid, name, ty));
        }
        out
    }

    /// Record that the symbol at `sym` is the typedef naming `tid`.
    pub(crate) fn bind_typedef(&mut self, tid: TypeId, sym: u32) {
        self.typedefs.insert(tid, sym);
    }

    fn object_type_without_typedef(&self, types: &TypeStore, tid: TypeId) -> ObjectType {
        ObjectType::of(&Shapes { types, b: self }, tid)
    }

    /// The c5 description of an object of type `tid`, and the typedef its
    /// declaration spells, if any.
    pub(crate) fn object_type(&self, types: &TypeStore, tid: TypeId) -> (ObjectType, Option<u32>) {
        let ty = ObjectType::of(&Shapes { types, b: self }, tid);
        (ty, self.spelling_typedef(types, tid))
    }

    /// A function symbol has just one result tag. For a by-value array,
    /// use the shared array descriptor so the dimensions survive as well.
    pub(crate) fn return_type(&mut self, types: &TypeStore, tid: TypeId) -> (i64, Option<u32>) {
        if matches!(types.get(types.dealias(tid)).kind, TyKind::Array { .. }) {
            let mut array = StructDef::empty(
                spell(types, tid, 0),
                types.size_of(tid) as usize,
                types.align_of(tid).clamp(1, 8) as usize,
                false,
            );
            array.is_array = true;
            array.fields.push(self.field(types, String::new(), 0, tid));
            let tag = struct_ty_for(self.structs.len());
            self.structs.push(array);
            return (tag, None);
        }
        let (ty, typedef) = self.object_type(types, tid);
        (ty.tag, typedef)
    }

    /// The typedef naming the type below the array and pointer
    /// derivations of `tid`, which a declarator's base type spells.
    fn spelling_typedef(&self, types: &TypeStore, mut tid: TypeId) -> Option<u32> {
        for _ in 0..MAX_SPELLING_DEPTH * 16 {
            if let Some(&sym) = self.typedefs.get(&tid) {
                return Some(sym);
            }
            match &types.get(tid).kind {
                TyKind::Array { elem, .. } => tid = *elem,
                TyKind::Pointer { referent, .. } => tid = *referent,
                TyKind::Alias {
                    target: Some(t), ..
                } if !self.type_to_struct_id.contains_key(&tid) => tid = *t,
                _ => return None,
            }
        }
        None
    }

    fn field(&self, types: &TypeStore, name: String, offset: usize, ty: TypeId) -> StructField {
        let mut sf = StructField::plain(name, offset, 0);
        let (ot, typedef) = self.object_type(types, ty);
        ot.apply_to_field(&mut sf);
        sf.decl_spelling.typedef = typedef;
        sf.align = (types.align_of(ty) as u32).clamp(1, 8);
        sf
    }

    fn build_struct_fields(&self, types: &TypeStore, tid: TypeId) -> Vec<StructField> {
        let ptr_sz = types.ptr_size() as usize;
        let size_tag = int_tag(types.ptr_size(), false);
        let sized = |ty: TypeId| {
            let sz = types.size_of(ty);
            sz > 0 && sz != SIZE_UNDEFINED
        };
        match &types.get(tid).kind {
            TyKind::Prim(PrimType::Str) | TyKind::Slice(_) => {
                let data = match types.get(tid).kind {
                    TyKind::Slice(elem) => ObjectType::pointer_to(&Shapes { types, b: self }, elem),
                    _ => ObjectType::of(&Shapes { types, b: self }, TypeId::U8),
                };
                let mut data_field = StructField::plain(String::from("data"), 0, 0);
                data.apply_to_field(&mut data_field);
                if !matches!(types.get(tid).kind, TyKind::Slice(_)) {
                    data_field.ty += Ty::Ptr as i64;
                }
                alloc::vec![
                    data_field,
                    StructField::plain(String::from("length"), ptr_sz, size_tag),
                    StructField::plain(String::from("capacity"), 2 * ptr_sz, size_tag),
                ]
            }
            TyKind::Struct { fields, .. } | TyKind::Union { fields } => (fields.iter())
                .enumerate()
                .filter(|(_, f)| sized(f.ty))
                .map(|(i, f)| {
                    let name = f.name.clone().unwrap_or_else(|| format!("_{i}"));
                    self.field(types, name, f.offset as usize, f.ty)
                })
                .collect(),
            TyKind::Tuple(elems) => (elems.iter())
                .enumerate()
                .filter(|(_, e)| sized(e.ty))
                .map(|(i, e)| self.field(types, format!("{i}"), e.offset as usize, e.ty))
                .collect(),
            TyKind::Tagged(members) => {
                let tag_ty = match self.tagged_tag_enums.get(&tid) {
                    Some(&eid) => enum_ty((Ty::Int as i64) | UNSIGNED_BIT, eid),
                    None => (Ty::Int as i64) | UNSIGNED_BIT,
                };
                let mut tag_field = StructField::plain(String::from("tag"), 0, tag_ty);
                tag_field.align = 4;
                let mut out = alloc::vec![tag_field];
                for &m in members.iter().filter(|&&m| sized(m)) {
                    let offset = types.tagged_payload_offset(m) as usize;
                    out.push(self.field(types, spell(types, m, 0), offset, m));
                }
                out
            }
            _ => Vec::new(),
        }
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
        for (lv, storage) in hf.locals.iter().zip(locals) {
            let Some(scope) = lv.scope else {
                continue;
            };
            if lv.name.is_empty() || lv.name == "_" {
                continue;
            }
            let fp_slot = match *storage {
                LocalStorage::ZeroSized => continue,
                LocalStorage::Scalar { slot, .. } | LocalStorage::Aggregate { slot, .. } => slot,
            };
            let (ty, typedef) = self.object_type(types, lv.ty);
            let mut v = ty.variable(ent_pc, &lv.name, fp_slot, param_ids.contains(&lv.id));
            v.decl_spelling.typedef = typedef;
            v.decl_file = scope.file as u32;
            v.decl_line = scope.decl_line;
            v.scope_end_line = scope.end_line;
            out.push(v);
        }
    }
}

/// Whether C spells the tag of primitive `p` otherwise than Hare does, so
/// a typedef carries its name.
fn prim_spelled_by_typedef(p: PrimType) -> bool {
    !matches!(
        p,
        PrimType::Int
            | PrimType::Str
            | PrimType::Void
            | PrimType::Done
            | PrimType::Never
            | PrimType::Nomem
            | PrimType::Null
            | PrimType::Opaque
            | PrimType::Valist
    )
}

/// The Hare type store as the c5 tag scheme sees it.
struct Shapes<'a> {
    types: &'a TypeStore,
    b: &'a HareDwarfBuilder,
}

impl TypeShapes for Shapes<'_> {
    type Id = TypeId;

    fn shape(&self, tid: TypeId) -> Shape<TypeId> {
        let types = self.types;
        if let Some(&sid) = self.b.type_to_struct_id.get(&tid) {
            return Shape::Leaf(struct_ty_for(sid));
        }
        let base = types.dealias(tid);
        if let Some(&sid) = self.b.type_to_struct_id.get(&base) {
            return Shape::Leaf(struct_ty_for(sid));
        }
        if let Some(&eid) = self.b.type_to_enum_id.get(&base) {
            let storage = types.enum_storage(base);
            return Shape::Leaf(enum_ty(scalar_tag(types, storage), eid));
        }
        match &types.get(base).kind {
            TyKind::Pointer { referent, .. } => Shape::Pointer(*referent),
            TyKind::Array { elem, kind } => Shape::Array(
                *elem,
                match kind {
                    ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => Some(*n),
                    ArrayKind::Unbounded => None,
                },
            ),
            TyKind::Func(sig) => Shape::Function(FnShape {
                ret: (types.dealias(sig.result) != TypeId::VOID).then_some(sig.result),
                params: sig.params.iter().map(|p| (p.ty, false)).collect(),
                variadic: sig.variadism != Variadism::None,
            }),
            _ => Shape::Leaf(scalar_tag(types, base)),
        }
    }
}

fn scalar_tag(types: &TypeStore, tid: TypeId) -> i64 {
    match types.get(types.dealias(tid)).kind {
        TyKind::Prim(PrimType::Bool) => Ty::Bool as i64,
        TyKind::Prim(PrimType::I8) => int_tag(1, true),
        TyKind::Prim(PrimType::U8) => int_tag(1, false),
        TyKind::Prim(PrimType::I16) => int_tag(2, true),
        TyKind::Prim(PrimType::U16) => int_tag(2, false),
        TyKind::Prim(PrimType::I32 | PrimType::Int) => int_tag(4, true),
        TyKind::Prim(PrimType::U32 | PrimType::Uint | PrimType::Rune) => int_tag(4, false),
        TyKind::Prim(PrimType::I64) => int_tag(8, true),
        TyKind::Prim(PrimType::U64) => int_tag(8, false),
        TyKind::Prim(PrimType::Size | PrimType::Uintptr) => int_tag(types.ptr_size(), false),
        TyKind::Prim(PrimType::F32) => Ty::Float as i64,
        TyKind::Prim(PrimType::F64) => Ty::Double as i64,
        TyKind::Prim(PrimType::Null) => VOID_PTR,
        TyKind::Prim(
            PrimType::Void | PrimType::Done | PrimType::Nomem | PrimType::Never | PrimType::Opaque,
        ) => VOID_TAG,
        _ => Ty::LongLong as i64,
    }
}

/// The name of type `tid` as Hare spells it: an alias's or enumeration's
/// identifier, otherwise its structure.
fn spell(types: &TypeStore, tid: TypeId, depth: u32) -> String {
    let inner = |id| spell(types, id, depth + 1);
    let list = |ids: &mut dyn Iterator<Item = String>, sep: &str| -> String {
        ids.collect::<Vec<_>>().join(sep)
    };
    match &types.get(tid).kind {
        TyKind::Alias { ident, .. } | TyKind::Enum { ident, .. } => return ident.unparse(),
        TyKind::Prim(p) => return String::from(p.as_str()),
        _ if depth >= MAX_SPELLING_DEPTH => return String::from("..."),
        _ => {}
    }
    match &types.get(tid).kind {
        TyKind::Error(inner_ty) => format!("!{}", inner(*inner_ty)),
        TyKind::Pointer { nullable, referent } => {
            let nullable = if *nullable { "nullable " } else { "" };
            format!("{nullable}*{}", inner(*referent))
        }
        TyKind::Slice(elem) => format!("[]{}", inner(*elem)),
        TyKind::Array { elem, kind } => match kind {
            ArrayKind::Bounded(n) => format!("[{n}]{}", inner(*elem)),
            ArrayKind::Expandable(n) => format!("[{n}...]{}", inner(*elem)),
            ArrayKind::Unbounded => format!("[*]{}", inner(*elem)),
        },
        TyKind::Struct { fields, .. } | TyKind::Union { fields } => {
            let kw = match types.get(tid).kind {
                TyKind::Union { .. } => "union",
                _ => "struct",
            };
            let mut fields = fields.iter().map(|f| match &f.name {
                Some(n) => format!("{n}: {}", inner(f.ty)),
                None => inner(f.ty),
            });
            format!("{kw} {{ {} }}", list(&mut fields, ", "))
        }
        TyKind::Tuple(elems) => format!("({})", list(&mut elems.iter().map(|e| inner(e.ty)), ", ")),
        TyKind::Tagged(members) => {
            format!("({})", list(&mut members.iter().map(|&m| inner(m)), " | "))
        }
        TyKind::Func(sig) => {
            let mut params = sig.params.iter().map(|p| inner(p.ty));
            format!("fn({}) {}", list(&mut params, ", "), inner(sig.result))
        }
        _ => String::from("?"),
    }
}
