//! Comptime values, mutable comptime heap, and static data serialization.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::ops::{Deref, DerefMut};

use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::{F128, Format, NanRules};
use crate::zig::ast::{ContainerLayout, DeclId, PtrSize};
use crate::zig::hir::{ExternFnId, FnId, GlobalId, HirReloc};
use crate::zig::span::Span;
use crate::zig::types::{
    ContainerId, FileId, Sentinel, TypeId, TypeKind, TypeTable, UnionFieldInfo,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FnTemplateKey {
    pub file: FileId,
    pub container: ContainerId,
    pub decl: DeclId,
    /// A coerced generic function instantiates with the signature at the call.
    pub signature: Option<TypeId>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComptimePathStep {
    Field(usize),
    Index(usize),
    /// The payload of an optional or an error union.
    Payload,
    /// Elements `start..start + len` of an array, as one array; only last in a path.
    Range {
        start: usize,
        len: usize,
    },
    /// The value as the only element of an array: where `*T` coerced to `*[1]T`.
    Single,
    /// The same comptime-only elements, grouped in arrays of type `ty`.
    Reshape {
        start: usize,
        ty: TypeId,
    },
    /// The bytes of the value at `byte_offset`, read as a `ty`: where a
    /// pointer was cast to another element type.
    View {
        byte_offset: usize,
        ty: TypeId,
    },
}

/// `path` with each `Single` step resolved: followed by element 0 it is the
/// value itself; whether a whole one-element array is left at the end.
fn resolve_single(path: &[ComptimePathStep]) -> Option<(Vec<ComptimePathStep>, bool)> {
    let mut out = Vec::with_capacity(path.len());
    let mut it = path.iter().peekable();
    while let Some(step) = it.next() {
        if *step != ComptimePathStep::Single {
            out.push(step.clone());
            continue;
        }
        match it.next() {
            Some(ComptimePathStep::Index(0)) => {}
            Some(ComptimePathStep::Range { start: 0, len: 1 }) | None if it.peek().is_none() => {
                return Some((out, true));
            }
            _ => return None,
        }
    }
    Some((out, false))
}

/// A string and the start of a slice of it.
#[derive(Debug, Clone)]
pub struct BytesWithin {
    pub bytes: Shared<u8>,
    pub start: usize,
    pub nul_terminated: bool,
}

#[derive(Debug, Clone)]
pub enum ComptimePtr {
    /// An integer address when held in the pointer field of a slice.
    Address(i128),
    Slot {
        slot: u32,
        path: Vec<ComptimePathStep>,
        offset: usize,
    },
    Const {
        val: Box<ComptimeVal>,
        ty: TypeId,
    },
    Bytes {
        bytes: Shared<u8>,
        offset: usize,
        nul_terminated: bool,
        /// The string `bytes` were sliced from: the object the pointer is
        /// into at run time.
        within: Option<Box<BytesWithin>>,
    },
    Global {
        id: GlobalId,
        offset: i64,
    },
    Fn(FnId),
    ExternFn(ExternFnId),
    Null,
}

/// A list whose copies share their contents until one of them is written, so
/// that a constant of any size is copied at the same cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared<T>(Rc<Vec<T>>);

impl<T> Deref for Shared<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T: Clone> DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        Rc::make_mut(&mut self.0)
    }
}

impl<T> From<Vec<T>> for Shared<T> {
    fn from(list: Vec<T>) -> Self {
        Self(Rc::new(list))
    }
}

impl<T: Clone> From<Shared<T>> for Vec<T> {
    fn from(list: Shared<T>) -> Self {
        Rc::unwrap_or_clone(list.0)
    }
}

impl<T> FromIterator<T> for Shared<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Vec::from_iter(items).into()
    }
}

impl<T: Clone> IntoIterator for Shared<T> {
    type Item = T;
    type IntoIter = vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        Vec::from(self).into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Shared<T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Some of the elements of a comptime-known sequence.
pub struct Elems {
    of: ElemList,
    start: usize,
    len: usize,
}

enum ElemList {
    Values(Shared<ComptimeVal>),
    Bytes(Shared<u8>),
}

impl From<Shared<ComptimeVal>> for ElemList {
    fn from(values: Shared<ComptimeVal>) -> Self {
        Self::Values(values)
    }
}

impl From<Shared<u8>> for ElemList {
    fn from(bytes: Shared<u8>) -> Self {
        Self::Bytes(bytes)
    }
}

impl Elems {
    #[allow(private_bounds)]
    pub fn of(list: impl Into<ElemList>) -> Self {
        let of = list.into();
        let len = match &of {
            ElemList::Values(v) => v.len(),
            ElemList::Bytes(b) => b.len(),
        };
        Self { of, start: 0, len }
    }

    /// The elements from `start` on, `len` at most.
    pub fn part(self, start: usize, len: usize) -> Self {
        let skipped = start.min(self.len);
        Self {
            start: self.start + skipped,
            len: len.min(self.len - skipped),
            ..self
        }
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub fn get(&self, i: usize) -> Option<ComptimeVal> {
        let at = self.start + (i < self.len).then_some(i)?;
        Some(match &self.of {
            ElemList::Values(v) => v[at].clone(),
            ElemList::Bytes(b) => ComptimeVal::Int(i128::from(b[at])),
        })
    }

    pub fn to_vec(&self) -> Vec<ComptimeVal> {
        (0..self.len).filter_map(|i| self.get(i)).collect()
    }
}

#[derive(Debug, Clone)]
pub enum ComptimeVal {
    Void,
    Undef,
    Null,
    Bool(bool),
    Int(i128),
    /// A `comptime_int` outside the i128 range.
    BigInt(Box<BigInt>),
    /// A float's value; `comptime_float` is binary128, which holds the value of
    /// every float type exactly.
    Float(F128),
    Type(TypeId),
    EnumLiteral(String),
    Error(u16),
    /// Byte sequence (used for string literals and `[N]u8` / `[N:0]u8`).
    Bytes(Shared<u8>),
    Array(Shared<ComptimeVal>),
    Vector(Shared<ComptimeVal>),
    Struct(Shared<ComptimeVal>),
    Union {
        field_idx: usize,
        payload: Box<ComptimeVal>,
    },
    Optional(Option<Box<ComptimeVal>>),
    ErrorUnion(Result<Box<ComptimeVal>, u16>),
    Ptr(ComptimePtr),
    Slice {
        ptr: ComptimePtr,
        len: usize,
    },
    /// Reference to a Zig function template (may be generic or concrete).
    FnTemplate(FnTemplateKey),
    /// Reference to an already-resolved runtime function or extern function.
    FnConcrete(FnId),
    ExternFn(ExternFnId),
    /// Placeholder carrying a runtime local/parameter's static type for `@TypeOf`.
    RuntimeValue,
}

/// Canonical, `Ord`-comparable key for memoizing generic instantiations and types.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComptimeKey {
    Void,
    Undef,
    Null,
    Bool(bool),
    Int(i128),
    BigInt(BigInt),
    FloatBits(u128),
    Type(TypeId),
    EnumLiteral(String),
    Error(u16),
    Bytes(Vec<u8>),
    BytePtr(Vec<u8>, usize),
    Array(Vec<ComptimeKey>),
    Vector(Vec<ComptimeKey>),
    Struct(Vec<ComptimeKey>),
    Union(usize, Box<ComptimeKey>),
    Optional(Option<Box<ComptimeKey>>),
    ErrorUnion(Result<Box<ComptimeKey>, u16>),
    FnTemplate(FnTemplateKey),
    FnConcrete(FnId),
    ExternFn(ExternFnId),
    Global(GlobalId, i64),
    Slot(u32, Vec<ComptimePathStep>, usize),
    ConstPtr(TypeId, Box<ComptimeKey>),
    Slice(Box<ComptimeKey>, usize),
    RuntimeValue,
}

impl ComptimePtr {
    pub fn into_val(self) -> ComptimeVal {
        match self {
            Self::Address(value) => ComptimeVal::Int(value),
            ptr => ComptimeVal::Ptr(ptr),
        }
    }

    /// The run-time object of the byte pointer `self`, its sentinel
    /// included, and the pointer's offset in it.
    pub fn byte_object(&self) -> Option<(Vec<u8>, usize)> {
        let ComptimePtr::Bytes {
            bytes,
            offset,
            nul_terminated,
            within,
        } = self
        else {
            return None;
        };
        let (whole, at, nul) = match within.as_deref() {
            Some(w) => (&w.bytes, w.start + offset, w.nul_terminated),
            None => (bytes, *offset, *nul_terminated),
        };
        let mut data = whole.to_vec();
        if nul {
            data.push(0);
        }
        Some((data, at))
    }

    pub fn to_key(&self) -> ComptimeKey {
        match self {
            ComptimePtr::Slot { slot, path, offset } => {
                ComptimeKey::Slot(*slot, path.clone(), *offset)
            }
            ComptimePtr::Const { val, ty } => ComptimeKey::ConstPtr(*ty, Box::new(val.to_key())),
            ComptimePtr::Address(i) => ComptimeKey::Int(*i),
            ComptimePtr::Bytes { .. } => {
                let (bytes, at) = self.byte_object().unwrap();
                ComptimeKey::BytePtr(bytes, at)
            }
            ComptimePtr::Global { id, offset } => ComptimeKey::Global(*id, *offset),
            ComptimePtr::Fn(id) => ComptimeKey::FnConcrete(*id),
            ComptimePtr::ExternFn(id) => ComptimeKey::ExternFn(*id),
            ComptimePtr::Null => ComptimeKey::Null,
        }
    }
}

impl ComptimeVal {
    /// Whether this is a pointer or slice into a global, whose contents are
    /// loaded only at run time.
    pub fn targets_global(&self) -> bool {
        matches!(
            self,
            ComptimeVal::Ptr(ComptimePtr::Global { .. })
                | ComptimeVal::Slice {
                    ptr: ComptimePtr::Global { .. },
                    ..
                }
        )
    }

    /// Whether this refers to a comptime variable, which Zig's
    /// `canMutateComptimeVarState` asks of a value used at run time.
    pub fn refs_comptime_var(&self, heap: &ComptimeHeap) -> bool {
        match self {
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. })
            | ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, .. },
                ..
            } => !heap.is_const(*slot),
            ComptimeVal::Ptr(ComptimePtr::Const { val, .. })
            | ComptimeVal::Slice {
                ptr: ComptimePtr::Const { val, .. },
                ..
            } => val.refs_comptime_var(heap),
            ComptimeVal::Array(vs) | ComptimeVal::Vector(vs) | ComptimeVal::Struct(vs) => {
                vs.iter().any(|v| v.refs_comptime_var(heap))
            }
            ComptimeVal::Optional(Some(v)) | ComptimeVal::ErrorUnion(Ok(v)) => {
                v.refs_comptime_var(heap)
            }
            ComptimeVal::Union { payload, .. } => payload.refs_comptime_var(heap),
            _ => false,
        }
    }

    /// Whether this is a pointer to, or a slice of, a comptime variable.
    pub fn points_to_comptime_var(&self, heap: &ComptimeHeap) -> bool {
        matches!(self,
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. })
            | ComptimeVal::Slice { ptr: ComptimePtr::Slot { slot, .. }, .. }
                if !heap.is_const(*slot))
    }

    /// Whether it is a number or a list of numbers.
    fn is_numeric(&self) -> bool {
        match self {
            ComptimeVal::Bytes(_) => true,
            ComptimeVal::Array(vs) => vs.iter().all(|v| v.as_int().is_some()),
            v => v.as_int().is_some(),
        }
    }

    /// Whether the value holds a run-time value, directly or through a
    /// constant pointer or an aggregate.
    pub fn holds_runtime(&self) -> bool {
        self.holds(|v| matches!(v, ComptimeVal::RuntimeValue))
    }

    /// Whether the value or a part of it is undefined.
    pub fn holds_undef(&self) -> bool {
        self.holds(|v| matches!(v, ComptimeVal::Undef))
    }

    /// Whether `test` is true of the value, of a part of it, or of what a
    /// constant pointer in it points to.
    fn holds(&self, test: fn(&Self) -> bool) -> bool {
        test(self)
            || match self {
                ComptimeVal::Ptr(ComptimePtr::Const { val, .. })
                | ComptimeVal::Slice {
                    ptr: ComptimePtr::Const { val, .. },
                    ..
                } => val.holds(test),
                ComptimeVal::Array(vs) | ComptimeVal::Vector(vs) | ComptimeVal::Struct(vs) => {
                    vs.iter().any(|v| v.holds(test))
                }
                ComptimeVal::Optional(Some(v)) | ComptimeVal::ErrorUnion(Ok(v)) => v.holds(test),
                ComptimeVal::Union { payload, .. } => payload.holds(test),
                _ => false,
            }
    }

    pub fn to_key(&self) -> ComptimeKey {
        match self {
            ComptimeVal::Void => ComptimeKey::Void,
            ComptimeVal::Undef => ComptimeKey::Undef,
            ComptimeVal::Null => ComptimeKey::Null,
            ComptimeVal::Bool(b) => ComptimeKey::Bool(*b),
            ComptimeVal::Int(i) => ComptimeKey::Int(*i),
            ComptimeVal::BigInt(b) => ComptimeKey::BigInt((**b).clone()),
            ComptimeVal::Float(f) => ComptimeKey::FloatBits(f.to_bits()),
            ComptimeVal::Type(t) => ComptimeKey::Type(*t),
            ComptimeVal::EnumLiteral(s) => ComptimeKey::EnumLiteral(s.clone()),
            ComptimeVal::Error(e) => ComptimeKey::Error(*e),
            ComptimeVal::Bytes(b) => ComptimeKey::Bytes(b.to_vec()),
            ComptimeVal::Array(vs) => {
                ComptimeKey::Array(vs.iter().map(ComptimeVal::to_key).collect())
            }
            ComptimeVal::Vector(vs) => {
                ComptimeKey::Vector(vs.iter().map(ComptimeVal::to_key).collect())
            }
            ComptimeVal::Struct(vs) => {
                ComptimeKey::Struct(vs.iter().map(ComptimeVal::to_key).collect())
            }
            ComptimeVal::Union { field_idx, payload } => {
                ComptimeKey::Union(*field_idx, Box::new(payload.to_key()))
            }
            ComptimeVal::Optional(opt) => {
                ComptimeKey::Optional(opt.as_ref().map(|v| Box::new(v.to_key())))
            }
            ComptimeVal::ErrorUnion(res) => match res {
                Ok(v) => ComptimeKey::ErrorUnion(Ok(Box::new(v.to_key()))),
                Err(e) => ComptimeKey::ErrorUnion(Err(*e)),
            },
            ComptimeVal::Ptr(p) => p.to_key(),
            ComptimeVal::Slice { ptr, len } => ComptimeKey::Slice(Box::new(ptr.to_key()), *len),
            ComptimeVal::FnTemplate(k) => ComptimeKey::FnTemplate(k.clone()),
            ComptimeVal::FnConcrete(id) => ComptimeKey::FnConcrete(*id),
            ComptimeVal::ExternFn(id) => ComptimeKey::ExternFn(*id),
            ComptimeVal::RuntimeValue => ComptimeKey::RuntimeValue,
        }
    }

    /// The integer `v`: an `Int` when it fits i128.
    pub fn from_big(v: BigInt) -> Self {
        match v.to_i128() {
            Some(i) => ComptimeVal::Int(i),
            None => ComptimeVal::BigInt(Box::new(v)),
        }
    }

    pub fn as_int(&self) -> Option<i128> {
        match self {
            ComptimeVal::Int(i) => Some(*i),
            ComptimeVal::Bool(b) => Some(if *b { 1 } else { 0 }),
            _ => None,
        }
    }

    /// The value of a float, or of an integer, rounded to `fmt`.
    pub fn to_float(&self, fmt: Format) -> Option<F128> {
        match self {
            ComptimeVal::Float(f) => Some(f.to_format(fmt)),
            ComptimeVal::Int(i) => Some(F128::from_i128(*i, fmt)),
            ComptimeVal::BigInt(b) => Some(F128::from_big(b, fmt)),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            ComptimeVal::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_type(&self) -> Option<TypeId> {
        match self {
            ComptimeVal::Type(t) => Some(*t),
            _ => None,
        }
    }

    pub fn as_bytes(&self, heap: &ComptimeHeap, types: &TypeTable) -> Option<Vec<u8>> {
        match self {
            ComptimeVal::Bytes(b) => Some(b.to_vec()),
            ComptimeVal::Ptr(ComptimePtr::Bytes { bytes, offset, .. }) => {
                Some(bytes.get(*offset..).unwrap_or(&[]).to_vec())
            }
            ComptimeVal::Slice { ptr, len } => match ptr {
                ComptimePtr::Bytes { bytes, offset, .. } => {
                    let end = (*offset + *len).min(bytes.len());
                    Some(bytes.get(*offset..end).unwrap_or(&[]).to_vec())
                }
                ComptimePtr::Slot { slot, path, offset } => {
                    let base = heap.read_path(types, *slot, path)?;
                    match base {
                        ComptimeVal::Bytes(b) => {
                            let end = (*offset + *len).min(b.len());
                            Some(b.get(*offset..end).unwrap_or(&[]).to_vec())
                        }
                        ComptimeVal::Array(elems) => {
                            let end = (*offset + *len).min(elems.len());
                            let mut out = Vec::with_capacity(end.saturating_sub(*offset));
                            for e in elems.get(*offset..end).unwrap_or(&[]) {
                                out.push(e.as_int()? as u8);
                            }
                            Some(out)
                        }
                        _ => None,
                    }
                }
                ComptimePtr::Const { val, .. } => {
                    if let Some(mut b) = val.as_bytes(heap, types) {
                        b.truncate(*len);
                        Some(b)
                    } else if *len == 1 {
                        Some(vec![val.as_int()? as u8])
                    } else {
                        None
                    }
                }
                _ => None,
            },
            ComptimeVal::Array(elems) | ComptimeVal::Struct(elems) => {
                let mut out = Vec::with_capacity(elems.len());
                for e in elems {
                    out.push(e.as_int()? as u8);
                }
                Some(out)
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val, .. }) => val.as_bytes(heap, types),
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                let base = heap.read_path(types, *slot, path)?;
                if *offset == 0 {
                    base.as_bytes(heap, types)
                } else {
                    match base {
                        ComptimeVal::Bytes(b) => Some(b.get(*offset..).unwrap_or(&[]).to_vec()),
                        ComptimeVal::Array(elems) => {
                            let mut out = Vec::with_capacity(elems.len().saturating_sub(*offset));
                            for e in elems.get(*offset..).unwrap_or(&[]) {
                                out.push(e.as_int()? as u8);
                            }
                            Some(out)
                        }
                        _ => None,
                    }
                }
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypedComptime {
    pub ty: TypeId,
    pub val: ComptimeVal,
}

impl TypedComptime {
    /// A generic function has no code address until its arguments are known.
    /// Its address therefore carries the template, just as a bare function does.
    pub fn fn_template(&self, types: &TypeTable) -> Option<&FnTemplateKey> {
        match &self.val {
            ComptimeVal::FnTemplate(key) => Some(key),
            ComptimeVal::Ptr(ComptimePtr::Const { val, ty })
                if matches!(types.get(self.ty), TypeKind::Pointer(p) if p.size == PtrSize::One && p.child == *ty)
                    && let ComptimeVal::FnTemplate(key) = val.as_ref() =>
            {
                Some(key)
            }
            _ => None,
        }
    }

    pub fn as_usize(&self) -> Option<usize> {
        debug_assert!(self.ty == TypeId::USIZE || self.val.holds_runtime());
        usize::try_from(self.val.as_int()?).ok()
    }

    pub fn new(ty: TypeId, val: ComptimeVal) -> Self {
        Self { ty, val }
    }
}

/// Mutable storage slots used by the comptime interpreter.
#[derive(Debug, Clone, Default)]
pub struct ComptimeHeap {
    /// What the code that is being evaluated depends on at run time.
    pub flow: Option<RunTimeFlow>,
    slots: Vec<(TypeId, ComptimeVal)>,
    /// The alignment a variable declares beyond its type's.
    aligns: BTreeMap<u32, u64>,
    /// The value each slot held before an open speculation first wrote it,
    /// oldest first.
    undo: Vec<(u32, ComptimeVal)>,
    /// The open speculations, innermost last.
    levels: Vec<UndoLevel>,
    /// The slots that hold constants, which are never written, each with the
    /// constant global it lowers to once a run-time value refers to it.
    consts: BTreeMap<u32, Option<GlobalId>>,
    /// The reverse lookup lets checked HIR recover a constant's value
    /// without evaluating the expression that produced it again.
    global_consts: BTreeMap<GlobalId, u32>,
    /// The constant slot of a type and value, as Zig interns an anonymous
    /// declaration.
    const_slots: BTreeMap<(TypeId, ComptimeKey), u32>,
}

/// The run-time control flow around code, as the `runtime_index`,
/// `runtime_cond`, and `runtime_loop` of Zig's `Block`.
#[derive(Debug, Clone, Copy)]
pub struct RunTimeFlow {
    pub cause: FlowCause,
    /// The number of conditions and loops around the code.
    pub depth: u32,
    /// The first slot of a variable that is declared under all of them.
    pub first_slot: u32,
}

/// A condition of the run time, or a loop that is not `inline`.
#[derive(Debug, Clone, Copy)]
pub enum FlowCause {
    Condition(FileId, Span),
    Loop(FileId, Span),
}

/// A speculative evaluation whose writes to older slots can be undone.
#[derive(Debug, Clone, Default)]
struct UndoLevel {
    /// The slots that existed when it began.
    floor: u32,
    /// Where its entries in `undo` begin.
    start: usize,
    saved: BTreeSet<u32>,
}

impl ComptimeHeap {
    pub fn alloc(&mut self, ty: TypeId, val: ComptimeVal) -> u32 {
        let id = self.slots.len() as u32;
        self.slots.push((ty, val));
        id
    }

    /// The slot that the next variable gets.
    pub fn next_slot(&self) -> u32 {
        self.slots.len() as u32
    }

    pub fn read_slot(&self, slot: u32) -> Option<&ComptimeVal> {
        self.slots.get(slot as usize).map(|(_, v)| v)
    }

    pub fn set_align(&mut self, slot: u32, align: u64) {
        self.aligns.insert(slot, align);
    }

    pub fn slot_align(&self, slot: u32) -> Option<u64> {
        self.aligns.get(&slot).copied()
    }

    pub fn slot_ty(&self, slot: u32) -> Option<TypeId> {
        self.slots.get(slot as usize).map(|(t, _)| *t)
    }

    /// The constant slot holding `val` of type `ty`, one per type and value.
    pub fn intern_const(&mut self, ty: TypeId, val: ComptimeVal) -> u32 {
        let key = (ty, val.to_key());
        if let Some(&slot) = self.const_slots.get(&key) {
            return slot;
        }
        let slot = self.alloc_const(ty, val);
        self.const_slots.insert(key, slot);
        slot
    }

    /// A new constant slot holding `val` of type `ty`.
    pub fn alloc_const(&mut self, ty: TypeId, val: ComptimeVal) -> u32 {
        let slot = self.alloc(ty, val);
        self.consts.insert(slot, None);
        slot
    }

    pub fn finish_const(&mut self, slot: u32, value: ComptimeVal) {
        debug_assert!(
            self.is_const(slot) && matches!(self.read_slot(slot), Some(ComptimeVal::RuntimeValue))
        );
        self.slots[slot as usize].1 = value;
    }

    pub fn is_const(&self, slot: u32) -> bool {
        self.consts.contains_key(&slot)
    }

    pub fn const_global(&self, slot: u32) -> Option<GlobalId> {
        self.consts.get(&slot).copied().flatten()
    }

    pub fn set_const_global(&mut self, slot: u32, gid: GlobalId) {
        self.consts.insert(slot, Some(gid));
        self.global_consts.insert(gid, slot);
    }

    pub(super) fn global_const_slot(&self, gid: GlobalId) -> Option<u32> {
        self.global_consts.get(&gid).copied()
    }

    pub(super) fn global_const_value(&self, gid: GlobalId) -> Option<&ComptimeVal> {
        self.read_slot(self.global_const_slot(gid)?)
    }

    /// A pointer's position in a slot, including an anonymous constant that
    /// acquired a slot when a cast took a view of it.
    pub(super) fn pointer_place(&self, types: &TypeTable, ptr: &ComptimePtr) -> Option<(u32, i64)> {
        match ptr {
            ComptimePtr::Slot { slot, path, offset } => {
                Some((*slot, self.place_offset(types, *slot, path, *offset)?))
            }
            ComptimePtr::Const { val, ty } => {
                Some((*self.const_slots.get(&(*ty, val.to_key()))?, 0))
            }
            _ => None,
        }
    }

    /// The byte offset from the start of `slot` of the place `path` and
    /// then `offset` elements reach, when the layout fixes one.
    pub fn place_offset(
        &self,
        types: &TypeTable,
        slot: u32,
        path: &[ComptimePathStep],
        offset: usize,
    ) -> Option<i64> {
        let mut ty = self.slot_ty(slot)?;
        let (path, _) = resolve_single(path)?;
        let mut at = 0u64;
        let elem_of = |ty| match types.get(ty) {
            TypeKind::Array(a) => Some(a.child),
            TypeKind::Vector(v) if types.size_of(v.child) * 8 == types.bit_size_of(v.child) => {
                Some(v.child)
            }
            _ => None,
        };
        for step in &path {
            (ty, at) = match (step, types.get(ty)) {
                (ComptimePathStep::View { byte_offset, ty }, _) => {
                    (*ty, at.checked_add(*byte_offset as u64)?)
                }
                (ComptimePathStep::Field(i), TypeKind::Struct(st))
                    if st.layout != ContainerLayout::Packed =>
                {
                    let f = st.fields.get(*i)?;
                    (f.ty, at.checked_add(f.offset)?)
                }
                (ComptimePathStep::Field(i), TypeKind::Union(u)) => {
                    (u.fields.get(*i)?.ty, at.checked_add(u.payload_offset)?)
                }
                (ComptimePathStep::Index(i), _) => {
                    let e = elem_of(ty)?;
                    (
                        e,
                        at.checked_add((*i as u64).checked_mul(types.size_of(e))?)?,
                    )
                }
                // A range is last; `offset` counts its elements.
                (ComptimePathStep::Range { start, .. }, _) => {
                    let e = elem_of(ty)?;
                    let i = start.checked_add(offset)? as u64;
                    let at = at.checked_add(i.checked_mul(types.size_of(e))?)?;
                    return i64::try_from(at).ok();
                }
                (ComptimePathStep::Payload, TypeKind::Optional(c)) => (*c, at),
                (ComptimePathStep::Payload, TypeKind::ErrorUnion { payload, .. }) => (
                    *payload,
                    at.checked_add(types.error_union_payload_offset(*payload))?,
                ),
                _ => return None,
            };
        }
        if offset != 0 {
            let elem = types.size_of(elem_of(ty).unwrap_or(ty));
            at = at.checked_add((offset as u64).checked_mul(elem)?)?;
        }
        i64::try_from(at).ok()
    }

    /// Begins a speculative evaluation, ended by [`Self::end_speculation`].
    pub fn begin_speculation(&mut self) {
        self.levels.push(UndoLevel {
            floor: self.slots.len() as u32,
            start: self.undo.len(),
            saved: BTreeSet::new(),
        });
    }

    /// Ends the innermost speculative evaluation, undoing its writes to
    /// slots older than it unless `keep`.
    pub fn end_speculation(&mut self, keep: bool) {
        let Some(level) = self.levels.pop() else {
            return;
        };
        if !keep {
            for (slot, val) in self.undo.drain(level.start..).rev() {
                self.slots[slot as usize].1 = val;
            }
        }
        if self.levels.is_empty() {
            self.undo.clear();
        }
    }

    /// Whether the innermost speculation wrote a slot older than it.
    pub fn speculation_wrote(&self) -> bool {
        self.levels.last().is_some_and(|l| !l.saved.is_empty())
    }

    /// Records `slot`'s value before the innermost speculation first writes it.
    fn note_write(&mut self, slot: u32) {
        if let Some(level) = self.levels.last_mut()
            && slot < level.floor
            && level.saved.insert(slot)
            && let Some((_, v)) = self.slots.get(slot as usize)
        {
            self.undo.push((slot, v.clone()));
        }
    }

    pub fn write_slot(&mut self, slot: u32, val: ComptimeVal) {
        debug_assert!(!self.is_const(slot), "a write to the constant slot {slot}");
        self.note_write(slot);
        if let Some((_, v)) = self.slots.get_mut(slot as usize) {
            *v = val;
        }
    }

    pub fn read_path(
        &self,
        types: &TypeTable,
        slot: u32,
        path: &[ComptimePathStep],
    ) -> Option<ComptimeVal> {
        let (path, single) = resolve_single(path)?;
        let (ty, root) = self.slots.get(slot as usize)?;
        let v = self.read_in(types, root, *ty, &path)?;
        Some(if single {
            ComptimeVal::Array(vec![v].into())
        } else {
            v
        })
    }

    /// The part of `root`, of type `ty`, that `path` selects.
    fn read_in(
        &self,
        types: &TypeTable,
        root: &ComptimeVal,
        ty: TypeId,
        path: &[ComptimePathStep],
    ) -> Option<ComptimeVal> {
        let (mut cur, mut ty) = (root, ty);
        for (i, step) in path.iter().enumerate() {
            if let ComptimePathStep::Reshape { start, ty: dest } = *step {
                let view = reshape(types, ty, cur, start, dest, None)?;
                return self.read_in(types, &view, dest, &path[i + 1..]);
            }
            if let ComptimePathStep::View {
                byte_offset,
                ty: vty,
            } = *step
            {
                let view = self.view_of(types, cur, ty, byte_offset, vty)?;
                return self.read_in(types, &view, vty, &path[i + 1..]);
            }
            ty = step_type(types, ty, step).unwrap_or(ty);
            match (cur, step) {
                (ComptimeVal::Struct(fields), ComptimePathStep::Field(i)) => {
                    cur = fields.get(*i)?;
                }
                (ComptimeVal::Array(elems), ComptimePathStep::Index(i)) => {
                    cur = elems.get(*i)?;
                }
                (ComptimeVal::Vector(elems), ComptimePathStep::Index(i)) => {
                    cur = elems.get(*i)?;
                }
                (ComptimeVal::Bytes(b), ComptimePathStep::Index(i)) => {
                    let byte = *b.get(*i)?;
                    return Some(ComptimeVal::Int(i128::from(byte)));
                }
                (ComptimeVal::Slice { ptr, len }, ComptimePathStep::Field(f))
                    if i + 1 == path.len() =>
                {
                    return match f {
                        0 => Some(ComptimeVal::Ptr(ptr.clone())),
                        1 => Some(ComptimeVal::Int(*len as i128)),
                        _ => None,
                    };
                }
                (ComptimeVal::Union { payload, .. }, ComptimePathStep::Field(_))
                | (ComptimeVal::Optional(Some(payload)), ComptimePathStep::Payload)
                | (ComptimeVal::ErrorUnion(Ok(payload)), ComptimePathStep::Payload) => {
                    cur = payload;
                }
                (ComptimeVal::Array(elems), ComptimePathStep::Range { start, len }) => {
                    return Some(ComptimeVal::Array(
                        elems.get(*start..start + len)?.to_vec().into(),
                    ));
                }
                (ComptimeVal::Bytes(b), ComptimePathStep::Range { start, len }) => {
                    return Some(ComptimeVal::Bytes(
                        b.get(*start..start + len)?.to_vec().into(),
                    ));
                }
                _ => return None,
            }
        }
        Some(cur.clone())
    }

    pub fn write_path(
        &mut self,
        types: &TypeTable,
        slot: u32,
        path: &[ComptimePathStep],
        val: ComptimeVal,
    ) -> bool {
        let Some((path, single)) = resolve_single(path) else {
            return false;
        };
        let val = match val {
            ComptimeVal::Array(mut v) if single && v.len() == 1 => v.remove(0),
            ComptimeVal::Bytes(b) if single && b.len() == 1 => ComptimeVal::Int(i128::from(b[0])),
            _ if single => return false,
            v => v,
        };
        let path = path.as_slice();
        if self.is_const(slot) {
            return false;
        }
        self.note_write(slot);
        let Some((ty, root)) = self.slots.get_mut(slot as usize) else {
            return false;
        };
        if path.is_empty() {
            *root = val;
            return true;
        }
        let ty = *ty;
        // The root is moved out while a view in the path reads its bytes.
        let mut root = core::mem::replace(root, ComptimeVal::Undef);
        let done = self.write_in(types, &mut root, ty, path, val);
        self.slots[slot as usize].1 = root;
        done
    }

    /// The type of the part of slot `slot` that `path` selects.
    pub fn path_type(&self, types: &TypeTable, slot: u32, path: &[ComptimePathStep]) -> TypeId {
        let ty = self.slot_ty(slot).unwrap_or(TypeId::VOID);
        (path.iter()).fold(ty, |t, s| step_type(types, t, s).unwrap_or(t))
    }

    /// The `vty` that the bytes of `val`, a `ty`, hold at `byte_offset`;
    /// `None` when `val` holds a pointer, whose address is not known.
    fn view_of(
        &self,
        types: &TypeTable,
        val: &ComptimeVal,
        ty: TypeId,
        byte_offset: usize,
        vty: TypeId,
    ) -> Option<ComptimeVal> {
        let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
        serialize_comptime(types, self, ty, val, &mut bytes, &mut relocs)?;
        let end = byte_offset + types.size_of(vty) as usize;
        if !relocs.is_empty() || end > bytes.len() {
            return None;
        }
        deserialize_comptime(types, vty, &bytes[byte_offset..end])
    }

    /// Writes `val` to the part of `cur`, a `ty`, that `path` selects; a
    /// view in it writes its bytes back into the value it views.
    fn write_in(
        &self,
        types: &TypeTable,
        cur: &mut ComptimeVal,
        ty: TypeId,
        path: &[ComptimePathStep],
        val: ComptimeVal,
    ) -> bool {
        let Some(at) = path.iter().position(|s| {
            matches!(
                s,
                ComptimePathStep::View { .. } | ComptimePathStep::Reshape { .. }
            )
        }) else {
            return write_path_rec(types, cur, ty, path, val);
        };
        let (prefix, rest) = (&path[..at], &path[at + 1..]);
        let Some(region) = self.read_in(types, cur, ty, prefix) else {
            return false;
        };
        let region_ty = (prefix.iter()).fold(ty, |t, s| step_type(types, t, s).unwrap_or(t));
        let Some(vty) = step_type(types, region_ty, &path[at]) else {
            return false;
        };
        let Some(mut view) = self.read_in(types, &region, region_ty, &path[at..=at]) else {
            return false;
        };
        if !self.write_in(types, &mut view, vty, rest, val) {
            return false;
        }
        let byte_offset = match path[at] {
            ComptimePathStep::Reshape { start, .. } => {
                let Some(region) = reshape(types, region_ty, &region, start, vty, Some(&view))
                else {
                    return false;
                };
                return write_path_rec(types, cur, ty, prefix, region);
            }
            ComptimePathStep::View { byte_offset, .. } => byte_offset,
            _ => return false,
        };
        let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
        let mut patch = Vec::new();
        if serialize_comptime(types, self, region_ty, &region, &mut bytes, &mut relocs).is_none()
            || serialize_comptime(types, self, vty, &view, &mut patch, &mut relocs).is_none()
            || !relocs.is_empty()
        {
            return false;
        }
        let Some(dst) = bytes.get_mut(byte_offset..byte_offset + patch.len()) else {
            return false;
        };
        dst.copy_from_slice(&patch);
        let Some(region) = deserialize_comptime(types, region_ty, &bytes) else {
            return false;
        };
        if prefix.is_empty() {
            *cur = region;
            return true;
        }
        write_path_rec(types, cur, ty, prefix, region)
    }
}

/// The common element type under nested arrays and the number of those
/// elements. A comptime-only element still occupies a position.
pub(super) fn array_shape(types: &TypeTable, mut ty: TypeId) -> Option<(TypeId, usize)> {
    let mut n = 1usize;
    while let TypeKind::Array(a) = types.get(ty) {
        n = n.checked_mul(usize::try_from(a.len).ok()?)?;
        ty = a.child;
    }
    Some((ty, n))
}

fn collect_elements<'a>(
    types: &TypeTable,
    ty: TypeId,
    v: &'a ComptimeVal,
    values: &mut Vec<&'a ComptimeVal>,
) -> Option<()> {
    match (types.get(ty), v) {
        (TypeKind::Array(a), ComptimeVal::Array(vs)) if vs.len() as u64 == a.len => {
            for val in vs {
                collect_elements(types, a.child, val, values)?;
            }
        }
        (TypeKind::Array(_), _) => return None,
        _ => values.push(v),
    }
    Some(())
}

fn shape_elements<'a>(
    types: &TypeTable,
    ty: TypeId,
    values: &mut impl Iterator<Item = &'a ComptimeVal>,
) -> Option<ComptimeVal> {
    let TypeKind::Array(a) = types.get(ty) else {
        return values.next().cloned();
    };
    let mut out = Vec::new();
    for _ in 0..a.len {
        out.push(shape_elements(types, a.child, values)?);
    }
    Some(ComptimeVal::Array(out.into()))
}

/// An array of comptime-only elements has no byte image. Read and write it
/// in element order when a pointer gives it different dimensions.
fn reshape(
    types: &TypeTable,
    region_ty: TypeId,
    region: &ComptimeVal,
    start: usize,
    view_ty: TypeId,
    patch: Option<&ComptimeVal>,
) -> Option<ComptimeVal> {
    let mut values = Vec::new();
    collect_elements(types, region_ty, region, &mut values)?;
    let (base, _) = array_shape(types, region_ty)?;
    let (other, n) = array_shape(types, view_ty)?;
    if n == 0 || base != other {
        return None;
    }
    let part = values.get_mut(start..start.checked_add(n)?)?;
    if let Some(v) = patch {
        let mut changed = Vec::new();
        collect_elements(types, view_ty, v, &mut changed)?;
        if changed.len() != part.len() {
            return None;
        }
        part.copy_from_slice(&changed);
        shape_elements(types, region_ty, &mut values.into_iter())
    } else {
        shape_elements(types, view_ty, &mut part.iter().copied())
    }
}

/// The type of the part of a `ty` value that `step` selects.
fn step_type(types: &TypeTable, ty: TypeId, step: &ComptimePathStep) -> Option<TypeId> {
    Some(match (types.get(ty), step) {
        (_, ComptimePathStep::View { ty, .. } | ComptimePathStep::Reshape { ty, .. }) => *ty,
        (TypeKind::Struct(s), ComptimePathStep::Field(i)) => s.fields.get(*i)?.ty,
        (TypeKind::Union(u), ComptimePathStep::Field(i)) => u.fields.get(*i)?.ty,
        (TypeKind::Pointer(p), ComptimePathStep::Field(1)) if p.size == PtrSize::Slice => {
            TypeId::USIZE
        }
        (TypeKind::Array(a), _) => a.child,
        (TypeKind::Vector(v), _) => v.child,
        (TypeKind::Optional(c), ComptimePathStep::Payload) => *c,
        (TypeKind::ErrorUnion { payload, .. }, ComptimePathStep::Payload) => *payload,
        _ => return None,
    })
}

fn write_path_rec(
    types: &TypeTable,
    cur: &mut ComptimeVal,
    ty: TypeId,
    path: &[ComptimePathStep],
    val: ComptimeVal,
) -> bool {
    let (first, rest) = match path.split_first() {
        Some(x) => x,
        None => {
            *cur = val;
            return true;
        }
    };
    // An undefined aggregate gets elements that the write can reach, as an
    // undefined variable does.
    if matches!(cur, ComptimeVal::Undef) {
        *cur = default_undef_val(types, ty);
    }
    // Only a list of values has room for one that is not a number.
    if let ComptimeVal::Bytes(bytes) = cur
        && !val.is_numeric()
    {
        let elems = bytes.iter().map(|b| ComptimeVal::Int(i128::from(*b)));
        *cur = ComptimeVal::Array(elems.collect());
    }
    let child = step_type(types, ty, first).unwrap_or(ty);
    match (cur, first) {
        (ComptimeVal::Struct(fields), ComptimePathStep::Field(i)) => {
            if let Some(f) = fields.get_mut(*i) {
                write_path_rec(types, f, child, rest, val)
            } else {
                false
            }
        }
        (ComptimeVal::Array(elems), ComptimePathStep::Index(i))
        | (ComptimeVal::Vector(elems), ComptimePathStep::Index(i)) => {
            if let Some(e) = elems.get_mut(*i) {
                write_path_rec(types, e, child, rest, val)
            } else {
                false
            }
        }
        (ComptimeVal::Bytes(bytes), ComptimePathStep::Index(i)) if rest.is_empty() => {
            if let (Some(slot), Some(iv)) = (bytes.get_mut(*i), val.as_int()) {
                *slot = iv as u8;
                true
            } else {
                false
            }
        }
        (ComptimeVal::Slice { ptr, len }, ComptimePathStep::Field(f)) if rest.is_empty() => {
            match (f, val) {
                (0, ComptimeVal::Ptr(p)) => *ptr = p,
                (1, v) => match v.as_int().and_then(|n| usize::try_from(n).ok()) {
                    Some(n) => *len = n,
                    None => return false,
                },
                _ => return false,
            }
            true
        }
        (ComptimeVal::Union { payload, .. }, ComptimePathStep::Field(_))
        | (ComptimeVal::Optional(Some(payload)), ComptimePathStep::Payload)
        | (ComptimeVal::ErrorUnion(Ok(payload)), ComptimePathStep::Payload) => {
            write_path_rec(types, payload, child, rest, val)
        }
        (ComptimeVal::Array(elems), ComptimePathStep::Range { start, len }) if rest.is_empty() => {
            let src = match val {
                ComptimeVal::Array(v) => v,
                ComptimeVal::Bytes(b) => b
                    .into_iter()
                    .map(|x| ComptimeVal::Int(i128::from(x)))
                    .collect(),
                ComptimeVal::Undef => vec![ComptimeVal::Undef; *len].into(),
                _ => return false,
            };
            match elems.get_mut(*start..start + len) {
                Some(dst) if dst.len() == src.len() => {
                    dst.clone_from_slice(&src);
                    true
                }
                _ => false,
            }
        }
        (ComptimeVal::Bytes(bytes), ComptimePathStep::Range { start, len }) if rest.is_empty() => {
            let src: Option<Shared<u8>> = match val {
                ComptimeVal::Bytes(b) => Some(b),
                ComptimeVal::Array(v) => v.iter().map(|e| e.as_int().map(|x| x as u8)).collect(),
                _ => None,
            };
            match (bytes.get_mut(*start..start + len), src) {
                (Some(dst), Some(src)) if dst.len() == src.len() => {
                    dst.copy_from_slice(&src);
                    true
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Clamp an integer value to the representable range of `(signed, bits)`.
pub fn saturate_int(v: i128, signed: bool, bits: u16) -> i128 {
    if bits == 0 {
        return 0;
    }
    if signed {
        if bits >= 128 {
            return v;
        }
        let max = (1i128 << (bits - 1)) - 1;
        let min = -(1i128 << (bits - 1));
        v.clamp(min, max)
    } else {
        if bits >= 127 {
            return v.max(0);
        }
        let max = (1i128 << bits) - 1;
        v.clamp(0, max)
    }
}

/// Whether integer `v` lies in the range of `(signed, bits)`. `v` is the
/// value itself; a `u128` value at or above 2^127, which is stored as a
/// negative `i128`, is passed through [`Sema::int_value_fits`](super::Sema::int_value_fits).
pub fn int_fits(v: i128, signed: bool, bits: u16) -> bool {
    match (signed, bits) {
        (_, 0) => v == 0,
        (true, 128..) => true,
        (false, 128..) => v >= 0,
        _ => crate::zig::types::int_bounds(signed, bits)
            .is_some_and(|(lo, hi)| (lo..=hi).contains(&v)),
    }
}

/// The value of a type with one possible value, which every value of it is
/// known to be: `void`, `u0`, a one-tag enum, and aggregates of such types.
pub fn one_possible_value(types: &TypeTable, ty: TypeId) -> Option<ComptimeVal> {
    match types.get(ty) {
        TypeKind::Void => Some(ComptimeVal::Void),
        TypeKind::Int { bits: 0, .. } => Some(ComptimeVal::Int(0)),
        TypeKind::Enum(e) if !e.non_exhaustive && e.fields.len() == 1 => {
            Some(e.fields[0].value().clone())
        }
        TypeKind::Array(a) => {
            let elem = if a.len == 0 {
                ComptimeVal::Void
            } else {
                one_possible_value(types, a.child)?
            };
            Some(ComptimeVal::Array(alloc::vec![elem; a.len as usize].into()))
        }
        TypeKind::Vector(v) if v.len == 0 => Some(ComptimeVal::Vector(Vec::new().into())),
        TypeKind::Vector(v) => {
            let elem = one_possible_value(types, v.child)?;
            Some(ComptimeVal::Vector(
                alloc::vec![elem; v.len as usize].into(),
            ))
        }
        TypeKind::Struct(s) if s.fields.iter().all(|f| !f.is_comptime) => s
            .fields
            .iter()
            .map(|f| one_possible_value(types, f.ty))
            .collect::<Option<_>>()
            .map(ComptimeVal::Struct),
        _ => None,
    }
}

/// Whether `ty` has no values, as Zig's `Type.classify` gives
/// `no_possible_value`: `noreturn`, opaque types, and aggregates holding one.
pub fn no_possible_value(types: &TypeTable, ty: TypeId) -> bool {
    match types.get(ty) {
        TypeKind::NoReturn | TypeKind::AnyOpaque | TypeKind::Opaque { .. } => true,
        TypeKind::Enum(e) => e.fields.is_empty() && !e.non_exhaustive && !types.is_unresolved(ty),
        TypeKind::ErrorSet(names) => names.is_empty() && !types.is_inferred_error_set(ty),
        TypeKind::Array(a) => a.len > 0 && no_possible_value(types, a.child),
        TypeKind::Vector(v) => v.len > 0 && no_possible_value(types, v.child),
        TypeKind::Struct(s) if !types.is_packed(ty) => {
            (s.fields.iter()).any(|f| !f.is_comptime && no_possible_value(types, f.ty))
        }
        TypeKind::Union(u) if !types.is_packed(ty) => {
            u.fields.iter().all(|f| no_possible_value(types, f.ty))
        }
        _ => false,
    }
}

/// The narrowest `(signed, bits)` holding every integer in `from..=to`, as
/// `std.math.IntFittingRange` gives it.
pub fn int_fitting_range(from: &BigInt, to: &BigInt) -> (bool, u16) {
    let signed = from.is_neg();
    let one = BigInt::from_i128(1);
    let magnitude = if signed {
        from.add(&one).neg()
    } else {
        from.clone()
    };
    let largest = magnitude.max(if to.is_neg() {
        BigInt::from_i128(0)
    } else {
        to.clone()
    });
    (signed, largest.bit_len() as u16 + u16::from(signed))
}

/// The key that orders integers `v` stored for type `ty` by value: a `u128`
/// at or above 2^127 is stored as a negative i128, which orders above every
/// other stored value and in order among the `u128` values stored so.
pub fn int_key(types: &TypeTable, v: i128, ty: TypeId) -> (bool, i128) {
    (v < 0 && types.int_info(ty) == Some((false, 128)), v)
}

/// Mask or sign-extend an integer value to fit `(signed, bits)`.
pub fn wrap_int(v: i128, signed: bool, bits: u16) -> i128 {
    if bits == 0 {
        return 0;
    }
    if bits >= 128 {
        return v;
    }
    let mask = (1u128 << bits) - 1;
    let masked = (v as u128) & mask;
    if signed {
        let sign_bit = 1u128 << (bits - 1);
        if (masked & sign_bit) != 0 {
            (masked | !mask) as i128
        } else {
            masked as i128
        }
    } else {
        masked as i128
    }
}

/// Compare two comptime values when ordered comparison makes sense.
/// Orders two numbers of types `a_ty` and `b_ty`.
pub fn cmp_comptime(
    types: &TypeTable,
    a: &ComptimeVal,
    a_ty: TypeId,
    b: &ComptimeVal,
    b_ty: TypeId,
) -> Option<Ordering> {
    match (a, b) {
        (ComptimeVal::BigInt(_), ComptimeVal::Int(_) | ComptimeVal::BigInt(_))
        | (ComptimeVal::Int(_), ComptimeVal::BigInt(_)) => {
            Some(int_value(types, a, a_ty)?.cmp(&int_value(types, b, b_ty)?))
        }
        (ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
            Some(int_key(types, *x, a_ty).cmp(&int_key(types, *y, b_ty)))
        }
        // An integer compares as its value rounded to binary128, as Zig's `order`.
        (ComptimeVal::Float(x), ComptimeVal::Float(y)) => x.compare(*y),
        (ComptimeVal::Float(x), _) => {
            x.compare(F128::from_big(&int_value(types, b, b_ty)?, Format::F128))
        }
        (_, ComptimeVal::Float(y)) => {
            F128::from_big(&int_value(types, a, a_ty)?, Format::F128).compare(*y)
        }
        _ => None,
    }
}

/// The exact value of the integer `val` of type `ty`.
pub fn int_value(types: &TypeTable, val: &ComptimeVal, ty: TypeId) -> Option<BigInt> {
    match val {
        // A `u128` value at or above 2^127 is stored as a negative `i128`.
        ComptimeVal::Int(v) if *v < 0 && types.int_info(ty) == Some((false, 128)) => {
            Some(BigInt::from_u128(*v as u128))
        }
        ComptimeVal::Int(v) => Some(BigInt::from_i128(*v)),
        ComptimeVal::BigInt(b) => Some((**b).clone()),
        _ => None,
    }
}

/// The integer type that holds a switch operand of type `ty`.
fn switch_int_ty(types: &TypeTable, ty: TypeId) -> TypeId {
    match types.get(ty) {
        TypeKind::Enum(e) => e.backing_ty,
        _ => ty,
    }
}

/// The integer a switch operand or item of type `ty` stands for: an
/// integer's or an enum tag's value, an error's code, a bool's 0 or 1.
pub fn switch_value(types: &TypeTable, val: &ComptimeVal, ty: TypeId) -> Option<BigInt> {
    match val {
        ComptimeVal::Error(e) => Some(BigInt::from_i128(i128::from(*e))),
        ComptimeVal::Bool(b) => Some(BigInt::from_i128(i128::from(*b))),
        _ => int_value(types, val, switch_int_ty(types, ty)),
    }
}

/// Whether `a` and `b`, integers of type `ty`, are equal in whichever
/// encoding each one is held.
pub fn int_eq(types: &TypeTable, ty: TypeId, a: &ComptimeVal, b: &ComptimeVal) -> bool {
    match (a, b) {
        (ComptimeVal::Int(x), ComptimeVal::Int(y)) => x == y,
        _ => int_value(types, a, ty).is_some_and(|x| int_value(types, b, ty) == Some(x)),
    }
}

/// The value of the enum or union tag `v` of type `ty`.
pub fn tag_value(types: &TypeTable, ty: TypeId, v: &ComptimeVal) -> BigInt {
    switch_value(types, v, ty).unwrap_or_else(|| match v {
        ComptimeVal::BigInt(b) => (**b).clone(),
        _ => BigInt::from_i128(v.as_int().unwrap_or(0)),
    })
}

/// The switch value `v` as a comptime value of type `ty`.
pub fn switch_comptime(types: &TypeTable, ty: TypeId, v: BigInt) -> ComptimeVal {
    match types.int_info(switch_int_ty(types, ty)) {
        Some((false, 128)) if v.fits(false, 128) => ComptimeVal::Int(v.low_u128() as i128),
        _ => ComptimeVal::from_big(v),
    }
}

/// The ranges of the non-exhaustive enum `ty`'s tag values that name no
/// field, in ascending order; `None` for any other type.
pub fn unnamed_enum_ranges(types: &TypeTable, ty: TypeId) -> Option<Vec<(BigInt, BigInt)>> {
    let TypeKind::Enum(e) = types.get(ty) else {
        return None;
    };
    if !e.non_exhaustive {
        return None;
    }
    let (signed, bits) = types.int_info(e.backing_ty)?;
    let (min, max) = BigInt::int_range(signed, bits);
    let mut named: Vec<BigInt> = (e.fields.iter())
        .map(|f| tag_value(types, ty, f.value()))
        .filter(|v| min <= *v && *v <= max)
        .collect();
    named.sort_unstable();
    named.dedup();
    let one = BigInt::from_i128(1);
    let mut ranges = Vec::new();
    let mut lo = min;
    for v in named {
        if v > lo {
            ranges.push((lo, v.sub(&one)));
        }
        lo = v.add(&one);
    }
    if lo <= max {
        ranges.push((lo, max));
    }
    Some(ranges)
}

/// A comparison fixed by one number and the other operand's type.
pub(super) fn known_number_comparison(
    types: &TypeTable,
    c: &TypedComptime,
    c_left: bool,
    other: TypeId,
    unequal: bool,
    holds: impl Fn(Ordering) -> bool,
) -> Option<bool> {
    if let ComptimeVal::Float(f) = c.val {
        if f.is_nan() && (types.is_float(other) || types.is_int(other)) {
            return Some(unequal);
        }
        let (signed, bits) = types.int_info(other)?;
        if f.is_infinite() {
            let less = f.is_sign_negative() == c_left;
            return Some(holds(if less {
                Ordering::Less
            } else {
                Ordering::Greater
            }));
        }
        if !f.is_integral() {
            return (holds(Ordering::Less) == holds(Ordering::Greater)).then_some(unequal);
        }
        return cmp_known_over_type(&f.to_big()?, c_left, signed, bits, holds);
    }
    if !types.is_int(c.ty) {
        return None;
    }
    let (signed, bits) = types.int_info(other)?;
    let n = int_value(types, &c.val, c.ty)?;
    cmp_known_over_type(&n, c_left, signed, bits, holds)
}

/// The result of comparing the integer `c` with a value of the integer
/// type (`signed`, `bits`), when every value of the type gives the same one,
/// as Zig's `compareIntsOnlyPossibleResult` decides it. `holds` maps the
/// order of the left operand to the right one to the result; `c_left`
/// puts `c` on the left.
pub fn cmp_known_over_type(
    c: &BigInt,
    c_left: bool,
    signed: bool,
    bits: u16,
    holds: impl Fn(Ordering) -> bool,
) -> Option<bool> {
    let (min, max) = BigInt::int_range(signed, bits);
    // The orders of `c` to the type's values: above those below it, equal
    // to itself in range, below those above it.
    let orders = [
        (min < *c, Ordering::Greater),
        (min <= *c && *c <= max, Ordering::Equal),
        (*c < max, Ordering::Less),
    ];
    let mut results = orders
        .into_iter()
        .filter(|&(seen, _)| seen)
        .map(|(_, o)| holds(if c_left { o } else { o.reverse() }));
    let first = results.next()?;
    results.all(|r| r == first).then_some(first)
}

/// `v` reduced to `bits` bits, two's complement when `signed`.
pub fn wrap_big(v: &BigInt, signed: bool, bits: u16) -> BigInt {
    let m = BigInt::from_i128(1).shl(u64::from(bits));
    let r = v.bitwise(&m.sub(&BigInt::from_i128(1)), |a, b| a & b);
    if signed && bits > 0 && r.bit_len() == u64::from(bits) {
        r.sub(&m)
    } else {
        r
    }
}

/// `@popCount`, `@clz`, `@ctz`, `@bitReverse` or `@byteSwap` of the
/// `bits`-bit integer `v`.
pub fn bit_builtin(name: &str, v: &BigInt, bits: u16) -> BigInt {
    let n = usize::from(bits);
    let bytes = v.to_le_bytes(n.div_ceil(8));
    let bit = |i: usize| ((bytes[i / 8] >> (i % 8)) & 1) == 1;
    let zeros = |it: &mut dyn Iterator<Item = usize>| it.take_while(|&i| !bit(i)).count();
    let from_bits = |f: &dyn Fn(usize) -> bool| {
        let mut out = vec![0u8; n.div_ceil(8)];
        for i in (0..n).filter(|&i| f(i)) {
            out[i / 8] |= 1 << (i % 8);
        }
        BigInt::from_le_bytes(&out)
    };
    match name {
        "popCount" => BigInt::from_i128((0..n).filter(|&i| bit(i)).count() as i128),
        "clz" => BigInt::from_i128(zeros(&mut (0..n).rev()) as i128),
        "ctz" => BigInt::from_i128(zeros(&mut (0..n)) as i128),
        "bitReverse" => from_bits(&|i| bit(n - 1 - i)),
        _ => from_bits(&|i| bit((n / 8 - 1 - i / 8) * 8 + i % 8)),
    }
}

/// The integer `v` as a value of type `ty`, wrapped to its width when
/// `wrap`; `None` when `ty` cannot represent it.
pub fn int_of_type(types: &TypeTable, v: &BigInt, ty: TypeId, wrap: bool) -> Option<ComptimeVal> {
    let Some((signed, bits)) = types.int_info(ty) else {
        return Some(ComptimeVal::from_big(v.clone()));
    };
    if !wrap && !v.fits(signed, bits) {
        return None;
    }
    let v = wrap_big(v, signed, bits);
    // A `u128` value at or above 2^127 is stored as a negative `i128`.
    Some(match bits {
        ..=128 => ComptimeVal::Int(v.low_u128() as i128),
        _ => ComptimeVal::from_big(v),
    })
}

/// Serialize a concrete `ComptimeVal` of runtime type `ty` into little-endian bytes and relocations.
/// Returns `None` if a symbolic address would need a relocation between bytes.
pub fn serialize_comptime(
    types: &TypeTable,
    heap: &ComptimeHeap,
    ty: TypeId,
    val: &ComptimeVal,
    out: &mut Vec<u8>,
    relocs: &mut Vec<HirReloc>,
) -> Option<()> {
    let mut unaligned = false;
    let (start, count) = (out.len(), relocs.len());
    let mut dst = Relocations {
        entries: relocs,
        base_bits: 0,
        unaligned: &mut unaligned,
    };
    serialize_image(types, heap, ty, val, out, &mut dst);
    if unaligned {
        out.truncate(start);
        relocs.truncate(count);
        return None;
    }
    Some(())
}

/// A packed field may start within a byte. Only the final address of a
/// pointer in the enclosing object needs to be byte-aligned.
struct Relocations<'a> {
    entries: &'a mut Vec<HirReloc>,
    base_bits: usize,
    unaligned: &'a mut bool,
}

impl Relocations<'_> {
    fn at_bit(&mut self, offset: usize) -> Relocations<'_> {
        Relocations {
            entries: self.entries,
            base_bits: self.base_bits + offset,
            unaligned: self.unaligned,
        }
    }

    fn nested<'a>(&'a mut self, entries: &'a mut Vec<HirReloc>) -> Relocations<'a> {
        Relocations {
            entries,
            base_bits: 0,
            unaligned: self.unaligned,
        }
    }

    fn push(&mut self, mut r: HirReloc) {
        if !self.base_bits.is_multiple_of(8) {
            *self.unaligned = true;
            return;
        }
        let (HirReloc::Bytes { offset, .. }
        | HirReloc::Global { offset, .. }
        | HirReloc::Fn { offset, .. }
        | HirReloc::ExternFn { offset, .. }) = &mut r;
        *offset += self.base_bits / 8;
        self.entries.push(r);
    }
}

fn serialize_image(
    types: &TypeTable,
    heap: &ComptimeHeap,
    ty: TypeId,
    val: &ComptimeVal,
    out: &mut Vec<u8>,
    relocs: &mut Relocations<'_>,
) {
    let base = out.len();
    let sz = types.size_of(ty) as usize;
    if sz == 0 {
        return;
    }
    out.resize(base + sz, 0);
    write_comptime_at(types, heap, ty, val, base, out, relocs);
}

fn write_comptime_at(
    types: &TypeTable,
    heap: &ComptimeHeap,
    ty: TypeId,
    val: &ComptimeVal,
    off: usize,
    out: &mut [u8],
    relocs: &mut Relocations<'_>,
) {
    let sz = types.size_of(ty) as usize;
    if sz == 0 || matches!(val, ComptimeVal::Undef | ComptimeVal::Void) {
        return;
    }
    match types.get(ty).clone() {
        TypeKind::Bool => {
            if let ComptimeVal::Bool(b) = val {
                out[off] = u8::from(*b);
            }
        }
        TypeKind::Int { signed, bits } if bits > 128 => {
            let v = int_value(types, val, ty).unwrap_or_else(|| BigInt::from_i128(0));
            let le = wrap_big(&v, signed, bits).to_le_bytes(sz);
            out[off..off + sz].copy_from_slice(&le);
        }
        TypeKind::Int { signed, bits } => {
            let iv = val.as_int().unwrap_or(0);
            let w = wrap_int(iv, signed, bits) as u128;
            let le = w.to_le_bytes();
            let n = sz.min(16);
            out[off..off + n].copy_from_slice(&le[..n]);
        }
        TypeKind::Float { bits } => {
            let n = usize::from(bits / 8);
            let image = float_image(val, bits).to_le_bytes();
            out[off..off + n].copy_from_slice(&image[..n]);
        }
        TypeKind::AnyError | TypeKind::ErrorSet(_) => {
            let code = match val {
                ComptimeVal::Error(e) => *e,
                ComptimeVal::Int(i) => *i as u16,
                _ => 0,
            };
            out[off..off + 2].copy_from_slice(&code.to_le_bytes());
        }
        TypeKind::Enum(e) => {
            write_comptime_at(types, heap, e.backing_ty, val, off, out, relocs);
        }
        TypeKind::Pointer(p) => match p.size {
            PtrSize::One | PtrSize::Many | PtrSize::C => {
                write_ptr_at(types, heap, p.child, val, off, out, relocs);
            }
            PtrSize::Slice => {
                match val {
                    ComptimeVal::Slice {
                        ptr: ComptimePtr::Slot { slot, path, offset },
                        len,
                    } => {
                        write_slot_slice_at(
                            types, heap, p.child, p.sentinel, *slot, path, *offset, *len, off, out,
                            relocs,
                        );
                    }
                    ComptimeVal::Slice { ptr, len } => {
                        write_ptr_at(
                            types,
                            heap,
                            p.child,
                            &ComptimeVal::Ptr(ptr.clone()),
                            off,
                            out,
                            relocs,
                        );
                        let psz = types.target.ptr_width_bytes();
                        let len_b = (*len as u64).to_le_bytes();
                        out[off + psz..off + 2 * psz].copy_from_slice(&len_b[..psz]);
                    }
                    ComptimeVal::Bytes(b) => {
                        let mut data = b.to_vec();
                        if let Some(s) = p.sentinel.and_then(|s| types.sentinel_val(s).as_int()) {
                            data.push(s as u8);
                        }
                        relocs.push(HirReloc::Bytes {
                            offset: off,
                            bytes: data,
                            align: types.align_of(p.child).max(1) as usize,
                            addend: 0,
                            sub_relocs: Vec::new(),
                        });
                        let psz = types.target.ptr_width_bytes();
                        let len_b = (b.len() as u64).to_le_bytes();
                        out[off + psz..off + 2 * psz].copy_from_slice(&len_b[..psz]);
                    }
                    ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                        let total = match heap.read_path(types, *slot, path) {
                            Some(ComptimeVal::Array(a)) => a.len().saturating_sub(*offset),
                            Some(ComptimeVal::Bytes(b)) => b.len().saturating_sub(*offset),
                            _ => 0,
                        };
                        write_slot_slice_at(
                            types, heap, p.child, p.sentinel, *slot, path, *offset, total, off,
                            out, relocs,
                        );
                    }
                    ComptimeVal::Ptr(ptr) => {
                        // Coercion from `*[N]T` to `[]T`.
                        write_ptr_at(
                            types,
                            heap,
                            p.child,
                            &ComptimeVal::Ptr(ptr.clone()),
                            off,
                            out,
                            relocs,
                        );
                        let len = match ptr {
                            ComptimePtr::Bytes { bytes, offset, .. } => {
                                bytes.len().saturating_sub(*offset)
                            }
                            ComptimePtr::Const { val: inner, .. } => match inner.as_ref() {
                                ComptimeVal::Bytes(b) => b.len(),
                                ComptimeVal::Array(a) => a.len(),
                                _ => 0,
                            },
                            _ => 0,
                        };
                        let psz = types.target.ptr_width_bytes();
                        let len_b = (len as u64).to_le_bytes();
                        out[off + psz..off + 2 * psz].copy_from_slice(&len_b[..psz]);
                    }
                    _ => {}
                }
            }
        },
        TypeKind::Array(a) => {
            let elem_sz = types.size_of(a.child) as usize;
            match val {
                ComptimeVal::Bytes(b) => {
                    for (i, &byte) in b.iter().enumerate().take(a.len as usize) {
                        if elem_sz == 1 {
                            out[off + i] = byte;
                        } else {
                            write_comptime_at(
                                types,
                                heap,
                                a.child,
                                &ComptimeVal::Int(i128::from(byte)),
                                off + i * elem_sz,
                                out,
                                relocs,
                            );
                        }
                    }
                }
                ComptimeVal::Array(elems) => {
                    for (i, e) in elems.iter().enumerate().take(a.len as usize) {
                        write_comptime_at(types, heap, a.child, e, off + i * elem_sz, out, relocs);
                    }
                }
                _ => {}
            }
            if let Some(sent) = a.sentinel {
                write_comptime_at(
                    types,
                    heap,
                    a.child,
                    types.sentinel_val(sent),
                    off + (a.len as usize) * elem_sz,
                    out,
                    relocs,
                );
            }
        }
        TypeKind::Vector(v) => {
            let elem_sz = types.size_of(v.child) as usize;
            let packed = types.packed_lanes(ty);
            if let ComptimeVal::Vector(elems) | ComptimeVal::Array(elems) = val {
                for (i, e) in elems.iter().enumerate().take(v.len as usize) {
                    let Some(w) = packed else {
                        write_comptime_at(types, heap, v.child, e, off + i * elem_sz, out, relocs);
                        continue;
                    };
                    let mut lane = alloc::vec![0u8; elem_sz];
                    let mut field = relocs.at_bit(off * 8 + i * w as usize);
                    write_comptime_at(types, heap, v.child, e, 0, &mut lane, &mut field);
                    for b in 0..w as usize {
                        let bit = (lane[b / 8] >> (b % 8)) & 1;
                        let at = off * 8 + i * w as usize + b;
                        out[at / 8] |= bit << (at % 8);
                    }
                }
            }
        }
        TypeKind::Optional(child) => {
            if types.optional_null_is_zero(child) {
                match val {
                    ComptimeVal::Optional(None) | ComptimeVal::Null => {}
                    ComptimeVal::Optional(Some(inner)) => {
                        write_comptime_at(types, heap, child, inner, off, out, relocs);
                    }
                    other => write_comptime_at(types, heap, child, other, off, out, relocs),
                }
            } else {
                let flag_off = types.optional_flag_offset(child) as usize;
                match val {
                    ComptimeVal::Optional(Some(inner)) => {
                        write_comptime_at(types, heap, child, inner, off, out, relocs);
                        out[off + flag_off] = 1;
                    }
                    ComptimeVal::Optional(None) | ComptimeVal::Null => {
                        out[off + flag_off] = 0;
                    }
                    other => {
                        write_comptime_at(types, heap, child, other, off, out, relocs);
                        out[off + flag_off] = 1;
                    }
                }
            }
        }
        TypeKind::ErrorUnion { payload, .. } => {
            let psz = types.size_of(payload) as usize;
            let poff = types.error_union_payload_offset(payload) as usize;
            match val {
                ComptimeVal::ErrorUnion(Err(code)) | ComptimeVal::Error(code) => {
                    out[off..off + 2].copy_from_slice(&code.to_le_bytes());
                }
                ComptimeVal::ErrorUnion(Ok(inner)) => {
                    out[off..off + 2].copy_from_slice(&0u16.to_le_bytes());
                    if psz > 0 {
                        write_comptime_at(types, heap, payload, inner, off + poff, out, relocs);
                    }
                }
                other => {
                    out[off..off + 2].copy_from_slice(&0u16.to_le_bytes());
                    if psz > 0 {
                        write_comptime_at(types, heap, payload, other, off + poff, out, relocs);
                    }
                }
            }
        }
        TypeKind::Struct(s) => {
            if let ComptimeVal::Struct(vals) = val {
                if s.layout == ContainerLayout::Packed {
                    let mut buf = Vec::new();
                    for (f, v) in s.fields.iter().zip(vals) {
                        if f.is_comptime || f.bit_width == 0 {
                            continue;
                        }
                        let start = f.bit_offset as usize;
                        let width = f.bit_width as usize;
                        if start + width > sz * 8 || width > types.size_of(f.ty) as usize * 8 {
                            continue;
                        }
                        if start.is_multiple_of(8) && width == types.size_of(f.ty) as usize * 8 {
                            write_comptime_at(types, heap, f.ty, v, off + start / 8, out, relocs);
                        } else {
                            buf.clear();
                            let mut field = relocs.at_bit(off * 8 + start);
                            serialize_image(types, heap, f.ty, v, &mut buf, &mut field);
                            copy_field_bits(&buf, 0, &mut out[off..off + sz], start, width);
                        }
                    }
                } else {
                    for (f, fv) in s.fields.iter().zip(vals.iter()) {
                        if f.is_comptime {
                            continue;
                        }
                        write_comptime_at(
                            types,
                            heap,
                            f.ty,
                            fv,
                            off + f.offset as usize,
                            out,
                            relocs,
                        );
                    }
                }
            }
        }
        TypeKind::Union(u) => {
            if let ComptimeVal::Union { field_idx, payload } = val {
                if let (Some((tag_ty, at)), Some(f)) = (u.stored_tag(), u.fields.get(*field_idx)) {
                    write_comptime_at(types, heap, tag_ty, f.tag(), off + at as usize, out, relocs);
                }
                if let Some(f) = u.fields.get(*field_idx) {
                    write_comptime_at(
                        types,
                        heap,
                        f.ty,
                        payload,
                        off + u.payload_offset as usize,
                        out,
                        relocs,
                    );
                }
            }
        }
        _ => {}
    }
}

/// The constant global and byte offset of a place in a constant slot that
/// has been lowered.
fn const_place_global(
    types: &TypeTable,
    heap: &ComptimeHeap,
    slot: u32,
    path: &[ComptimePathStep],
    offset: usize,
) -> Option<(GlobalId, i64)> {
    let gid = heap.const_global(slot)?;
    Some((gid, heap.place_offset(types, slot, path, offset)?))
}

#[allow(clippy::too_many_arguments)]
fn write_slot_slice_at(
    types: &TypeTable,
    heap: &ComptimeHeap,
    elem_ty: TypeId,
    sentinel: Option<Sentinel>,
    slot: u32,
    path: &[ComptimePathStep],
    elem_offset: usize,
    len: usize,
    off: usize,
    out: &mut [u8],
    relocs: &mut Relocations<'_>,
) {
    if let Some((target, addend)) = const_place_global(types, heap, slot, path, elem_offset) {
        relocs.push(HirReloc::Global {
            offset: off,
            target,
            addend,
        });
        let psz = types.target.ptr_width_bytes();
        let len_b = (len as u64).to_le_bytes();
        out[off + psz..off + 2 * psz].copy_from_slice(&len_b[..psz]);
        return;
    }
    let elem_sz = types.size_of(elem_ty) as usize;
    let total_elems = len + usize::from(sentinel.is_some());
    let mut sub_bytes = vec![0u8; total_elems * elem_sz];
    let mut sub_relocs = Vec::new();
    let mut nested = relocs.nested(&mut sub_relocs);
    if let Some(base) = heap.read_path(types, slot, path) {
        match base {
            ComptimeVal::Bytes(b) => {
                let end = (elem_offset + len).min(b.len());
                for (i, &byte) in b.get(elem_offset..end).unwrap_or(&[]).iter().enumerate() {
                    if elem_sz == 1 {
                        sub_bytes[i] = byte;
                    } else {
                        write_comptime_at(
                            types,
                            heap,
                            elem_ty,
                            &ComptimeVal::Int(i128::from(byte)),
                            i * elem_sz,
                            &mut sub_bytes,
                            &mut nested,
                        );
                    }
                }
            }
            ComptimeVal::Array(elems) => {
                let end = (elem_offset + len).min(elems.len());
                for (i, e) in elems
                    .get(elem_offset..end)
                    .unwrap_or(&[])
                    .iter()
                    .enumerate()
                {
                    write_comptime_at(
                        types,
                        heap,
                        elem_ty,
                        e,
                        i * elem_sz,
                        &mut sub_bytes,
                        &mut nested,
                    );
                }
            }
            _ => {}
        }
    }
    if let Some(sent) = sentinel {
        write_comptime_at(
            types,
            heap,
            elem_ty,
            types.sentinel_val(sent),
            len * elem_sz,
            &mut sub_bytes,
            &mut nested,
        );
    }
    relocs.push(HirReloc::Bytes {
        offset: off,
        bytes: sub_bytes,
        align: types.align_of(elem_ty).max(1) as usize,
        addend: 0,
        sub_relocs,
    });
    let psz = types.target.ptr_width_bytes();
    let len_b = (len as u64).to_le_bytes();
    out[off + psz..off + 2 * psz].copy_from_slice(&len_b[..psz]);
}

fn write_ptr_at(
    types: &TypeTable,
    heap: &ComptimeHeap,
    pointee_ty: TypeId,
    val: &ComptimeVal,
    off: usize,
    out: &mut [u8],
    relocs: &mut Relocations<'_>,
) {
    match val {
        ComptimeVal::Ptr(ComptimePtr::Global { id, offset }) => {
            relocs.push(HirReloc::Global {
                offset: off,
                target: *id,
                addend: *offset,
            });
        }
        ComptimeVal::Ptr(ComptimePtr::Fn(id)) | ComptimeVal::FnConcrete(id) => {
            relocs.push(HirReloc::Fn {
                offset: off,
                target: *id,
            });
        }
        ComptimeVal::Ptr(ComptimePtr::ExternFn(id)) | ComptimeVal::ExternFn(id) => {
            relocs.push(HirReloc::ExternFn {
                offset: off,
                target: *id,
            });
        }
        ComptimeVal::Ptr(ptr @ ComptimePtr::Bytes { .. }) => {
            let (data, at) = ptr.byte_object().unwrap_or_default();
            relocs.push(HirReloc::Bytes {
                offset: off,
                bytes: data,
                align: 1,
                addend: at as i64,
                sub_relocs: Vec::new(),
            });
        }
        ComptimeVal::Bytes(b) => {
            let mut data = b.to_vec();
            data.push(0);
            relocs.push(HirReloc::Bytes {
                offset: off,
                bytes: data,
                align: 1,
                addend: 0,
                sub_relocs: Vec::new(),
            });
        }
        ComptimeVal::Ptr(ComptimePtr::Const { val: inner, ty }) => {
            let mut sub_bytes = Vec::new();
            let mut sub_relocs = Vec::new();
            serialize_image(
                types,
                heap,
                *ty,
                inner,
                &mut sub_bytes,
                &mut relocs.nested(&mut sub_relocs),
            );
            relocs.push(HirReloc::Bytes {
                offset: off,
                bytes: sub_bytes,
                align: types.align_of(*ty).max(1) as usize,
                addend: 0,
                sub_relocs,
            });
        }
        ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
            if let Some((target, addend)) = const_place_global(types, heap, *slot, path, *offset) {
                relocs.push(HirReloc::Global {
                    offset: off,
                    target,
                    addend,
                });
                return;
            }
            let mut full_path = path.clone();
            if *offset > 0 {
                full_path.push(ComptimePathStep::Index(*offset));
            }
            if let Some(inner) = heap.read_path(types, *slot, &full_path) {
                let ser_ty = if pointee_ty != TypeId::ANYOPAQUE && types.size_of(pointee_ty) > 0 {
                    pointee_ty
                } else {
                    heap.slot_ty(*slot).unwrap_or(pointee_ty)
                };
                let mut sub_bytes = Vec::new();
                let mut sub_relocs = Vec::new();
                serialize_image(
                    types,
                    heap,
                    ser_ty,
                    &inner,
                    &mut sub_bytes,
                    &mut relocs.nested(&mut sub_relocs),
                );
                relocs.push(HirReloc::Bytes {
                    offset: off,
                    bytes: sub_bytes,
                    align: types.align_of(ser_ty).max(1) as usize,
                    addend: 0,
                    sub_relocs,
                });
            }
        }
        ComptimeVal::Int(addr) | ComptimeVal::Ptr(ComptimePtr::Address(addr)) => {
            let psz = types.target.ptr_width_bytes();
            let ab = (*addr as u64).to_le_bytes();
            out[off..off + psz].copy_from_slice(&ab[..psz]);
        }
        _ => {}
    }
}

/// Copy a packed field into zeroed bits without the padding of its ABI type.
fn copy_field_bits(src: &[u8], mut from: usize, dst: &mut [u8], mut to: usize, mut n: usize) {
    while n > 0 {
        let width = n.min(8 - from % 8).min(8 - to % 8);
        let bits = src[from / 8] >> (from % 8);
        dst[to / 8] |= (bits & (u8::MAX >> (8 - width))) << (to % 8);
        from += width;
        to += width;
        n -= width;
    }
}

fn unpack_field_bits(types: &TypeTable, ty: TypeId, bits: u128) -> Option<ComptimeVal> {
    Some(match types.get(ty) {
        TypeKind::Void => ComptimeVal::Void,
        TypeKind::Bool => ComptimeVal::Bool(bits & 1 != 0),
        TypeKind::Int { signed, bits: w } => ComptimeVal::Int(wrap_int(bits as i128, *signed, *w)),
        TypeKind::Float { bits: w } => ComptimeVal::Float(float_from_image(bits, *w)),
        // A pointer read from bytes is the address they hold, as `@ptrFromInt`.
        TypeKind::Pointer(p) if p.size != PtrSize::Slice => ComptimeVal::Int(bits as i128),
        _ => return None,
    })
}

/// The value of type `ty` whose bytes are `bytes`, the inverse of
/// [`serialize_comptime`] for a type that holds no pointer to an object.
pub fn deserialize_comptime(types: &TypeTable, ty: TypeId, bytes: &[u8]) -> Option<ComptimeVal> {
    let b = bytes.get(..types.size_of(ty) as usize)?;
    let elems = |child: TypeId, len: u32| -> Option<Shared<ComptimeVal>> {
        let esz = types.size_of(child) as usize;
        (0..len as usize)
            .map(|i| deserialize_comptime(types, child, b.get(i * esz..)?))
            .collect()
    };
    match types.get(ty) {
        TypeKind::Array(a) => elems(a.child, u32::try_from(a.len).ok()?).map(ComptimeVal::Array),
        TypeKind::Vector(v) => match types.packed_lanes(ty) {
            Some(w) => (0..v.len as usize)
                .map(|i| {
                    let mut lane = alloc::vec![0u8; types.size_of(v.child) as usize];
                    for k in 0..w as usize {
                        let at = i * w as usize + k;
                        lane[k / 8] |= ((b[at / 8] >> (at % 8)) & 1) << (k % 8);
                    }
                    deserialize_comptime(types, v.child, &lane)
                })
                .collect::<Option<_>>()
                .map(ComptimeVal::Vector),
            None => elems(v.child, v.len).map(ComptimeVal::Vector),
        },
        TypeKind::AnyError | TypeKind::ErrorSet(_) => {
            Some(ComptimeVal::Error(u16::from_le_bytes([b[0], b[1]])))
        }
        TypeKind::Enum(e) => deserialize_comptime(types, e.backing_ty, b),
        TypeKind::Struct(s) if s.layout == ContainerLayout::Packed => {
            let mut vals = Vec::with_capacity(s.fields.len());
            for f in &s.fields {
                if f.is_comptime {
                    return None;
                }
                let mut field = alloc::vec![0; types.size_of(f.ty) as usize];
                if f.bit_offset as usize + f.bit_width as usize > b.len() * 8
                    || f.bit_width as usize > field.len() * 8
                {
                    return None;
                }
                copy_field_bits(
                    b,
                    f.bit_offset as usize,
                    &mut field,
                    0,
                    f.bit_width as usize,
                );
                vals.push(deserialize_comptime(types, f.ty, &field)?);
            }
            Some(ComptimeVal::Struct(vals.into()))
        }
        TypeKind::Union(u)
            if matches!(u.layout, ContainerLayout::Packed | ContainerLayout::Extern) =>
        {
            let width = types.bit_size_of(ty);
            let full = |f: &UnionFieldInfo| types.bit_size_of(f.ty) == width;
            let idx = (u.fields.iter().position(|f| full(f) && types.is_int(f.ty)))
                .or_else(|| u.fields.iter().position(full))?;
            let payload = Box::new(deserialize_comptime(types, u.fields[idx].ty, b)?);
            Some(ComptimeVal::Union {
                field_idx: idx,
                payload,
            })
        }
        TypeKind::Struct(s) if s.layout != ContainerLayout::Packed => (s.fields.iter())
            .map(|f| match f.is_comptime {
                true => None,
                false => deserialize_comptime(types, f.ty, b.get(f.offset as usize..)?),
            })
            .collect::<Option<_>>()
            .map(ComptimeVal::Struct),
        TypeKind::Int { signed, bits } if *bits > 128 => {
            let v = wrap_big(&BigInt::from_le_bytes(b), *signed, *bits);
            Some(ComptimeVal::from_big(v))
        }
        TypeKind::Optional(c) => {
            let some = match types.optional_null_is_zero(*c) {
                true if types.is_slice(*c) => b
                    .get(..types.target.ptr_width_bytes())?
                    .iter()
                    .any(|&x| x != 0),
                true => b.iter().any(|&x| x != 0),
                false => *b.get(types.optional_flag_offset(*c) as usize)? != 0,
            };
            let payload = match some {
                true => Some(Box::new(deserialize_comptime(types, *c, b)?)),
                false => None,
            };
            Some(ComptimeVal::Optional(payload))
        }
        _ if b.len() <= 16 => {
            let mut le = [0u8; 16];
            le[..b.len()].copy_from_slice(b);
            unpack_field_bits(types, ty, u128::from_le_bytes(le))
        }
        _ => None,
    }
}

/// The format of the float type `ty`, of the element type of a vector `ty`,
/// or binary128 for `comptime_float`.
pub fn float_format(types: &TypeTable, ty: TypeId) -> Format {
    let bits = scalar_float_bits(types, ty);
    let fmt = Format::of_bits(bits).unwrap_or(Format::F128);
    match bits {
        80 if types.target.is_x86_64() => fmt.with_nan_rules(NanRules::X87),
        80 | 128 => fmt.with_nan_rules(NanRules::CompilerRt),
        32 | 64 if types.target.is_x86_64() => fmt.with_nan_rules(NanRules::Sse),
        32 | 64 => fmt.with_nan_rules(NanRules::Arm),
        _ => fmt,
    }
}

/// The width of the float type `ty`, or of a vector `ty`'s elements; a
/// `comptime_float` is an `f128`.
fn scalar_float_bits(types: &TypeTable, ty: TypeId) -> u16 {
    match types.get(ty) {
        TypeKind::Vector(vt) => scalar_float_bits(types, vt.child),
        TypeKind::Float { bits } => *bits,
        _ => 128,
    }
}

/// `v` of the float type `from` converted to `to` as Zig's code for the
/// target converts it: compiler-rt's routines keep a NaN signaling.
pub fn convert_float(types: &TypeTable, v: F128, from: TypeId, to: TypeId) -> F128 {
    let (fb, tb) = (scalar_float_bits(types, from), scalar_float_bits(types, to));
    let (ff, tf) = (float_format(types, from), float_format(types, to));
    match crate::zig::rt_routines::conversion(fb, tb, types.target) {
        Some(_) => v.to_format(tf),
        None => v.convert(ff, tf),
    }
}

/// `v` rounded to the float type `ty`, or to the element type of a vector `ty`.
pub fn round_float(types: &TypeTable, ty: TypeId, v: F128) -> F128 {
    v.to_format(float_format(types, ty))
}

/// The storage image of the float or integer `val` as a float of `bits`
/// bits, in the low bits: IEEE binary16, 32, 64 or 128, or the x87 extended
/// format for 80.
fn float_image(val: &ComptimeVal, bits: u16) -> u128 {
    let fmt = Format::of_bits(bits).unwrap_or(Format::F128);
    val.to_float(fmt).unwrap_or(F128::ZERO).image(fmt)
}

/// The value whose storage image as a float of `bits` bits is `image`, the
/// inverse of [`float_image`].
fn float_from_image(image: u128, bits: u16) -> F128 {
    F128::from_image(image, Format::of_bits(bits).unwrap_or(Format::F128))
}

/// Adds element `i` of an array or vector to `path`, the path to it: an
/// element of a range is one of the array that holds it.
pub fn push_elem(path: &mut Vec<ComptimePathStep>, i: usize) {
    let start = match path.last() {
        Some(&ComptimePathStep::Range { start, .. }) => {
            path.pop();
            start
        }
        _ => 0,
    };
    path.push(ComptimePathStep::Index(start.saturating_add(i)));
}

/// Create a default zero/undef comptime value for any runtime type.
pub fn default_undef_val(types: &TypeTable, ty: TypeId) -> ComptimeVal {
    match types.get(ty).clone() {
        TypeKind::Void => ComptimeVal::Void,
        TypeKind::Bool => ComptimeVal::Bool(false),
        TypeKind::Int { .. } | TypeKind::Enum(_) => ComptimeVal::Int(0),
        TypeKind::Float { .. } => ComptimeVal::Float(F128::ZERO),
        TypeKind::AnyError | TypeKind::ErrorSet(_) => ComptimeVal::Error(0),
        TypeKind::Optional(_) => ComptimeVal::Optional(None),
        TypeKind::ErrorUnion { payload, .. } => {
            ComptimeVal::ErrorUnion(Ok(Box::new(default_undef_val(types, payload))))
        }
        TypeKind::Array(a) => {
            if a.child == TypeId::U8 {
                ComptimeVal::Bytes(vec![0u8; a.len as usize].into())
            } else {
                let mut v = Vec::with_capacity(a.len as usize);
                for _ in 0..a.len {
                    v.push(default_undef_val(types, a.child));
                }
                ComptimeVal::Array(v.into())
            }
        }
        TypeKind::Vector(v) => {
            let mut elems = Vec::with_capacity(v.len as usize);
            for _ in 0..v.len {
                elems.push(default_undef_val(types, v.child));
            }
            ComptimeVal::Vector(elems.into())
        }
        TypeKind::Struct(s) => {
            let mut fields = Vec::with_capacity(s.fields.len());
            for f in &s.fields {
                fields.push(default_undef_val(types, f.ty));
            }
            ComptimeVal::Struct(fields.into())
        }
        TypeKind::Union(u) => {
            let payload = u
                .fields
                .first()
                .map(|f| default_undef_val(types, f.ty))
                .unwrap_or(ComptimeVal::Void);
            ComptimeVal::Union {
                field_idx: 0,
                payload: Box::new(payload),
            }
        }
        TypeKind::Pointer(p) if p.size == PtrSize::Slice => ComptimeVal::Slice {
            ptr: ComptimePtr::Null,
            len: 0,
        },
        TypeKind::Pointer(_) => ComptimeVal::Ptr(ComptimePtr::Null),
        _ => ComptimeVal::Undef,
    }
}
