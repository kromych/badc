/// Buffers that are partly filled and not always initialized.
pub mod __io_buffer {
    use crate::fmt;
    use crate::marker::PhantomData;
    use crate::mem::MaybeUninit;
    use crate::ptr::NonNull;
    use crate::slice;

    #[unstable(feature = "core_io_borrowed_buf")]
    pub struct BorrowedBuf<'data, T> {
        buf: &'data mut [MaybeUninit<T>],
        filled: usize,
        /// Whether all of `buf` is initialized.
        init: bool,
    }

    /// The part of a buffer that is not filled.
    #[unstable(feature = "core_io_borrowed_buf")]
    pub struct BorrowedCursor<'a, T> {
        buf: NonNull<BorrowedBuf<'a, T>>,
        /// The lifetime is the one of the buffer's borrow, and may shrink.
        of: PhantomData<&'a mut [T]>,
    }
    unsafe impl<T: Send> Send for BorrowedCursor<'_, T> {}
    unsafe impl<T: Sync> Sync for BorrowedCursor<'_, T> {}

    impl<T> fmt::Debug for BorrowedBuf<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("BorrowedBuf")
                .field("init", &self.init)
                .field("filled", &self.filled)
                .field("capacity", &self.buf.len())
                .finish()
        }
    }
    impl<T> fmt::Debug for BorrowedCursor<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("BorrowedCursor").field("buf", self.whole()).finish()
        }
    }

    impl<'data, T: Copy> From<&'data mut [T]> for BorrowedBuf<'data, T> {
        fn from(slice: &'data mut [T]) -> Self {
            // SAFETY: only initialized values are written to `buf`.
            let buf = unsafe { &mut *(slice as *mut [T] as *mut [MaybeUninit<T>]) };
            BorrowedBuf { buf, filled: 0, init: true }
        }
    }
    impl<'data, T: Copy> From<&'data mut [MaybeUninit<T>]> for BorrowedBuf<'data, T> {
        fn from(buf: &'data mut [MaybeUninit<T>]) -> Self {
            BorrowedBuf { buf, filled: 0, init: false }
        }
    }
    impl<'data, T: Copy> From<BorrowedCursor<'data, T>> for BorrowedBuf<'data, T> {
        fn from(mut cursor: BorrowedCursor<'data, T>) -> Self {
            let init = cursor.is_init();
            let rest: *mut [MaybeUninit<T>] = unsafe { cursor.as_mut() };
            // SAFETY: the cursor, which borrows the buffer, is gone.
            BorrowedBuf { buf: unsafe { &mut *rest }, filled: 0, init }
        }
    }

    impl<'data, T> BorrowedBuf<'data, T> {
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn capacity(&self) -> usize {
            self.buf.len()
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn len(&self) -> usize {
            self.filled
        }
        #[unstable(feature = "borrowed_buf_init")]
        pub fn is_init(&self) -> bool {
            self.init
        }
    }
    impl<'data, T: Copy> BorrowedBuf<'data, T> {
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn filled(&self) -> &[T] {
            // SAFETY: what is filled is initialized.
            unsafe { slice::from_raw_parts(self.buf.as_ptr().cast(), self.filled) }
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn filled_mut(&mut self) -> &mut [T] {
            unsafe { slice::from_raw_parts_mut(self.buf.as_mut_ptr().cast(), self.filled) }
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn into_filled(self) -> &'data [T] {
            self.into_filled_mut()
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn into_filled_mut(self) -> &'data mut [T] {
            unsafe { slice::from_raw_parts_mut(self.buf.as_mut_ptr().cast(), self.filled) }
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn unfilled<'this>(&'this mut self) -> BorrowedCursor<'this, T> {
            BorrowedCursor { buf: NonNull::from(self).cast(), of: PhantomData }
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn clear(&mut self) -> &mut Self {
            self.filled = 0;
            self
        }
        /// # Safety
        /// The whole buffer is initialized.
        #[unstable(feature = "borrowed_buf_init")]
        pub unsafe fn set_init(&mut self) -> &mut Self {
            self.init = true;
            self
        }
    }

    impl<'a, T> BorrowedCursor<'a, T> {
        fn whole(&self) -> &BorrowedBuf<'a, T> {
            // SAFETY: the cursor borrows the buffer.
            unsafe { self.buf.as_ref() }
        }
        fn whole_mut(&mut self) -> &mut BorrowedBuf<'a, T> {
            unsafe { self.buf.as_mut() }
        }
    }
    impl<'a, T: Copy> BorrowedCursor<'a, T> {
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn reborrow<'this>(&'this mut self) -> BorrowedCursor<'this, T> {
            BorrowedCursor { buf: self.buf.cast(), of: PhantomData }
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn capacity(&self) -> usize {
            self.whole().buf.len() - self.whole().filled
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn written(&self) -> usize {
            self.whole().filled
        }
        #[unstable(feature = "borrowed_buf_init")]
        pub fn is_init(&self) -> bool {
            self.whole().init
        }
        /// # Safety
        /// The whole buffer is initialized.
        #[unstable(feature = "borrowed_buf_init")]
        pub unsafe fn set_init(&mut self) {
            self.whole_mut().init = true;
        }
        /// # Safety
        /// The caller does not make initialized values uninitialized.
        #[unstable(feature = "core_io_borrowed_buf")]
        pub unsafe fn as_mut(&mut self) -> &mut [MaybeUninit<T>] {
            let whole = self.whole_mut();
            &mut whole.buf[whole.filled..]
        }
        #[unstable(feature = "borrowed_buf_init")]
        pub fn advance_checked(&mut self, n: usize) -> &mut Self {
            assert!(n <= if self.is_init() { self.capacity() } else { 0 });
            // SAFETY: the values are initialized.
            unsafe { self.advance(n) }
        }
        /// # Safety
        /// The next `n` values are initialized.
        #[unstable(feature = "core_io_borrowed_buf")]
        pub unsafe fn advance(&mut self, n: usize) -> &mut Self {
            self.whole_mut().filled += n;
            self
        }
        #[unstable(feature = "core_io_borrowed_buf")]
        pub fn append(&mut self, values: &[T]) {
            assert!(self.capacity() >= values.len());
            unsafe {
                self.as_mut()[..values.len()].write_copy_of_slice(values);
                self.advance(values.len());
            }
        }
        #[unstable(feature = "borrowed_buf_init")]
        pub fn with_unfilled_buf<R>(&mut self, f: impl FnOnce(&mut BorrowedBuf<'_, T>) -> R) -> R {
            let mut buf = BorrowedBuf::from(self.reborrow());
            let start = buf.buf.as_ptr();
            let result = f(&mut buf);
            assert!(start == buf.buf.as_ptr(), "the buffer was replaced");
            let (filled, init) = (buf.filled, buf.init);
            self.whole_mut().init = init;
            unsafe { self.advance(filled) };
            result
        }
    }
    impl<'a, T: Default + Copy> BorrowedCursor<'a, T> {
        #[unstable(feature = "borrowed_buf_init")]
        pub fn ensure_init(&mut self) -> &mut [T] {
            let is_init = self.is_init();
            // SAFETY: all values are initialized below.
            let rest = unsafe { self.as_mut() };
            if !is_init {
                rest.fill(MaybeUninit::new(T::default()));
            }
            let (start, len) = (rest.as_mut_ptr(), rest.len());
            unsafe {
                self.set_init();
                slice::from_raw_parts_mut(start.cast(), len)
            }
        }
    }
}

pub mod io {
    pub use crate::__io_buffer::{BorrowedBuf, BorrowedCursor};
    pub use crate::__io_error::{Error, ErrorKind, Result};
    #[cfg(windows)]
    pub(crate) use crate::__io_error::__win_cvt;
    #[cfg(has_descriptors)]
    pub(crate) use crate::__io_error::{__cvt, __cvt_r, __errno};
    use crate::__std_streams::{self, Stream};
    use crate::alloc::Allocator;
    use crate::cell::{Cell, RefCell};
    use crate::collections::VecDeque;
    use crate::fmt;
    use crate::fs::File;
    use crate::marker::PhantomData;
    use crate::mem::{self, MaybeUninit};
    use crate::ops::{Deref, DerefMut};
    use crate::panic::{RefUnwindSafe, UnwindSafe};
    use crate::result::Result as CoreResult;
    use crate::sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError, ReentrantLock, ReentrantLockGuard,
    };
    use crate::vec;

    const BUFFER_SIZE: usize = 8 * 1024;

    #[cfg(not(windows))]
    type RawLen = usize;
    #[cfg(windows)]
    type RawLen = u32;

    /// A buffer as the calls of the system for several buffers take it.
    #[cfg(not(windows))]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct RawSlice {
        ptr: *mut u8,
        len: RawLen,
    }
    #[cfg(windows)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct RawSlice {
        len: RawLen,
        ptr: *mut u8,
    }

    impl RawSlice {
        fn new(ptr: *mut u8, len: usize) -> RawSlice {
            assert!(len <= RawLen::MAX as usize);
            RawSlice { ptr, len: len as RawLen }
        }
        fn advance(&mut self, n: usize) {
            self.len -= n as RawLen;
            // SAFETY: the callers have compared `n` with the length.
            self.ptr = unsafe { self.ptr.add(n) };
        }
    }

    #[repr(transparent)]
    #[derive(Copy, Clone)]
    pub struct IoSlice<'a>(RawSlice, PhantomData<&'a [u8]>);

    #[repr(transparent)]
    pub struct IoSliceMut<'a>(RawSlice, PhantomData<&'a mut [u8]>);

    macro_rules! io_slices {
        ($($name:ident $message:literal;)*) => { $(
            unsafe impl Send for $name<'_> {}
            unsafe impl Sync for $name<'_> {}
            impl<'a> $name<'a> {
                pub fn advance(&mut self, n: usize) {
                    if (self.0.len as usize) < n {
                        panic!($message);
                    }
                    self.0.advance(n);
                }
                pub fn advance_slices(bufs: &mut &mut [$name<'a>], n: usize) {
                    let (mut done, mut left) = (0, n);
                    for buf in bufs.iter() {
                        let Some(rest) = left.checked_sub(buf.len()) else {
                            break;
                        };
                        (done, left) = (done + 1, rest);
                    }
                    *bufs = &mut mem::take(bufs)[done..];
                    match bufs.first_mut() {
                        Some(first) => first.advance(left),
                        None => assert!(left == 0, "advancing io slices beyond their length"),
                    }
                }
            }
            impl Deref for $name<'_> {
                type Target = [u8];
                fn deref(&self) -> &[u8] {
                    // SAFETY: the parts are of a slice.
                    unsafe { crate::slice::from_raw_parts(self.0.ptr, self.0.len as usize) }
                }
            }
            impl fmt::Debug for $name<'_> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::Debug::fmt(&**self, f)
                }
            }
        )* };
    }
    io_slices! {
        IoSlice "advancing IoSlice beyond its length";
        IoSliceMut "advancing IoSliceMut beyond its length";
    }

    impl<'a> IoSlice<'a> {
        pub fn new(buf: &'a [u8]) -> IoSlice<'a> {
            IoSlice(RawSlice::new(buf.as_ptr().cast_mut(), buf.len()), PhantomData)
        }
        #[unstable(feature = "io_slice_as_bytes")]
        pub const fn as_slice(self) -> &'a [u8] {
            unsafe { crate::slice::from_raw_parts(self.0.ptr, self.0.len as usize) }
        }
    }
    impl<'a> IoSliceMut<'a> {
        pub fn new(buf: &'a mut [u8]) -> IoSliceMut<'a> {
            IoSliceMut(RawSlice::new(buf.as_mut_ptr(), buf.len()), PhantomData)
        }
        #[unstable(feature = "io_slice_as_bytes")]
        pub const fn into_slice(self) -> &'a mut [u8] {
            unsafe { crate::slice::from_raw_parts_mut(self.0.ptr, self.0.len as usize) }
        }
    }
    impl DerefMut for IoSliceMut<'_> {
        fn deref_mut(&mut self) -> &mut [u8] {
            // SAFETY: the parts are of a slice.
            unsafe { crate::slice::from_raw_parts_mut(self.0.ptr, self.0.len as usize) }
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    pub enum SeekFrom {
        Start(u64),
        End(i64),
        Current(i64),
    }

    /// Repeats `call` while signals interrupt it.
    fn uninterrupted<T>(mut call: impl FnMut() -> Result<T>) -> Result<T> {
        loop {
            match call() {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }

    /// Appends what `reader` has up to its end. `expected` is the size if it is known.
    pub(crate) fn __read_all<R: Read + ?Sized>(
        reader: &mut R,
        buf: &mut Vec<u8>,
        expected: Option<usize>,
    ) -> Result<usize> {
        const PROBE: usize = 32;
        let (start, capacity) = (buf.len(), buf.capacity());
        // Asks for a few bytes, so that the vector does not grow if there is nothing more.
        let probe = |reader: &mut R, buf: &mut Vec<u8>| -> Result<usize> {
            let mut bytes = [0; PROBE];
            let n = uninterrupted(|| reader.read(&mut bytes))?;
            buf.extend_from_slice(&bytes[..n]);
            Ok(n)
        };
        let step = |size: usize| size.checked_add(1024)?.checked_next_multiple_of(BUFFER_SIZE);
        let mut most = expected.and_then(step).unwrap_or(BUFFER_SIZE);
        // The memory of the vector is initialized up to here.
        let mut initialized = start;
        if expected.unwrap_or(0) == 0 && capacity - start < PROBE && probe(reader, buf)? == 0 {
            return Ok(0);
        }
        loop {
            let len = buf.len();
            if buf.capacity() - len < PROBE {
                if buf.capacity() == capacity {
                    if probe(reader, buf)? == 0 {
                        return Ok(len - start);
                    }
                    initialized = buf.len();
                    continue;
                }
                buf.try_reserve(PROBE)?;
                initialized = len;
            }
            let size = match initialized.checked_sub(len) {
                Some(ready) if ready > PROBE => ready,
                _ => most.min(buf.capacity() - len),
            };
            let mut room = BorrowedBuf::from(&mut buf.spare_capacity_mut()[..size]);
            if initialized >= len + size {
                // SAFETY: an earlier read has initialized it.
                unsafe { room.set_init() };
            }
            let mut cursor = room.unfilled();
            let result = uninterrupted(|| reader.read_buf(cursor.reborrow()));
            let (n, is_init) = (cursor.written(), cursor.is_init());
            if is_init {
                initialized = len + size;
            }
            // SAFETY: the reader has initialized what it has filled.
            unsafe { buf.set_len(len + n) };
            result?;
            if n == 0 {
                return Ok(len - start);
            }
            if expected.is_none() {
                if !is_init {
                    // No time is lost with the initialization of memory that is not filled.
                    most = usize::MAX;
                } else if n == most {
                    most = most.saturating_mul(2);
                }
            }
        }
    }

    /// Appends the bytes that `read` appends to the text, or nothing if they are not text.
    fn append_text(
        text: &mut String,
        read: impl FnOnce(&mut Vec<u8>) -> Result<usize>,
    ) -> Result<usize> {
        struct Guard<'a> {
            bytes: &'a mut Vec<u8>,
            len: usize,
        }
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.bytes.truncate(self.len);
            }
        }
        // SAFETY: the guard takes away what is not text.
        let bytes = unsafe { text.as_mut_vec() };
        let mut guard = Guard { len: bytes.len(), bytes };
        let result = read(guard.bytes);
        match crate::str::from_utf8(&guard.bytes[guard.len..]) {
            Ok(_) => guard.len = guard.bytes.len(),
            Err(_) => {
                result?;
                return Err(Error::INVALID_UTF8);
            }
        }
        result
    }
    pub(crate) fn __read_all_text<R: Read + ?Sized>(
        reader: &mut R,
        text: &mut String,
        expected: Option<usize>,
    ) -> Result<usize> {
        append_text(text, |bytes| __read_all(reader, bytes, expected))
    }

    /// Reads with a function of the system, which only writes to the buffer it gets.
    pub(crate) fn __read_into(
        mut cursor: BorrowedCursor<'_, u8>,
        read: impl FnOnce(&mut [u8]) -> Result<usize>,
    ) -> Result<()> {
        // SAFETY: `read` does not look at the bytes, and has filled as many as it says.
        unsafe {
            let n = read(&mut *(cursor.as_mut() as *mut [MaybeUninit<u8>] as *mut [u8]))?;
            cursor.advance(n);
        }
        Ok(())
    }

    #[rustc_must_implement_one_of(read, read_buf)]
    pub trait Read {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let mut buf = BorrowedBuf::from(buf);
            self.read_buf(buf.unfilled())?;
            Ok(buf.len())
        }
        fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
            let first = bufs.iter_mut().find(|b| !b.is_empty());
            self.read(first.map_or(&mut [][..], |b| &mut **b))
        }
        #[unstable(feature = "can_vector")]
        fn is_read_vectored(&self) -> bool {
            false
        }
        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            __read_all(self, buf, None)
        }
        fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
            __read_all_text(self, buf, None)
        }
        fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
            read_exact_from(self, buf)
        }
        #[unstable(feature = "read_buf")]
        fn read_buf(&mut self, mut buf: BorrowedCursor<'_, u8>) -> Result<()> {
            let n = self.read(buf.ensure_init())?;
            buf.advance_checked(n);
            Ok(())
        }
        #[unstable(feature = "read_buf")]
        fn read_buf_exact(&mut self, mut cursor: BorrowedCursor<'_, u8>) -> Result<()> {
            while cursor.capacity() > 0 {
                let before = cursor.written();
                uninterrupted(|| self.read_buf(cursor.reborrow()))?;
                if cursor.written() == before {
                    return Err(Error::READ_EXACT_EOF);
                }
            }
            Ok(())
        }
        fn by_ref(&mut self) -> &mut Self
        where
            Self: Sized,
        {
            self
        }
        fn bytes(self) -> Bytes<Self>
        where
            Self: Sized,
        {
            Bytes { inner: self }
        }
        fn chain<R: Read>(self, next: R) -> Chain<Self, R>
        where
            Self: Sized,
        {
            Chain { first: self, second: next, done_first: false }
        }
        fn take(self, limit: u64) -> Take<Self>
        where
            Self: Sized,
        {
            Take { inner: self, len: limit, limit }
        }
        #[unstable(feature = "read_array")]
        fn read_array<const N: usize>(&mut self) -> Result<[u8; N]>
        where
            Self: Sized,
        {
            let mut array = [0; N];
            self.read_exact(&mut array)?;
            Ok(array)
        }
    }

    /// How many bytes a reader has left, if that is known without reading.
    trait SizeHint {
        fn lower_bound(&self) -> usize;
        fn upper_bound(&self) -> Option<usize>;
    }
    impl<T: ?Sized> SizeHint for T {
        default fn lower_bound(&self) -> usize {
            0
        }
        default fn upper_bound(&self) -> Option<usize> {
            None
        }
    }
    impl<T> SizeHint for &mut T {
        fn lower_bound(&self) -> usize {
            SizeHint::lower_bound(&**self)
        }
        fn upper_bound(&self) -> Option<usize> {
            SizeHint::upper_bound(&**self)
        }
    }
    impl<T, A: Allocator> SizeHint for Box<T, A> {
        fn lower_bound(&self) -> usize {
            SizeHint::lower_bound(&**self)
        }
        fn upper_bound(&self) -> Option<usize> {
            SizeHint::upper_bound(&**self)
        }
    }
    impl SizeHint for &[u8] {
        fn lower_bound(&self) -> usize {
            self.len()
        }
        fn upper_bound(&self) -> Option<usize> {
            Some(self.len())
        }
    }
    impl SizeHint for Empty {
        fn upper_bound(&self) -> Option<usize> {
            Some(0)
        }
    }
    impl SizeHint for Repeat {
        fn lower_bound(&self) -> usize {
            usize::MAX
        }
    }
    impl<T, U> SizeHint for Chain<T, U> {
        fn lower_bound(&self) -> usize {
            SizeHint::lower_bound(&self.first) + SizeHint::lower_bound(&self.second)
        }
        fn upper_bound(&self) -> Option<usize> {
            let second = SizeHint::upper_bound(&self.second);
            SizeHint::upper_bound(&self.first)?.checked_add(second?)
        }
    }
    impl<T> SizeHint for Take<T> {
        fn lower_bound(&self) -> usize {
            self.limit.min(SizeHint::lower_bound(&self.inner) as u64) as usize
        }
        fn upper_bound(&self) -> Option<usize> {
            match SizeHint::upper_bound(&self.inner) {
                Some(bound) => Some(self.limit.min(bound as u64) as usize),
                None => self.limit.try_into().ok(),
            }
        }
    }
    impl<R: ?Sized> SizeHint for BufReader<R> {
        fn lower_bound(&self) -> usize {
            SizeHint::lower_bound(&self.inner) + self.buffer().len()
        }
        fn upper_bound(&self) -> Option<usize> {
            SizeHint::upper_bound(&self.inner)?.checked_add(self.buffer().len())
        }
    }

    fn read_exact_from<R: Read + ?Sized>(reader: &mut R, mut buf: &mut [u8]) -> Result<()> {
        while !buf.is_empty() {
            match uninterrupted(|| reader.read(buf))? {
                0 => return Err(Error::READ_EXACT_EOF),
                n => buf = &mut buf[n..],
            }
        }
        Ok(())
    }

    pub fn read_to_string<R: Read>(mut reader: R) -> Result<String> {
        let mut text = String::new();
        reader.read_to_string(&mut text)?;
        Ok(text)
    }

    pub trait Write {
        fn write(&mut self, buf: &[u8]) -> Result<usize>;
        fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
            let first = bufs.iter().find(|b| !b.is_empty());
            self.write(first.map_or(&[][..], |b| &**b))
        }
        #[unstable(feature = "can_vector")]
        fn is_write_vectored(&self) -> bool {
            false
        }
        fn flush(&mut self) -> Result<()>;
        fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
            while !buf.is_empty() {
                match uninterrupted(|| self.write(buf))? {
                    0 => return Err(Error::WRITE_ALL_EOF),
                    n => buf = &buf[n..],
                }
            }
            Ok(())
        }
        #[unstable(feature = "write_all_vectored")]
        fn write_all_vectored(&mut self, mut bufs: &mut [IoSlice<'_>]) -> Result<()> {
            // Empty buffers at the start would look like the end of the output.
            IoSlice::advance_slices(&mut bufs, 0);
            while !bufs.is_empty() {
                match uninterrupted(|| self.write_vectored(bufs))? {
                    0 => return Err(Error::WRITE_ALL_EOF),
                    n => IoSlice::advance_slices(&mut bufs, n),
                }
            }
            Ok(())
        }
        fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
            /// Keeps the error that the formatting functions cannot carry.
            struct Adapter<'a, T: ?Sized> {
                inner: &'a mut T,
                error: Result<()>,
            }
            impl<T: Write + ?Sized> fmt::Write for Adapter<'_, T> {
                fn write_str(&mut self, s: &str) -> fmt::Result {
                    self.inner.write_all(s.as_bytes()).map_err(|e| {
                        self.error = Err(e);
                        fmt::Error
                    })
                }
            }
            if let Some(text) = args.as_str() {
                return self.write_all(text.as_bytes());
            }
            let mut adapter = Adapter { inner: self, error: Ok(()) };
            match fmt::write(&mut adapter, args) {
                Ok(()) => Ok(()),
                Err(_) if adapter.error.is_err() => adapter.error,
                Err(_) => panic!(
                    "a formatting trait implementation returned an error when the underlying stream did not"
                ),
            }
        }
        fn by_ref(&mut self) -> &mut Self
        where
            Self: Sized,
        {
            self
        }
    }

    pub trait Seek {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64>;
        fn rewind(&mut self) -> Result<()> {
            self.seek(SeekFrom::Start(0)).map(drop)
        }
        #[unstable(feature = "seek_stream_len")]
        fn stream_len(&mut self) -> Result<u64> {
            let old = self.stream_position()?;
            let len = self.seek(SeekFrom::End(0))?;
            if old != len {
                self.seek(SeekFrom::Start(old))?;
            }
            Ok(len)
        }
        fn stream_position(&mut self) -> Result<u64> {
            self.seek(SeekFrom::Current(0))
        }
        fn seek_relative(&mut self, offset: i64) -> Result<()> {
            self.seek(SeekFrom::Current(offset)).map(drop)
        }
    }

    /// Passes the bytes up to and with the next `byte` to `take`.
    fn until<R: BufRead + ?Sized>(
        reader: &mut R,
        byte: u8,
        mut take: impl FnMut(&[u8]),
    ) -> Result<usize> {
        let mut read = 0;
        loop {
            let (done, used) = {
                let available = match reader.fill_buf() {
                    Ok(bytes) => bytes,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                let end = available.iter().position(|b| *b == byte);
                let used = end.map_or(available.len(), |at| at + 1);
                take(&available[..used]);
                (end.is_some(), used)
            };
            reader.consume(used);
            read += used;
            if done || used == 0 {
                return Ok(read);
            }
        }
    }

    pub trait BufRead: Read {
        fn fill_buf(&mut self) -> Result<&[u8]>;
        fn consume(&mut self, amount: usize);
        #[unstable(feature = "buf_read_has_data_left")]
        fn has_data_left(&mut self) -> Result<bool> {
            self.fill_buf().map(|b| !b.is_empty())
        }
        fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
            until(self, byte, |bytes| buf.extend_from_slice(bytes))
        }
        fn skip_until(&mut self, byte: u8) -> Result<usize> {
            until(self, byte, |_| {})
        }
        fn read_line(&mut self, buf: &mut String) -> Result<usize> {
            append_text(buf, |bytes| until(self, b'\n', |more| bytes.extend_from_slice(more)))
        }
        fn split(self, byte: u8) -> Split<Self>
        where
            Self: Sized,
        {
            Split { buf: self, delim: byte }
        }
        fn lines(self) -> Lines<Self>
        where
            Self: Sized,
        {
            Lines { buf: self }
        }
    }

    macro_rules! forwarded {
        ($(($($generic:tt)*) $t:ty;)*) => { $(
            impl<$($generic)*: Read + ?Sized> Read for $t {
                fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
                    (**self).read(buf)
                }
                fn read_buf(&mut self, cursor: BorrowedCursor<'_, u8>) -> Result<()> {
                    (**self).read_buf(cursor)
                }
                fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
                    (**self).read_vectored(bufs)
                }
                fn is_read_vectored(&self) -> bool {
                    (**self).is_read_vectored()
                }
                fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
                    (**self).read_to_end(buf)
                }
                fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
                    (**self).read_to_string(buf)
                }
                fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
                    (**self).read_exact(buf)
                }
                fn read_buf_exact(&mut self, cursor: BorrowedCursor<'_, u8>) -> Result<()> {
                    (**self).read_buf_exact(cursor)
                }
            }
            impl<$($generic)*: Write + ?Sized> Write for $t {
                fn write(&mut self, buf: &[u8]) -> Result<usize> {
                    (**self).write(buf)
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
                    (**self).write_vectored(bufs)
                }
                fn is_write_vectored(&self) -> bool {
                    (**self).is_write_vectored()
                }
                fn flush(&mut self) -> Result<()> {
                    (**self).flush()
                }
                fn write_all(&mut self, buf: &[u8]) -> Result<()> {
                    (**self).write_all(buf)
                }
                fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<()> {
                    (**self).write_all_vectored(bufs)
                }
                fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
                    (**self).write_fmt(args)
                }
            }
            impl<$($generic)*: Seek + ?Sized> Seek for $t {
                fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
                    (**self).seek(pos)
                }
                fn rewind(&mut self) -> Result<()> {
                    (**self).rewind()
                }
                fn stream_len(&mut self) -> Result<u64> {
                    (**self).stream_len()
                }
                fn stream_position(&mut self) -> Result<u64> {
                    (**self).stream_position()
                }
                fn seek_relative(&mut self, offset: i64) -> Result<()> {
                    (**self).seek_relative(offset)
                }
            }
            impl<$($generic)*: BufRead + ?Sized> BufRead for $t {
                fn fill_buf(&mut self) -> Result<&[u8]> {
                    (**self).fill_buf()
                }
                fn consume(&mut self, amount: usize) {
                    (**self).consume(amount)
                }
                fn has_data_left(&mut self) -> Result<bool> {
                    (**self).has_data_left()
                }
                fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
                    (**self).read_until(byte, buf)
                }
                fn skip_until(&mut self, byte: u8) -> Result<usize> {
                    (**self).skip_until(byte)
                }
                fn read_line(&mut self, buf: &mut String) -> Result<usize> {
                    (**self).read_line(buf)
                }
            }
        )* };
    }
    forwarded! {
        (T) &mut T;
        (A: Allocator, T) Box<T, A>;
    }

    impl Read for &[u8] {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let n = buf.len().min(self.len());
            let (head, rest) = self.split_at(n);
            buf[..n].copy_from_slice(head);
            *self = rest;
            Ok(n)
        }
        fn read_buf(&mut self, mut cursor: BorrowedCursor<'_, u8>) -> Result<()> {
            let (head, rest) = self.split_at(cursor.capacity().min(self.len()));
            cursor.append(head);
            *self = rest;
            Ok(())
        }
        fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
            let mut read = 0;
            for buf in bufs {
                read += self.read(buf)?;
                if self.is_empty() {
                    break;
                }
            }
            Ok(read)
        }
        fn is_read_vectored(&self) -> bool {
            true
        }
        fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
            if buf.len() > self.len() {
                *self = &self[self.len()..];
                return Err(Error::READ_EXACT_EOF);
            }
            self.read(buf).map(drop)
        }
        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            let len = self.len();
            buf.try_reserve(len)?;
            buf.extend_from_slice(mem::take(self));
            Ok(len)
        }
        fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
            let text = crate::str::from_utf8(self).map_err(|_| Error::INVALID_UTF8)?;
            buf.try_reserve(text.len())?;
            buf.push_str(text);
            Ok(mem::take(self).len())
        }
    }
    impl BufRead for &[u8] {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            Ok(*self)
        }
        fn consume(&mut self, amount: usize) {
            *self = &self[amount..];
        }
    }

    impl Write for &mut [u8] {
        fn write(&mut self, data: &[u8]) -> Result<usize> {
            let n = data.len().min(self.len());
            let (head, rest) = mem::take(self).split_at_mut(n);
            head.copy_from_slice(&data[..n]);
            *self = rest;
            Ok(n)
        }
        fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
            let mut written = 0;
            for buf in bufs {
                written += self.write(buf)?;
                if self.is_empty() {
                    break;
                }
            }
            Ok(written)
        }
        fn is_write_vectored(&self) -> bool {
            true
        }
        fn write_all(&mut self, data: &[u8]) -> Result<()> {
            match self.write(data)? < data.len() {
                true => Err(Error::WRITE_ALL_EOF),
                false => Ok(()),
            }
        }
        fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<()> {
            bufs.iter().try_for_each(|b| self.write_all(b))
        }
        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }

    macro_rules! growing_writers {
        ($(($($generic:tt)*) $t:ty: $buf:ident => $extend:expr;)*) => { $(
            impl<$($generic)*> Write for $t {
                fn write(&mut self, $buf: &[u8]) -> Result<usize> {
                    let extend: fn(&mut $t, &[u8]) = $extend;
                    extend(self, $buf);
                    Ok($buf.len())
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
                    self.reserve(bufs.iter().map(|b| b.len()).sum());
                    bufs.iter().map(|b| self.write(b)).sum()
                }
                fn is_write_vectored(&self) -> bool {
                    true
                }
                fn write_all(&mut self, buf: &[u8]) -> Result<()> {
                    self.write(buf).map(drop)
                }
                fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<()> {
                    self.write_vectored(bufs).map(drop)
                }
                fn flush(&mut self) -> Result<()> {
                    Ok(())
                }
            }
        )* };
    }
    growing_writers! {
        (A: Allocator) Vec<u8, A>: buf => |to, buf| to.extend_from_slice(buf);
        () VecDeque<u8>: buf => |to, buf| to.extend(buf);
    }

    impl Write for BorrowedCursor<'_, u8> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let n = buf.len().min(self.capacity());
            self.append(&buf[..n]);
            Ok(n)
        }
        fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
            bufs.iter().map(|b| self.write(b)).sum()
        }
        fn is_write_vectored(&self) -> bool {
            true
        }
        fn write_all(&mut self, buf: &[u8]) -> Result<()> {
            match self.write(buf)? < buf.len() {
                true => Err(Error::WRITE_ALL_EOF),
                false => Ok(()),
            }
        }
        fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<()> {
            bufs.iter().try_for_each(|b| self.write_all(b))
        }
        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }

    impl Read for VecDeque<u8> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let n = self.as_slices().0.read(buf)?;
            self.drain(..n);
            Ok(n)
        }
        fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
            if buf.len() > self.len() {
                self.clear();
                return Err(Error::READ_EXACT_EOF);
            }
            let bytes = self.drain(..buf.len());
            for (to, from) in buf.iter_mut().zip(bytes) {
                *to = from;
            }
            Ok(())
        }
        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            let len = self.len();
            buf.try_reserve(len)?;
            let (front, back) = self.as_slices();
            buf.extend_from_slice(front);
            buf.extend_from_slice(back);
            self.clear();
            Ok(len)
        }
    }
    impl BufRead for VecDeque<u8> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            Ok(self.as_slices().0)
        }
        fn consume(&mut self, amount: usize) {
            self.drain(..amount);
        }
    }

    #[derive(Debug)]
    pub struct Chain<T, U> {
        first: T,
        second: U,
        done_first: bool,
    }
    impl<T, U> Chain<T, U> {
        pub fn into_inner(self) -> (T, U) {
            (self.first, self.second)
        }
        pub fn get_ref(&self) -> (&T, &U) {
            (&self.first, &self.second)
        }
        pub fn get_mut(&mut self) -> (&mut T, &mut U) {
            (&mut self.first, &mut self.second)
        }
    }
    impl<T: Read, U: Read> Read for Chain<T, U> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            if !self.done_first {
                match self.first.read(buf)? {
                    0 if !buf.is_empty() => self.done_first = true,
                    n => return Ok(n),
                }
            }
            self.second.read(buf)
        }
        fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
            if !self.done_first {
                match self.first.read_vectored(bufs)? {
                    0 if bufs.iter().any(|b| !b.is_empty()) => self.done_first = true,
                    n => return Ok(n),
                }
            }
            self.second.read_vectored(bufs)
        }
        fn is_read_vectored(&self) -> bool {
            self.first.is_read_vectored() || self.second.is_read_vectored()
        }
        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            let mut read = 0;
            if !self.done_first {
                read += self.first.read_to_end(buf)?;
                self.done_first = true;
            }
            Ok(read + self.second.read_to_end(buf)?)
        }
    }
    impl<T: BufRead, U: BufRead> BufRead for Chain<T, U> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            if !self.done_first {
                match self.first.fill_buf()? {
                    bytes if bytes.is_empty() => self.done_first = true,
                    // SAFETY: the bytes stay borrowed from `self`, which nothing below changes.
                    bytes => return Ok(unsafe { &*(bytes as *const [u8]) }),
                }
            }
            self.second.fill_buf()
        }
        fn consume(&mut self, amount: usize) {
            match self.done_first {
                false => self.first.consume(amount),
                true => self.second.consume(amount),
            }
        }
        fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
            let mut read = 0;
            if !self.done_first {
                let n = self.first.read_until(byte, buf)?;
                read += n;
                if n != 0 && buf.last() == Some(&byte) {
                    return Ok(read);
                }
                self.done_first = true;
            }
            Ok(read + self.second.read_until(byte, buf)?)
        }
    }

    #[derive(Debug)]
    pub struct Take<T> {
        inner: T,
        len: u64,
        limit: u64,
    }
    impl<T> Take<T> {
        pub fn limit(&self) -> u64 {
            self.limit
        }
        #[unstable(feature = "seek_io_take_position")]
        pub fn position(&self) -> u64 {
            self.len - self.limit
        }
        pub fn set_limit(&mut self, limit: u64) {
            (self.len, self.limit) = (limit, limit);
        }
        pub fn into_inner(self) -> T {
            self.inner
        }
        pub fn get_ref(&self) -> &T {
            &self.inner
        }
        pub fn get_mut(&mut self) -> &mut T {
            &mut self.inner
        }
    }
    impl<T: Read> Read for Take<T> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            // The inner reader could wait.
            if self.limit == 0 {
                return Ok(0);
            }
            let most = self.limit.min(buf.len() as u64) as usize;
            let n = self.inner.read(&mut buf[..most])?;
            assert!(n as u64 <= self.limit, "number of read bytes exceeds limit");
            self.limit -= n as u64;
            Ok(n)
        }
        fn read_buf(&mut self, mut buf: BorrowedCursor<'_, u8>) -> Result<()> {
            if self.limit == 0 {
                return Ok(());
            }
            let size = self.limit.min(buf.capacity() as u64) as usize;
            let was_init = buf.is_init();
            // SAFETY: only initialized bytes are written to it.
            let mut part = BorrowedBuf::from(unsafe { &mut buf.as_mut()[..size] });
            if was_init {
                unsafe { part.set_init() };
            }
            let result = self.inner.read_buf(part.unfilled());
            let (n, is_init) = (part.len(), part.is_init());
            // SAFETY: the reader has initialized what it has filled, or all of `part`.
            unsafe {
                if is_init && !was_init {
                    buf.as_mut()[size..].fill(MaybeUninit::new(0));
                    buf.set_init();
                }
                buf.advance(n);
            }
            self.limit -= n as u64;
            result
        }
    }
    impl<T: BufRead> BufRead for Take<T> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            if self.limit == 0 {
                return Ok(&[]);
            }
            let bytes = self.inner.fill_buf()?;
            Ok(&bytes[..self.limit.min(bytes.len() as u64) as usize])
        }
        fn consume(&mut self, amount: usize) {
            let amount = self.limit.min(amount as u64);
            self.limit -= amount;
            self.inner.consume(amount as usize);
        }
    }
    impl<T: Seek> Seek for Take<T> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            let to = match pos {
                SeekFrom::Start(v) => Some(v),
                SeekFrom::Current(v) => self.position().checked_add_signed(v),
                SeekFrom::End(v) => self.len.checked_add_signed(v),
            };
            let to = to.filter(|to| *to <= self.len).ok_or(ErrorKind::InvalidInput)?;
            while to != self.position() {
                let step = i128::from(to) - i128::from(self.position());
                let step = step.clamp(i64::MIN.into(), i64::MAX.into()) as i64;
                self.inner.seek_relative(step)?;
                self.limit = self.limit.wrapping_sub(step as u64);
            }
            Ok(to)
        }
        fn stream_len(&mut self) -> Result<u64> {
            Ok(self.len)
        }
        fn stream_position(&mut self) -> Result<u64> {
            Ok(self.position())
        }
        fn seek_relative(&mut self, offset: i64) -> Result<()> {
            let to = self.position().checked_add_signed(offset);
            if to.is_none_or(|to| to > self.len) {
                return Err(ErrorKind::InvalidInput.into());
            }
            self.inner.seek_relative(offset)?;
            self.limit = self.limit.wrapping_sub(offset as u64);
            Ok(())
        }
    }

    #[derive(Debug)]
    pub struct Bytes<R> {
        inner: R,
    }
    impl<R: Read> Iterator for Bytes<R> {
        type Item = Result<u8>;
        fn next(&mut self) -> Option<Result<u8>> {
            let mut byte = [0];
            match uninterrupted(|| self.inner.read(&mut byte)) {
                Ok(0) => None,
                result => Some(result.map(|_| byte[0])),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (SizeHint::lower_bound(&self.inner), SizeHint::upper_bound(&self.inner))
        }
    }

    #[derive(Debug)]
    pub struct Split<B> {
        buf: B,
        delim: u8,
    }
    impl<B: BufRead> Iterator for Split<B> {
        type Item = Result<Vec<u8>>;
        fn next(&mut self) -> Option<Result<Vec<u8>>> {
            let mut part = Vec::new();
            match self.buf.read_until(self.delim, &mut part) {
                Ok(0) => None,
                Ok(_) => {
                    part.pop_if(|b| *b == self.delim);
                    Some(Ok(part))
                }
                Err(e) => Some(Err(e)),
            }
        }
    }

    #[derive(Debug)]
    pub struct Lines<B> {
        buf: B,
    }
    impl<B: BufRead> Iterator for Lines<B> {
        type Item = Result<String>;
        fn next(&mut self) -> Option<Result<String>> {
            let mut line = String::new();
            match self.buf.read_line(&mut line) {
                Ok(0) => None,
                Ok(_) => {
                    if line.ends_with('\n') {
                        line.pop();
                        if line.ends_with('\r') {
                            line.pop();
                        }
                    }
                    Some(Ok(line))
                }
                Err(e) => Some(Err(e)),
            }
        }
    }

    #[derive(Debug, Default, Eq, PartialEq)]
    pub struct Cursor<T> {
        inner: T,
        pos: u64,
    }
    impl<T> Cursor<T> {
        pub const fn new(inner: T) -> Cursor<T> {
            Cursor { inner, pos: 0 }
        }
        pub fn into_inner(self) -> T {
            self.inner
        }
        pub const fn get_ref(&self) -> &T {
            &self.inner
        }
        pub const fn get_mut(&mut self) -> &mut T {
            &mut self.inner
        }
        pub const fn position(&self) -> u64 {
            self.pos
        }
        pub const fn set_position(&mut self, pos: u64) {
            self.pos = pos;
        }
        #[unstable(feature = "core_io_internals")]
        pub const fn into_parts_mut(&mut self) -> (&mut u64, &mut T) {
            (&mut self.pos, &mut self.inner)
        }
    }
    impl<T: Clone> Clone for Cursor<T> {
        fn clone(&self) -> Self {
            Cursor { inner: self.inner.clone(), pos: self.pos }
        }
        fn clone_from(&mut self, other: &Self) {
            self.inner.clone_from(&other.inner);
            self.pos = other.pos;
        }
    }
    impl<T: AsMut<[u8]>> Cursor<T> {
        #[unstable(feature = "cursor_split")]
        pub fn split_mut(&mut self) -> (&mut [u8], &mut [u8]) {
            let bytes = self.inner.as_mut();
            let at = self.pos.min(bytes.len() as u64) as usize;
            bytes.split_at_mut(at)
        }
    }
    impl<T: AsRef<[u8]>> Cursor<T> {
        #[unstable(feature = "cursor_split")]
        pub fn split(&self) -> (&[u8], &[u8]) {
            let bytes = self.inner.as_ref();
            bytes.split_at(self.pos.min(bytes.len() as u64) as usize)
        }
        /// Reads from the bytes behind the position, and moves it.
        fn advance<R>(&mut self, read: impl FnOnce(&mut &[u8]) -> Result<R>) -> Result<R> {
            let mut rest = Cursor::split(self).1;
            let before = rest.len();
            let result = read(&mut rest);
            self.pos += (before - rest.len()) as u64;
            result
        }
    }
    impl<T: AsRef<[u8]>> Read for Cursor<T> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            self.advance(|rest| rest.read(buf))
        }
        fn read_buf(&mut self, cursor: BorrowedCursor<'_, u8>) -> Result<()> {
            self.advance(|rest| rest.read_buf(cursor))
        }
        fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
            self.advance(|rest| rest.read_vectored(bufs))
        }
        fn is_read_vectored(&self) -> bool {
            true
        }
        fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
            let result = self.advance(|rest| rest.read_exact(buf));
            if result.is_err() {
                self.pos = self.inner.as_ref().len() as u64;
            }
            result
        }
        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            self.advance(|rest| rest.read_to_end(buf))
        }
        fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
            self.advance(|rest| rest.read_to_string(buf))
        }
    }
    impl<T: AsRef<[u8]>> BufRead for Cursor<T> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            Ok(Cursor::split(self).1)
        }
        fn consume(&mut self, amount: usize) {
            self.pos += amount as u64;
        }
    }
    impl<T: AsRef<[u8]>> Seek for Cursor<T> {
        fn seek(&mut self, style: SeekFrom) -> Result<u64> {
            let (base, offset) = match style {
                SeekFrom::Start(n) => {
                    self.pos = n;
                    return Ok(n);
                }
                SeekFrom::End(n) => (self.inner.as_ref().len() as u64, n),
                SeekFrom::Current(n) => (self.pos, n),
            };
            let message = "invalid seek to a negative or overflowing position";
            let invalid = Error::__const(ErrorKind::InvalidInput, message);
            self.pos = base.checked_add_signed(offset).ok_or(invalid)?;
            Ok(self.pos)
        }
        fn stream_len(&mut self) -> Result<u64> {
            Ok(self.inner.as_ref().len() as u64)
        }
        fn stream_position(&mut self) -> Result<u64> {
            Ok(self.pos)
        }
    }

    macro_rules! cursor_writers {
        ($(($($generic:tt)*) $t:ty: $write:ident $($slice:ident)*;)*) => { $(
            impl<$($generic)*> Write for Cursor<$t> {
                fn write(&mut self, buf: &[u8]) -> Result<usize> {
                    $write(&mut self.pos, &mut self.inner $(.$slice())*, &[IoSlice::new(buf)])
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
                    $write(&mut self.pos, &mut self.inner $(.$slice())*, bufs)
                }
                fn is_write_vectored(&self) -> bool {
                    true
                }
                fn write_all(&mut self, buf: &[u8]) -> Result<()> {
                    match self.write(buf)? < buf.len() {
                        true => Err(Error::WRITE_ALL_EOF),
                        false => Ok(()),
                    }
                }
                fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<()> {
                    bufs.iter().try_for_each(|b| self.write_all(b))
                }
                fn flush(&mut self) -> Result<()> {
                    Ok(())
                }
            }
        )* };
    }
    cursor_writers! {
        () &mut [u8]: write_to_slice;
        (A: Allocator) &mut Vec<u8, A>: write_to_vec;
        (A: Allocator) Vec<u8, A>: write_to_vec;
        (A: Allocator) Box<[u8], A>: write_to_slice;
        (const N: usize) [u8; N]: write_to_slice;
    }
    fn write_to_slice(pos: &mut u64, slice: &mut [u8], bufs: &[IoSlice<'_>]) -> Result<usize> {
        let start = (*pos).min(slice.len() as u64) as usize;
        let written = (&mut slice[start..]).write_vectored(bufs)?;
        *pos += written as u64;
        Ok(written)
    }
    fn write_to_vec<A: Allocator>(
        pos: &mut u64,
        vec: &mut Vec<u8, A>,
        bufs: &[IoSlice<'_>],
    ) -> Result<usize> {
        let message = "cursor position exceeds maximum possible vector length";
        let invalid = Error::__const(ErrorKind::InvalidInput, message);
        let start = usize::try_from(*pos).map_err(|_| invalid)?;
        let len: usize = bufs.iter().map(|b| b.len()).sum();
        vec.reserve(start.saturating_add(len).saturating_sub(vec.len()));
        if vec.len() < start {
            vec.resize(start, 0);
        }
        let mut at = start;
        for buf in bufs {
            let over = buf.len().min(vec.len() - at);
            vec[at..at + over].copy_from_slice(&buf[..over]);
            vec.extend_from_slice(&buf[over..]);
            at += buf.len();
        }
        *pos += len as u64;
        Ok(len)
    }

    #[non_exhaustive]
    #[derive(Copy, Clone, Debug, Default)]
    pub struct Empty;
    pub const fn empty() -> Empty {
        Empty
    }
    #[non_exhaustive]
    #[derive(Copy, Clone, Debug, Default)]
    pub struct Sink;
    pub const fn sink() -> Sink {
        Sink
    }
    pub struct Repeat {
        byte: u8,
    }
    pub const fn repeat(byte: u8) -> Repeat {
        Repeat { byte }
    }

    impl Read for Empty {
        fn read(&mut self, _buf: &mut [u8]) -> Result<usize> {
            Ok(0)
        }
    }
    impl BufRead for Empty {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            Ok(&[])
        }
        fn consume(&mut self, _n: usize) {}
    }
    impl Seek for Empty {
        fn seek(&mut self, _pos: SeekFrom) -> Result<u64> {
            Ok(0)
        }
    }
    impl Read for Repeat {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            buf.fill(self.byte);
            Ok(buf.len())
        }
        fn read_buf(&mut self, mut buf: BorrowedCursor<'_, u8>) -> Result<()> {
            // SAFETY: all bytes are written.
            unsafe {
                buf.as_mut().fill(MaybeUninit::new(self.byte));
                buf.advance(buf.capacity());
            }
            Ok(())
        }
        fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
            self.read(buf).map(drop)
        }
        fn read_to_end(&mut self, _: &mut Vec<u8>) -> Result<usize> {
            Err(ErrorKind::OutOfMemory.into())
        }
        fn read_to_string(&mut self, _: &mut String) -> Result<usize> {
            Err(ErrorKind::OutOfMemory.into())
        }
        fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
            bufs.iter_mut().map(|b| self.read(b)).sum()
        }
        fn is_read_vectored(&self) -> bool {
            true
        }
    }
    impl fmt::Debug for Repeat {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Repeat").finish_non_exhaustive()
        }
    }

    macro_rules! swallowing {
        ($($t:ty)*) => { $(
            impl Write for $t {
                fn write(&mut self, buf: &[u8]) -> Result<usize> {
                    Ok(buf.len())
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
                    Ok(bufs.iter().map(|b| b.len()).sum())
                }
                fn is_write_vectored(&self) -> bool {
                    true
                }
                fn write_all(&mut self, _buf: &[u8]) -> Result<()> {
                    Ok(())
                }
                fn write_all_vectored(&mut self, _bufs: &mut [IoSlice<'_>]) -> Result<()> {
                    Ok(())
                }
                fn write_fmt(&mut self, _args: fmt::Arguments<'_>) -> Result<()> {
                    Ok(())
                }
                fn flush(&mut self) -> Result<()> {
                    Ok(())
                }
            }
        )* };
    }
    swallowing! { Empty &Empty Sink &Sink }

    pub fn copy<R: ?Sized, W: ?Sized>(reader: &mut R, writer: &mut W) -> Result<u64>
    where
        R: Read,
        W: Write,
    {
        let from = CopyFrom::buffer_size(reader);
        if from >= BUFFER_SIZE && from >= CopyTo::buffer_size(writer) {
            return CopyFrom::copy_to(reader, writer);
        }
        CopyTo::copy_from(writer, reader)
    }

    fn copy_with_buffer<R: Read + ?Sized, W: Write + ?Sized>(
        reader: &mut R,
        writer: &mut W,
    ) -> Result<u64> {
        let mut bytes = [MaybeUninit::uninit(); BUFFER_SIZE];
        let mut buf = BorrowedBuf::from(&mut bytes[..]);
        let mut copied = 0;
        loop {
            uninterrupted(|| reader.read_buf(buf.unfilled()))?;
            if buf.len() == 0 {
                return Ok(copied);
            }
            copied += buf.len() as u64;
            writer.write_all(buf.filled())?;
            buf.clear();
        }
    }

    /// Readers whose own memory can be written.
    trait CopyFrom {
        fn buffer_size(&self) -> usize;
        fn copy_to<W: Write + ?Sized>(&mut self, to: &mut W) -> Result<u64>;
    }
    impl<T: Read + ?Sized> CopyFrom for T {
        default fn buffer_size(&self) -> usize {
            0
        }
        default fn copy_to<W: Write + ?Sized>(&mut self, to: &mut W) -> Result<u64> {
            copy_with_buffer(self, to)
        }
    }
    impl CopyFrom for &[u8] {
        fn buffer_size(&self) -> usize {
            usize::MAX
        }
        fn copy_to<W: Write + ?Sized>(&mut self, to: &mut W) -> Result<u64> {
            to.write_all(self)?;
            Ok(mem::take(self).len() as u64)
        }
    }
    impl CopyFrom for VecDeque<u8> {
        fn buffer_size(&self) -> usize {
            usize::MAX
        }
        fn copy_to<W: Write + ?Sized>(&mut self, to: &mut W) -> Result<u64> {
            let len = self.len();
            let (front, back) = self.as_slices();
            to.write_all_vectored(&mut [IoSlice::new(front), IoSlice::new(back)])?;
            self.clear();
            Ok(len as u64)
        }
    }
    impl<R: ?Sized> CopyFrom for BufReader<R>
    where
        Self: Read,
    {
        fn buffer_size(&self) -> usize {
            self.capacity()
        }
        fn copy_to<W: Write + ?Sized>(&mut self, to: &mut W) -> Result<u64> {
            let mut copied = 0;
            loop {
                // Also a read of nothing fills an empty buffer.
                uninterrupted(|| self.read(&mut []))?;
                let bytes = self.buffer();
                if bytes.is_empty() {
                    return Ok(copied);
                }
                to.write_all(bytes)?;
                copied += bytes.len() as u64;
                self.discard();
            }
        }
    }

    /// Writers into whose memory can be read.
    trait CopyTo {
        fn buffer_size(&self) -> usize;
        fn copy_from<R: Read + ?Sized>(&mut self, from: &mut R) -> Result<u64>;
    }
    impl<T: Write + ?Sized> CopyTo for T {
        default fn buffer_size(&self) -> usize {
            0
        }
        default fn copy_from<R: Read + ?Sized>(&mut self, from: &mut R) -> Result<u64> {
            copy_with_buffer(from, self)
        }
    }
    impl CopyTo for Vec<u8> {
        fn buffer_size(&self) -> usize {
            self.capacity() - self.len()
        }
        fn copy_from<R: Read + ?Sized>(&mut self, from: &mut R) -> Result<u64> {
            from.read_to_end(self).map(|n| n as u64)
        }
    }
    impl<W: Write + ?Sized> CopyTo for BufWriter<W> {
        fn buffer_size(&self) -> usize {
            self.capacity()
        }
        fn copy_from<R: Read + ?Sized>(&mut self, from: &mut R) -> Result<u64> {
            if self.capacity() < BUFFER_SIZE {
                return copy_with_buffer(from, self);
            }
            let (mut copied, mut is_init) = (0, false);
            loop {
                if self.buf.capacity() - self.buf.len() < BUFFER_SIZE {
                    self.flush_buf()?;
                    continue;
                }
                let mut room = BorrowedBuf::from(self.buf.spare_capacity_mut());
                if is_init {
                    // SAFETY: the read before has initialized the memory.
                    unsafe { room.set_init() };
                }
                uninterrupted(|| from.read_buf(room.unfilled()))?;
                let n = room.len();
                is_init = room.is_init();
                if n == 0 {
                    return Ok(copied);
                }
                copied += n as u64;
                // SAFETY: the reader has initialized what it has filled.
                unsafe { self.buf.set_len(self.buf.len() + n) };
            }
        }
    }

    pub struct BufReader<R: ?Sized> {
        buf: Box<[u8]>,
        pos: usize,
        end: usize,
        inner: R,
    }
    impl<R: Read> BufReader<R> {
        pub fn new(inner: R) -> BufReader<R> {
            BufReader::with_capacity(BUFFER_SIZE, inner)
        }
        pub fn with_capacity(capacity: usize, inner: R) -> BufReader<R> {
            BufReader { buf: vec![0; capacity].into(), pos: 0, end: 0, inner }
        }
    }
    impl<R: Read + ?Sized> BufReader<R> {
        #[unstable(feature = "bufreader_peek")]
        pub fn peek(&mut self, n: usize) -> Result<&[u8]> {
            assert!(n <= self.capacity());
            while n > self.end - self.pos {
                if self.pos > 0 {
                    self.buf.copy_within(self.pos..self.end, 0);
                    (self.pos, self.end) = (0, self.end - self.pos);
                }
                match self.inner.read(&mut self.buf[self.end..])? {
                    0 => break,
                    more => self.end += more,
                }
            }
            Ok(&self.buf[self.pos..self.end.min(self.pos + n)])
        }
    }
    impl<R: ?Sized> BufReader<R> {
        pub fn get_ref(&self) -> &R {
            &self.inner
        }
        pub fn get_mut(&mut self) -> &mut R {
            &mut self.inner
        }
        pub fn buffer(&self) -> &[u8] {
            &self.buf[self.pos..self.end]
        }
        pub fn capacity(&self) -> usize {
            self.buf.len()
        }
        pub fn into_inner(self) -> R
        where
            R: Sized,
        {
            self.inner
        }
        fn discard(&mut self) {
            (self.pos, self.end) = (0, 0);
        }
    }
    impl<R: ?Sized + Seek> BufReader<R> {
        pub fn seek_relative(&mut self, offset: i64) -> Result<()> {
            let to = (self.pos as u64).checked_add_signed(offset);
            if let Some(to) = to.filter(|to| *to <= self.end as u64) {
                self.pos = to as usize;
                return Ok(());
            }
            self.seek(SeekFrom::Current(offset)).map(drop)
        }
    }
    impl<R: ?Sized + Read> Read for BufReader<R> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            // A large read does not go through the empty buffer.
            if self.pos == self.end && buf.len() >= self.capacity() {
                self.discard();
                return self.inner.read(buf);
            }
            let n = self.fill_buf()?.read(buf)?;
            self.consume(n);
            Ok(n)
        }
        fn read_buf(&mut self, mut cursor: BorrowedCursor<'_, u8>) -> Result<()> {
            if self.pos == self.end && cursor.capacity() >= self.capacity() {
                self.discard();
                return self.inner.read_buf(cursor);
            }
            let before = cursor.written();
            self.fill_buf()?.read_buf(cursor.reborrow())?;
            self.consume(cursor.written() - before);
            Ok(())
        }
        fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
            if let Some(bytes) = self.buffer().get(..buf.len()) {
                buf.copy_from_slice(bytes);
                self.pos += buf.len();
                return Ok(());
            }
            read_exact_from(self, buf)
        }
        fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
            let len: usize = bufs.iter().map(|b| b.len()).sum();
            if self.pos == self.end && len >= self.capacity() {
                self.discard();
                return self.inner.read_vectored(bufs);
            }
            let n = self.fill_buf()?.read_vectored(bufs)?;
            self.consume(n);
            Ok(n)
        }
        fn is_read_vectored(&self) -> bool {
            self.inner.is_read_vectored()
        }
        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            let bytes = self.buffer();
            let n = bytes.len();
            buf.try_reserve(n)?;
            buf.extend_from_slice(bytes);
            self.discard();
            Ok(n + self.inner.read_to_end(buf)?)
        }
        fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
            if buf.is_empty() {
                return append_text(buf, |bytes| self.read_to_end(bytes));
            }
            // The text stays as it is if there is an error.
            let mut bytes = Vec::new();
            self.read_to_end(&mut bytes)?;
            let text = crate::str::from_utf8(&bytes).map_err(|_| Error::INVALID_UTF8)?;
            buf.push_str(text);
            Ok(text.len())
        }
    }
    impl<R: ?Sized + Read> BufRead for BufReader<R> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            if self.pos == self.end {
                self.discard();
                self.end = self.inner.read(&mut self.buf)?;
            }
            Ok(self.buffer())
        }
        fn consume(&mut self, amount: usize) {
            self.pos = self.end.min(self.pos + amount);
        }
    }
    impl<R: ?Sized + Seek> Seek for BufReader<R> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            let result = match pos {
                SeekFrom::Current(n) => {
                    let ahead = (self.end - self.pos) as i64;
                    match n.checked_sub(ahead) {
                        Some(offset) => self.inner.seek(SeekFrom::Current(offset))?,
                        None => {
                            self.inner.seek(SeekFrom::Current(-ahead))?;
                            self.discard();
                            self.inner.seek(SeekFrom::Current(n))?
                        }
                    }
                }
                _ => self.inner.seek(pos)?,
            };
            self.discard();
            Ok(result)
        }
        fn stream_position(&mut self) -> Result<u64> {
            let ahead = (self.end - self.pos) as u64;
            let message = "overflow when subtracting remaining buffer size from inner stream position";
            self.inner.stream_position().map(|pos| pos.checked_sub(ahead).expect(message))
        }
        fn seek_relative(&mut self, offset: i64) -> Result<()> {
            self.seek_relative(offset)
        }
    }
    impl<R: ?Sized + fmt::Debug> fmt::Debug for BufReader<R> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("BufReader")
                .field("reader", &&self.inner)
                .field("buffer", &format_args!("{}/{}", self.end - self.pos, self.capacity()))
                .finish()
        }
    }

    pub struct BufWriter<W: ?Sized + Write> {
        buf: Vec<u8>,
        /// The writer panicked in a write, so it is not known what it has written.
        panicked: bool,
        inner: W,
    }
    impl<W: Write> BufWriter<W> {
        pub fn new(inner: W) -> BufWriter<W> {
            BufWriter::with_capacity(BUFFER_SIZE, inner)
        }
        pub fn with_capacity(capacity: usize, inner: W) -> BufWriter<W> {
            BufWriter { buf: Vec::with_capacity(capacity), panicked: false, inner }
        }
        pub fn into_inner(mut self) -> CoreResult<W, IntoInnerError<BufWriter<W>>> {
            match self.flush_buf() {
                Err(e) => Err(IntoInnerError(self, e)),
                Ok(()) => Ok(self.into_parts().0),
            }
        }
        pub fn into_parts(self) -> (W, CoreResult<Vec<u8>, WriterPanicked>) {
            let mut this = mem::ManuallyDrop::new(self);
            let buf = mem::take(&mut this.buf);
            let buf = if this.panicked { Err(WriterPanicked { buf }) } else { Ok(buf) };
            // SAFETY: nothing uses the writer in `this` any more.
            (unsafe { (&raw const this.inner).read() }, buf)
        }
    }
    impl<W: ?Sized + Write> BufWriter<W> {
        /// Writes what is in the buffer. What was written leaves it, also after an error.
        fn flush_buf(&mut self) -> Result<()> {
            struct Guard<'a> {
                buf: &'a mut Vec<u8>,
                written: usize,
            }
            impl Drop for Guard<'_> {
                fn drop(&mut self) {
                    if self.written > 0 {
                        self.buf.drain(..self.written);
                    }
                }
            }
            let mut guard = Guard { buf: &mut self.buf, written: 0 };
            while guard.written < guard.buf.len() {
                self.panicked = true;
                let result = uninterrupted(|| self.inner.write(&guard.buf[guard.written..]));
                self.panicked = false;
                match result? {
                    0 => {
                        let message = "failed to write the buffered data";
                        return Err(Error::__const(ErrorKind::WriteZero, message));
                    }
                    n => guard.written += n,
                }
            }
            Ok(())
        }
        /// Puts as much of `buf` into the buffer as fits.
        fn write_to_buf(&mut self, buf: &[u8]) -> usize {
            let n = buf.len().min(self.buf.capacity() - self.buf.len());
            self.buf.extend_from_slice(&buf[..n]);
            n
        }
        fn direct<T>(&mut self, write: impl FnOnce(&mut W) -> T) -> T {
            self.panicked = true;
            let result = write(&mut self.inner);
            self.panicked = false;
            result
        }
        pub fn get_ref(&self) -> &W {
            &self.inner
        }
        pub fn get_mut(&mut self) -> &mut W {
            &mut self.inner
        }
        pub fn buffer(&self) -> &[u8] {
            &self.buf
        }
        pub fn capacity(&self) -> usize {
            self.buf.capacity()
        }
    }
    impl<W: ?Sized + Write> Write for BufWriter<W> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            if buf.len() > self.buf.capacity() - self.buf.len() {
                self.flush_buf()?;
            }
            if buf.len() >= self.buf.capacity() {
                return self.direct(|w| w.write(buf));
            }
            Ok(self.write_to_buf(buf))
        }
        fn write_all(&mut self, buf: &[u8]) -> Result<()> {
            if buf.len() > self.buf.capacity() - self.buf.len() {
                self.flush_buf()?;
            }
            if buf.len() >= self.buf.capacity() {
                return self.direct(|w| w.write_all(buf));
            }
            self.write_to_buf(buf);
            Ok(())
        }
        fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
            if self.inner.is_write_vectored() {
                let len = bufs.iter().fold(0usize, |sum, b| sum.saturating_add(b.len()));
                if len > self.buf.capacity() - self.buf.len() {
                    self.flush_buf()?;
                }
                if len >= self.buf.capacity() {
                    return self.direct(|w| w.write_vectored(bufs));
                }
                return Ok(bufs.iter().map(|b| self.write_to_buf(b)).sum());
            }
            let mut bufs = bufs.iter().filter(|b| !b.is_empty());
            let Some(first) = bufs.next() else {
                return Ok(0);
            };
            if first.len() > self.buf.capacity() - self.buf.len() {
                self.flush_buf()?;
            }
            if first.len() >= self.buf.capacity() {
                return self.direct(|w| w.write(first));
            }
            let mut written = self.write_to_buf(first);
            for buf in bufs {
                if buf.len() > self.buf.capacity() - self.buf.len() {
                    break;
                }
                written += self.write_to_buf(buf);
            }
            Ok(written)
        }
        fn is_write_vectored(&self) -> bool {
            true
        }
        fn flush(&mut self) -> Result<()> {
            self.flush_buf()?;
            self.inner.flush()
        }
    }
    impl<W: ?Sized + Write + Seek> Seek for BufWriter<W> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            self.flush_buf()?;
            self.inner.seek(pos)
        }
    }
    impl<W: ?Sized + Write + fmt::Debug> fmt::Debug for BufWriter<W> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("BufWriter")
                .field("writer", &&self.inner)
                .field("buffer", &format_args!("{}/{}", self.buf.len(), self.buf.capacity()))
                .finish()
        }
    }
    impl<W: ?Sized + Write> Drop for BufWriter<W> {
        fn drop(&mut self) {
            if !self.panicked {
                // Nobody is left who could be told of an error.
                let _ = self.flush_buf();
            }
        }
    }

    pub struct WriterPanicked {
        buf: Vec<u8>,
    }
    impl WriterPanicked {
        const DESCRIPTION: &'static str =
            "BufWriter inner writer panicked, what data remains unwritten is not known";
        pub fn into_inner(self) -> Vec<u8> {
            self.buf
        }
    }
    impl crate::error::Error for WriterPanicked {}
    impl fmt::Display for WriterPanicked {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(WriterPanicked::DESCRIPTION)
        }
    }
    impl fmt::Debug for WriterPanicked {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let buffer = format_args!("{}/{}", self.buf.len(), self.buf.capacity());
            f.debug_struct("WriterPanicked").field("buffer", &buffer).finish()
        }
    }

    #[derive(Debug)]
    pub struct IntoInnerError<W>(W, Error);
    impl<W> IntoInnerError<W> {
        pub fn error(&self) -> &Error {
            &self.1
        }
        pub fn into_inner(self) -> W {
            self.0
        }
        pub fn into_error(self) -> Error {
            self.1
        }
        pub fn into_parts(self) -> (Error, W) {
            (self.1, self.0)
        }
    }
    impl<W> From<IntoInnerError<W>> for Error {
        fn from(e: IntoInnerError<W>) -> Error {
            e.1
        }
    }
    impl<W: Send + fmt::Debug> crate::error::Error for IntoInnerError<W> {}
    impl<W> fmt::Display for IntoInnerError<W> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.1.fmt(f)
        }
    }

    pub struct LineWriter<W: ?Sized + Write> {
        inner: BufWriter<W>,
    }
    impl<W: Write> LineWriter<W> {
        pub fn new(inner: W) -> LineWriter<W> {
            // Lines are short.
            LineWriter::with_capacity(1024, inner)
        }
        pub fn with_capacity(capacity: usize, inner: W) -> LineWriter<W> {
            LineWriter { inner: BufWriter::with_capacity(capacity, inner) }
        }
        pub fn into_inner(self) -> CoreResult<W, IntoInnerError<LineWriter<W>>> {
            self.inner
                .into_inner()
                .map_err(|IntoInnerError(inner, e)| IntoInnerError(LineWriter { inner }, e))
        }
        pub fn get_mut(&mut self) -> &mut W {
            self.inner.get_mut()
        }
    }
    impl<W: ?Sized + Write> LineWriter<W> {
        pub fn get_ref(&self) -> &W {
            self.inner.get_ref()
        }
        /// An error can have left a whole line in the buffer.
        fn flush_line(&mut self) -> Result<()> {
            match self.inner.buf.last() {
                Some(b'\n') => self.inner.flush_buf(),
                _ => Ok(()),
            }
        }
    }
    impl<W: ?Sized + Write> Write for LineWriter<W> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let Some(end) = buf.iter().rposition(|b| *b == b'\n').map(|at| at + 1) else {
                self.flush_line()?;
                return self.inner.write(buf);
            };
            // What was there before goes out first, and an error says that nothing of `buf` did.
            self.inner.flush_buf()?;
            let written = self.inner.inner.write(&buf[..end])?;
            if written == 0 {
                return Ok(0);
            }
            let rest = &buf[written..];
            let capacity = self.inner.buf.capacity();
            // Of lines that are left, whole ones go to the buffer as far as they fit.
            let tail = if written >= end {
                if rest.len() >= capacity {
                    return Ok(written);
                }
                rest
            } else if end - written <= capacity {
                &buf[written..end]
            } else {
                let part = &rest[..capacity];
                part.iter().rposition(|b| *b == b'\n').map_or(part, |at| &part[..at + 1])
            };
            Ok(written + self.inner.write_to_buf(tail))
        }
        fn write_all(&mut self, buf: &[u8]) -> Result<()> {
            let Some(end) = buf.iter().rposition(|b| *b == b'\n').map(|at| at + 1) else {
                self.flush_line()?;
                return self.inner.write_all(buf);
            };
            let (lines, tail) = buf.split_at(end);
            if self.inner.buf.is_empty() {
                self.inner.inner.write_all(lines)?;
            } else {
                self.inner.write_all(lines)?;
                self.inner.flush_buf()?;
            }
            self.inner.write_all(tail)
        }
        fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
            if !self.inner.inner.is_write_vectored() {
                let first = bufs.iter().find(|b| !b.is_empty());
                return first.map_or(Ok(0), |b| self.write(b));
            }
            // Not more than the system takes at once.
            let bufs = &bufs[..bufs.len().min(1024)];
            let last = bufs.iter().rposition(|b| b.contains(&b'\n'));
            let Some(last) = last else {
                self.flush_line()?;
                return self.inner.write_vectored(bufs);
            };
            self.inner.flush_buf()?;
            let (lines, tail) = bufs.split_at(last + 1);
            let written = self.inner.inner.write_vectored(lines)?;
            let len = lines.iter().fold(0usize, |sum, b| sum.saturating_add(b.len()));
            if written == 0 || written < len {
                return Ok(written);
            }
            let mut buffered = 0;
            for buf in tail.iter().filter(|b| !b.is_empty()) {
                let n = self.inner.write_to_buf(buf);
                buffered += n;
                if n < buf.len() {
                    break;
                }
            }
            Ok(written + buffered)
        }
        fn is_write_vectored(&self) -> bool {
            self.inner.is_write_vectored()
        }
        fn flush(&mut self) -> Result<()> {
            self.inner.flush()
        }
    }
    impl<W: ?Sized + Write + fmt::Debug> fmt::Debug for LineWriter<W> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let buf = &self.inner.buf;
            f.debug_struct("LineWriter")
                .field("writer", &self.get_ref())
                .field("buffer", &format_args!("{}/{}", buf.len(), buf.capacity()))
                .finish_non_exhaustive()
        }
    }

    pub struct Stdin {
        inner: &'static Mutex<BufReader<Stream>>,
    }
    pub struct StdinLock<'a> {
        inner: MutexGuard<'a, BufReader<Stream>>,
    }
    pub fn stdin() -> Stdin {
        static INPUT: OnceLock<Mutex<BufReader<Stream>>> = OnceLock::new();
        let input = || BufReader::with_capacity(__std_streams::INPUT_SIZE, Stream::new(0));
        Stdin { inner: INPUT.get_or_init(|| Mutex::new(input())) }
    }
    impl Stdin {
        pub fn lock(&self) -> StdinLock<'static> {
            StdinLock { inner: self.inner.lock().unwrap_or_else(PoisonError::into_inner) }
        }
        pub fn read_line(&self, buf: &mut String) -> Result<usize> {
            self.lock().read_line(buf)
        }
        pub fn lines(self) -> Lines<StdinLock<'static>> {
            self.lock().lines()
        }
    }
    macro_rules! input {
        ($($t:ty: $this:ident => $reader:expr;)*) => { $(
            impl Read for $t {
                fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
                    let $this = self;
                    $reader.read(buf)
                }
                fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> Result<()> {
                    let $this = self;
                    $reader.read_buf(buf)
                }
                fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
                    let $this = self;
                    $reader.read_vectored(bufs)
                }
                fn is_read_vectored(&self) -> bool {
                    cfg!(has_descriptors)
                }
                fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
                    let $this = self;
                    $reader.read_to_end(buf)
                }
                fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
                    let $this = self;
                    $reader.read_to_string(buf)
                }
                fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
                    let $this = self;
                    $reader.read_exact(buf)
                }
            }
        )* };
    }
    input! {
        Stdin: this => this.lock();
        &Stdin: this => this.lock();
        StdinLock<'_>: this => this.inner;
    }
    impl BufRead for StdinLock<'_> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            self.inner.fill_buf()
        }
        fn consume(&mut self, amount: usize) {
            self.inner.consume(amount)
        }
    }

    type Output<W> = ReentrantLock<RefCell<W>>;

    static OUTPUT: OnceLock<Output<LineWriter<Stream>>> = OnceLock::new();

    fn output(capacity: usize) -> LineWriter<Stream> {
        LineWriter::with_capacity(capacity, Stream::new(1))
    }

    /// Writes what is left of the output when the process ends. What follows is not buffered.
    pub(crate) fn __finish_output() {
        let mut is_new = false;
        let lock = OUTPUT.get_or_init(|| {
            is_new = true;
            ReentrantLock::new(RefCell::new(output(0)))
        });
        // Another thread can have the lock for good.
        if !is_new && let Some(writer) = lock.try_lock() {
            *writer.borrow_mut() = output(0);
        }
    }

    pub struct Stdout {
        inner: &'static Output<LineWriter<Stream>>,
    }
    pub struct StdoutLock<'a> {
        inner: ReentrantLockGuard<'a, RefCell<LineWriter<Stream>>>,
    }
    pub fn stdout() -> Stdout {
        Stdout { inner: OUTPUT.get_or_init(|| ReentrantLock::new(RefCell::new(output(1024)))) }
    }
    impl Stdout {
        pub fn lock(&self) -> StdoutLock<'static> {
            StdoutLock { inner: self.inner.lock() }
        }
    }

    pub struct Stderr {
        inner: &'static Output<Stream>,
    }
    pub struct StderrLock<'a> {
        inner: ReentrantLockGuard<'a, RefCell<Stream>>,
    }
    pub fn stderr() -> Stderr {
        static ERRORS: Output<Stream> = ReentrantLock::new(RefCell::new(Stream::new(2)));
        Stderr { inner: &ERRORS }
    }
    impl Stderr {
        pub fn lock(&self) -> StderrLock<'static> {
            StderrLock { inner: self.inner.lock() }
        }
    }
    macro_rules! unwind_safe {
        ($($t:ty)*) => { $(
            impl UnwindSafe for $t {}
            impl RefUnwindSafe for $t {}
        )* };
    }
    unwind_safe! { Stdout StdoutLock<'_> Stderr StderrLock<'_> }

    macro_rules! outputs {
        ($($t:ty: $this:ident => $writer:expr;)*) => { $(
            impl Write for $t {
                fn write(&mut self, buf: &[u8]) -> Result<usize> {
                    let $this = self;
                    $writer.write(buf)
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
                    let $this = self;
                    $writer.write_vectored(bufs)
                }
                fn is_write_vectored(&self) -> bool {
                    let $this = self;
                    $writer.is_write_vectored()
                }
                fn flush(&mut self) -> Result<()> {
                    let $this = self;
                    $writer.flush()
                }
                fn write_all(&mut self, buf: &[u8]) -> Result<()> {
                    let $this = self;
                    $writer.write_all(buf)
                }
                fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<()> {
                    let $this = self;
                    $writer.write_all_vectored(bufs)
                }
                fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
                    let $this = self;
                    $writer.write_fmt(args)
                }
            }
        )* };
    }
    outputs! {
        Stdout: this => this.lock();
        &Stdout: this => this.lock();
        Stderr: this => this.lock();
        &Stderr: this => this.lock();
    }
    macro_rules! locked_outputs {
        ($($t:ty)*) => { $(
            // Without `write_fmt`: what is formatted can write to the stream itself.
            impl Write for $t {
                fn write(&mut self, buf: &[u8]) -> Result<usize> {
                    self.inner.borrow_mut().write(buf)
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
                    self.inner.borrow_mut().write_vectored(bufs)
                }
                fn is_write_vectored(&self) -> bool {
                    self.inner.borrow_mut().is_write_vectored()
                }
                fn flush(&mut self) -> Result<()> {
                    self.inner.borrow_mut().flush()
                }
                fn write_all(&mut self, buf: &[u8]) -> Result<()> {
                    self.inner.borrow_mut().write_all(buf)
                }
                fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<()> {
                    self.inner.borrow_mut().write_all_vectored(bufs)
                }
            }
        )* };
    }
    locked_outputs! { StdoutLock<'_> StderrLock<'_> }

    crate::thread_local! {
        /// Where `print!` and `eprint!` of the thread write instead of the standard streams.
        static CAPTURED: Cell<Option<Arc<Mutex<Vec<u8>>>>> = const { Cell::new(None) };
    }

    /// The functions that use `CAPTURED`: a program that never sets it does not contain them.
    struct Capture {
        write: fn(fmt::Arguments<'_>) -> bool,
        share: fn() -> Box<dyn FnOnce() + Send>,
    }
    static CAPTURE: OnceLock<Capture> = OnceLock::new();

    #[doc(hidden)]
    #[unstable(feature = "internal_output_capture")]
    pub fn set_output_capture(
        sink: Option<Arc<Mutex<Vec<u8>>>>,
    ) -> Option<Arc<Mutex<Vec<u8>>>> {
        if sink.is_none() && CAPTURE.get().is_none() {
            return None;
        }
        CAPTURE.get_or_init(|| Capture {
            write: |args| {
                // What the arguments print themselves goes to the standard streams.
                let Ok(Some(sink)) = CAPTURED.try_with(Cell::take) else {
                    return false;
                };
                let _ = sink.lock().unwrap_or_else(PoisonError::into_inner).write_fmt(args);
                CAPTURED.set(Some(sink));
                true
            },
            share: || {
                let sink = CAPTURED.take();
                CAPTURED.set(sink.clone());
                Box::new(|| CAPTURED.set(sink))
            },
        });
        CAPTURED.replace(sink)
    }

    /// Whether the output of the thread is captured. If so, it contains the text now.
    pub(crate) fn __write_captured(args: fmt::Arguments<'_>) -> bool {
        CAPTURE.get().is_some_and(|c| (c.write)(args))
    }
    /// What a new thread does so that its output goes where that of this one does.
    pub(crate) fn __share_capture() -> Option<Box<dyn FnOnce() + Send>> {
        CAPTURE.get().map(|c| (c.share)())
    }

    pub fn _print(args: fmt::Arguments<'_>) {
        if __write_captured(args) {
            return;
        }
        if let Err(e) = stdout().write_fmt(args) {
            panic!("failed printing to stdout: {e}");
        }
    }
    pub fn _eprint(args: fmt::Arguments<'_>) {
        if __write_captured(args) {
            return;
        }
        if let Err(e) = stderr().write_fmt(args) {
            panic!("failed printing to stderr: {e}");
        }
    }

    pub impl(crate) trait IsTerminal {
        fn is_terminal(&self) -> bool;
    }
    macro_rules! terminals {
        ($($t:ty)*) => { $(
            impl IsTerminal for $t {
                fn is_terminal(&self) -> bool {
                    __std_streams::is_terminal(self)
                }
            }
        )* };
    }
    terminals! { File Stdin StdinLock<'_> Stdout StdoutLock<'_> Stderr StderrLock<'_> }
    #[cfg(has_descriptors)]
    terminals! { crate::os::fd::BorrowedFd<'_> crate::os::fd::OwnedFd }
    #[cfg(windows)]
    terminals! { crate::os::windows::io::BorrowedHandle<'_> crate::os::windows::io::OwnedHandle }

    macro_rules! standard {
        ($($name:ident of $stream:ident = $number:literal;)*) => { $(
            #[cfg(has_descriptors)]
            impl crate::os::fd::AsRawFd for $name<'_> {
                fn as_raw_fd(&self) -> crate::os::fd::RawFd {
                    $number
                }
            }
            #[cfg(has_descriptors)]
            impl crate::os::fd::AsFd for $name<'_> {
                fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> {
                    unsafe { crate::os::fd::BorrowedFd::borrow_raw($number) }
                }
            }
            #[cfg(windows)]
            impl crate::os::windows::io::AsRawHandle for $name<'_> {
                fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle {
                    __std_streams::handle($number)
                }
            }
            #[cfg(windows)]
            impl crate::os::windows::io::AsHandle for $name<'_> {
                fn as_handle(&self) -> crate::os::windows::io::BorrowedHandle<'_> {
                    let handle = __std_streams::handle($number);
                    unsafe { crate::os::windows::io::BorrowedHandle::borrow_raw(handle) }
                }
            }
            #[cfg(has_descriptors)]
            impl crate::os::fd::AsRawFd for $stream {
                fn as_raw_fd(&self) -> crate::os::fd::RawFd {
                    $number
                }
            }
            #[cfg(has_descriptors)]
            impl crate::os::fd::AsFd for $stream {
                fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> {
                    unsafe { crate::os::fd::BorrowedFd::borrow_raw($number) }
                }
            }
            #[cfg(windows)]
            impl crate::os::windows::io::AsRawHandle for $stream {
                fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle {
                    __std_streams::handle($number)
                }
            }
            #[cfg(windows)]
            impl crate::os::windows::io::AsHandle for $stream {
                fn as_handle(&self) -> crate::os::windows::io::BorrowedHandle<'_> {
                    let handle = __std_streams::handle($number);
                    unsafe { crate::os::windows::io::BorrowedHandle::borrow_raw(handle) }
                }
            }
            impl fmt::Debug for $name<'_> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct(stringify!($name)).finish_non_exhaustive()
                }
            }
            impl fmt::Debug for $stream {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct(stringify!($stream)).finish_non_exhaustive()
                }
            }
        )* };
    }
    standard! {
        StdinLock of Stdin = 0;
        StdoutLock of Stdout = 1;
        StderrLock of Stderr = 2;
    }

    #[derive(Debug)]
    pub struct PipeReader(__std_streams::Pipe);
    #[derive(Debug)]
    pub struct PipeWriter(__std_streams::Pipe);

    pub fn pipe() -> Result<(PipeReader, PipeWriter)> {
        let (reader, writer) = __std_streams::pipe()?;
        Ok((PipeReader(reader), PipeWriter(writer)))
    }

    macro_rules! pipe_ends {
        ($($name:ident)*) => { $(
            impl $name {
                pub fn try_clone(&self) -> Result<$name> {
                    Ok(self.0.0.try_clone()?.into())
                }
            }
            #[cfg(has_descriptors)]
            const _: () = {
                use crate::os::fd::*;
                impl AsRawFd for $name {
                    fn as_raw_fd(&self) -> RawFd {
                        self.0.0.as_raw_fd()
                    }
                }
                impl IntoRawFd for $name {
                    fn into_raw_fd(self) -> RawFd {
                        self.0.0.into_raw_fd()
                    }
                }
                impl FromRawFd for $name {
                    unsafe fn from_raw_fd(fd: RawFd) -> $name {
                        unsafe { OwnedFd::from_raw_fd(fd) }.into()
                    }
                }
                impl AsFd for $name {
                    fn as_fd(&self) -> BorrowedFd<'_> {
                        self.0.0.as_fd()
                    }
                }
                impl From<OwnedFd> for $name {
                    fn from(fd: OwnedFd) -> $name {
                        $name(__std_streams::FileDesc(fd))
                    }
                }
                impl From<$name> for OwnedFd {
                    fn from(end: $name) -> OwnedFd {
                        end.0.0
                    }
                }
            };
            #[cfg(windows)]
            const _: () = {
                use crate::os::windows::io::*;
                impl AsRawHandle for $name {
                    fn as_raw_handle(&self) -> RawHandle {
                        self.0.0.as_raw_handle()
                    }
                }
                impl IntoRawHandle for $name {
                    fn into_raw_handle(self) -> RawHandle {
                        self.0.0.into_raw_handle()
                    }
                }
                impl FromRawHandle for $name {
                    unsafe fn from_raw_handle(handle: RawHandle) -> $name {
                        unsafe { OwnedHandle::from_raw_handle(handle) }.into()
                    }
                }
                impl AsHandle for $name {
                    fn as_handle(&self) -> BorrowedHandle<'_> {
                        self.0.0.as_handle()
                    }
                }
                impl From<OwnedHandle> for $name {
                    fn from(handle: OwnedHandle) -> $name {
                        $name(__std_streams::Handle(handle))
                    }
                }
                impl From<$name> for OwnedHandle {
                    fn from(end: $name) -> OwnedHandle {
                        end.0.0
                    }
                }
            };
        )* };
    }
    pipe_ends! { PipeReader PipeWriter }

    macro_rules! pipe_io {
        ($($reader:ty, $writer:ty;)*) => { $(
            impl Read for $reader {
                fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
                    self.0.file().read(buf)
                }
                fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> Result<()> {
                    self.0.file().read_buf(buf)
                }
                fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
                    self.0.file().read_vectored(bufs)
                }
                fn is_read_vectored(&self) -> bool {
                    cfg!(has_descriptors)
                }
            }
            impl Write for $writer {
                fn write(&mut self, buf: &[u8]) -> Result<usize> {
                    self.0.file().write(buf)
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
                    self.0.file().write_vectored(bufs)
                }
                fn is_write_vectored(&self) -> bool {
                    cfg!(has_descriptors)
                }
                fn flush(&mut self) -> Result<()> {
                    Ok(())
                }
            }
        )* };
    }
    pipe_io! {
        PipeReader, PipeWriter;
        &PipeReader, &PipeWriter;
    }

    pub mod prelude {
        pub use super::{BufRead, Read, Seek, Write};
    }
}
