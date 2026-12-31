// Hashing: the traits, SipHash, and the impls for the types of the language and of `alloc`.
pub mod hash {
    use crate::alloc::Allocator;
    use crate::boxed::Box;
    use crate::cell::Cell;
    use crate::fmt;
    use crate::marker::{PhantomData, PointeeSized};
    use crate::string::String;
    use crate::vec::Vec;

    pub trait Hash: PointeeSized {
        fn hash<H: Hasher>(&self, state: &mut H);

        #[inline]
        fn hash_slice<H: Hasher>(data: &[Self], state: &mut H)
        where
            Self: Sized,
        {
            for element in data {
                element.hash(state);
            }
        }
    }

    macro_rules! __by_bytes {
        ($($method:ident($int:ident))*) => { $(
            #[inline]
            fn $method(&mut self, i: $int) {
                self.write(&i.to_ne_bytes());
            }
        )* };
    }

    macro_rules! __by_unsigned {
        ($($method:ident($int:ident) = $unsigned_method:ident($unsigned:ident))*) => { $(
            #[inline]
            fn $method(&mut self, i: $int) {
                self.$unsigned_method(i as $unsigned);
            }
        )* };
    }

    pub trait Hasher {
        fn finish(&self) -> u64;
        fn write(&mut self, bytes: &[u8]);

        __by_bytes! {
            write_u8(u8) write_u16(u16) write_u32(u32) write_u64(u64) write_u128(u128)
            write_usize(usize)
        }
        __by_unsigned! {
            write_i8(i8) = write_u8(u8)
            write_i16(i16) = write_u16(u16)
            write_i32(i32) = write_u32(u32)
            write_i64(i64) = write_u64(u64)
            write_i128(i128) = write_u128(u128)
            write_isize(isize) = write_usize(usize)
        }

        #[inline]
        #[unstable(feature = "hasher_prefixfree_extras")]
        fn write_length_prefix(&mut self, len: usize) {
            self.write_usize(len);
        }

        #[inline]
        #[unstable(feature = "hasher_prefixfree_extras")]
        fn write_str(&mut self, s: &str) {
            self.write(s.as_bytes());
            self.write_u8(0xff);
        }
    }

    macro_rules! __forwarding_hasher {
        ($([$($params:tt)*] $pointer:ty: $($method:ident($arg:ty))*;)*) => { $(
            impl<$($params)*> Hasher for $pointer {
                fn finish(&self) -> u64 {
                    (**self).finish()
                }
                $(fn $method(&mut self, value: $arg) {
                    (**self).$method(value)
                })*
            }
        )* };
        ($([$($params:tt)*] $pointer:ty;)*) => {
            __forwarding_hasher! { $([$($params)*] $pointer:
                write(&[u8]) write_u8(u8) write_u16(u16) write_u32(u32) write_u64(u64)
                write_u128(u128) write_usize(usize) write_i8(i8) write_i16(i16) write_i32(i32)
                write_i64(i64) write_i128(i128) write_isize(isize) write_length_prefix(usize)
                write_str(&str);
            )* }
        };
    }
    __forwarding_hasher! {
        [H: Hasher + ?Sized] &mut H;
        [H: Hasher + ?Sized, A: Allocator] Box<H, A>;
    }

    pub trait BuildHasher {
        type Hasher: Hasher;
        fn build_hasher(&self) -> Self::Hasher;

        fn hash_one<T: Hash>(&self, x: T) -> u64
        where
            Self: Sized,
            Self::Hasher: Hasher,
        {
            let mut hasher = self.build_hasher();
            x.hash(&mut hasher);
            hasher.finish()
        }
    }

    pub struct BuildHasherDefault<H>(PhantomData<fn() -> H>);

    impl<H> BuildHasherDefault<H> {
        pub const fn new() -> Self {
            BuildHasherDefault(PhantomData)
        }
    }

    impl<H> fmt::Debug for BuildHasherDefault<H> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("BuildHasherDefault").finish()
        }
    }

    impl<H: Default + Hasher> BuildHasher for BuildHasherDefault<H> {
        type Hasher = H;
        fn build_hasher(&self) -> H {
            H::default()
        }
    }

    impl<H> Clone for BuildHasherDefault<H> {
        fn clone(&self) -> Self {
            Self::new()
        }
    }

    const impl<H> Default for BuildHasherDefault<H> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<H> PartialEq for BuildHasherDefault<H> {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    impl<H> Eq for BuildHasherDefault<H> {}

    /// SipHash with `ROUNDS` rounds for each word and `LAST` rounds at the end.
    #[derive(Clone, Debug)]
    struct Sip<const ROUNDS: usize, const LAST: usize> {
        state: [u64; 4],
        /// The bytes after the last whole word.
        tail: u64,
        length: usize,
    }

    /// Fewer than eight bytes as a little-endian number.
    #[inline]
    fn partial_word(bytes: &[u8]) -> u64 {
        let (mut word, mut at) = (0, 0);
        if let Some(four) = bytes.first_chunk::<4>() {
            word = u32::from_le_bytes(*four) as u64;
            at = 4;
        }
        if let Some(two) = bytes[at..].first_chunk::<2>() {
            word |= (u16::from_le_bytes(*two) as u64) << (8 * at);
            at += 2;
        }
        if let Some(&one) = bytes.get(at) {
            word |= (one as u64) << (8 * at);
        }
        word
    }

    #[inline]
    fn mix(state: &mut [u64; 4], rounds: usize) {
        let [mut a, mut b, mut c, mut d] = *state;
        for _ in 0..rounds {
            a = a.wrapping_add(b);
            c = c.wrapping_add(d);
            b = b.rotate_left(13) ^ a;
            d = d.rotate_left(16) ^ c;
            a = a.rotate_left(32);
            c = c.wrapping_add(b);
            a = a.wrapping_add(d);
            b = b.rotate_left(17) ^ c;
            d = d.rotate_left(21) ^ a;
            c = c.rotate_left(32);
        }
        *state = [a, b, c, d];
    }

    impl<const ROUNDS: usize, const LAST: usize> Sip<ROUNDS, LAST> {
        const fn new(key0: u64, key1: u64) -> Self {
            let state = [
                key0 ^ 0x736f6d6570736575,
                key1 ^ 0x646f72616e646f6d,
                key0 ^ 0x6c7967656e657261,
                key1 ^ 0x7465646279746573,
            ];
            Sip { state, tail: 0, length: 0 }
        }

        #[inline]
        fn word(&mut self, word: u64) {
            self.state[3] ^= word;
            mix(&mut self.state, ROUNDS);
            self.state[0] ^= word;
        }

        /// Takes the lower `size` bytes of `value`, whose others are zero, as `write` does.
        #[inline]
        fn number(&mut self, value: u64, size: usize) {
            let held = self.length % 8;
            self.length = self.length.wrapping_add(size);
            self.tail |= value << (8 * held);
            if held + size >= 8 {
                self.word(self.tail);
                self.tail = if held == 0 { 0 } else { value >> (8 * (8 - held)) };
            }
        }

        fn write(&mut self, bytes: &[u8]) {
            let held = self.length % 8;
            self.length = self.length.wrapping_add(bytes.len());
            let mut rest = bytes;
            if held != 0 {
                let (first, others) = bytes.split_at(crate::cmp::min(bytes.len(), 8 - held));
                self.tail |= partial_word(first) << (8 * held);
                if held + first.len() < 8 {
                    return;
                }
                self.word(self.tail);
                rest = others;
            }
            let (words, last) = rest.as_chunks::<8>();
            for word in words {
                self.word(u64::from_le_bytes(*word));
            }
            self.tail = partial_word(last);
        }

        #[inline]
        fn finish(&self) -> u64 {
            let mut end = Sip::<ROUNDS, LAST> { ..*self };
            end.word((self.length as u64) << 56 | self.tail);
            end.state[2] ^= 0xff;
            mix(&mut end.state, LAST);
            let [a, b, c, d] = end.state;
            a ^ b ^ c ^ d
        }
    }

    #[derive(Clone, Debug)]
    pub struct SipHasher(Sip<2, 4>);

    impl SipHasher {
        pub fn new() -> SipHasher {
            SipHasher::new_with_keys(0, 0)
        }

        pub fn new_with_keys(key0: u64, key1: u64) -> SipHasher {
            SipHasher(Sip::new(key0, key1))
        }
    }

    #[derive(Clone, Debug)]
    pub struct DefaultHasher(Sip<1, 3>);

    impl DefaultHasher {
        #[rustc_const_unstable(feature = "const_default")]
        pub const fn new() -> DefaultHasher {
            DefaultHasher(Sip::new(0, 0))
        }
        #[inline]
        pub(crate) fn __with_keys(key0: u64, key1: u64) -> DefaultHasher {
            DefaultHasher(Sip::new(key0, key1))
        }
    }

    macro_rules! __sip_hashers {
        ($($name:ident)*) => { $(
            impl Default for $name {
                fn default() -> $name {
                    $name::new()
                }
            }
            impl Hasher for $name {
                #[inline]
                fn write(&mut self, bytes: &[u8]) {
                    self.0.write(bytes);
                }
                #[inline]
                fn write_u8(&mut self, i: u8) {
                    self.0.number(i as u64, 1);
                }
                #[inline]
                fn write_u16(&mut self, i: u16) {
                    self.0.number(i.to_le() as u64, 2);
                }
                #[inline]
                fn write_u32(&mut self, i: u32) {
                    self.0.number(i.to_le() as u64, 4);
                }
                #[inline]
                fn write_u64(&mut self, i: u64) {
                    self.0.number(i.to_le(), 8);
                }
                #[inline]
                fn write_usize(&mut self, i: usize) {
                    self.0.number(i.to_le() as u64, size_of::<usize>());
                }
                #[inline]
                fn finish(&self) -> u64 {
                    self.0.finish()
                }
            }
        )* };
    }
    __sip_hashers! { SipHasher DefaultHasher }

    #[cfg(has_std)]
    pub use crate::__random::RandomState;

    macro_rules! __hashed_integers {
        ($($method:ident($int:ident))*) => { $(
            impl Hash for $int {
                #[inline]
                fn hash<H: Hasher>(&self, state: &mut H) {
                    state.$method(*self);
                }
                #[inline]
                fn hash_slice<H: Hasher>(data: &[$int], state: &mut H) {
                    let bytes = data.as_ptr() as *const u8;
                    state.write(unsafe {
                        crate::slice::from_raw_parts(bytes, crate::mem::size_of_val(data))
                    });
                }
            }
        )* };
    }
    __hashed_integers! {
        write_u8(u8) write_u16(u16) write_u32(u32) write_u64(u64) write_u128(u128)
        write_usize(usize) write_i8(i8) write_i16(i16) write_i32(i32) write_i64(i64)
        write_i128(i128) write_isize(isize)
    }

    impl Hash for bool {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_u8(*self as u8);
        }
    }

    impl Hash for char {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_u32(*self as u32);
        }
    }

    impl Hash for str {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_str(self);
        }
    }

    impl<T: Hash> Hash for [T] {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len());
            Hash::hash_slice(self, state);
        }
    }

    // A pointer or container has the hash of what it derefs to, an array that of the slice.
    macro_rules! __hashed_by_target {
        ($([$($params:tt)*] $ty:ty, |$value:ident| $target:expr;)*) => { $(
            impl<$($params)*> Hash for $ty {
                #[inline]
                fn hash<S: Hasher>(&self, state: &mut S) {
                    let $value = self;
                    Hash::hash($target, state);
                }
            }
        )* };
    }
    __hashed_by_target! {
        [T: ?Sized + Hash] &T, |v| &**v;
        [T: ?Sized + Hash] &mut T, |v| &**v;
        [T: ?Sized + Hash, A: Allocator] Box<T, A>, |v| &**v;
        [T: Hash, A: Allocator] Vec<T, A>, |v| &**v;
        [] String, |v| &**v;
        [T: Hash, const N: usize] [T; N], |v| &v[..];
    }

    macro_rules! __hashed_tuples {
        ($($first:ident $($name:ident)*;)*) => { $(
            impl<$first: Hash, $($name: Hash),*> Hash for ($first, $($name,)*) {
                #[inline]
                #[allow(non_snake_case)]
                fn hash<S: Hasher>(&self, state: &mut S) {
                    let ($first, $($name,)*) = self;
                    $first.hash(state);
                    $($name.hash(state);)*
                }
            }
        )* };
    }
    impl Hash for () {
        #[inline]
        fn hash<H: Hasher>(&self, _: &mut H) {}
    }
    __hashed_tuples! {
        A; A B; A B C; A B C D; A B C D E; A B C D E F; A B C D E F G; A B C D E F G I;
        A B C D E F G I J; A B C D E F G I J K; A B C D E F G I J K L; A B C D E F G I J K L M;
    }
}
