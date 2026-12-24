//! Signatures of the methods on primitive types that the compiler implements itself.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use super::Sema;
use crate::rust::ast::{Crate, FnDecl, GenericParam, ItemKind, TraitDecl, TraitItem};
use crate::rust::{CfgContext, Origin, ParseEnv, RustError, SourceMap};

/// The primitive types that share a set of builtin methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BuiltinClass {
    Int,
    Float,
    ConstPtr,
    MutPtr,
    Slice,
    Str,
}

/// One declaration per class, in the order of `BuiltinClass`. A trait gives the methods a
/// `Self`; its parameter is the size, bits type, pointee, or element. No type implements these
/// traits.
const DECLS: &str = r"
trait Int<const BYTES: usize> {
    fn bit_width(self) -> u32;
    fn checked_add(self, rhs: Self) -> crate::option::Option<Self>;
    fn checked_sub(self, rhs: Self) -> crate::option::Option<Self>;
    fn count_ones(self) -> u32;
    fn leading_zeros(self) -> u32;
    fn rotate_left(self, n: u32) -> Self;
    fn rotate_right(self, n: u32) -> Self;
    fn saturating_add(self, rhs: Self) -> Self;
    fn saturating_sub(self, rhs: Self) -> Self;
    fn swap_bytes(self) -> Self;
    fn to_be_bytes(self) -> [u8; BYTES];
    fn to_le_bytes(self) -> [u8; BYTES];
    fn to_ne_bytes(self) -> [u8; BYTES];
    fn trailing_zeros(self) -> u32;
    fn unchecked_add(self, rhs: Self) -> Self;
    fn unchecked_mul(self, rhs: Self) -> Self;
    fn unchecked_neg(self) -> Self;
    fn unchecked_shl(self, rhs: u32) -> Self;
    fn unchecked_shr(self, rhs: u32) -> Self;
    fn unchecked_sub(self, rhs: Self) -> Self;
    fn wrapping_add(self, rhs: Self) -> Self;
    fn wrapping_mul(self, rhs: Self) -> Self;
    fn wrapping_neg(self) -> Self;
    fn wrapping_sub(self, rhs: Self) -> Self;
}
trait Float<Bits> {
    fn abs(self) -> Self;
    fn acos(self) -> Self;
    fn acosh(self) -> Self;
    fn asin(self) -> Self;
    fn asinh(self) -> Self;
    fn atan(self) -> Self;
    fn atan2(self, other: Self) -> Self;
    fn atanh(self) -> Self;
    fn cbrt(self) -> Self;
    fn ceil(self) -> Self;
    fn classify(self) -> crate::num::FpCategory;
    fn cos(self) -> Self;
    fn cosh(self) -> Self;
    fn div_euclid(self, rhs: Self) -> Self;
    fn exp(self) -> Self;
    fn exp2(self) -> Self;
    fn exp_m1(self) -> Self;
    fn floor(self) -> Self;
    fn fract(self) -> Self;
    fn from_bits(v: Bits) -> Self;
    fn hypot(self, other: Self) -> Self;
    fn is_finite(self) -> bool;
    fn is_infinite(self) -> bool;
    fn is_nan(self) -> bool;
    fn is_sign_negative(self) -> bool;
    fn is_sign_positive(self) -> bool;
    fn ln(self) -> Self;
    fn ln_1p(self) -> Self;
    fn log10(self) -> Self;
    fn log2(self) -> Self;
    fn max(self, other: Self) -> Self;
    fn midpoint(self, other: Self) -> Self;
    fn min(self, other: Self) -> Self;
    fn mul_add(self, a: Self, b: Self) -> Self;
    fn powf(self, n: Self) -> Self;
    fn powi(self, n: i32) -> Self;
    fn recip(self) -> Self;
    fn rem_euclid(self, rhs: Self) -> Self;
    fn round(self) -> Self;
    fn round_ties_even(self) -> Self;
    fn signum(self) -> Self;
    fn sin(self) -> Self;
    fn sin_cos(self) -> (Self, Self);
    fn sinh(self) -> Self;
    fn sqrt(self) -> Self;
    fn tan(self) -> Self;
    fn tanh(self) -> Self;
    fn to_bits(self) -> Bits;
    fn to_int_unchecked<Int>(self) -> Int;
    fn trunc(self) -> Self;
}
trait ConstPtr<T: ?Sized> {
    fn add(self, count: usize) -> Self;
    fn addr(self) -> usize;
    fn align_offset(self, align: usize) -> usize;
    fn as_ref(self) -> crate::option::Option<&T>;
    fn as_ref_unchecked(self) -> &T;
    fn byte_add(self, count: usize) -> Self;
    fn byte_offset(self, count: isize) -> Self;
    fn byte_offset_from<U: ?Sized>(self, origin: *const U) -> isize;
    fn byte_offset_from_unsigned<U: ?Sized>(self, origin: *const U) -> usize;
    fn byte_sub(self, count: usize) -> Self;
    fn cast<U>(self) -> *const U;
    fn cast_mut(self) -> *mut T;
    fn copy_to(self, dest: *mut T, count: usize);
    fn copy_to_nonoverlapping(self, dest: *mut T, count: usize);
    fn expose_addr(self) -> usize;
    fn expose_provenance(self) -> usize;
    fn is_aligned(self) -> bool;
    fn is_aligned_to(self, align: usize) -> bool;
    fn is_empty(self) -> bool;
    fn is_null(self) -> bool;
    fn len(self) -> usize;
    fn map_addr<F: crate::ops::FnOnce(usize) -> usize>(self, f: F) -> Self;
    fn offset(self, count: isize) -> Self;
    fn offset_from(self, origin: *const T) -> isize;
    fn offset_from_unsigned(self, origin: *const T) -> usize;
    fn read(self) -> T;
    fn read_unaligned(self) -> T;
    fn read_volatile(self) -> T;
    fn sub(self, count: usize) -> Self;
    fn sub_ptr(self, origin: *const T) -> usize;
    fn with_addr(self, addr: usize) -> Self;
    fn wrapping_add(self, count: usize) -> Self;
    fn wrapping_byte_add(self, count: usize) -> Self;
    fn wrapping_byte_offset(self, count: isize) -> Self;
    fn wrapping_byte_sub(self, count: usize) -> Self;
    fn wrapping_offset(self, count: isize) -> Self;
    fn wrapping_sub(self, count: usize) -> Self;
}
trait MutPtr<T: ?Sized> {
    fn as_mut(self) -> crate::option::Option<&mut T>;
    fn as_mut_unchecked(self) -> &mut T;
    fn cast<U>(self) -> *mut U;
    fn cast_const(self) -> *const T;
    fn copy_from(self, src: *const T, count: usize);
    fn copy_from_nonoverlapping(self, src: *const T, count: usize);
    fn drop_in_place(self);
    fn replace(self, src: T) -> T;
    fn swap(self, with: *mut T);
    fn write(self, val: T);
    fn write_bytes(self, val: u8, count: usize);
    fn write_unaligned(self, val: T);
    fn write_volatile(self, val: T);
}
trait Slice<T> {
    fn as_mut_ptr(&mut self) -> *mut T;
    fn as_ptr(&self) -> *const T;
    fn get<I: crate::slice::SliceIndex<[T]>>(&self, index: I) -> crate::option::Option<&I::Output>;
    fn get_mut<I: crate::slice::SliceIndex<[T]>>(&mut self, index: I) -> crate::option::Option<&mut I::Output>;
    fn get_unchecked<I: crate::slice::SliceIndex<[T]>>(&self, index: I) -> &I::Output;
    fn get_unchecked_mut<I: crate::slice::SliceIndex<[T]>>(&mut self, index: I) -> &mut I::Output;
    fn is_empty(&self) -> bool;
    fn len(&self) -> usize;
    fn swap_with_slice(&mut self, other: &mut [T]);
}
trait Str {
    fn as_bytes_mut(&mut self) -> &mut [u8];
    fn as_mut_ptr(&mut self) -> *mut u8;
    fn as_ptr(&self) -> *const u8;
    fn get<I: crate::slice::SliceIndex<str>>(&self, index: I) -> crate::option::Option<&I::Output>;
    fn get_mut<I: crate::slice::SliceIndex<str>>(&mut self, index: I) -> crate::option::Option<&mut I::Output>;
    fn get_unchecked<I: crate::slice::SliceIndex<str>>(&self, index: I) -> &I::Output;
    fn get_unchecked_mut<I: crate::slice::SliceIndex<str>>(&mut self, index: I) -> &mut I::Output;
    fn trim_left(&self) -> &str;
    fn trim_right(&self) -> &str;
}
";

/// A builtin method and the type parameters of its class.
pub(crate) struct BuiltinMethod {
    pub class_generics: Vec<GenericParam>,
    pub decl: FnDecl,
}

impl Sema {
    /// The builtin method `name` of `class`. The methods of `*const T` include those that
    /// `*mut T` shares.
    pub(crate) fn builtin_method(
        &mut self,
        class: BuiltinClass,
        name: &str,
    ) -> Option<BuiltinMethod> {
        let decls = self.builtin_decls();
        let find = |class: BuiltinClass| {
            let tr = decls.get(class as usize)?;
            tr.items.iter().find_map(|it| match it {
                TraitItem::Fn(f) if f.name == name => Some(BuiltinMethod {
                    class_generics: tr.generics.clone(),
                    decl: f.clone(),
                }),
                _ => None,
            })
        };
        find(class).or_else(|| {
            (class == BuiltinClass::MutPtr)
                .then(|| find(BuiltinClass::ConstPtr))
                .flatten()
        })
    }

    pub(crate) fn builtin_decl(&mut self, class: BuiltinClass) -> Rc<TraitDecl> {
        Rc::clone(&self.builtin_decls()[class as usize])
    }

    /// The class and the index of the builtin method `name` of a type of `class`.
    pub(crate) fn builtin_item(
        &mut self,
        class: BuiltinClass,
        name: &str,
    ) -> Option<(BuiltinClass, u32)> {
        if crate::rust::next() {
            return None;
        }
        let decl = self.builtin_decl(class);
        let is_it = |it: &TraitItem| matches!(it, TraitItem::Fn(f) if f.name == name);
        match decl.items.iter().position(is_it) {
            Some(i) => Some((class, i as u32)),
            None if class == BuiltinClass::MutPtr => {
                self.builtin_item(BuiltinClass::ConstPtr, name)
            }
            None => None,
        }
    }

    fn builtin_decls(&mut self) -> Rc<Vec<Rc<TraitDecl>>> {
        if let Some(d) = &self.builtin_method_decls {
            return Rc::clone(d);
        }
        let decls = match parse_decls() {
            Ok(ast) => ast
                .items
                .into_iter()
                .filter_map(|it| match it.kind {
                    ItemKind::Trait(t) => Some(Rc::new(*t)),
                    _ => None,
                })
                .collect(),
            Err(e) => {
                self.errors.extend(e);
                Vec::new()
            }
        };
        let decls = Rc::new(decls);
        self.builtin_method_decls = Some(Rc::clone(&decls));
        decls
    }
}

fn parse_decls() -> Result<Crate, Vec<RustError>> {
    let (sources, names, cfg) = (
        SourceMap::default(),
        RefCell::default(),
        CfgContext::default(),
    );
    let source = sources.add("<builtin methods>", DECLS, Origin::Library)?;
    ParseEnv::new(&sources, &names, &cfg).parse(&source)
}
