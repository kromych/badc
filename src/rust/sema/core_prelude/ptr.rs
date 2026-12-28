pub mod ptr {
    pub use self::metadata::{DynMetadata, Pointee, Thin, from_raw_parts, from_raw_parts_mut, metadata};
    pub use self::non_null::NonNull;
    pub use crate::mem::Alignment;
    use crate::hash::{Hash, Hasher};
    use crate::ops::FnPtr;
    use crate::mem::{self, ManuallyDrop, MaybeUninit};

    #[inline(always)]
    #[rustc_promotable]
    pub const fn null<T: ?Sized + Thin>() -> *const T {
        from_raw_parts(without_provenance::<()>(0), ())
    }
    #[inline(always)]
    #[rustc_promotable]
    pub const fn null_mut<T: ?Sized + Thin>() -> *mut T {
        from_raw_parts_mut(without_provenance_mut::<()>(0), ())
    }
    #[inline(always)]
    pub const fn dangling<T>() -> *const T {
        mem::align_of::<T>() as *const T
    }
    #[inline(always)]
    pub const fn dangling_mut<T>() -> *mut T {
        mem::align_of::<T>() as *mut T
    }
    #[inline(always)]
    pub const fn without_provenance<T>(addr: usize) -> *const T {
        addr as *const T
    }
    #[inline(always)]
    pub const fn without_provenance_mut<T>(addr: usize) -> *mut T {
        addr as *mut T
    }
    #[inline(always)]
    pub const fn with_exposed_provenance<T>(addr: usize) -> *const T {
        addr as *const T
    }
    #[inline(always)]
    pub const fn with_exposed_provenance_mut<T>(addr: usize) -> *mut T {
        addr as *mut T
    }
    #[inline(always)]
    pub const fn from_ref<T: ?Sized>(r: &T) -> *const T {
        r
    }
    #[inline(always)]
    pub const fn from_mut<T: ?Sized>(r: &mut T) -> *mut T {
        r
    }
    #[rustc_intrinsic]
    pub const fn slice_from_raw_parts<T>(data: *const T, len: usize) -> *const [T];
    #[rustc_intrinsic = "slice_from_raw_parts"]
    pub const fn slice_from_raw_parts_mut<T>(data: *mut T, len: usize) -> *mut [T];

    #[rustc_intrinsic]
    pub const unsafe fn drop_in_place<T: ?Sized>(to_drop: *mut T);
    #[rustc_intrinsic = "read_via_copy"]
    #[badc_checked = "__checked_read"]
    pub const unsafe fn read<T>(src: *const T) -> T;
    #[rustc_intrinsic = "read_via_copy"]
    pub const unsafe fn read_unaligned<T>(src: *const T) -> T;
    // TODO: volatile accesses are ordinary ones.
    #[rustc_intrinsic = "read_via_copy"]
    #[badc_checked = "__checked_read_volatile"]
    pub unsafe fn read_volatile<T>(src: *const T) -> T;
    #[rustc_intrinsic = "write_via_move"]
    #[badc_checked = "__checked_write"]
    pub const unsafe fn write<T>(dst: *mut T, src: T);
    #[rustc_intrinsic]
    pub const unsafe fn write_unaligned<T>(dst: *mut T, src: T);
    /// Evaluates `value` in the memory at `dst`, which nothing else has access to. After a
    /// panic the memory has no value.
    #[rustc_intrinsic = "__construct"]
    pub(crate) const unsafe fn __construct<T>(dst: *mut T, value: T);
    #[rustc_intrinsic = "write_via_move"]
    #[badc_checked = "__checked_write_volatile"]
    pub unsafe fn write_volatile<T>(dst: *mut T, src: T);

    /// Whether a reference to a `T` can have this address, or one to a value of size 0 if
    /// `is_empty`.
    pub(crate) fn __is_place<T>(ptr: *const T, is_empty: bool) -> bool {
        ptr.addr() % align_of::<T>() == 0 && (is_empty || size_of::<T>() == 0 || !ptr.is_null())
    }
    fn __are_apart<T>(a: *const T, b: *const T, count: usize) -> bool {
        let size = size_of::<T>().checked_mul(count);
        size.is_some_and(|size| a.addr().abs_diff(b.addr()) >= size)
    }

    const unsafe fn __checked_read<T>(src: *const T) -> T {
        __requires!(
            __is_place(src, false),
            "ptr::read requires that the pointer argument is aligned and non-null",
        );
        unsafe { read(src) }
    }
    unsafe fn __checked_read_volatile<T>(src: *const T) -> T {
        __requires!(
            src.addr() % align_of::<T>() == 0,
            "ptr::read_volatile requires that the pointer argument is aligned",
        );
        unsafe { read_volatile(src) }
    }
    const unsafe fn __checked_write<T>(dst: *mut T, src: T) {
        __requires!(
            __is_place(dst, false),
            "ptr::write requires that the pointer argument is aligned and non-null",
        );
        unsafe { write(dst, src) }
    }
    unsafe fn __checked_write_volatile<T>(dst: *mut T, src: T) {
        __requires!(
            dst.addr() % align_of::<T>() == 0,
            "ptr::write_volatile requires that the pointer argument is aligned",
        );
        unsafe { write_volatile(dst, src) }
    }

    #[inline]
    #[badc_checked]
    pub const unsafe fn copy<T>(src: *const T, dst: *mut T, count: usize) {
        __requires!(
            __is_place(src, count == 0) && __is_place(dst, count == 0),
            "ptr::copy requires that both pointer arguments are aligned and non-null",
        );
        let size = count * mem::size_of::<T>();
        if size > 0 {
            unsafe { crate::alloc::memmove(dst as *mut u8, src as *const u8, size) };
        }
    }
    #[inline]
    #[badc_checked]
    pub const unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) {
        __requires!(
            __is_place(src, count == 0)
                && __is_place(dst, count == 0)
                && __are_apart(src, dst, count),
            "ptr::copy_nonoverlapping requires that both pointer arguments are aligned and \
             non-null and the specified memory ranges do not overlap",
        );
        let size = count * mem::size_of::<T>();
        if size > 0 {
            unsafe { crate::alloc::memcpy(dst as *mut u8, src as *const u8, size) };
        }
    }
    /// Fills `all` elements with copies of the first `have` of them, which are there. At least one
    /// has to be.
    pub(crate) unsafe fn __repeat<T>(first: *mut T, mut have: usize, all: usize) {
        while have < all {
            let count = have.min(all - have);
            unsafe { copy_nonoverlapping(first, first.add(have), count) };
            have += count;
        }
    }
    #[inline]
    #[badc_checked]
    pub const unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize) {
        __requires!(
            __is_place(dst, count == 0),
            "ptr::write_bytes requires that the destination pointer is aligned and non-null",
        );
        let size = count * mem::size_of::<T>();
        if size > 0 {
            unsafe { crate::alloc::memset(dst as *mut u8, val as i32, size) };
        }
    }

    #[inline]
    #[badc_checked]
    pub const unsafe fn replace<T>(dst: *mut T, src: T) -> T {
        __requires!(
            __is_place(dst, false),
            "ptr::replace requires that the pointer argument is aligned and non-null",
        );
        unsafe {
            let old = read(dst);
            write(dst, src);
            old
        }
    }
    /// The two places may overlap.
    #[inline]
    pub const unsafe fn swap<T>(x: *mut T, y: *mut T) {
        let mut tmp = MaybeUninit::<T>::uninit();
        unsafe {
            copy_nonoverlapping(x, tmp.as_mut_ptr(), 1);
            copy(y, x, 1);
            copy_nonoverlapping(tmp.as_ptr(), y, 1);
        }
    }
    #[inline]
    #[badc_checked]
    pub const unsafe fn swap_nonoverlapping<T>(x: *mut T, y: *mut T, count: usize) {
        __requires!(
            __is_place(x, count == 0) && __is_place(y, count == 0) && __are_apart(x, y, count),
            "ptr::swap_nonoverlapping requires that both pointer arguments are aligned and \
             non-null and the specified memory ranges do not overlap",
        );
        let mut i = 0;
        while i < count {
            unsafe {
                let (x, y) = (x.add(i), y.add(i));
                let old = ManuallyDrop::new(read(x));
                copy_nonoverlapping(y, x, 1);
                write(y, ManuallyDrop::into_inner(old));
            }
            i += 1;
        }
    }

    #[inline(always)]
    pub fn eq<T: ?Sized>(a: *const T, b: *const T) -> bool {
        a == b
    }
    #[inline(always)]
    pub fn addr_eq<T: ?Sized, U: ?Sized>(p: *const T, q: *const U) -> bool {
        p as *const () == q as *const ()
    }
    #[inline(always)]
    pub fn fn_addr_eq<T: FnPtr, U: FnPtr>(f: T, g: U) -> bool {
        f.addr() == g.addr()
    }
    #[inline]
    pub fn hash<T: ?Sized, S: Hasher>(hashee: *const T, into: &mut S) {
        hashee.hash(into);
    }

    /// The length or the address of the vtable that a pointer to an unsized value carries.
    #[inline]
    pub(crate) fn __metadata<T: ?Sized>(ptr: *const T) -> Option<usize> {
        const WORD: usize = mem::size_of::<usize>();
        match mem::size_of::<*const T>() > WORD {
            true => Some(unsafe { *(&raw const ptr as *const usize).add(1) }),
            false => None,
        }
    }
    /// A pointer to `data` with the metadata of `like`.
    #[inline]
    pub(crate) unsafe fn __with_metadata_of<T: ?Sized>(data: *mut u8, like: *const T) -> *mut T {
        let mut ptr = like as *mut T;
        unsafe { *(&raw mut ptr as *mut *mut u8) = data };
        ptr
    }

    /// How many elements to go from `p` for a multiple of `align`, a power of two, or
    /// `usize::MAX` if there is no such number.
    pub(crate) fn __align_offset<T>(p: *const T, align: usize) -> usize {
        /// The inverse of the odd number `x` modulo the power of two `m`. Each step doubles
        /// the count of right bits, of which `x` itself has three.
        fn inverse(x: usize, m: usize) -> usize {
            let mut inverse = x;
            let mut bits = 3;
            while bits < usize::BITS && 1 << bits < m {
                let error = x.wrapping_mul(inverse);
                inverse = inverse.wrapping_mul(2usize.wrapping_sub(error));
                bits *= 2;
            }
            inverse & (m - 1)
        }

        let stride = mem::size_of::<T>();
        let past = p.addr() & (align - 1);
        if past == 0 {
            return 0;
        }
        if stride == 0 {
            return usize::MAX;
        }
        // Solves `past + n * stride = 0` modulo `align`.
        let common = stride.trailing_zeros().min(align.trailing_zeros());
        if past & ((1 << common) - 1) != 0 {
            return usize::MAX;
        }
        let align = align >> common;
        let stride = stride >> common & (align - 1);
        let missing = align - (past >> common);
        missing.wrapping_mul(inverse(stride, align)) & (align - 1)
    }

    mod metadata {
        use crate::alloc::Layout;
        use crate::clone::TrivialClone;
        use crate::cmp::Ordering;
        use crate::fmt;
        use crate::hash::{Hash, Hasher};
        use crate::marker::{PhantomData, PointeeSized, Unpin};
        use crate::mem;
        use crate::ptr::{self, NonNull};

        /// What pointers to `Self` hold besides the address. The compiler implements it for
        /// every type.
        #[unstable(feature = "ptr_metadata")]
        pub trait Pointee: PointeeSized {
            type Metadata: fmt::Debug + Copy + Send + Sync + Ord + Hash + Unpin;
        }
        #[unstable(feature = "ptr_metadata")]
        pub trait Thin = Pointee<Metadata = ()> + PointeeSized;

        /// A pointer and what it consists of.
        #[repr(C)]
        union Repr<T: ?Sized> {
            pointer: *const T,
            parts: Parts<T>,
        }
        #[repr(C)]
        struct Parts<T: ?Sized> {
            address: *const (),
            metadata: <T as Pointee>::Metadata,
        }
        impl<T: ?Sized> Copy for Parts<T> {}
        impl<T: ?Sized> Clone for Parts<T> {
            fn clone(&self) -> Self { *self }
        }

        #[unstable(feature = "ptr_metadata")]
        #[inline]
        pub const fn metadata<T: ?Sized>(ptr: *const T) -> <T as Pointee>::Metadata {
            unsafe { Repr { pointer: ptr }.parts.metadata }
        }
        #[unstable(feature = "ptr_metadata")]
        #[inline]
        pub const fn from_raw_parts<T: ?Sized>(
            data_pointer: *const impl Thin,
            metadata: <T as Pointee>::Metadata,
        ) -> *const T {
            let address = data_pointer as *const ();
            unsafe { Repr { parts: Parts { address, metadata } }.pointer }
        }
        #[unstable(feature = "ptr_metadata")]
        #[inline]
        pub const fn from_raw_parts_mut<T: ?Sized>(
            data_pointer: *mut impl Thin,
            metadata: <T as Pointee>::Metadata,
        ) -> *mut T {
            from_raw_parts::<T>(data_pointer as *const (), metadata) as *mut T
        }

        /// The vtable of a type for the objects `Dyn`.
        #[unstable(feature = "ptr_metadata")]
        pub struct DynMetadata<Dyn: ?Sized> {
            vtable: NonNull<()>,
            object: PhantomData<Dyn>,
        }
        impl<Dyn: ?Sized> DynMetadata<Dyn> {
            /// A pointer that holds the vtable, and no address of an object.
            fn pointer(self) -> *const Dyn {
                #[repr(C)]
                union Object<Dyn: ?Sized> {
                    parts: (*const (), DynMetadata<Dyn>),
                    pointer: *const Dyn,
                }
                unsafe { Object { parts: (ptr::null(), self) }.pointer }
            }
            #[inline]
            pub fn size_of(self) -> usize { unsafe { mem::size_of_val_raw(self.pointer()) } }
            #[inline]
            pub fn align_of(self) -> usize { unsafe { mem::align_of_val_raw(self.pointer()) } }
            #[inline]
            pub fn layout(self) -> Layout {
                unsafe { Layout::from_size_align_unchecked(self.size_of(), self.align_of()) }
            }
        }
        unsafe impl<Dyn: ?Sized> Send for DynMetadata<Dyn> {}
        unsafe impl<Dyn: ?Sized> Sync for DynMetadata<Dyn> {}
        impl<Dyn: ?Sized> Unpin for DynMetadata<Dyn> {}
        impl<Dyn: ?Sized> Copy for DynMetadata<Dyn> {}
        unsafe impl<Dyn: ?Sized> TrivialClone for DynMetadata<Dyn> {}
        impl<Dyn: ?Sized> Clone for DynMetadata<Dyn> {
            fn clone(&self) -> Self { *self }
        }
        impl<Dyn: ?Sized> Eq for DynMetadata<Dyn> {}
        impl<Dyn: ?Sized> PartialEq for DynMetadata<Dyn> {
            fn eq(&self, other: &Self) -> bool { self.vtable == other.vtable }
        }
        impl<Dyn: ?Sized> Ord for DynMetadata<Dyn> {
            fn cmp(&self, other: &Self) -> Ordering { self.vtable.cmp(&other.vtable) }
        }
        impl<Dyn: ?Sized> PartialOrd for DynMetadata<Dyn> {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
        }
        impl<Dyn: ?Sized> Hash for DynMetadata<Dyn> {
            fn hash<H: Hasher>(&self, state: &mut H) { self.vtable.hash(state) }
        }
        impl<Dyn: ?Sized> fmt::Debug for DynMetadata<Dyn> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("DynMetadata").field(&self.vtable).finish()
            }
        }
    }

    mod non_null {
        use crate::clone::TrivialClone;
        use crate::cmp::Ordering;
        use crate::fmt;
        use crate::hash::{Hash, Hasher};
        use crate::marker::Unsize;
        use crate::mem::{self, MaybeUninit};
        use crate::num::NonZero;
        use crate::ops::CoerceUnsized;
        use crate::ptr;
        use crate::slice::{self, SliceIndex};

        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_start(1)]
        pub struct NonNull<T: ?Sized> {
            pointer: *const T,
        }

        impl<T> NonNull<T> {
            #[inline]
            pub const fn without_provenance(addr: NonZero<usize>) -> Self {
                NonNull { pointer: ptr::without_provenance(addr.get()) }
            }
            #[inline]
            pub const fn dangling() -> Self {
                NonNull { pointer: ptr::dangling() }
            }
            #[inline]
            #[rustc_const_unstable(feature = "const_nonnull_with_exposed_provenance")]
            pub const fn with_exposed_provenance(addr: NonZero<usize>) -> Self {
                NonNull { pointer: ptr::with_exposed_provenance(addr.get()) }
            }
            #[inline]
            #[unstable(feature = "ptr_as_uninit")]
            pub const unsafe fn as_uninit_ref<'a>(self) -> &'a MaybeUninit<T> {
                unsafe { &*(self.pointer as *const MaybeUninit<T>) }
            }
            #[inline]
            #[unstable(feature = "ptr_as_uninit")]
            pub const unsafe fn as_uninit_mut<'a>(self) -> &'a mut MaybeUninit<T> {
                unsafe { &mut *(self.as_ptr() as *mut MaybeUninit<T>) }
            }
            #[inline]
            #[unstable(feature = "ptr_cast_array")]
            pub const fn cast_array<const N: usize>(self) -> NonNull<[T; N]> {
                self.cast()
            }
            #[inline]
            #[unstable(feature = "cast_maybe_uninit")]
            pub const fn cast_uninit(self) -> NonNull<MaybeUninit<T>> {
                self.cast()
            }
            #[inline]
            #[unstable(feature = "ptr_cast_slice")]
            pub const fn cast_slice(self, len: usize) -> NonNull<[T]> {
                NonNull::slice_from_raw_parts(self, len)
            }
        }

        impl<T> NonNull<MaybeUninit<T>> {
            #[inline]
            #[unstable(feature = "cast_maybe_uninit")]
            pub const fn cast_init(self) -> NonNull<T> {
                self.cast()
            }
        }

        impl<T: ?Sized> NonNull<T> {
            #[unstable(feature = "ptr_metadata")]
            #[inline]
            pub const fn from_raw_parts(
                data_pointer: NonNull<impl ptr::Thin>,
                metadata: <T as ptr::Pointee>::Metadata,
            ) -> Self {
                NonNull { pointer: ptr::from_raw_parts(data_pointer.pointer, metadata) }
            }
            #[unstable(feature = "ptr_metadata")]
            #[inline]
            pub const fn to_raw_parts(self) -> (NonNull<()>, <T as ptr::Pointee>::Metadata) {
                (self.cast(), ptr::metadata(self.pointer))
            }
            #[inline(always)]
            #[badc_checked]
            pub const unsafe fn new_unchecked(ptr: *mut T) -> Self {
                __requires!(!ptr.is_null(), "NonNull::new_unchecked requires that the pointer is non-null");
                NonNull { pointer: ptr as *const T }
            }
            #[inline]
            pub const fn new(ptr: *mut T) -> Option<Self> {
                if ptr.is_null() { None } else { Some(NonNull { pointer: ptr as *const T }) }
            }
            #[inline]
            pub const fn from_ref(r: &T) -> Self {
                NonNull { pointer: r }
            }
            #[inline]
            pub const fn from_mut(r: &mut T) -> Self {
                NonNull { pointer: r }
            }
            #[inline]
            pub fn addr(self) -> NonZero<usize> {
                unsafe { NonZero::new_unchecked(self.pointer.addr()) }
            }
            #[inline]
            pub fn expose_provenance(self) -> NonZero<usize> {
                unsafe { NonZero::new_unchecked(self.pointer.expose_provenance()) }
            }
            #[inline]
            pub fn with_addr(self, addr: NonZero<usize>) -> Self {
                NonNull { pointer: self.pointer.with_addr(addr.get()) }
            }
            #[inline]
            pub fn map_addr(self, f: impl FnOnce(NonZero<usize>) -> NonZero<usize>) -> Self {
                self.with_addr(f(self.addr()))
            }
            #[inline(always)]
            pub const fn as_ptr(self) -> *mut T {
                self.pointer as *mut T
            }
            #[inline(always)]
            pub const unsafe fn as_ref<'a>(&self) -> &'a T {
                unsafe { &*self.pointer }
            }
            #[inline(always)]
            pub const unsafe fn as_mut<'a>(&mut self) -> &'a mut T {
                unsafe { &mut *self.as_ptr() }
            }
            #[inline]
            pub const fn cast<U>(self) -> NonNull<U> {
                NonNull { pointer: self.pointer as *const U }
            }
            #[inline]
            #[unstable(feature = "pointer_try_cast_aligned")]
            pub fn try_cast_aligned<U>(self) -> Option<NonNull<U>> {
                if self.is_aligned_to(mem::align_of::<U>()) { Some(self.cast()) } else { None }
            }
            #[inline]
            pub const unsafe fn offset(self, count: isize) -> Self
            where
                T: Sized,
            {
                NonNull { pointer: unsafe { self.pointer.offset(count) } }
            }
            #[inline]
            pub const unsafe fn byte_offset(self, count: isize) -> Self {
                NonNull { pointer: unsafe { self.pointer.byte_offset(count) } }
            }
            #[inline]
            pub const unsafe fn add(self, count: usize) -> Self
            where
                T: Sized,
            {
                NonNull { pointer: unsafe { self.pointer.add(count) } }
            }
            #[inline]
            pub const unsafe fn byte_add(self, count: usize) -> Self {
                NonNull { pointer: unsafe { self.pointer.byte_add(count) } }
            }
            #[inline]
            pub const unsafe fn sub(self, count: usize) -> Self
            where
                T: Sized,
            {
                NonNull { pointer: unsafe { self.pointer.sub(count) } }
            }
            #[inline]
            pub const unsafe fn byte_sub(self, count: usize) -> Self {
                NonNull { pointer: unsafe { self.pointer.byte_sub(count) } }
            }
            #[inline]
            pub const unsafe fn offset_from(self, origin: NonNull<T>) -> isize
            where
                T: Sized,
            {
                unsafe { self.pointer.offset_from(origin.pointer) }
            }
            #[inline]
            pub const unsafe fn byte_offset_from<U: ?Sized>(self, origin: NonNull<U>) -> isize {
                unsafe { self.pointer.byte_offset_from(origin.pointer) }
            }
            #[inline]
            pub const unsafe fn offset_from_unsigned(self, origin: NonNull<T>) -> usize
            where
                T: Sized,
            {
                unsafe { self.pointer.offset_from_unsigned(origin.pointer) }
            }
            #[inline]
            pub const unsafe fn byte_offset_from_unsigned<U: ?Sized>(
                self,
                origin: NonNull<U>,
            ) -> usize {
                unsafe { self.pointer.byte_offset_from_unsigned(origin.pointer) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn read(self) -> T
            where
                T: Sized,
            {
                unsafe { ptr::read(self.pointer) }
            }
            #[inline]
            #[badc_checked]
            pub unsafe fn read_volatile(self) -> T
            where
                T: Sized,
            {
                unsafe { ptr::read_volatile(self.pointer) }
            }
            #[inline]
            pub const unsafe fn read_unaligned(self) -> T
            where
                T: Sized,
            {
                unsafe { ptr::read_unaligned(self.pointer) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn copy_to(self, dest: NonNull<T>, count: usize)
            where
                T: Sized,
            {
                unsafe { ptr::copy(self.pointer, dest.as_ptr(), count) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn copy_to_nonoverlapping(self, dest: NonNull<T>, count: usize)
            where
                T: Sized,
            {
                unsafe { ptr::copy_nonoverlapping(self.pointer, dest.as_ptr(), count) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn copy_from(self, src: NonNull<T>, count: usize)
            where
                T: Sized,
            {
                unsafe { ptr::copy(src.pointer, self.as_ptr(), count) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn copy_from_nonoverlapping(self, src: NonNull<T>, count: usize)
            where
                T: Sized,
            {
                unsafe { ptr::copy_nonoverlapping(src.pointer, self.as_ptr(), count) }
            }
            #[inline]
            #[rustc_const_unstable(feature = "const_drop_in_place")]
            pub const unsafe fn drop_in_place(self) {
                unsafe { ptr::drop_in_place(self.as_ptr()) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn write(self, val: T)
            where
                T: Sized,
            {
                unsafe { ptr::write(self.as_ptr(), val) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn write_bytes(self, val: u8, count: usize)
            where
                T: Sized,
            {
                unsafe { ptr::write_bytes(self.as_ptr(), val, count) }
            }
            #[inline]
            #[badc_checked]
            pub unsafe fn write_volatile(self, val: T)
            where
                T: Sized,
            {
                unsafe { ptr::write_volatile(self.as_ptr(), val) }
            }
            #[inline]
            pub const unsafe fn write_unaligned(self, val: T)
            where
                T: Sized,
            {
                unsafe { ptr::write_unaligned(self.as_ptr(), val) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn replace(self, src: T) -> T
            where
                T: Sized,
            {
                unsafe { ptr::replace(self.as_ptr(), src) }
            }
            #[inline]
            #[badc_checked]
            pub const unsafe fn swap(self, with: NonNull<T>)
            where
                T: Sized,
            {
                unsafe { ptr::swap(self.as_ptr(), with.as_ptr()) }
            }
            #[inline]
            #[track_caller]
            pub fn align_offset(self, align: usize) -> usize
            where
                T: Sized,
            {
                self.pointer.align_offset(align)
            }
            #[inline]
            pub fn is_aligned(self) -> bool
            where
                T: Sized,
            {
                self.pointer.is_aligned()
            }
            #[inline]
            #[track_caller]
            #[unstable(feature = "pointer_is_aligned_to")]
            pub fn is_aligned_to(self, align: usize) -> bool {
                self.pointer.is_aligned_to(align)
            }
        }

        impl<T> NonNull<[T]> {
            #[inline]
            pub const fn slice_from_raw_parts(data: NonNull<T>, len: usize) -> Self {
                NonNull { pointer: ptr::slice_from_raw_parts(data.pointer, len) }
            }
            #[inline]
            pub const fn len(self) -> usize {
                self.pointer.len()
            }
            #[inline]
            pub const fn is_empty(self) -> bool {
                self.len() == 0
            }
            #[inline]
            #[unstable(feature = "slice_ptr_get")]
            pub const fn as_non_null_ptr(self) -> NonNull<T> {
                self.cast()
            }
            #[inline]
            #[unstable(feature = "slice_ptr_get")]
            pub const fn as_mut_ptr(self) -> *mut T {
                self.as_ptr() as *mut T
            }
            #[inline]
            #[unstable(feature = "ptr_as_uninit")]
            pub const unsafe fn as_uninit_slice<'a>(self) -> &'a [MaybeUninit<T>] {
                unsafe { slice::from_raw_parts(self.pointer as *const MaybeUninit<T>, self.len()) }
            }
            #[inline]
            #[unstable(feature = "ptr_as_uninit")]
            pub const unsafe fn as_uninit_slice_mut<'a>(self) -> &'a mut [MaybeUninit<T>] {
                let data = self.as_ptr() as *mut MaybeUninit<T>;
                unsafe { slice::from_raw_parts_mut(data, self.len()) }
            }
            #[inline]
            #[unstable(feature = "slice_ptr_get")]
            #[badc_checked]
            pub unsafe fn get_unchecked_mut<I: SliceIndex<[T]>>(
                self,
                index: I,
            ) -> NonNull<I::Output> {
                unsafe { NonNull::new_unchecked(self.as_ptr().get_unchecked_mut(index)) }
            }
        }

        const impl<T: ?Sized> Clone for NonNull<T> {
            #[inline(always)]
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<T: ?Sized> Copy for NonNull<T> {}
        unsafe impl<T: ?Sized> TrivialClone for NonNull<T> {}
        impl<T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<NonNull<U>> for NonNull<T> {}

        impl<T: ?Sized> fmt::Debug for NonNull<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Pointer::fmt(&self.as_ptr(), f)
            }
        }
        impl<T: ?Sized> fmt::Pointer for NonNull<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Pointer::fmt(&self.as_ptr(), f)
            }
        }
        impl<T: ?Sized> Eq for NonNull<T> {}
        impl<T: ?Sized> PartialEq for NonNull<T> {
            #[inline]
            fn eq(&self, other: &Self) -> bool {
                self.as_ptr() == other.as_ptr()
            }
        }
        impl<T: ?Sized> Ord for NonNull<T> {
            #[inline]
            fn cmp(&self, other: &Self) -> Ordering {
                self.as_ptr().cmp(&other.as_ptr())
            }
        }
        impl<T: ?Sized> PartialOrd for NonNull<T> {
            #[inline]
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                self.as_ptr().partial_cmp(&other.as_ptr())
            }
        }
        impl<T: ?Sized> Hash for NonNull<T> {
            #[inline]
            fn hash<H: Hasher>(&self, state: &mut H) {
                self.as_ptr().hash(state)
            }
        }
        const impl<T: ?Sized> From<&mut T> for NonNull<T> {
            #[inline]
            fn from(r: &mut T) -> Self {
                NonNull::from_mut(r)
            }
        }
        const impl<T: ?Sized> From<&T> for NonNull<T> {
            #[inline]
            fn from(r: &T) -> Self {
                NonNull::from_ref(r)
            }
        }
    }
}
