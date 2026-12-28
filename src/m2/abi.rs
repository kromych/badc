//! How a Modula-2 record, array, wide set, or complex number crosses a
//! call by value: by the target's C convention, as gm2 passes it, with
//! each type described as the C structure c5's classification takes.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::Target;
use crate::badc_codegen::aggregate::{
    AggArg, StructReturnAbi, aggregate_arg, struct_return_abi_conv,
};
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types::struct_ty_for;
use crate::badc_codegen::types::{StructDef, StructField};

use super::dwarf::M2DwarfBuilder;
use super::types::{M2TypeId, M2TypeKind, RecordField, TypeTable, VariantPart};

/// The C structures of a program's aggregate types: the debug description's
/// records and complex types, with each variant part a union of one
/// structure per arm, and a structure holding each array and wide set.
pub(crate) struct AbiTypes {
    structs: Vec<StructDef>,
    ids: BTreeMap<M2TypeId, usize>,
    target: Target,
}

impl AbiTypes {
    pub(crate) fn new(types: &TypeTable, dwarf: &M2DwarfBuilder, target: Target) -> Self {
        let mut me = Self {
            structs: dwarf.structs.clone(),
            ids: dwarf.struct_ids().collect(),
            target,
        };
        for tid in types.ids() {
            let t = types.get(tid);
            match &t.kind {
                M2TypeKind::Record { fields, variants } if !variants.is_empty() => {
                    let in_parts: BTreeSet<usize> =
                        variants.iter().flat_map(VariantPart::fields).collect();
                    let mut own: Vec<StructField> = (0..fields.len())
                        .filter(|i| !in_parts.contains(i))
                        .map(|i| dwarf.field(types, &fields[i], 0))
                        .collect();
                    for part in variants {
                        own.push(me.union_of(types, dwarf, fields, part, 0));
                    }
                    own.sort_by_key(|f| f.offset);
                    me.structs[me.ids[&tid]].fields = own;
                }
                M2TypeKind::Array { .. } | M2TypeKind::Set { words: 2.., .. } => {
                    let mut f = StructField::plain(String::new(), 0, 0);
                    dwarf.object_type(types, tid).apply_to_field(&mut f);
                    me.ids.insert(tid, me.structs.len());
                    me.push(t.size, t.align, false, alloc::vec![f]);
                }
                _ => {}
            }
        }
        me
    }

    fn push(&mut self, size: u64, align: u64, union: bool, fields: Vec<StructField>) -> usize {
        let align = (align as usize).clamp(1, 16);
        let mut sd = StructDef::empty(String::new(), size as usize, align, union);
        (sd.fields, sd.is_anonymous) = (fields, true);
        self.structs.push(sd);
        self.structs.len() - 1
    }

    /// The field of `part`, a union of one structure per arm, in the
    /// aggregate that starts at byte `base` of the record.
    fn union_of(
        &mut self,
        types: &TypeTable,
        dwarf: &M2DwarfBuilder,
        fields: &[RecordField],
        part: &VariantPart,
        base: u64,
    ) -> StructField {
        let mut arms = Vec::with_capacity(part.arms.len());
        for arm in &part.arms {
            let nested: BTreeSet<usize> = arm.parts.iter().flat_map(VariantPart::fields).collect();
            let mut own: Vec<StructField> = (arm.fields.iter())
                .filter(|i| !nested.contains(i))
                .map(|&i| dwarf.field(types, &fields[i], part.offset))
                .collect();
            for p in &arm.parts {
                own.push(self.union_of(types, dwarf, fields, p, part.offset));
            }
            own.sort_by_key(|f| f.offset);
            let sid = self.push(arm.size, arm.align, false, own);
            arms.push(self.member(sid, 0));
        }
        let uid = self.push(part.size, part.align, true, arms);
        self.member(uid, part.offset - base)
    }

    fn member(&self, sid: usize, offset: u64) -> StructField {
        let mut f = StructField::plain(String::new(), offset as usize, struct_ty_for(sid));
        f.align = self.structs[sid].align as u32;
        f
    }

    /// The C type of the aggregate type `tid`.
    pub(crate) fn c_type(&self, types: &TypeTable, tid: M2TypeId) -> Option<i64> {
        let base = types.base_type(types.resolve_opaque(tid));
        if types.wide_real(base) {
            return Some(crate::badc_codegen::types::long_double_ty());
        }
        self.ids.get(&base).map(|&sid| struct_ty_for(sid))
    }

    /// How an argument of the aggregate type `tid` is passed, in the
    /// variadic part of a call when `variadic`, where an array goes as its
    /// address, as a C array does.
    pub(crate) fn arg(&self, types: &TypeTable, tid: M2TypeId, variadic: bool) -> AggArg {
        let (target, conv) = (self.target, CallConv::Target);
        let base = types.base_type(types.resolve_opaque(tid));
        if variadic && matches!(types.get(base).kind, M2TypeKind::Array { .. }) {
            return AggArg::Address;
        }
        let Some(ty) = self.c_type(types, tid) else {
            return AggArg::Address;
        };
        aggregate_arg(&self.structs, target, conv, ty, variadic)
    }

    /// How a procedure returns a value of type `tid`.
    pub(crate) fn ret(&self, types: &TypeTable, tid: M2TypeId) -> StructReturnAbi {
        // The System V COMPLEX_X87 result is not a pair of record fields.
        if types.complex_width(tid) == Some(super::types::RealWidth::F80) {
            use crate::badc_codegen::abi_classify::{FlatField, ScalarKind};
            return StructReturnAbi::Regs(crate::badc_codegen::ir::AggDesc {
                size: 32,
                align: 16,
                member_align: 16,
                fields: alloc::vec![FlatField {
                    offset: 0,
                    size: 32,
                    kind: ScalarKind::ComplexF80,
                    align: 16,
                    no_class: false
                }],
                homogeneous: None,
                kind: crate::badc_codegen::ir::AggKind::Composite,
            });
        }
        match self.c_type(types, tid) {
            Some(ty) => struct_return_abi_conv(&self.structs, self.target, CallConv::Target, ty),
            None => StructReturnAbi::NotStruct,
        }
    }
}
