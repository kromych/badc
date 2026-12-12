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

#[test]
fn phase13_crates25_topo_regressions() {
    run_rust_both(
        r#"
use core::cell::Cell;
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ops::{Deref, DerefMut};
use core::ptr;
use core::sync::atomic::{AtomicUsize, Ordering};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

static DROPS: AtomicUsize = AtomicUsize::new(0);
static CLONES: AtomicUsize = AtomicUsize::new(0);

struct Counted(i32);
impl Drop for Counted {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}
impl Clone for Counted {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1, Ordering::SeqCst);
        Counted(self.0 + 100)
    }
}

// 1. ManuallyDrop deref must not shadow inner `.value` field.
struct Guard<T> {
    value: T,
}
impl<T> Deref for Guard<T> {
    type Target = T;
    fn deref(&self) -> &T { &self.value }
}
impl<T> DerefMut for Guard<T> {
    fn deref_mut(&mut self) -> &mut T { &mut self.value }
}

// 2. ExactSizeIterator default `len()` delegates to `size_hint().0`.
struct Countdown(usize);
impl Iterator for Countdown {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        if self.0 == 0 {
            None
        } else {
            self.0 -= 1;
            Some(self.0)
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.0, Some(self.0))
    }
}
impl ExactSizeIterator for Countdown {}

// 3. Array-to-slice fat-pointer coercion in `<[_] as PartialEq<_>>::eq(self, other)`.
struct MySlice([i32]);
impl MySlice {
    fn from_slice(s: &[i32]) -> &Self {
        unsafe { &*(s as *const [i32] as *const MySlice) }
    }
}
impl PartialEq<MySlice> for [i32] {
    fn eq(&self, other: &MySlice) -> bool {
        self.len() == other.0.len() && self.iter().zip(other.0.iter()).all(|(a, b)| a == b)
    }
}
impl<const N: usize> PartialEq<MySlice> for [i32; N] {
    fn eq(&self, other: &MySlice) -> bool {
        <[_] as PartialEq<_>>::eq(self, other)
    }
}

// 4. Shadowing `let dir = dir.into();` followed by generic `AsRef<Path>` + struct field.
fn probe_path<P: AsRef<Path>>(_p: P) {}
fn takes_path(_p: &Path) -> usize { 1 }
struct Cfg {
    n: usize,
    out_dir: PathBuf,
}
impl Cfg {
    fn with_dir<T: Into<PathBuf>>(dir: T) -> Result<Self, ()> {
        let dir = dir.into();
        probe_path(&dir);
        let ac = Cfg { n: takes_path(&dir), out_dir: dir };
        Ok(ac)
    }
}

// 5. Shadowing `[None; N]` -> `.map(Option::unwrap)` inference.
fn collect_exact<const N: usize>(xs: &[i32]) -> [i32; N] {
    let mut items = [None; N];
    for (slot, &v) in items.iter_mut().zip(xs.iter()) {
        *slot = Some(v);
    }
    let items = items.map(Option::unwrap);
    items
}

// 6. RPIT-in-Result match arm ordering (Err before Ok and Ok before Err).
fn make_iter(flag: bool) -> Result<impl Iterator<Item = i32>, i32> {
    match flag {
        false => Err(-1),
        true => Ok([10, 20, 30].into_iter()),
    }
}

// 7. Single-block RMW loop (LICM critical-edge split) + narrow-int return + IPSCCP FP callee.
#[inline(never)]
fn narrow_ret(x: i32) -> i8 {
    (x - 10) as i8
}

#[inline(never)]
fn shared_calc(x: i32) -> i32 {
    x * 3 + 1
}

#[inline(never)]
fn via_f32(y: i32) -> f32 {
    shared_calc(y) as f32
}

#[inline(never)]
fn rmw_loop_sum(state: &mut u64, limit: u64) -> u64 {
    loop {
        let cur = *state;
        let next = cur.wrapping_add(7);
        *state = next;
        if next >= limit {
            return next;
        }
    }
}

fn main() -> i32 {
    // 1. ManuallyDrop inner `.value` field access.
    let mut md = ManuallyDrop::new(Guard { value: 77i32 });
    assert_eq!(md.value, 77);
    md.value = 88;
    assert_eq!(md.value, 88);

    // 2. ptr::write / *mut T::write / MaybeUninit::write / swap drop-safety.
    DROPS.store(0, Ordering::SeqCst);
    {
        let mut slot: MaybeUninit<Counted> = MaybeUninit::uninit();
        unsafe {
            ptr::write(slot.as_mut_ptr(), Counted(1));
            let old = ptr::replace(slot.as_mut_ptr(), Counted(2));
            assert_eq!(old.0, 1);
            drop(old);
            assert_eq!(DROPS.load(Ordering::SeqCst), 1);
            let mut other = Counted(3);
            core::mem::swap(&mut *slot.as_mut_ptr(), &mut other);
            assert_eq!(other.0, 2);
            let mut slot2: MaybeUninit<Counted> = MaybeUninit::uninit();
            slot2.as_mut_ptr().write(other);
            assert_eq!(DROPS.load(Ordering::SeqCst), 1);
            ptr::drop_in_place(slot.as_mut_ptr());
            ptr::drop_in_place(slot2.as_mut_ptr());
        }
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 3);

    // 3. Option<&T>::cloned calls custom Clone::clone.
    CLONES.store(0, Ordering::SeqCst);
    {
        let c = Counted(5);
        let cloned = Some(&c).cloned().unwrap();
        assert_eq!(cloned.0, 105);
        assert_eq!(CLONES.load(Ordering::SeqCst), 1);
    }

    // 4. ExactSizeIterator::len default + Vec::reserve_exact / shrink_to + Cell derives.
    let cd = Countdown(5);
    assert_eq!(cd.len(), 5);
    let mut v: Vec<i32> = Vec::new();
    v.reserve_exact(5);
    assert_eq!(v.capacity(), 5);
    v.push(1);
    v.push(2);
    v.shrink_to(3);
    assert!(v.capacity() <= 5);
    v.shrink_to_fit();
    assert_eq!(v.capacity(), 2);
    assert_eq!(Cell::new(4), Cell::new(4));
    assert!(Cell::new(2) < Cell::new(5));
    assert_eq!(Cell::new(9).clone().get(), 9);

    // 5. Array-to-slice coercion via `<[_] as PartialEq<_>>::eq`.
    let arr = [10, 20, 30, 40];
    let backing = [10, 20, 30, 40];
    let ms = MySlice::from_slice(&backing);
    assert!(arr == *ms);
    let bad = [10, 20, 30];
    assert!(!(arr == *MySlice::from_slice(&bad)));

    // 6. Shadowing `let dir = dir.into();` with `OsString -> PathBuf`.
    let cfg = Cfg::with_dir(OsString::from("/tmp")).unwrap();
    assert_eq!(cfg.n, 1);
    assert_eq!(cfg.out_dir.as_str(), "/tmp");

    // 7. Shadowing `[None; N]` -> `.map(Option::unwrap)` + RPIT-in-Result match arm ordering.
    let got: [i32; 3] = collect_exact(&[7, 8, 9]);
    assert_eq!(got, [7, 8, 9]);
    let sum: i32 = make_iter(true).unwrap().sum();
    assert_eq!(sum, 60);
    assert!(make_iter(false).is_err());

    // 8. Narrow-int return, single-block RMW loop, and IPSCCP FP-returning callee.
    assert_eq!(narrow_ret(5) as i32, -5);
    let mut st = 0u64;
    assert_eq!(rmw_loop_sum(&mut st, 25), 28);
    assert_eq!(st, 28);
    let a = shared_calc(10);
    let b = via_f32(20) as i32;
    assert_eq!(a, 31);
    assert_eq!(b, 61);

    42
}
"#,
        42,
    );
}

#[test]
fn phase14_next50_topo_regressions() {
    run_rust_both(
        r#"
use std::collections::VecDeque;
use std::error::Error;
use std::ffi::OsStr;
use std::fmt;
use std::mem::ManuallyDrop;
use std::num::Wrapping;
use std::pin::Pin;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static BOX_DROPS: AtomicUsize = AtomicUsize::new(0);

struct Tracked {
    val: u64,
}
impl Drop for Tracked {
    fn drop(&mut self) {
        BOX_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

struct MyErr(i32);
impl fmt::Display for MyErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "disp:{}", self.0)
    }
}
impl fmt::Debug for MyErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "dbg:{}", self.0)
    }
}
impl Error for MyErr {}

trait RawBits: Sized {
    fn inc_bits(self) -> Self;
}
impl RawBits for f32 {
    fn inc_bits(self) -> Self {
        Self::from_bits(self.to_bits() + 1)
    }
}

struct Guard<T>(T);
impl<T> Guard<T> {
    fn roundtrip(s: Self) -> Self {
        let s = ManuallyDrop::new(s);
        ManuallyDrop::into_inner(s)
    }
}

struct PinPair<T, U> {
    a: T,
    b: U,
}
impl<T, U> PinPair<T, U> {
    fn swap_b(self: Pin<&mut Self>, new_b: U) -> U {
        let this = unsafe { self.get_unchecked_mut() };
        std::mem::replace(&mut this.b, new_b)
    }
}

trait MiniBuf {
    fn rem(&self) -> usize;
    fn adv(&mut self, n: usize);
}
impl MiniBuf for &[u8] {
    fn rem(&self) -> usize { self.len() }
    fn adv(&mut self, n: usize) { *self = &self[n..]; }
}
fn drain_buf<B: MiniBuf>(mut b: B) -> usize {
    let mut steps = 0usize;
    while b.rem() > 0 {
        let k = b.rem();
        b.adv(k);
        steps += 1;
    }
    steps
}

const U128_MAX_F64: f64 = u128::MAX as f64;
const U128_MAX_F32: f32 = u128::MAX as f32;

struct ParseErr;
type ParseRes<T> = Result<T, ParseErr>;
trait MiniParse: Sized {
    fn parse(input: i32) -> ParseRes<Self>;
}
struct MiniLit(i32);
struct MiniPath(i32);
impl MiniParse for MiniLit {
    fn parse(input: i32) -> ParseRes<Self> { Ok(MiniLit(input)) }
}
impl MiniParse for MiniPath {
    fn parse(input: i32) -> ParseRes<Self> { Ok(MiniPath(input + 1)) }
}
impl MiniLit {
    fn parse<T: MiniParse>(&self) -> ParseRes<T> { T::parse(self.0) }
}
fn parse_lit_into_mini_path(lit: MiniLit) -> ParseRes<Option<MiniPath>> {
    Ok(match lit.parse() {
        Ok(p) => Some(p),
        Err(_) => None,
    })
}

fn main() -> i32 {
    // 1. Rvalue `*Box::from_raw(p)` deref-move does not drop moved-out `T`.
    BOX_DROPS.store(0, Ordering::SeqCst);
    {
        let raw = Box::into_raw(Box::new(Tracked { val: 77 }));
        let moved = unsafe { *Box::from_raw(raw) };
        assert_eq!(BOX_DROPS.load(Ordering::SeqCst), 0);
        assert_eq!(moved.val, 77);
    }
    assert_eq!(BOX_DROPS.load(Ordering::SeqCst), 1);

    // 2. Immutable slicing `&mut_slice[..]` produces `&[u8]`, not `&mut [u8]`.
    let mut arr = *b"abcdef";
    let mslice: &mut [u8] = &mut arr[..];
    assert_eq!(drain_buf(&mslice[..]), 1);

    // 3. Const-eval unsigned int-to-float, `to_int_unchecked`, and `Self::from_bits`.
    assert!(U128_MAX_F64 > 1.0e38);
    assert!(U128_MAX_F32.is_infinite());
    let f: f64 = 123.75;
    let u: u128 = unsafe { f.to_int_unchecked::<u128>() };
    assert_eq!(u, 123);
    assert!(1.0f32.inc_bits() > 1.0f32);

    // 4. `dyn Error` Display vs Debug vtable dispatch + `Arguments::as_str`.
    let e = MyErr(9);
    let de: &dyn Error = &e;
    assert_eq!(format!("{}", de), "disp:9");
    assert_eq!(format!("{:?}", de), "dbg:9");
    assert_eq!(format_args!("literal").as_str(), Some("literal"));
    assert_eq!(format_args!("n={}", 1).as_str(), None);

    // 5. Formatter width/align/fill, Pointer, LowerExp, UpperExp.
    assert_eq!(format!("{:>5}", "ab"), "   ab");
    assert_eq!(format!("{:*^6}", "hi"), "**hi**");
    let null_p: *const u32 = std::ptr::null();
    assert_eq!(format!("{:p}", null_p), "0x0");
    assert_eq!(format!("{:e}", 49374i32), "4.9374e4");
    assert_eq!(format!("{:E}", 49374i32), "4.9374E4");

    // 6. Integer `FromStr` overflow checking.
    assert_eq!("127".parse::<i8>(), Ok(127));
    assert!("128".parse::<i8>().is_err());
    assert!("-129".parse::<i8>().is_err());
    assert!("256".parse::<u8>().is_err());

    // 7. `Wrapping<u8>` ops + UFCS `<u8>::wrapping_add`.
    assert_eq!((Wrapping(255u8) + Wrapping(1u8)).0, 0);
    assert_eq!((-Wrapping(255u8)).0, 1);
    assert_eq!(<u8>::wrapping_add(250, 10), 4);

    // 8. Caller `subst_stack` isolation + arbitrary `self: Pin<&mut Self>`.
    let g = Guard::roundtrip(Guard((10i32, 20i32)));
    assert_eq!(g.0, (10, 20));
    let mut pp = PinPair { a: 1i32, b: 2i32 };
    let old = Pin::new(&mut pp).swap_b(9);
    assert_eq!(old, 2);
    assert_eq!(pp.b, 9);

    // 9. `VecDeque` split ring-buffer + `Option::flatten` + `Iterator::inspect`.
    let mut dq = VecDeque::new();
    dq.reserve_exact(8);
    let extra = dq.capacity() - 3;
    dq.resize(extra, 0u8);
    dq.extend(b"AB");
    dq.drain(..extra);
    dq.extend(b"CD");
    let (s1, s2) = dq.as_slices();
    assert!(!s1.is_empty() && !s2.is_empty());
    assert_eq!(s1.len() + s2.len(), 4);
    assert_eq!(Some(Some(5i32)).flatten(), Some(5));
    let mut seen = 0i32;
    let sum: i32 = [1, 2, 3].into_iter().inspect(|&x| seen += x).sum();
    assert_eq!(sum, 6);
    assert_eq!(seen, 6);

    // 10. Closure `provisional_result_ok`, generic assoc fn value, and `Command::env` overwrite.
    let f = |ok: bool| {
        if !ok {
            return Err("boom");
        }
        Ok(())
    };
    assert!(f(true).is_ok());
    assert_eq!(f(false), Err("boom"));
    let os = OsStr::new;
    assert_eq!(os("cc").to_str(), Some("cc"));
    let mut cmd = Command::new("cc");
    cmd.env("K", "v1").env("K", "v2").env_remove("R");
    let envs: Vec<(&OsStr, Option<&OsStr>)> = cmd.get_envs().collect();
    assert_eq!(envs.len(), 2);
    assert_eq!(envs[0], (OsStr::new("K"), Some(OsStr::new("v2"))));
    assert_eq!(envs[1], (OsStr::new("R"), None));

    // 11. Inherent generic method shadowing trait assoc fn in `match ... { Ok(p) => Some(p) }`.
    let parsed = parse_lit_into_mini_path(MiniLit(40));
    assert_eq!(parsed.ok().and_then(|o| o.map(|p| p.0)), Some(41));

    42
}
"#,
        42,
    );
}

#[test]
fn phase15_self_hosting_fixed_point_regressions() {
    run_rust_both(
        r#"
use core::cell::Cell;
use core::ffi::CStr;
use core::fmt::Write as _;
use core::ops::{Deref, DerefMut};
use core::time::Duration;
use std::format as my_format;
use std::io::Read;

// 1. Compact Rust enum layout.
enum CompactEnum {
    A(u8),
    B(u16),
    C(u8, u8),
}

// 2. Const struct `..base` update syntax with `fn` pointers.
struct PassCfg {
    tag: u32,
    run: fn(u32) -> u32,
}
fn add_one(x: u32) -> u32 { x + 1 }
fn add_ten(x: u32) -> u32 { x + 10 }
const BASE_CFG: PassCfg = PassCfg { tag: 1, run: add_one };
const DERIVED_CFG: PassCfg = PassCfg { tag: 2, ..BASE_CFG };
const OVERRIDE_CFG: PassCfg = PassCfg { run: add_ten, ..BASE_CFG };

// 3. Const-eval untyped-int tuple/array coercion and wide untyped left-shifts.
#[derive(Clone, Copy)]
enum MiniOp {
    Reg(u8),
    Fpr(u8),
}
impl MiniOp {
    const fn key(self) -> [u8; 4] {
        let (tag, a, b, c) = match self {
            MiniOp::Reg(n) => (10, n, 0, 0),
            MiniOp::Fpr(n) => (24, n, 0, 0),
        };
        [tag, a, b, c]
    }
}
const FPR_KEY: [u8; 4] = MiniOp::Fpr(3).key();
const fn wide_mask(exp_bits: u32, sig_bits: u32) -> u64 {
    let inf = ((1 << exp_bits) - 1) << sig_bits;
    let sign = 1 << (exp_bits + sig_bits);
    (inf | sign) as u64
}
const F64_SIGN_INF: u64 = wide_mask(11, 52);

// 4. `Box<T>` partial-move & pattern-move drop elaboration.
struct DropSpy<'a> {
    id: u32,
    drops: &'a Cell<u32>,
}
impl<'a> Drop for DropSpy<'a> {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}
enum NodeKind<'a> {
    Leaf(DropSpy<'a>),
    Pair { left: DropSpy<'a>, right: DropSpy<'a> },
}
struct Node<'a> {
    kind: NodeKind<'a>,
    meta: DropSpy<'a>,
}
fn extract_left<'a>(n: Box<Node<'a>>) -> DropSpy<'a> {
    let NodeKind::Pair { left, right: _right } = n.kind else {
        panic!("expected Pair");
    };
    left
}
fn extract_left_rest(n: Box<(NodeKind<'_>, String)>) -> u32 {
    let NodeKind::Pair { left, .. } = n.0 else {
        panic!("expected Pair");
    };
    left.id
}
fn make_node_box<'a>(drops: &'a Cell<u32>) -> Box<Node<'a>> {
    Box::new(Node {
        kind: NodeKind::Leaf(DropSpy { id: 77, drops }),
        meta: DropSpy { id: 88, drops },
    })
}

// 5. `Stamped<T>` (`Deref` vs `DerefMut` & `Index`/`IndexMut` place mutability).
struct Stamped<T> {
    items: Vec<T>,
    stamp: Cell<u64>,
    next_id: Cell<u64>,
}
impl<T> Stamped<T> {
    fn new(items: Vec<T>) -> Self {
        Self { items, stamp: Cell::new(0), next_id: Cell::new(1) }
    }
    fn stamp(&self) -> u64 {
        let s = self.stamp.get();
        if s == 0 {
            let id = self.next_id.get();
            self.next_id.set(id + 1);
            self.stamp.set(id);
            id
        } else {
            s
        }
    }
}
impl<T> Deref for Stamped<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> { &self.items }
}
impl<T> DerefMut for Stamped<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        *self.stamp.get_mut() = 0;
        &mut self.items
    }
}
struct CellBox { v: u32 }
impl CellBox {
    fn get(&self) -> u32 { self.v }
    fn bump(&mut self, d: u32) { self.v += d; }
}
struct Wrap { c: CellBox }
struct Holder { list: Stamped<Wrap> }
fn inspect_holder(h: &Holder) -> u32 {
    let mut sum = h.list.len() as u32;
    for w in h.list.iter() {
        sum += w.c.get();
    }
    sum + h.list[0].c.get()
}

// 6. RFC 2229 ref closure capture in escaping `-> impl Iterator`.
fn ref_capture_iter<'a>(xs: &'a [i32], bias: &'a i32) -> impl Iterator<Item = i32> + 'a {
    xs.iter().map(move |x| *x + *bias)
}

// 7. Static promotion of `EnumInit` / `ArrayToSlice` const expressions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tag { X(u8), Y }
static STATIC_TAGS: &[Tag] = &[Tag::X(4), Tag::Y];

fn main() -> i32 {
    // 1. Compact enum size.
    assert!(core::mem::size_of::<CompactEnum>() <= 4);

    // 2. Aliased builtin macro + `Option::as_slice` + `Read::take` + `Lines::rev` + `Duration::as_secs_f64` + `CStr`.
    let formatted = my_format!("v={}", 9);
    assert_eq!(formatted, "v=9");
    let mut sbuf = String::new();
    let _ = core::write!(&mut sbuf, "ok");
    assert_eq!(sbuf, "ok");
    assert_eq!(Some(7u32).as_slice(), &[7u32]);
    assert_eq!(None::<u32>.as_slice().len(), 0);
    let mut rdr = (&b"abcdef"[..]).take(3);
    let mut dst = [0u8; 4];
    let nread = rdr.read(&mut dst).unwrap();
    assert_eq!(nread, 3);
    assert_eq!(&dst[..3], b"abc");
    let rev_lines: Vec<&str> = "one\ntwo\nthree".lines().rev().collect();
    assert_eq!(rev_lines, vec!["three", "two", "one"]);
    let dur = Duration::from_millis(1500);
    assert!((dur.as_secs_f64() - 1.5).abs() < 1e-9);
    let cs = CStr::from_bytes_with_nul(b"hi\0").unwrap();
    assert_eq!(cs.to_string_lossy().as_ref(), "hi");
    assert_eq!(u128::from_str_radix("340282366920938463463374607431768211455", 10).unwrap(), u128::MAX);
    assert_eq!(i128::from_str_radix("-170141183460469231731687303715884105728", 10).unwrap(), i128::MIN);
    assert_eq!(i128::from_str_radix("170141183460469231731687303715884105727", 10).unwrap(), i128::MAX);

    // 3. Const `..base` update + untyped-int const-eval coercion & wide shifts.
    assert_eq!(DERIVED_CFG.tag, 2);
    assert_eq!((DERIVED_CFG.run)(5), 6);
    assert_eq!(OVERRIDE_CFG.tag, 1);
    assert_eq!((OVERRIDE_CFG.run)(5), 15);
    assert_eq!(FPR_KEY, [24, 3, 0, 0]);
    assert_eq!(F64_SIGN_INF, 0xfff0_0000_0000_0000u64);

    // 4. `Box<T>` partial-move, field overwrite, and `&(*make_box()).field` drop safety.
    let drops = Cell::new(0u32);
    {
        let b = Box::new(Node {
            kind: NodeKind::Pair {
                left: DropSpy { id: 1, drops: &drops },
                right: DropSpy { id: 2, drops: &drops },
            },
            meta: DropSpy { id: 3, drops: &drops },
        });
        let kept = extract_left(b);
        assert_eq!(kept.id, 1);
        assert_eq!(drops.get(), 2);
    }
    assert_eq!(drops.get(), 3);
    {
        let mut n = Node {
            kind: NodeKind::Leaf(DropSpy { id: 10, drops: &drops }),
            meta: DropSpy { id: 11, drops: &drops },
        };
        n.meta = DropSpy { id: 12, drops: &drops };
        assert_eq!(drops.get(), 4);
    }
    assert_eq!(drops.get(), 6);
    {
        let mid = (&(*make_node_box(&drops)).meta).id;
        assert_eq!(mid, 88);
    }
    assert_eq!(drops.get(), 8);
    let rest_id = extract_left_rest(Box::new((
        NodeKind::Pair {
            left: DropSpy { id: 99, drops: &drops },
            right: DropSpy { id: 100, drops: &drops },
        },
        String::from("rest_meta"),
    )));
    assert_eq!(rest_id, 99);

    // 5. Temporary lifetime extension across `Slice` / `as_str` / `for`-loop scrutinee.
    let orig = String::from("STR_OP");
    let lower = &orig.to_ascii_lowercase()[..];
    let _churn1 = String::from("XXXXXXXXXXXX");
    let _churn2 = String::from("YYYYYYYYYYYY");
    assert_eq!(lower, "str_op");
    let base_v = vec![10i32, 20, 30];
    let mut fsum = 0;
    for x in &base_v.clone() {
        fsum += *x;
    }
    assert_eq!(fsum, 60);

    // 6. No-drop `.clone()` copy materialization on `Range` and `Chain`.
    let r = 0usize..4;
    assert!(r.clone().all(|x| x < 10));
    assert_eq!(r.collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    let a = [1i32, 2];
    let b = [3i32, 4];
    let ch = a.iter().chain(b.iter());
    assert!(ch.clone().all(|&x| x > 0));
    assert_eq!(ch.copied().collect::<Vec<_>>(), vec![1, 2, 3, 4]);

    // 7. `Stamped<T>` `Deref` vs `DerefMut` & `Index`/`IndexMut` place mutability.
    let mut h = Holder {
        list: Stamped::new(vec![Wrap { c: CellBox { v: 10 } }, Wrap { c: CellBox { v: 20 } }]),
    };
    let s0 = h.list.stamp();
    assert_eq!(inspect_holder(&h), 42);
    assert_eq!(h.list.len(), 2);
    assert_eq!(h.list[0].c.get(), 10);
    assert_eq!(h.list.stamp(), s0);
    h.list[0] = Wrap { c: CellBox { v: 11 } };
    let s1 = h.list.stamp();
    assert_ne!(s1, s0);
    h.list[0].c.v = 12;
    let s2 = h.list.stamp();
    assert_ne!(s2, s1);
    {
        let p = &mut h.list[0].c.v;
        *p = 13;
    }
    let s3 = h.list.stamp();
    assert_ne!(s3, s2);
    h.list[0].c.bump(2);
    let s4 = h.list.stamp();
    assert_ne!(s4, s3);
    assert_eq!(h.list[0].c.get(), 15);
    assert_eq!(h.list.stamp(), s4);
    h.list.push(Wrap { c: CellBox { v: 30 } });
    let s5 = h.list.stamp();
    assert_ne!(s5, s4);
    for w in h.list.iter_mut() {
        w.c.v += 1;
    }
    let s6 = h.list.stamp();
    assert_ne!(s6, s5);

    // 8. RFC 2229 ref capture + static promotion + match-guard let-chain with Drop.
    let bias = 5;
    let out: Vec<i32> = ref_capture_iter(&[1, 2, 3], &bias).collect();
    assert_eq!(out, vec![6, 7, 8]);
    assert!(STATIC_TAGS[0] == Tag::X(4) && STATIC_TAGS[1] == Tag::Y);
    let opt = Some(String::from("guard"));
    let matched = match opt {
        Some(ref s) if let Some(first) = s.bytes().next() && first == b'g' => 1,
        _ => 0,
    };
    assert_eq!(matched, 1);

    // 9. Exact IEEE 754 `f64::from_str` / `f32::from_str` (0 ULP error).
    let f1: f64 = "170141183460469231731687303715884105728.0".parse().unwrap();
    let f2: f64 = "340282366920938463463374607431768211456.0".parse().unwrap();
    assert_eq!(f1.to_bits(), 0x47e0_0000_0000_0000u64);
    assert_eq!(f2.to_bits(), 0x47f0_0000_0000_0000u64);
    assert_eq!("0.1".parse::<f64>().unwrap().to_bits(), 0x3fb9_9999_9999_999au64);
    assert_eq!("3.1415927".parse::<f32>().unwrap().to_bits(), 0x4049_0fdbu32);
    assert!(" 1.0".parse::<f64>().is_err());
    assert!("0x1p0".parse::<f64>().is_err());

    42
}
"#,
        42,
    );
}

#[test]
fn phase15_self_hosted_cli_suite_regressions() {
    run_rust_both(
        r#"
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

static DROPS: AtomicUsize = AtomicUsize::new(0);

struct Tracked(String);
impl Drop for Tracked {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

struct Entity {
    ty: Tracked,
    line: usize,
    flag: bool,
}

fn transform_tracked(mut t: Tracked) -> Tracked {
    t.0.push_str("_next");
    t
}

struct SubArgs {
    kind: Option<u8>,
    file: Option<Tracked>,
    flag: bool,
}

struct OuterParser {
    dep: SubArgs,
    rest: Tracked,
}

struct OutDeps {
    kind: u8,
    file: Option<Tracked>,
    flag: bool,
}

impl OuterParser {
    fn finish(self) -> (Option<OutDeps>, Tracked) {
        let deps = self.dep.kind.map(|kind| OutDeps {
            kind,
            file: self.dep.file,
            flag: self.dep.flag,
        });
        (deps, self.rest)
    }
}

struct TableEntry {
    id: u32,
    tag: &'static str,
}

const E0: &TableEntry = &TableEntry { id: 10, tag: "e0" };
const E1: &TableEntry = &TableEntry { id: 20, tag: "e1" };
const E2: &TableEntry = &TableEntry { id: 30, tag: "e2" };
const E3: &TableEntry = &TableEntry { id: 40, tag: "e3" };

const TABLE_2D: [[&TableEntry; 2]; 2] = {
    let mut t = [[E0; 2]; 2];
    t[0][1] = E1;
    t[1][0] = E2;
    t[1][1] = E3;
    t
};

const ABS_CONST: u64 = (-10i64).abs_diff(5i64);

fn test_forward_local_struct() -> usize {
    enum Slot {
        Empty,
        Lazy {
            members: Vec<Option<Lazy>>,
        },
    }
    struct Lazy {
        name: String,
        vals: Vec<String>,
        id: usize,
    }
    assert!(core::mem::size_of::<Option<Lazy>>() > core::mem::size_of::<Lazy>());
    let mut slot = Slot::Lazy {
        members: vec![
            Some(Lazy {
                name: String::from("a"),
                vals: vec![String::from("helper")],
                id: 1,
            }),
            Some(Lazy {
                name: String::from("b"),
                vals: vec![String::from("other")],
                id: 2,
            }),
        ],
    };
    let mut pulled = 0usize;
    if let Slot::Lazy { ref mut members } = slot {
        for m in members.iter_mut() {
            let wanted = m.as_ref().is_some_and(|l| l.vals.iter().any(|s| s == "helper"));
            if wanted {
                let item = m.take().unwrap();
                assert_eq!(item.name.as_str(), "a");
                assert_eq!(item.id, 1);
                pulled += 1;
            }
        }
    }
    pulled
}

fn main() -> i32 {
    // 1. FRU `..place` after moving an overridden Drop field must not double-drop.
    DROPS.store(0, Ordering::SeqCst);
    {
        let prior = Entity {
            ty: Tracked(String::from("fn")),
            line: 7,
            flag: true,
        };
        let ty = transform_tracked(prior.ty);
        let updated = Entity { ty, ..prior };
        assert_eq!(updated.ty.0.as_str(), "fn_next");
        assert_eq!(updated.line, 7);
        assert!(updated.flag);
        assert_eq!(DROPS.load(Ordering::SeqCst), 0);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 1);

    // 2. RFC 2229 closure capturing a moved Drop sub-field (Some and None paths).
    DROPS.store(0, Ordering::SeqCst);
    {
        let p = OuterParser {
            dep: SubArgs {
                kind: Some(1),
                file: Some(Tracked(String::from("leaf.d"))),
                flag: true,
            },
            rest: Tracked(String::from("rest")),
        };
        let (deps, rest) = p.finish();
        assert_eq!(DROPS.load(Ordering::SeqCst), 0);
        let d = deps.unwrap();
        assert_eq!(d.kind, 1);
        assert_eq!(d.file.as_ref().unwrap().0.as_str(), "leaf.d");
        assert_eq!(rest.0.as_str(), "rest");
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 2);
    DROPS.store(0, Ordering::SeqCst);
    {
        let p = OuterParser {
            dep: SubArgs {
                kind: None,
                file: Some(Tracked(String::from("unused.d"))),
                flag: false,
            },
            rest: Tracked(String::from("rest2")),
        };
        let (deps, rest) = p.finish();
        assert!(deps.is_none());
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
        assert_eq!(rest.0.as_str(), "rest2");
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 2);

    // 3. Inherent integer `abs_diff` (signed, unsigned, extreme, const).
    assert_eq!(ABS_CONST, 15);
    assert_eq!(10u8.abs_diff(3u8), 7u8);
    assert_eq!(3u8.abs_diff(10u8), 7u8);
    assert_eq!(i8::MIN.abs_diff(i8::MAX), 255u8);
    assert_eq!(i64::MIN.abs_diff(i64::MAX), u64::MAX);

    // 4. Backward `str::rfind` (ASCII, UTF-8, predicate, char slice).
    let s = "alpha\nbeta\ngamma";
    assert_eq!(s.rfind('\n'), Some(10));
    assert_eq!(s.rfind(|c: char| c == 'a'), Some(15));
    assert_eq!(s.rfind(&['b', 'g'][..]), Some(11));

    // 5. Nested `const` 2D table writes with overwritten relocs.
    assert_eq!(TABLE_2D[0][0].id, 10);
    assert_eq!(TABLE_2D[0][1].id, 20);
    assert_eq!(TABLE_2D[1][0].id, 30);
    assert_eq!(TABLE_2D[1][1].id, 40);
    assert_eq!(TABLE_2D[1][1].tag, "e3");

    // 6. Dynamic format width/precision, scientific float, and u128 hex.
    let p = 6usize;
    assert_eq!(format!("{:.p$}", 0.5f64).as_str(), "0.500000");
    assert_eq!(format!("{:.*}", 3usize, 3.14159f64).as_str(), "3.142");
    let prec = 2usize;
    assert_eq!(format!("{:.prec$e}", 1.0e-5f64).as_str(), "1.00e-5");
    assert_eq!(format!("{:.prec$E}", 1234.5f64).as_str(), "1.23E3");
    let exact = format!("{:.100}", 0.5f64);
    assert_eq!(exact.len(), 102);
    assert!(exact.starts_with("0.5000"));
    let digits = 13usize;
    let frac: u128 = 1;
    assert_eq!(format!("{:0digits$x}", frac).as_str(), "0000000000001");
    let wide: u128 = 0x1234_5678_9abc_def0_0123_4567u128;
    assert_eq!(format!("{:x}", wide).as_str(), "123456789abcdef001234567");

    // 7. `Path::file_name` on `.` and `..`.
    assert!(Path::new("..").file_name().is_none());
    assert!(Path::new("../").file_name().is_none());
    assert!(Path::new("foo/..").file_name().is_none());
    assert!(Path::new(".").file_name().is_none());
    assert!(Path::new("/").file_name().is_none());
    assert_eq!(Path::new("foo/bar/.").file_name().unwrap().to_str(), Some("bar"));

    // 8. Forward-referenced local struct inside local enum.
    assert_eq!(test_forward_local_struct(), 1);

    // 9. Format alignment, fill, and padding for `String`, `Cow<str>`, ints, floats.
    assert_eq!(format!("v{:<3} {:<10} -> -", 0u32, String::from("Imm(1)")).as_str(), "v0   Imm(1)     -> -");
    assert_eq!(format!("v{:<3} {:<10} -> -", 12u32, String::from("Alloca")).as_str(), "v12  Alloca     -> -");
    assert_eq!(format!("{:>11}", format!("0x{:x}", 0x150u64)).as_str(), "      0x150");
    assert_eq!(format!("{:^7}", 42u32).as_str(), "  42   ");
    assert_eq!(format!("{:0<5}", 42u32).as_str(), "42000");
    assert_eq!(format!("{:#>4}", 7u32).as_bytes(), &[b'#', b'#', b'#', b'7']);
    assert_eq!(format!("{:5}", -7i32).as_str(), "   -7");
    assert_eq!(format!("{:05}", -7i32).as_str(), "-0007");
    assert_eq!(format!("{:<#6x}", 0xau32).as_str(), "0xa   ");
    assert_eq!(format!("{:>7.2}", 3.5f64).as_str(), "   3.50");
    let w = 6usize;
    assert_eq!(format!("{:<w$}", String::from("ok")).as_str(), "ok    ");
    let cow: std::borrow::Cow<str> = std::borrow::Cow::Owned(String::from("hi"));
    assert_eq!(format!("{:>5}", cow).as_str(), "   hi");

    // 10. `Debug` escaping for `str`, `String`, and `char`.
    assert_eq!(format!("{:?}", "a\nb\tc'd\"e\\f\0\x01").as_str(), "\"a\\nb\\tc'd\\\"e\\\\f\\0\\u{1}\"");
    assert_eq!(format!("{:?}", String::from("x\n\t")).as_str(), "\"x\\n\\t\"");
    assert_eq!(format!("{:?}", '\n').as_str(), "'\\n'");
    assert_eq!(format!("{:?}", '\'').as_str(), "'\\''");
    assert_eq!(format!("{:?}", '"').as_str(), "'\"'");

    77
}
"#,
        77,
    );
}

#[test]
fn phase16_perf_merge_sort_btree_and_utf8_regressions() {
    run_rust_both(
        r#"
use std::collections::{BTreeMap, BTreeSet};
use std::collections::btree_map::Entry;
use std::sync::atomic::{AtomicUsize, Ordering};

static DROPS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Tracked(u32, String);
impl Drop for Tracked {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::Relaxed);
    }
}

fn main() -> i32 {
    // 1. O(N log N) stable merge sort: Copy, Drop, stability, cached key.
    let mut xs: Vec<(i32, usize)> = Vec::new();
    let mut i: usize = 0;
    while i < 200 {
        let key = ((i * 73 + 19) % 37) as i32;
        xs.push((key, i));
        i += 1;
    }
    xs.sort_by(|a, b| a.0.cmp(&b.0));
    i = 1;
    while i < xs.len() {
        assert!(xs[i - 1].0 < xs[i].0 || (xs[i - 1].0 == xs[i].0 && xs[i - 1].1 < xs[i].1));
        i += 1;
    }

    let mut strs: Vec<String> = Vec::new();
    i = 0;
    while i < 100 {
        let v = (i * 31 + 7) % 100;
        strs.push(format!("k{:03}", v));
        i += 1;
    }
    strs.sort_by_cached_key(|s| s.clone());
    i = 0;
    while i < 100 {
        assert_eq!(strs[i].as_str(), format!("k{:03}", i).as_str());
        i += 1;
    }

    // 2. O(log N) BTreeMap multi-level split, lookup, entry, range, retain, split_off, delete, Drop.
    DROPS.store(0, Ordering::Relaxed);
    {
        let mut m: BTreeMap<u32, Tracked> = BTreeMap::new();
        let n: u32 = 400;
        let mut k: u32 = 0;
        while k < n {
            let key = (k * 137 + 29) % n;
            assert!(m.insert(key, Tracked(key * 2, format!("v{key}"))).is_none());
            k += 1;
        }
        assert_eq!(m.len(), n as usize);
        assert_eq!(m.first_key_value().unwrap().0, &0);
        assert_eq!(m.last_key_value().unwrap().0, &(n - 1));

        // Forward and reverse iteration order.
        let mut expect: u32 = 0;
        for (&mk, mv) in m.iter() {
            assert_eq!(mk, expect);
            assert_eq!(mv.0, expect * 2);
            expect += 1;
        }
        assert_eq!(expect, n);

        let mut rev_expect: u32 = n;
        let mut rit = m.iter();
        while let Some((&mk, _)) = rit.next_back() {
            rev_expect -= 1;
            assert_eq!(mk, rev_expect);
        }
        assert_eq!(rev_expect, 0);

        // Bidirectional range queries (including `..=x` next_back used by struct_return_reg).
        assert_eq!(m.range(..=123u32).next_back().unwrap().0, &123);
        assert_eq!(m.range(..123u32).next_back().unwrap().0, &122);
        let rvec: Vec<u32> = m.range(50u32..75u32).map(|(&k, _)| k).collect();
        assert_eq!(rvec.len(), 25);
        assert_eq!(rvec[0], 50);
        assert_eq!(rvec[24], 74);
        assert!(m.range(500u32..600u32).next().is_none());

        // Entry API: Occupied update, Occupied remove, Vacant insert.
        match m.entry(42) {
            Entry::Occupied(mut e) => {
                e.get_mut().0 = 999;
            }
            Entry::Vacant(_) => panic!("expected occupied"),
        }
        assert_eq!(m.get(&42).unwrap().0, 999);
        match m.entry(43) {
            Entry::Occupied(e) => {
                let removed = e.remove();
                assert_eq!(removed.0, 86);
            }
            Entry::Vacant(_) => panic!("expected occupied"),
        }
        assert!(!m.contains_key(&43));
        m.entry(43).or_insert(Tracked(86, String::from("v43")));
        assert_eq!(m.get(&43).unwrap().0, 86);

        // Clone + Eq.
        let m2 = m.clone();
        assert_eq!(m, m2);

        // Remove half the keys in scrambled order (triggers borrows + merges + root shrink).
        k = 0;
        while k < n {
            let key = (k * 97 + 11) % n;
            if key % 2 == 0 {
                let rm = m.remove(&key).unwrap();
                assert_eq!(rm.0, if key == 42 { 999 } else { key * 2 });
            }
            k += 1;
        }
        assert_eq!(m.len(), (n / 2) as usize);
        let mut prev: u32 = 0;
        for (&mk, _) in m.iter() {
            assert!(mk % 2 == 1);
            assert!(mk > prev || prev == 0);
            prev = mk;
        }

        // pop_first / pop_last / split_off / retain.
        assert_eq!(m.pop_first().unwrap().0, 1);
        assert_eq!(m.pop_last().unwrap().0, n - 1);
        let hi = m.split_off(&200);
        assert!(m.iter().all(|(&k, _)| k < 200));
        assert!(hi.iter().all(|(&k, _)| k >= 200));
        assert_eq!(m.len() + hi.len(), (n / 2 - 2) as usize);

        let mut hi2 = hi;
        hi2.retain(|&k, _| k % 3 == 0);
        for (&k, _) in hi2.iter() {
            assert!(k >= 200 && k % 2 == 1 && k % 3 == 0);
        }
        m.append(&mut hi2);
        assert!(hi2.is_empty());
    }
    // Every constructed Tracked (400 in m + 1 re-inserted + 400 in m2 = 801) dropped exactly once!
    assert_eq!(DROPS.load(Ordering::Relaxed), 801);

    // 3. BTreeMap<String, i32> Borrow<str> lookups + BTreeSet set ops.
    let mut sm: BTreeMap<String, i32> = BTreeMap::new();
    sm.insert(String::from("alpha"), 1);
    sm.insert(String::from("beta"), 2);
    sm.insert(String::from("gamma"), 3);
    assert_eq!(sm.get("beta"), Some(&2));
    assert!(sm.contains_key("alpha"));
    assert_eq!(sm.remove("beta"), Some(2));
    assert_eq!(sm.get("beta"), None);

    // BTreeSet union / intersection / difference / symmetric_difference.
    let a: BTreeSet<i32> = [1, 2, 3, 5, 8, 13].into_iter().collect();
    let b: BTreeSet<i32> = [2, 3, 4, 5, 10].into_iter().collect();
    let u: Vec<i32> = a.union(&b).copied().collect();
    assert_eq!(u.as_slice(), &[1, 2, 3, 4, 5, 8, 10, 13]);
    let inter: Vec<i32> = a.intersection(&b).copied().collect();
    assert_eq!(inter.as_slice(), &[2, 3, 5]);
    let diff: Vec<i32> = a.difference(&b).copied().collect();
    assert_eq!(diff.as_slice(), &[1, 8, 13]);
    let sdiff: Vec<i32> = a.symmetric_difference(&b).copied().collect();
    assert_eq!(sdiff.as_slice(), &[1, 4, 8, 10, 13]);

    // 4. UTF-8 8-byte ASCII fast path + unaligned slices + multi-byte + invalid UTF-8.
    let ascii = "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ!";
    assert_eq!(core::str::from_utf8(ascii.as_bytes()).unwrap(), ascii);
    assert_eq!(core::str::from_utf8(&ascii.as_bytes()[1..]).unwrap(), &ascii[1..]);
    assert_eq!(core::str::from_utf8(&ascii.as_bytes()[3..19]).unwrap(), &ascii[3..19]);
    let mixed = "hello_world_0123456789_\u{00e9}_\u{1f600}_tail";
    assert_eq!(core::str::from_utf8(mixed.as_bytes()).unwrap(), mixed);
    assert!(core::str::from_utf8(&[b'a', b'b', 0xFF, b'c']).is_err());
    assert!(ascii.contains('Z'));
    assert!(!ascii.contains('@'));
    assert!(mixed.contains('\u{1f600}'));
    assert!(ascii.starts_with('a'));
    assert!(ascii.ends_with('!'));

    88
}
"#,
        88,
    );
}
