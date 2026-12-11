//! Phase 10-12 crates.io, adversarial, and upstream test-runner regression suites.

use super::run_rust_both;

#[test]
fn phase10_crates25_regressions_and_int128_builtins() {
    run_rust_both(
        r#"
use core::alloc::Layout;
use core::borrow::Borrow;
use core::ptr::NonNull;
use std::cell::Cell;

// 1. Crate-root 1-arg Result alias vs child module bare Result<T, E>.
type Result<T> = core::result::Result<T, i32>;
mod child {
    pub fn two_arg(ok: bool) -> Result<i32, &'static str> {
        if ok { Ok(7) } else { Err("bad") }
    }
}

// 2. Transmute drop-safety & unsized `*box_str == *other_str`.
struct DropCounter<'a>(&'a Cell<i32>);
impl<'a> Drop for DropCounter<'a> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

// 3. `PartialEq<T: ?Sized + AsRef<str>>` `&str` vs `&&str` ABI.
struct Ident(String);
impl<T: ?Sized + AsRef<str>> PartialEq<T> for Ident {
    fn eq(&self, other: &T) -> bool {
        self.0.as_str() == other.as_ref()
    }
}

// 4. `require_self` trait method disambiguation (`Deserialize` vs `DeserializeSeed`).
trait Deser: Sized {
    fn deser(x: i32) -> Self;
}
trait DeserSeed {
    type Val;
    fn deser(self, x: i32) -> Self::Val;
}
struct Seed(i32);
impl Deser for Seed {
    fn deser(x: i32) -> Self { Seed(x) }
}
impl DeserSeed for Seed {
    type Val = i32;
    fn deser(self, x: i32) -> i32 { self.0 + x }
}

// 5. Generic associated `const fn` on concrete struct (`TableLayout::new::<T>()`).
#[derive(Copy, Clone)]
struct TableLayout {
    size: usize,
    align: usize,
}
impl TableLayout {
    const fn new<T>() -> Self {
        let l = Layout::new::<T>();
        Self { size: l.size(), align: l.align() }
    }
}
struct Table<T>(core::marker::PhantomData<T>);
impl<T> Table<T> {
    const LAYOUT: TableLayout = TableLayout::new::<T>();
}

// 6. Blanket `Equivalent<K>` trait (both method call & `Q::equivalent(k, &v)`).
trait Equiv<K: ?Sized> {
    fn equiv(&self, key: &K) -> bool;
}
impl<Q: ?Sized + Eq, K: ?Sized + Borrow<Q>> Equiv<K> for Q {
    fn equiv(&self, key: &K) -> bool {
        PartialEq::eq(self, key.borrow())
    }
}
fn check_equiv<Q: ?Sized + Equiv<K>, K>(q: &Q, k: &K) -> bool {
    q.equiv(k) && Q::equiv(q, k)
}

// 7. Return-type-driven trait method with non-empty args (`Distribution<T>::sample(self)`).
struct StdDist;
trait Dist<T> {
    fn sample<R>(&self, rng: &mut R) -> T;
}
impl Dist<f32> for StdDist {
    fn sample<R>(&self, _rng: &mut R) -> f32 { 1.5 }
}
impl Dist<u64> for StdDist {
    fn sample<R>(&self, _rng: &mut R) -> u64 { 99 }
}
impl Dist<u32> for StdDist {
    fn sample<R>(&self, _rng: &mut R) -> u32 { 33 }
}
fn sample_u64(r: &mut i32) -> u64 { StdDist.sample(r) }
fn sample_u32(r: &mut i32) -> u32 { StdDist.sample(r) }

fn hex_sum(s: &[u8], idx: usize) -> u16 {
    match s[idx..] {
        [a, b, c, ..] => (a as u16) + (b as u16) + (c as u16),
        _ => 0,
    }
}

fn folded_mul(x: u64, y: u64) -> u64 {
    let full = (x as u128).wrapping_mul(y as u128);
    (full as u64) ^ ((full >> 64) as u64)
}

fn main() -> i32 {
    // 1. Module Result scoping.
    let r1: Result<i32> = Ok(10);
    assert_eq!(r1.unwrap(), 10);
    assert_eq!(child::two_arg(true), Ok(7));
    assert_eq!(child::two_arg(false), Err("bad"));

    // 2. Transmute consuming drop-safety + `_ = place;` non-moving wildcard.
    let drops = Cell::new(0i32);
    {
        let c = DropCounter(&drops);
        _ = c;
        assert_eq!(drops.get(), 0);
        let raw: *const Cell<i32> = unsafe { core::mem::transmute(c) };
        assert_eq!(drops.get(), 0);
        let _ = raw;
    }
    assert_eq!(drops.get(), 0);
    {
        let b1: Box<[u8]> = vec![b'h', b'i'].into_boxed_slice();
        let b2: Box<[u8]> = vec![b'h', b'i'].into_boxed_slice();
        let s1: Box<str> = unsafe { core::mem::transmute(b1) };
        let s2: Box<str> = unsafe { core::mem::transmute(b2) };
        assert!(*s1 == *s2);
        assert_eq!(&*s1, "hi");
    }

    // 3. `PartialEq<T: ?Sized + AsRef<str>>` `&str` vs `&&str` ABI.
    let id = Ident(String::from("hello"));
    assert!(id == "hello");
    assert!(id != "world");
    let sr: &str = "hello";
    assert!(id == sr);

    // 4. `DeserializeSeed` vs `Deserialize`.
    let seed = Seed(12);
    assert_eq!(seed.deser(30), 42);
    assert_eq!(Seed::deser(5).0, 5);

    // 5. Generic associated `const fn` on concrete struct.
    assert_eq!(Table::<(u64, u32)>::LAYOUT.size, 16);
    assert_eq!(Table::<(u64, u32)>::LAYOUT.align, 8);

    // 6. `Equivalent<K>` + `bool::then_some` / `then`.
    let k = 7i32;
    assert!(check_equiv(&k, &7i32));
    assert!(!check_equiv(&k, &8i32));
    assert_eq!(true.then_some(11i32), Some(11));
    assert_eq!(false.then_some(11i32), None);
    assert_eq!(true.then(|| 19i32), Some(19));

    // 7. Return-type-driven trait method with non-empty args.
    let mut rng = 0i32;
    assert_eq!(sample_u64(&mut rng), 99);
    assert_eq!(sample_u32(&mut rng), 33);

    // 8. Unsized slice match scrutinee `match s[i..] { [a, b, c, ..] => ... }`.
    assert_eq!(hex_sum(b"XabcZ", 1), (b'a' as u16) + (b'b' as u16) + (b'c' as u16));
    assert_eq!(hex_sum(b"ab", 0), 0);

    // 9. `Result::from_iter` / `Option::from_iter`.
    let ok_v: core::result::Result<Vec<i32>, &str> = [1, 2, 3]
        .into_iter()
        .map(|n| -> core::result::Result<i32, &str> { Ok(n) })
        .collect();
    assert_eq!(ok_v, Ok(vec![1, 2, 3]));
    let err_items: [core::result::Result<i32, &str>; 3] = [Ok(1), Err("e"), Ok(3)];
    let err_v: core::result::Result<Vec<i32>, &str> = err_items.into_iter().collect();
    assert_eq!(err_v, Err("e"));
    let opt_v: Option<Vec<i32>> = [Some(4), Some(5)].into_iter().collect();
    assert_eq!(opt_v, Some(vec![4, 5]));

    // 10. `NonNull<[u8]>::len`, `*mut T::drop_in_place`, `*const T::is_aligned`.
    let mut arr = [10u8, 20, 30, 40];
    let nn = NonNull::slice_from_raw_parts(NonNull::new(arr.as_mut_ptr()).unwrap(), arr.len());
    assert_eq!(nn.len(), 4);
    assert!(!nn.is_empty());
    let mut x = 5u64;
    let px: *mut u64 = &mut x;
    assert!(px.is_aligned());
    assert!(px.is_aligned_to(8));
    unsafe { px.drop_in_place(); }

    // 11. Full 128-bit BuiltinIntOp suite.
    assert_eq!(folded_mul(0x123456789abcdef0, 0xfedcba9876543211), 0x27be7f7c27a8d9d2);
    let a: u128 = (1u128 << 64) | 5;
    let b: u128 = (2u128 << 64) | 7;
    assert_eq!(a.wrapping_add(b), (3u128 << 64) | 12);
    assert_eq!(b.wrapping_sub(a), (1u128 << 64) | 2);
    assert_eq!(0u128.wrapping_sub(1), u128::MAX);
    assert_eq!(u128::MAX.saturating_add(1), u128::MAX);
    assert_eq!(0u128.saturating_sub(1), 0);
    assert_eq!(i128::MAX.saturating_add(1), i128::MAX);
    assert_eq!(i128::MIN.saturating_sub(1), i128::MIN);
    assert_eq!((-42i128).abs(), 42);
    assert_eq!((-42i128).wrapping_neg(), 42);
    assert_eq!(a.min(b), a);
    assert_eq!(a.max(b), b);
    assert_eq!(a.count_ones(), 3);
    assert_eq!((1u128 << 64).leading_zeros(), 63);
    assert_eq!((1u128 << 64).trailing_zeros(), 64);
    assert_eq!(0u128.leading_zeros(), 128);
    assert_eq!(0u128.trailing_zeros(), 128);
    assert_eq!(0x0102030405060708_090a0b0c0d0e0f10u128.swap_bytes(), 0x100f0e0d0c0b0a09_0807060504030201u128);
    assert_eq!((1u128 << 127).rotate_left(1), 1u128);
    assert_eq!(1u128.rotate_right(1), 1u128 << 127);
    assert_eq!(a.rotate_left(0), a);
    assert_eq!(a.rotate_left(64).rotate_right(64), a);

    42
}
"#,
        42,
    );
}

#[test]
fn phase11_adversarial_regressions() {
    run_rust_both(
        r#"
trait Base {
    fn base_val(&self) -> i64;
}
trait Sub: Base {
    fn sub_val(&self, delta: i64) -> i64;
}
struct NoDrop<T: ?Sized>(T);
struct Impl { a: i64, b: i64 }
impl Base for Impl {
    fn base_val(&self) -> i64 { self.a + self.b }
}
impl Sub for Impl {
    fn sub_val(&self, delta: i64) -> i64 { self.a + self.b + delta }
}

struct DstSlice<T: ?Sized> { tag: i32, data: T }

struct SeqA(i32);
impl Iterator for SeqA {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        if self.0 > 0 { let v = self.0; self.0 -= 1; Some(v) } else { None }
    }
}
struct SeqB(i32);
impl Iterator for SeqB {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        if self.0 > 0 { let v = self.0 * 10; self.0 -= 1; Some(v) } else { None }
    }
}

fn pick_op(add: bool) -> fn(i32, i32) -> i32 {
    if add { |a, b| a + b } else { |a, b| a * b }
}

fn parse_pos(s: &str) -> Result<i32, &'static str> {
    let n = s.parse::<i32>().map_err(|_| "nan")?;
    if n < 0 { Err("neg") } else { Ok(n) }
}

const fn const_labeled_loop() -> u32 {
    let mut i = 0u32;
    let res: u32 = 'lp: loop {
        if i == 5 {
            break 'lp i * 3;
        }
        i += 1;
    };
    res
}

const LOOP_RES: u32 = const_labeled_loop();

fn main() -> i32 {
    // 1. 128-bit <-> float exact & saturating casts.
    assert_eq!((1u128 << 70) as f64, 1180591620717411303424.0_f64);
    assert_eq!((-(1i128 << 70)) as f64, -1180591620717411303424.0_f64);
    assert_eq!((1180591620717411303424.0_f64) as u128, 1u128 << 70);
    assert_eq!((-1180591620717411303424.0_f64) as i128, -(1i128 << 70));
    assert_eq!(1.0e40_f64 as i128, i128::MAX);
    assert_eq!(-1.0e40_f64 as i128, i128::MIN);
    assert_eq!(1.0e40_f64 as u128, u128::MAX);
    assert_eq!(-5.0_f64 as u128, 0);
    assert_eq!(f64::NAN as i128, 0);
    assert_eq!(f64::NAN as u128, 0);

    // 2. DST struct field access, supertrait dispatch on bare `dyn Sub`, and DST slice indexing.
    let nd: Box<NoDrop<dyn Sub>> = Box::new(NoDrop(Impl { a: 4, b: 6 }));
    assert_eq!(nd.0.base_val(), 10);
    assert_eq!(nd.0.sub_val(5), 15);
    let ds: &DstSlice<[i32]> = &DstSlice { tag: 7, data: [10, 20, 30] };
    assert_eq!(ds.tag + ds.data[0] + ds.data[2], 47);

    // 3. RangeBounds inference on Vec::drain(..1) and method-level turbofish `first_chunk::<2>()`.
    let mut v = vec![10, 20, 30, 40];
    let drained: Vec<i32> = v.drain(..1).collect();
    assert_eq!(drained, vec![10]);
    assert_eq!(v, vec![20, 30, 40]);
    assert_eq!(v.first_chunk::<2>(), Some(&[20, 30]));
    assert_eq!([1, 2, 3, 4].last_chunk::<2>(), Some(&[3, 4]));

    // 4. Closure provisional `?` seeding in `.map(|s| Ok(parse_pos(s)? * 10))`.
    let mapped: Vec<Result<i32, &'static str>> = ["2", "-1", "4"]
        .iter()
        .map(|s| Ok(parse_pos(s)? * 10))
        .collect();
    assert_eq!(mapped[0], Ok(20));
    assert_eq!(mapped[1], Err("neg"));
    assert_eq!(mapped[2], Ok(40));

    // 5. Expected collection type propagation into `vec![Box::new(A), Box::new(B)]` for dyn Trait.
    let mut its: Vec<Box<dyn Iterator<Item = i32>>> = vec![
        Box::new(SeqA(3)),
        Box::new(SeqB(2)),
    ];
    let mut sum = 0;
    for it in its.iter_mut() {
        while let Some(x) = it.next() { sum += x; }
    }
    assert_eq!(sum, (3 + 2 + 1) + (20 + 10));

    // 6. Expected fn-pointer propagation into both branches of `if`/`else`.
    assert_eq!(pick_op(true)(3, 4), 7);
    assert_eq!(pick_op(false)(3, 4), 12);

    // 7. Const labeled loop break value, overflowing_neg, div_euclid, rem_euclid, total_cmp, option_env!.
    assert_eq!(LOOP_RES, 15);
    assert_eq!(i16::MIN.overflowing_neg(), (i16::MIN, true));
    assert_eq!((-7i32).div_euclid(4), -2);
    assert_eq!((-7i32).rem_euclid(4), 1);
    assert_eq!((-0.0_f64).total_cmp(&0.0_f64), core::cmp::Ordering::Less);
    assert_eq!(option_env!("BADC_PHASE11_UNSET_ENV"), None);

    42
}
"#,
        42,
    );
}

#[test]
fn phase12_crates25_test_runner_regressions() {
    run_rust_both(
        r#"
use std::ops::DerefMut;
use std::sync::atomic::{AtomicUsize, Ordering};

static DROPS: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug)]
struct Track(i32);
impl Drop for Track {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

struct Holder {
    tag: i32,
    sub: Box<Track>,
}

fn unbox_field(h: Holder) -> Track {
    if h.tag > 0 {
        return *h.sub;
    }
    Track(0)
}

#[derive(Clone)]
struct OwnedBuf {
    id: i32,
}
impl Drop for OwnedBuf {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}
impl From<&OwnedBuf> for OwnedBuf {
    fn from(s: &OwnedBuf) -> OwnedBuf {
        OwnedBuf { id: s.id + 100 }
    }
}
fn take_into<T: Into<OwnedBuf>>(x: T) -> OwnedBuf {
    x.into()
}

trait BaseRng {
    fn next_val(&mut self) -> u64;
}
trait CryptoBase: BaseRng {}
impl<R: DerefMut<Target = T>, T: BaseRng + ?Sized> BaseRng for R {
    fn next_val(&mut self) -> u64 {
        (**self).next_val()
    }
}
struct DummyRng(u64);
impl BaseRng for DummyRng {
    fn next_val(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}
impl CryptoBase for DummyRng {}

struct CachedEq {
    val: i32,
    cached: bool,
}
impl PartialEq for CachedEq {
    fn eq(&self, other: &CachedEq) -> bool {
        self.val == other.val
    }
}
#[derive(PartialEq)]
struct OuterEq {
    inner: CachedEq,
}

#[derive(PartialEq)]
struct MultiEq(i32);
struct OtherEq(i32);
impl PartialEq<OtherEq> for MultiEq {
    fn eq(&self, other: &OtherEq) -> bool {
        self.0 == other.0
    }
}

macro_rules! at_muncher {
    (@build $v:expr) => {{
        let mut build = $v;
        build += 1;
        build
    }};
    ($x:expr) => {{
        let build = $x;
        at_muncher!(@build build)
    }};
}

fn main() -> i32 {
    // 1. Box<T> field DerefMove without double-drop.
    {
        let h = Holder { tag: 1, sub: Box::new(Track(11)) };
        let t = unbox_field(h);
        assert_eq!(t.0, 11);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 1);

    // 2. Owned array `for` loop on Drop elements without double-drop.
    {
        let arr = [Track(2), Track(3)];
        let mut moved = Vec::new();
        for t in arr {
            moved.push(t);
        }
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
        assert_eq!(moved[0].0 + moved[1].0, 5);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 3);

    // 3. `&DropType::into()` calls `From<&T>` rather than bitwise-copying `*(&T)`.
    {
        let b = OwnedBuf { id: 7 };
        let c: OwnedBuf = take_into(&b);
        assert_eq!(b.id, 7);
        assert_eq!(c.id, 107);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 5);

    // 4. `&mut dyn Sub` supertrait dispatch beats blanket `impl<R: DerefMut> Base for R`.
    let mut rng = DummyRng(40);
    let dyn_rng: &mut dyn CryptoBase = &mut rng;
    assert_eq!(dyn_rng.next_val(), 41);
    assert_eq!(dyn_rng.next_val(), 42);

    // 5. Custom `PartialEq` respected by `assert_eq!` and `&T == &T`, and derive coexists with `PartialEq<Other>`.
    let a = OuterEq { inner: CachedEq { val: 9, cached: true } };
    let b = OuterEq { inner: CachedEq { val: 9, cached: false } };
    assert_eq!(a, b);
    assert!(&a.inner == &b.inner);
    let r1: Result<i32, MultiEq> = Err(MultiEq(5));
    let r2: Result<i32, MultiEq> = Err(MultiEq(5));
    assert_eq!(r1, r2);
    assert!(MultiEq(5) == OtherEq(5));

    // 6. RangeInclusive exhaustion at `u8::MAX`, `Vec::into_iter().size_hint()`, `[T; N]::map`, `Iterator::{eq, cycle}`.
    let mut count = 0usize;
    for _ in 250u8..=255u8 {
        count += 1;
    }
    assert_eq!(count, 6);
    let v = vec![10, 20, 30, 40];
    assert_eq!(v.into_iter().size_hint(), (4, Some(4)));
    let doubled = [1i32, 2, 3].map(|x| x * 2);
    assert_eq!(doubled, [2, 4, 6]);
    assert!([1, 2].iter().copied().cycle().take(5).eq([1, 2, 1, 2, 1]));

    // 7. Macro `@tag` hygiene, raw ident/lifetime `stringify!`, Unicode `write_char`, float/octal/pretty-debug fmt.
    assert_eq!(at_muncher!(9), 10);
    assert_eq!(stringify!(r#raw_id), "r#raw_id");
    assert_eq!(stringify!('r#async), "'r#async");
    assert_eq!(format!("{}", '\u{2603}'), "\u{2603}");
    assert_eq!(format!("{} {}", 2.345f32, 2.345f64), "2.345 2.345");
    assert_eq!(format!("{:o} {:b}", 10u32, 10u32), "12 1010");
    assert_eq!(format!("{:#?}", Track(3)), "Track(\n    3,\n)");

    42
}
"#,
        42,
    );
}
