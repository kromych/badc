// What `CStr`, `OsStr`, and `Path` have in common.

/// Clones and conversions among the unsized string `$slice`, its owner, and pointers to it.
macro_rules! __owner_conversions {
    ($slice:ident, $owned:ident) => {
        unsafe impl $crate::clone::CloneToUninit for $slice {
            unsafe fn clone_to_uninit(&self, dest: *mut u8) {
                let size = crate::mem::size_of_val(self);
                let src = self as *const $slice as *const u8;
                unsafe { crate::ptr::copy_nonoverlapping(src, dest, size) }
            }
        }
        impl<A: $crate::alloc::Allocator + Clone> Clone for Box<$slice, A> {
            fn clone(&self) -> Self {
                Box::clone_from_ref_in(&**self, Box::allocator(self).clone())
            }
        }
        __owner_conversions!(@pointers $slice $owned Box Rc Arc);
        impl From<$crate::borrow::Cow<'_, $slice>> for Box<$slice> {
            fn from(s: $crate::borrow::Cow<'_, $slice>) -> Box<$slice> { Box::clone_from_ref(&*s) }
        }
        impl From<Box<$slice>> for $owned {
            fn from(s: Box<$slice>) -> $owned { (*s).to_owned() }
        }
        impl<'a> From<&'a $slice> for $crate::borrow::Cow<'a, $slice> {
            fn from(s: &'a $slice) -> $crate::borrow::Cow<'a, $slice> { $crate::borrow::Cow::Borrowed(s) }
        }
        impl<'a> From<&'a $owned> for $crate::borrow::Cow<'a, $slice> {
            fn from(s: &'a $owned) -> $crate::borrow::Cow<'a, $slice> { $crate::borrow::Cow::Borrowed(&**s) }
        }
        impl<'a> From<$owned> for $crate::borrow::Cow<'a, $slice> {
            fn from(s: $owned) -> $crate::borrow::Cow<'a, $slice> { $crate::borrow::Cow::Owned(s) }
        }
        impl<'a> From<$crate::borrow::Cow<'a, $slice>> for $owned {
            fn from(s: $crate::borrow::Cow<'a, $slice>) -> $owned { s.into_owned() }
        }
    };
    (@pointers $slice:ident $owned:ident $($Ptr:ident)*) => { $(
        impl From<&$slice> for $Ptr<$slice> {
            fn from(s: &$slice) -> $Ptr<$slice> { $Ptr::clone_from_ref(s) }
        }
        impl From<&mut $slice> for $Ptr<$slice> {
            fn from(s: &mut $slice) -> $Ptr<$slice> { $Ptr::clone_from_ref(&*s) }
        }
        impl From<$owned> for $Ptr<$slice> {
            fn from(s: $owned) -> $Ptr<$slice> { $Ptr::clone_from_ref(&*s) }
        }
    )* };
}

/// Compares each pair of types, in both orders, as `$common`.
macro_rules! __compare_as {
    (eq $common:ty: $($a:ty, $b:ty;)*) => { $(
        __compare_as!(@eq $common, $a, $b);
        __compare_as!(@eq $common, $b, $a);
    )* };
    (ord $common:ty: $($a:ty, $b:ty;)*) => { $(
        __compare_as!(@eq $common, $a, $b);
        __compare_as!(@eq $common, $b, $a);
        __compare_as!(@ord $common, $a, $b);
        __compare_as!(@ord $common, $b, $a);
    )* };
    (@eq $common:ty, $a:ty, $b:ty) => {
        impl PartialEq<$b> for $a {
            fn eq(&self, other: &$b) -> bool {
                let (a, b): (&$common, &$common) = (self.as_ref(), other.as_ref());
                a == b
            }
        }
    };
    (@ord $common:ty, $a:ty, $b:ty) => {
        impl PartialOrd<$b> for $a {
            fn partial_cmp(&self, other: &$b) -> Option<$crate::cmp::Ordering> {
                let (a, b): (&$common, &$common) = (self.as_ref(), other.as_ref());
                a.partial_cmp(b)
            }
        }
    };
}

macro_rules! __default_empty {
    ($($Ptr:ident<$slice:ty>)*) => { $(
        impl Default for $Ptr<$slice> {
            fn default() -> $Ptr<$slice> { $Ptr::clone_from_ref(<&$slice>::default()) }
        }
    )* };
}

pub(crate) use {__compare_as, __default_empty, __owner_conversions};
