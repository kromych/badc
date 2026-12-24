//! Fortran 90 type system, derived-type layout, and numeric promotion rules.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;

use super::arith;
use super::ast::IntentKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DerivedId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharLen {
    Const(usize),
    Assumed,
    Deferred,
    Dynamic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseType {
    Void,
    Integer(u8),
    Real(u8),
    Complex(u8),
    Logical(u8),
    Character(CharLen),
    Derived(DerivedId),
    Procedure,
    CPtr,
}

impl BaseType {
    pub const INT4: BaseType = BaseType::Integer(4);
    pub const INT8: BaseType = BaseType::Integer(8);
    pub const REAL4: BaseType = BaseType::Real(4);
    pub const REAL8: BaseType = BaseType::Real(8);
    pub const CMPLX4: BaseType = BaseType::Complex(4);
    pub const CMPLX8: BaseType = BaseType::Complex(8);
    pub const LOGICAL4: BaseType = BaseType::Logical(4);

    pub fn is_integer(self) -> bool {
        matches!(self, BaseType::Integer(_))
    }

    pub fn is_real(self) -> bool {
        matches!(self, BaseType::Real(_))
    }

    pub fn is_complex(self) -> bool {
        matches!(self, BaseType::Complex(_))
    }

    pub fn is_numeric(self) -> bool {
        matches!(
            self,
            BaseType::Integer(_) | BaseType::Real(_) | BaseType::Complex(_)
        )
    }

    pub fn is_logical(self) -> bool {
        matches!(self, BaseType::Logical(_))
    }

    pub fn is_character(self) -> bool {
        matches!(self, BaseType::Character(_))
    }

    pub fn is_derived(self) -> bool {
        matches!(self, BaseType::Derived(_))
    }

    pub fn kind_value(self) -> i64 {
        match self {
            BaseType::Integer(k)
            | BaseType::Real(k)
            | BaseType::Complex(k)
            | BaseType::Logical(k) => i64::from(k),
            BaseType::Character(_) => 1,
            _ => 4,
        }
    }

    /// Whether a scalar of this base type is passed directly by value in a single ABI register.
    pub fn is_direct_abi_scalar(self) -> bool {
        !self.is_complex() && !self.is_derived() && !self.is_character()
    }

    /// Fortran numeric promotion rule (ISO 1539 Table 7.2).
    pub fn promote_numeric(a: BaseType, b: BaseType) -> BaseType {
        match (a, b) {
            (BaseType::Integer(ka), BaseType::Integer(kb)) => BaseType::Integer(ka.max(kb)),
            (BaseType::Integer(_), BaseType::Real(kr))
            | (BaseType::Real(kr), BaseType::Integer(_)) => BaseType::Real(kr),
            (BaseType::Real(ka), BaseType::Real(kb)) => BaseType::Real(ka.max(kb)),
            (BaseType::Integer(_), BaseType::Complex(kc))
            | (BaseType::Complex(kc), BaseType::Integer(_)) => BaseType::Complex(kc),
            (BaseType::Real(kr), BaseType::Complex(kc))
            | (BaseType::Complex(kc), BaseType::Real(kr)) => BaseType::Complex(kr.max(kc)),
            (BaseType::Complex(ka), BaseType::Complex(kb)) => BaseType::Complex(ka.max(kb)),
            _ => a,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticDim {
    Const { lower: i64, upper: i64 },
    Dynamic { lower_const: Option<i64> },
    AssumedSize { lower_const: Option<i64> },
    Deferred { lower_const: Option<i64> },
}

impl StaticDim {
    pub fn const_extent(&self) -> Option<i64> {
        match self {
            StaticDim::Const { lower, upper } => {
                let ext = i128::from(*upper) - i128::from(*lower) + 1;
                Some(ext.clamp(0, i128::from(i64::MAX)) as i64)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayKind {
    Explicit,
    AssumedSize,
    AssumedShape,
    Deferred,
    AssumedRank,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrayType {
    pub kind: ArrayKind,
    pub dims: Vec<StaticDim>,
}

impl ArrayType {
    pub fn rank(&self) -> usize {
        self.dims.len()
    }

    pub fn const_len(&self) -> Option<usize> {
        if self.kind == ArrayKind::AssumedRank {
            return None;
        }
        let mut total: Option<i64> = Some(1);
        let mut has_zero = false;
        for d in &self.dims {
            let ext = d.const_extent()?;
            if ext == 0 {
                has_zero = true;
            } else {
                total = total.and_then(|t| t.checked_mul(ext));
            }
        }
        if has_zero {
            return Some(0);
        }
        usize::try_from(total?).ok()
    }

    pub fn uses_descriptor(&self) -> bool {
        matches!(
            self.kind,
            ArrayKind::AssumedShape | ArrayKind::Deferred | ArrayKind::AssumedRank
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FType {
    pub base: BaseType,
    pub array: Option<ArrayType>,
}

impl FType {
    pub fn scalar(base: BaseType) -> Self {
        Self { base, array: None }
    }

    pub fn rank(&self) -> usize {
        self.array.as_ref().map_or(0, ArrayType::rank)
    }

    pub fn is_array(&self) -> bool {
        self.array.is_some()
    }

    pub fn is_scalar(&self) -> bool {
        self.array.is_none()
    }

    pub fn uses_descriptor(&self) -> bool {
        self.array.as_ref().is_some_and(ArrayType::uses_descriptor)
    }

    pub fn is_assumed_size(&self) -> bool {
        self.array
            .as_ref()
            .is_some_and(|a| a.kind == ArrayKind::AssumedSize)
    }

    pub fn is_assumed_rank(&self) -> bool {
        self.array
            .as_ref()
            .is_some_and(|a| a.kind == ArrayKind::AssumedRank)
    }
}

/// Array descriptor layout: `{ base_ptr, elem_size, rank, [lower, extent, byte_stride] * rank }`.
pub const DESC_HEADER_BYTES: u64 = 24;
pub const DESC_DIM_BYTES: u64 = 24;
pub const DESC_OFF_BASE: i64 = 0;
pub const DESC_OFF_ELEM_SIZE: i64 = 8;
pub const DESC_OFF_RANK: i64 = 16;

pub const fn desc_size_bytes(rank: usize) -> u64 {
    DESC_HEADER_BYTES + (rank as u64) * DESC_DIM_BYTES
}

pub const fn desc_dim_lower_off(d: usize) -> i64 {
    (DESC_HEADER_BYTES as i64) + (d as i64) * (DESC_DIM_BYTES as i64)
}

pub const fn desc_dim_extent_off(d: usize) -> i64 {
    desc_dim_lower_off(d) + 8
}

pub const fn desc_dim_stride_off(d: usize) -> i64 {
    desc_dim_lower_off(d) + 16
}

#[derive(Debug, Clone)]
pub struct DerivedField {
    pub name: String,
    pub ty: FType,
    pub is_allocatable: bool,
    pub is_pointer: bool,
    pub offset: u64,
    pub size: u64,
    pub default_init: Option<ConstVal>,
}

#[derive(Debug, Clone)]
pub struct DerivedType {
    pub id: DerivedId,
    pub name: String,
    pub module: Option<String>,
    pub is_sequence: bool,
    pub bind_c: bool,
    pub fields: Vec<DerivedField>,
    pub size: u64,
    pub align: u64,
}

impl DerivedType {
    pub fn find_field(&self, name: &str) -> Option<(usize, &DerivedField)> {
        self.fields.iter().enumerate().find(|(_, f)| f.name == name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConstVal {
    Int(i64, u8),
    Real(f64, u8),
    Complex(f64, f64, u8),
    Logical(bool, u8),
    Char(Vec<u8>),
    Array {
        elem_base: BaseType,
        dims: Vec<(i64, i64)>,
        elems: Vec<ConstVal>,
    },
    Struct {
        id: DerivedId,
        fields: Vec<ConstVal>,
    },
    Null,
}

impl ConstVal {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            ConstVal::Int(v, _) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            ConstVal::Real(v, _) => Some(*v),
            ConstVal::Int(v, _) => Some(*v as f64),
            _ => None,
        }
    }

    /// The INTEGER or REAL value converted to REAL(`k`), rounded once.
    pub fn as_real(&self, k: u8) -> Option<f64> {
        match self {
            ConstVal::Real(v, _) => Some(arith::round_real_kind(*v, k)),
            ConstVal::Int(v, _) => Some(arith::real_of_int(*v, k)),
            _ => None,
        }
    }

    /// The INTEGER, REAL, or COMPLEX value converted to COMPLEX(`k`), rounded once.
    pub fn as_complex(&self, k: u8) -> Option<(f64, f64)> {
        match self {
            ConstVal::Complex(r, i, _) => {
                Some((arith::round_real_kind(*r, k), arith::round_real_kind(*i, k)))
            }
            _ => Some((self.as_real(k)?, 0.0)),
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            ConstVal::Logical(v, _) => Some(*v),
            _ => None,
        }
    }

    pub fn base_type(&self) -> BaseType {
        match self {
            ConstVal::Int(_, k) => BaseType::Integer(*k),
            ConstVal::Real(_, k) => BaseType::Real(*k),
            ConstVal::Complex(_, _, k) => BaseType::Complex(*k),
            ConstVal::Logical(_, k) => BaseType::Logical(*k),
            ConstVal::Char(b) => BaseType::Character(CharLen::Const(b.len())),
            ConstVal::Array { elem_base, .. } => *elem_base,
            ConstVal::Struct { id, .. } => BaseType::Derived(*id),
            ConstVal::Null => BaseType::CPtr,
        }
    }

    pub fn ftype(&self) -> FType {
        match self {
            ConstVal::Array {
                elem_base, dims, ..
            } => FType {
                base: *elem_base,
                array: Some(ArrayType {
                    kind: ArrayKind::Explicit,
                    dims: dims
                        .iter()
                        .map(|&(lower, upper)| StaticDim::Const { lower, upper })
                        .collect(),
                }),
            },
            other => FType::scalar(other.base_type()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypeTable {
    pub derived: Vec<DerivedType>,
    pub ptr_size: u64,
}

impl Default for TypeTable {
    fn default() -> Self {
        Self {
            derived: Vec::new(),
            ptr_size: 8,
        }
    }
}

impl TypeTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_target(target: Target) -> Self {
        Self {
            derived: Vec::new(),
            ptr_size: target.ptr_width_bytes() as u64,
        }
    }

    pub fn try_get_derived(&self, id: DerivedId) -> Option<&DerivedType> {
        self.derived.get(id.0 as usize)
    }

    pub fn get_derived(&self, id: DerivedId) -> &DerivedType {
        &self.derived[id.0 as usize]
    }

    pub fn get_derived_mut(&mut self, id: DerivedId) -> &mut DerivedType {
        &mut self.derived[id.0 as usize]
    }

    pub fn alloc_derived(
        &mut self,
        name: String,
        module: Option<String>,
        is_sequence: bool,
        bind_c: bool,
    ) -> DerivedId {
        let id = DerivedId(self.derived.len() as u32);
        self.derived.push(DerivedType {
            id,
            name,
            module,
            is_sequence,
            bind_c,
            fields: Vec::new(),
            size: 0,
            align: 1,
        });
        id
    }

    pub fn base_size_of(&self, base: BaseType) -> u64 {
        match base {
            BaseType::Void => 0,
            BaseType::Integer(k) | BaseType::Logical(k) => u64::from(k),
            BaseType::Real(k) => u64::from(k),
            BaseType::Complex(k) => u64::from(k) * 2,
            BaseType::Character(CharLen::Const(n)) => n as u64,
            BaseType::Character(_) => 0,
            BaseType::Derived(id) => self.try_get_derived(id).map_or(0, |d| d.size),
            BaseType::Procedure => 8,
            BaseType::CPtr => self.ptr_size,
        }
    }

    pub fn base_align_of(&self, base: BaseType) -> u64 {
        match base {
            BaseType::Void => 1,
            BaseType::Integer(k) | BaseType::Logical(k) => u64::from(k).max(1),
            BaseType::Real(k) => u64::from(k).max(1),
            BaseType::Complex(k) => u64::from(k).max(1),
            BaseType::Character(_) => 1,
            BaseType::Derived(id) => self.try_get_derived(id).map_or(1, |d| d.align.max(1)),
            BaseType::Procedure => 8,
            BaseType::CPtr => self.ptr_size,
        }
    }

    pub fn storage_size_of(&self, ty: &FType, is_pointer_or_alloc: bool) -> u64 {
        if let Some(arr) = &ty.array {
            if arr.uses_descriptor() || is_pointer_or_alloc {
                return desc_size_bytes(arr.rank());
            }
            let esz = self.base_size_of(ty.base);
            if let Some(n) = arr.const_len() {
                return esz.saturating_mul(n as u64);
            }
            // Constant-bound array whose extent product overflowed i64/usize.
            if arr
                .dims
                .iter()
                .all(|d| matches!(d, StaticDim::Const { .. }))
            {
                if esz == 0 {
                    return 0;
                }
                return u64::MAX;
            }
            return 8;
        }
        if is_pointer_or_alloc {
            if matches!(ty.base, BaseType::Character(CharLen::Deferred)) {
                return 16;
            }
            return 8;
        }
        self.base_size_of(ty.base)
    }

    pub fn storage_align_of(&self, ty: &FType, is_pointer_or_alloc: bool) -> u64 {
        if let Some(arr) = &ty.array
            && (arr.uses_descriptor() || is_pointer_or_alloc || arr.const_len().is_none())
        {
            return 8;
        }
        if is_pointer_or_alloc {
            return 8;
        }
        self.base_align_of(ty.base)
    }

    pub fn type_needs_zero_init(&self, ty: &FType) -> bool {
        if ty.uses_descriptor() {
            return true;
        }
        if let BaseType::Derived(did) = ty.base {
            return self.derived_needs_zero_init(did);
        }
        false
    }

    fn derived_needs_zero_init(&self, id: DerivedId) -> bool {
        let mut seen: BTreeSet<DerivedId> = BTreeSet::new();
        let mut stack: Vec<DerivedId> = alloc::vec![id];
        while let Some(cur) = stack.pop() {
            if !seen.insert(cur) {
                continue;
            }
            let Some(dt) = self.try_get_derived(cur) else {
                continue;
            };
            for f in &dt.fields {
                if f.is_allocatable || f.is_pointer || f.ty.uses_descriptor() {
                    return true;
                }
                if let BaseType::Derived(sub) = f.ty.base {
                    stack.push(sub);
                }
            }
        }
        false
    }

    pub fn type_has_allocatable(&self, ty: &FType) -> bool {
        if let BaseType::Derived(did) = ty.base {
            return self.derived_has_allocatable(did);
        }
        false
    }

    pub fn derived_types_compatible(&self, a: DerivedId, b: DerivedId) -> bool {
        derived_types_compatible_with(a, b, |id| self.try_get_derived(id))
    }

    pub fn derived_has_allocatable(&self, id: DerivedId) -> bool {
        let mut seen: BTreeSet<DerivedId> = BTreeSet::new();
        let mut stack: Vec<DerivedId> = alloc::vec![id];
        while let Some(cur) = stack.pop() {
            if !seen.insert(cur) {
                continue;
            }
            let Some(dt) = self.try_get_derived(cur) else {
                continue;
            };
            for f in &dt.fields {
                if f.is_allocatable {
                    return true;
                }
                if !f.is_pointer
                    && let BaseType::Derived(sub) = f.ty.base
                {
                    stack.push(sub);
                }
            }
        }
        false
    }

    pub fn layout_derived(&mut self, id: DerivedId) {
        let mut stack: Vec<(DerivedId, bool)> = alloc::vec![(id, false)];
        let mut visiting: BTreeSet<DerivedId> = BTreeSet::new();
        while let Some((cur, ready)) = stack.pop() {
            if ready {
                let field_layouts: Vec<(u64, u64)> = self
                    .get_derived(cur)
                    .fields
                    .iter()
                    .map(|f| {
                        let p = f.is_allocatable || f.is_pointer;
                        (
                            self.storage_size_of(&f.ty, p),
                            self.storage_align_of(&f.ty, p),
                        )
                    })
                    .collect();

                let dt = self.get_derived_mut(cur);
                let mut off = 0u64;
                let mut max_align = 1u64;
                for (f, (sz, al)) in dt.fields.iter_mut().zip(field_layouts) {
                    let al = al.max(1);
                    off = off.checked_next_multiple_of(al).unwrap_or(u64::MAX);
                    f.offset = off;
                    f.size = sz;
                    off = off.saturating_add(sz);
                    if al > max_align {
                        max_align = al;
                    }
                }
                dt.align = max_align;
                dt.size = if off == 0 {
                    1
                } else {
                    off.checked_next_multiple_of(max_align).unwrap_or(u64::MAX)
                };
                visiting.remove(&cur);
                continue;
            }
            let Some(dt) = self.try_get_derived(cur) else {
                continue;
            };
            if (cur != id && dt.size != 0) || !visiting.insert(cur) {
                continue;
            }
            stack.push((cur, true));
            let nested: Vec<DerivedId> = dt
                .fields
                .iter()
                .filter_map(|f| {
                    let p = f.is_allocatable || f.is_pointer;
                    if !p && let BaseType::Derived(inner) = f.ty.base {
                        Some(inner)
                    } else {
                        None
                    }
                })
                .collect();
            for inner in nested {
                if let Some(idt) = self.try_get_derived(inner)
                    && idt.size == 0
                    && !visiting.contains(&inner)
                {
                    stack.push((inner, false));
                }
            }
        }
    }

    pub fn relayout_derived_group(&mut self, ids: &[DerivedId]) {
        for &id in ids {
            if let Some(dt) = self.derived.get_mut(id.0 as usize) {
                dt.size = 0;
            }
        }
        for &id in ids {
            if self.try_get_derived(id).is_some_and(|d| d.size == 0) {
                self.layout_derived(id);
            }
        }
    }

    /// Return all derived type IDs reachable from `ids` that participate in or contain
    /// a cyclic by-value component (linear O(V + E) iterative 3-color DFS).
    pub fn value_cycle_nodes(&self, ids: &[DerivedId]) -> BTreeSet<DerivedId> {
        // State: 1 = visiting, 2 = acyclic, 3 = cyclic.
        let mut state: BTreeMap<DerivedId, u8> = BTreeMap::new();
        let mut cyclic: BTreeSet<DerivedId> = BTreeSet::new();
        for &start in ids {
            if state.contains_key(&start) {
                continue;
            }
            let mut stack: Vec<(DerivedId, usize, bool)> = alloc::vec![(start, 0, false)];
            state.insert(start, 1);
            while let Some((cur, idx, has_cyc)) = stack.last_mut() {
                let cur_id = *cur;
                let fields = self
                    .try_get_derived(cur_id)
                    .map_or(&[][..], |dt| dt.fields.as_slice());
                if *idx >= fields.len() {
                    let is_cyc = *has_cyc;
                    stack.pop();
                    state.insert(cur_id, if is_cyc { 3 } else { 2 });
                    if is_cyc {
                        cyclic.insert(cur_id);
                        if let Some(parent) = stack.last_mut() {
                            parent.2 = true;
                        }
                    }
                    continue;
                }
                let f = &fields[*idx];
                *idx += 1;
                if f.is_allocatable || f.is_pointer {
                    continue;
                }
                if let BaseType::Derived(next) = f.ty.base {
                    match state.get(&next).copied() {
                        Some(1) | Some(3) => {
                            *has_cyc = true;
                        }
                        Some(2) => {}
                        _ => {
                            state.insert(next, 1);
                            stack.push((next, 0, false));
                        }
                    }
                }
            }
        }
        cyclic
    }
}

pub(crate) fn derived_types_compatible_with<'a>(
    a: DerivedId,
    b: DerivedId,
    lookup: impl Fn(DerivedId) -> Option<&'a DerivedType>,
) -> bool {
    let mut visited: BTreeSet<(DerivedId, DerivedId)> = BTreeSet::new();
    let mut stack: Vec<(DerivedId, DerivedId)> = alloc::vec![(a, b)];
    while let Some((ca, cb)) = stack.pop() {
        if ca == cb || !visited.insert((ca, cb)) {
            continue;
        }
        let (Some(da), Some(db)) = (lookup(ca), lookup(cb)) else {
            return false;
        };
        let struct_compat = (da.is_sequence && db.is_sequence) || (da.bind_c && db.bind_c);
        if !struct_compat || da.name != db.name || da.fields.len() != db.fields.len() {
            return false;
        }
        for (fa, fb) in da.fields.iter().zip(db.fields.iter()) {
            if fa.name != fb.name
                || fa.is_allocatable != fb.is_allocatable
                || fa.is_pointer != fb.is_pointer
                || fa.ty.array != fb.ty.array
            {
                return false;
            }
            match (fa.ty.base, fb.ty.base) {
                (BaseType::Derived(sa), BaseType::Derived(sb)) => stack.push((sa, sb)),
                (ba, bb) if ba == bb => {}
                _ => return false,
            }
        }
    }
    true
}

pub(crate) fn base_assignable_with<'a>(
    src: BaseType,
    dst: BaseType,
    lookup: impl Fn(DerivedId) -> Option<&'a DerivedType>,
) -> bool {
    match (src, dst) {
        (a, b) if a.is_numeric() && b.is_numeric() => true,
        (BaseType::Logical(_), BaseType::Logical(_)) => true,
        (BaseType::Character(_), BaseType::Character(_)) => true,
        (BaseType::Derived(a), BaseType::Derived(b)) => {
            a == b || derived_types_compatible_with(a, b, lookup)
        }
        (BaseType::CPtr, BaseType::CPtr) => true,
        _ => false,
    }
}

#[derive(Debug, Clone)]
pub struct ParamSig {
    pub name: String,
    pub ty: FType,
    pub intent: Option<IntentKind>,
    pub is_optional: bool,
    pub is_value: bool,
    pub is_allocatable: bool,
    pub is_pointer: bool,
    pub is_alt_return: bool,
}
