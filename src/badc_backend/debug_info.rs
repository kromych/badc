//! A front end's objects as the c5 type tags of `Symbol`, `StructField` and
//! `VariableInfo` describe them to the DWARF writer and the VM debugger.

use alloc::vec::Vec;

use crate::badc_codegen::program::VariableInfo;
use crate::badc_codegen::symbol::{FnParams, Symbol};
use crate::badc_codegen::types::StructField;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{MAX_PTR_LEVELS, UNSIGNED_BIT, VOID_BIT, ptr_depth_of};

pub(crate) const VOID_TAG: i64 = (Ty::Char as i64) | VOID_BIT;

pub(crate) const VOID_PTR: i64 = VOID_TAG + Ty::Ptr as i64;

/// Derivations followed before a type counts as cyclic.
const MAX_STEPS: u32 = 64;

pub(crate) fn int_tag(bytes: u64, signed: bool) -> i64 {
    let base = match bytes {
        1 => Ty::Char,
        2 => Ty::Short,
        4 => Ty::Int,
        _ => Ty::LongLong,
    } as i64;
    if signed { base } else { base | UNSIGNED_BIT }
}

/// `leaf` with `depth` more pointer levels, at most [`MAX_PTR_LEVELS`].
pub(crate) fn add_ptr_levels_clamped(leaf: i64, depth: i64) -> i64 {
    let room = (MAX_PTR_LEVELS - ptr_depth_of(leaf)).max(0);
    leaf + depth.clamp(0, room) * Ty::Ptr as i64
}

/// `(array_size, inner_array_size, array_dims)` of dimensions `dims`,
/// outermost first; -1, unknown size, when one is unknown or zero.
pub(crate) fn pack_array_dims(dims: Vec<i64>) -> (i64, i64, Vec<i64>) {
    if dims.is_empty() {
        return (0, 0, Vec::new());
    }
    let total = (dims.iter().all(|&d| d > 0))
        .then(|| dims.iter().try_fold(1i64, |acc, &d| acc.checked_mul(d)))
        .flatten();
    match total {
        None => (-1, 0, Vec::new()),
        Some(total) if dims.len() == 1 => (total, 0, Vec::new()),
        Some(total) => (total, dims[dims.len() - 1], dims),
    }
}

/// A function type: its return type (`None` for `void`) and parameters,
/// each with whether it is passed by reference.
pub(crate) struct FnShape<Id> {
    pub ret: Option<Id>,
    pub params: Vec<(Id, bool)>,
    pub variadic: bool,
}

/// One derivation of a front end's type; each builds the variants it has.
#[cfg_attr(
    not(all(
        feature = "modula2",
        feature = "hare",
        feature = "c3",
        feature = "zig",
        feature = "fortran"
    )),
    allow(dead_code)
)]
pub(crate) enum Shape<Id> {
    Pointer(Id),
    Array(Id, Option<u64>),
    /// An array of the given length of the type the tag names.
    TagArray(i64, u64),
    Function(FnShape<Id>),
    FunctionPointer(FnShape<Id>),
    /// A scalar, aggregate or enumeration, which a tag names.
    Leaf(i64),
}

pub(crate) trait TypeShapes {
    type Id: Copy;
    fn shape(&self, id: Self::Id) -> Shape<Self::Id>;
}

/// An object's tag (an array's element's), array extent, and for a
/// function pointer the levels down to the function and its parameter
/// tags; its tag is the return type's with those levels, as in C.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ObjectType {
    pub tag: i64,
    pub array_size: i64,
    pub inner_array_size: i64,
    pub array_dims: Vec<i64>,
    pub fn_ptr_indirection: i64,
    pub params: Vec<i64>,
    pub variadic: bool,
}

impl ObjectType {
    fn leaf(tag: i64) -> Self {
        ObjectType {
            tag,
            ..Default::default()
        }
    }

    pub(crate) fn of<T: TypeShapes>(t: &T, id: T::Id) -> Self {
        Self::object(t, id, 0)
    }

    /// A pointer to an object of type `id`, as passed by reference.
    pub(crate) fn pointer_to<T: TypeShapes>(t: &T, id: T::Id) -> Self {
        Self::pointed(t, id, 1, 0)
    }

    fn object<T: TypeShapes>(t: &T, id: T::Id, rec: u32) -> Self {
        let mut dims = Vec::new();
        let mut cur = id;
        let mut ty = None;
        for _ in 0..MAX_STEPS {
            match t.shape(cur) {
                Shape::Array(elem, len) => {
                    dims.push(len.and_then(|n| i64::try_from(n).ok()).unwrap_or(-1));
                    cur = elem;
                }
                Shape::TagArray(tag, len) => {
                    dims.push(i64::try_from(len).unwrap_or(-1));
                    ty = Some(Self::leaf(tag));
                    break;
                }
                _ => {
                    ty = Some(Self::pointed(t, cur, 0, rec));
                    break;
                }
            }
        }
        let mut ty = ty.unwrap_or_else(|| Self::leaf(VOID_TAG));
        (ty.array_size, ty.inner_array_size, ty.array_dims) = pack_array_dims(dims);
        ty
    }

    /// `depth` pointer levels over `cur`; an array below a pointer counts
    /// as its element.
    fn pointed<T: TypeShapes>(t: &T, mut cur: T::Id, mut depth: i64, rec: u32) -> Self {
        if rec >= MAX_STEPS {
            return Self::leaf(VOID_PTR);
        }
        for _ in 0..MAX_STEPS {
            match t.shape(cur) {
                Shape::Pointer(next) => {
                    depth += 1;
                    cur = next;
                }
                Shape::Array(elem, _) => cur = elem,
                Shape::TagArray(tag, _) | Shape::Leaf(tag) => {
                    return Self::leaf(add_ptr_levels_clamped(tag, depth));
                }
                Shape::Function(f) => return Self::function(t, f, depth, rec),
                Shape::FunctionPointer(f) => return Self::function(t, f, depth + 1, rec),
            }
        }
        Self::leaf(VOID_PTR)
    }

    fn function<T: TypeShapes>(t: &T, f: FnShape<T::Id>, depth: i64, rec: u32) -> Self {
        let tag_of = |id, by_ref| Self::pointed(t, id, i64::from(by_ref), rec + 1).tag;
        let ret = f.ret.map_or(VOID_TAG, |r| tag_of(r, false));
        ObjectType {
            tag: add_ptr_levels_clamped(ret, depth),
            fn_ptr_indirection: depth,
            params: (f.params.into_iter())
                .map(|(p, by_ref)| tag_of(p, by_ref))
                .collect(),
            variadic: f.variadic,
            ..Default::default()
        }
    }

    fn fn_params(&self) -> FnParams {
        FnParams {
            types: self.params.clone(),
            variadic: self.variadic,
            prototyped: true,
            ..Default::default()
        }
    }

    pub(crate) fn apply_to_field(&self, sf: &mut StructField) {
        sf.ty = self.tag;
        sf.array_size = self.array_size;
        sf.inner_array_size = self.inner_array_size;
        sf.array_dims = self.array_dims.clone();
        sf.fn_ptr_indirection = self.fn_ptr_indirection;
        sf.fn_type.params = self.fn_params();
    }

    pub(crate) fn apply_to_symbol(&self, sym: &mut Symbol) {
        sym.type_ = self.tag;
        sym.array_size = self.array_size;
        sym.inner_array_size = self.inner_array_size;
        sym.array_dims = self.array_dims.clone();
        sym.fn_ptr_indirection = self.fn_ptr_indirection;
        sym.set_fn_params(self.fn_params());
    }

    pub(crate) fn variable(
        self,
        ent_pc: usize,
        name: &str,
        fp_slot: i64,
        is_parameter: bool,
    ) -> VariableInfo {
        let mut v = VariableInfo::new(ent_pc as u64, name.into(), self.tag, fp_slot, is_parameter);
        v.fn_ptr_indirection = self.fn_ptr_indirection;
        v.params = self.params;
        v.is_variadic = self.variadic;
        v.array_size = self.array_size;
        v.array_dims = self.array_dims;
        v
    }
}
