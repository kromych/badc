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

#[test]
fn phase17_codegen_niche_lifetime_prelude_and_atomics_regressions() {
    run_rust_both(
        r#"
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::sync::{Arc, LazyLock, Mutex, Once, OnceLock, RwLock, mpsc};
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicI32, AtomicPtr, AtomicUsize, Ordering};

#[derive(Copy, Clone, PartialEq, Eq)]
enum Op {
    A(i32), B, C(i32), D, E(i32), F, G(i32), H,
}

fn eval_dense(op: &Op) -> i32 {
    match op {
        Op::A(x) if *x > 10 => *x * 2,
        Op::A(x) => *x + 1,
        Op::B | Op::D | Op::F => 100,
        Op::C(x) | Op::E(x) => *x + 5,
        Op::G(x) => *x - 3,
        Op::H => 999,
    }
}

fn is_pure_like(tag: u32) -> bool {
    match tag {
        0 | 2 | 5 | 7 | 11 | 19 | 31 | 42 | 60 => true,
        _ => false,
    }
}

fn eval_sparse(x: u32) -> i32 {
    match x {
        10 => 1,
        200 => 2,
        3000 => 3,
        40000 => 4,
        500000 => 5,
        6000000 => 6,
        _ => -1,
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
struct Big48 {
    a: u64, b: u64, c: u64, d: u64, e: u64, f: u64,
}

static CLONE_CNT: AtomicUsize = AtomicUsize::new(0);
static DROP_CNT: AtomicUsize = AtomicUsize::new(0);

struct CustomClone {
    id: u64,
    pad1: u64,
    pad2: u64,
    pad3: u64,
}
impl Clone for CustomClone {
    fn clone(&self) -> Self {
        CLONE_CNT.fetch_add(1, Ordering::Relaxed);
        CustomClone { id: self.id, pad1: self.pad1, pad2: self.pad2, pad3: self.pad3 }
    }
}
impl Drop for CustomClone {
    fn drop(&mut self) {
        DROP_CNT.fetch_add(1, Ordering::Relaxed);
    }
}

fn make_pair(x: i32) -> (i32, i32) {
    (x, x * 3)
}

fn sample_fn(x: i32) -> i32 { x + 7 }

const CONST_OPT_NONE: Option<&u32> = None;
static STATIC_U32: u32 = 77;
const CONST_OPT_SOME: Option<&u32> = Some(&STATIC_U32);

thread_local! {
    static TL_CELL: Cell<i32> = const { Cell::new(11) };
    static TL_VEC: RefCell<Vec<i32>> = RefCell::new(Vec::new());
}

fn main() -> i32 {
    // 17A: jump-table, bit-test, binary-search switches + bool CFG.
    assert_eq!(eval_dense(&Op::A(15)), 30);
    assert_eq!(eval_dense(&Op::A(4)), 5);
    assert_eq!(eval_dense(&Op::B), 100);
    assert_eq!(eval_dense(&Op::D), 100);
    assert_eq!(eval_dense(&Op::E(9)), 14);
    assert_eq!(eval_dense(&Op::G(8)), 5);
    assert_eq!(eval_dense(&Op::H), 999);
    assert!(is_pure_like(0) && is_pure_like(31) && is_pure_like(60));
    assert!(!is_pure_like(1) && !is_pure_like(61) && !is_pure_like(100));
    assert_eq!(eval_sparse(10), 1);
    assert_eq!(eval_sparse(40000), 4);
    assert_eq!(eval_sparse(6000000), 6);
    assert_eq!(eval_sparse(123), -1);

    // 17B: LifetimeEnd, NRVO, temp lifetime extension, all-zero ArrayRepeat.
    let r: &(i32, i32) = &make_pair(9);
    assert_eq!(r.0, 9);
    assert_eq!(r.1, 27);
    let zeros: [Big48; 4] = [Big48 { a: 0, b: 0, c: 0, d: 0, e: 0, f: 0 }; 4];
    assert_eq!(zeros[3].f, 0);

    // 17C: null-pointer niche Option<&T>, Option<&mut T>, Option<fn()>, Option<NonNull<T>>.
    assert_eq!(core::mem::size_of::<Option<&u32>>(), 8);
    assert_eq!(core::mem::size_of::<Option<&mut u32>>(), 8);
    assert_eq!(core::mem::size_of::<Option<fn(i32) -> i32>>(), 8);
    assert_eq!(core::mem::size_of::<Option<NonNull<u32>>>(), 8);
    assert_eq!(core::mem::size_of::<Option<u64>>(), 16);
    assert!(CONST_OPT_NONE.is_none());
    assert_eq!(*CONST_OPT_SOME.unwrap(), 77);
    let mut val: u32 = 123;
    let opt_r: Option<&u32> = Some(&val);
    let opt_n: Option<&u32> = None;
    assert_ne!(core::mem::discriminant(&opt_r), core::mem::discriminant(&opt_n));
    assert!(opt_n < opt_r);
    assert_eq!(opt_r, Some(&123u32));
    let raw_bits: usize = unsafe { core::mem::transmute(opt_n) };
    assert_eq!(raw_bits, 0);
    let fopt: Option<fn(i32) -> i32> = Some(sample_fn);
    assert_eq!(fopt.unwrap()(5), 12);
    let mut nn_opt: Option<NonNull<u32>> = NonNull::new(&mut val as *mut u32);
    assert!(nn_opt.is_some());
    assert_eq!(unsafe { *nn_opt.unwrap().as_ref() }, 123);
    nn_opt = NonNull::new(0 as *mut u32);
    assert!(nn_opt.is_none());

    // 17D: PtrWrite / ptr::swap on 48B structs, bitwise vs custom Clone, OnceCell, lazy BTreeMap::iter.
    let mut bv: Vec<Big48> = Vec::new();
    bv.push(Big48 { a: 1, b: 2, c: 3, d: 4, e: 5, f: 6 });
    bv.push(Big48 { a: 10, b: 20, c: 30, d: 40, e: 50, f: 60 });
    let bv2 = bv.clone();
    assert_eq!(bv2[1].f, 60);
    bv.swap(0, 1);
    assert_eq!(bv[0].a, 10);
    assert_eq!(bv[1].a, 1);
    {
        let mut cv: Vec<CustomClone> = Vec::new();
        cv.push(CustomClone { id: 1, pad1: 0, pad2: 0, pad3: 0 });
        cv.push(CustomClone { id: 2, pad1: 0, pad2: 0, pad3: 0 });
        let cv2 = cv.clone();
        let cv3 = cv.as_slice().to_vec();
        assert_eq!(cv2.len(), 2);
        assert_eq!(cv3[1].id, 2);
    }
    assert_eq!(CLONE_CNT.load(Ordering::Relaxed), 4);
    assert_eq!(DROP_CNT.load(Ordering::Relaxed), 6);

    let oc: OnceCell<i32> = OnceCell::new();
    assert_eq!(*oc.get_or_init(|| 55), 55);
    assert_eq!(*oc.get_or_init(|| 99), 55);

    // BTreeMap lazy back initialization: forward-only, reverse-only, and interleaved next/next_back.
    let mut tm: BTreeMap<i32, i32> = BTreeMap::new();
    for i in 0..40 {
        tm.insert(i, i * 10);
    }
    let mut it = tm.iter();
    assert_eq!(it.next().unwrap().0, &0);
    assert_eq!(it.next().unwrap().0, &1);
    assert_eq!(it.next_back().unwrap().0, &39);
    assert_eq!(it.next_back().unwrap().0, &38);
    let mut rem_cnt: usize = 0;
    while let Some(_) = it.next() {
        rem_cnt += 1;
    }
    assert_eq!(rem_cnt, 36);
    assert!(it.next_back().is_none());

    // 17E (single-thread / VM + JIT): hardware atomics, sync primitives, TLS.
    let ab = AtomicBool::new(false);
    assert_eq!(ab.swap(true, Ordering::AcqRel), false);
    assert!(ab.load(Ordering::Acquire));
    assert_eq!(ab.compare_exchange(true, false, Ordering::SeqCst, Ordering::Relaxed), Ok(true));
    assert!(!ab.load(Ordering::Relaxed));

    let ai8 = AtomicI8::new(-5);
    assert_eq!(ai8.fetch_add(3, Ordering::AcqRel), -5);
    assert_eq!(ai8.load(Ordering::Acquire), -2);
    assert_eq!(ai8.fetch_max(4, Ordering::SeqCst), -2);
    assert_eq!(ai8.fetch_min(-10, Ordering::SeqCst), 4);
    assert_eq!(ai8.load(Ordering::Relaxed), -10);

    let ai32 = AtomicI32::new(100);
    assert_eq!(ai32.fetch_sub(30, Ordering::AcqRel), 100);
    assert_eq!(ai32.fetch_or(1, Ordering::Relaxed), 70);
    assert_eq!(ai32.fetch_and(0x3f, Ordering::Relaxed), 71);
    assert_eq!(ai32.fetch_xor(7, Ordering::Relaxed), 7);
    assert_eq!(ai32.load(Ordering::Acquire), 0);

    let mut x_target: u32 = 5;
    let ap = AtomicPtr::new(&mut x_target as *mut u32);
    assert_eq!(ap.load(Ordering::Acquire), &mut x_target as *mut u32);
    std::sync::atomic::fence(Ordering::SeqCst);

    let arc1 = Arc::new(42i32);
    let arc2 = Arc::clone(&arc1);
    assert_eq!(Arc::strong_count(&arc1), 2);
    drop(arc2);
    assert_eq!(Arc::try_unwrap(arc1).ok(), Some(42));

    let m = Mutex::new(10i32);
    assert!(m.try_lock().is_ok());
    *m.lock().unwrap() += 5;
    assert_eq!(*m.lock().unwrap(), 15);

    let rw = RwLock::new(20i32);
    {
        let r1 = rw.read().unwrap();
        let r2 = rw.read().unwrap();
        assert_eq!(*r1 + *r2, 40);
    }
    *rw.write().unwrap() = 25;
    assert_eq!(*rw.read().unwrap(), 25);

    let once = Once::new();
    let mut hits = 0;
    once.call_once(|| hits += 1);
    once.call_once(|| hits += 1);
    assert_eq!(hits, 1);

    let ol: OnceLock<i32> = OnceLock::new();
    assert_eq!(*ol.get_or_init(|| 88), 88);
    let ll: LazyLock<i32> = LazyLock::new(|| 99);
    assert_eq!(*ll, 99);

    let (tx, rx) = mpsc::channel();
    tx.send(7i32).unwrap();
    drop(tx);
    assert_eq!(rx.recv().unwrap(), 7);
    assert!(rx.recv().is_err());

    TL_CELL.set(TL_CELL.get() + 4);
    assert_eq!(TL_CELL.get(), 15);
    TL_VEC.with_borrow_mut(|v| v.push(3));
    TL_VEC.with_borrow(|v| assert_eq!(v.as_slice(), &[3]));

    99
}
"#,
        99,
    );
}

#[test]
fn phase18b_true_suspending_async_coroutines_and_cancellation() {
    run_rust_both(
        r#"
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker, ready};

struct YieldN {
    rem: usize,
    tag: u32,
    log: Rc<RefCell<Vec<u32>>>,
}

impl Future for YieldN {
    type Output = usize;
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<usize> {
        let this = unsafe { self.get_unchecked_mut() };
        this.log.borrow_mut().push(this.tag);
        if this.rem == 0 {
            Poll::Ready(this.tag as usize)
        } else {
            this.rem -= 1;
            Poll::Pending
        }
    }
}

fn yield_n(rem: usize, tag: u32, log: &Rc<RefCell<Vec<u32>>>) -> YieldN {
    YieldN {
        rem,
        tag,
        log: Rc::clone(log),
    }
}

struct DropSpy {
    id: u32,
    drops: Rc<RefCell<Vec<u32>>>,
}

impl Drop for DropSpy {
    fn drop(&mut self) {
        self.drops.borrow_mut().push(self.id);
    }
}

struct PendingWithSpy {
    rem: usize,
    spy: DropSpy,
}

impl Future for PendingWithSpy {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<u32> {
        let this = unsafe { self.get_unchecked_mut() };
        if this.rem == 0 {
            Poll::Ready(this.spy.id)
        } else {
            this.rem -= 1;
            Poll::Pending
        }
    }
}

fn poll_once<F: Future>(fut: Pin<&mut F>) -> Poll<F::Output> {
    let w = Waker::noop();
    let mut cx = Context::from_waker(w);
    fut.poll(&mut cx)
}

fn block_on_local<F: Future>(mut fut: F) -> F::Output {
    let w = Waker::noop();
    let mut cx = Context::from_waker(w);
    loop {
        let p = unsafe { Pin::new_unchecked(&mut fut) };
        if let Poll::Ready(v) = Future::poll(p, &mut cx) {
            return v;
        }
    }
}

async fn inner_step(x: i32, log: Rc<RefCell<Vec<u32>>>) -> i32 {
    let a = yield_n(1, 10, &log).await as i32;
    let b = yield_n(1, 20, &log).await as i32;
    x + a + b
}

async fn outer_complex(seed: i32, log: Rc<RefCell<Vec<u32>>>) -> i32 {
    // 1. Compound binary + fn-arg await flattening.
    let s1 = inner_step(seed, Rc::clone(&log)).await + yield_n(1, 30, &log).await as i32;

    // 2. Loop + match + short-circuit && / || with await.
    let mut acc = s1;
    let mut i = 0;
    while i < 2 {
        let v = match i {
            0 => yield_n(1, 40, &log).await as i32,
            _ => yield_n(1, 50, &log).await as i32,
        };
        acc += v;
        i += 1;
    }
    let sc1 = false && (yield_n(5, 999, &log).await == 0);
    let sc2 = true && (yield_n(1, 60, &log).await == 60);
    let sc3 = true || (yield_n(5, 998, &log).await == 0);
    assert!(!sc1 && sc2 && sc3);

    // 3. Self-referential borrow & rvalue borrow across .await.
    let mut buf = [1i32, 2, 3, 4];
    let r = &mut buf[2];
    let rval = &77i32;
    let _ = yield_n(2, 70, &log).await;
    *r += *rval;
    acc + buf[2]
}

async fn task_interleave(id: u32, log: Rc<RefCell<Vec<u32>>>) -> u32 {
    let mut total = 0u32;
    let mut k = 0u32;
    while k < 3 {
        let _ = yield_n(1, id * 10 + k, &log).await;
        total += id + k;
        k += 1;
    }
    total
}

async fn return_ref_niche<'a>(v: &'a i32, log: Rc<RefCell<Vec<u32>>>) -> &'a i32 {
    let _ = yield_n(1, 80, &log).await;
    v
}

async fn return_unit_zst(log: Rc<RefCell<Vec<u32>>>) {
    let _ = yield_n(1, 81, &log).await;
}

async fn early_ret_async(flag: bool, cap: DropSpy, log: Rc<RefCell<Vec<u32>>>) -> u32 {
    let local1 = DropSpy {
        id: 201,
        drops: Rc::clone(&cap.drops),
    };
    let _ = yield_n(1, 82, &log).await;
    if flag {
        return cap.id + local1.id;
    }
    let _ = yield_n(1, 83, &log).await;
    0
}

async fn cancellable_async(cap: DropSpy, drops: Rc<RefCell<Vec<u32>>>) -> u32 {
    let live_local = DropSpy {
        id: 101,
        drops: Rc::clone(&drops),
    };
    let moved_local = DropSpy {
        id: 102,
        drops: Rc::clone(&drops),
    };
    drop(moved_local);
    let _ = PendingWithSpy {
        rem: 5,
        spy: DropSpy {
            id: 103,
            drops: Rc::clone(&drops),
        },
    }
    .await;
    let _never_reached = DropSpy {
        id: 104,
        drops: Rc::clone(&drops),
    };
    cap.id + live_local.id
}

async fn await_boxed_dyn(
    f: Pin<Box<dyn Future<Output = i32>>>,
    log: Rc<RefCell<Vec<u32>>>,
) -> i32 {
    let a = f.await;
    let b = yield_n(1, 90, &log).await as i32;
    a + b
}

struct ReadyMacroFut<F>(F);
impl<F: Future<Output = i32>> Future for ReadyMacroFut<F> {
    type Output = i32;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<i32> {
        let inner = unsafe { self.map_unchecked_mut(|s| &mut s.0) };
        let v = ready!(inner.poll(cx));
        Poll::Ready(v * 3)
    }
}

fn main() -> i32 {
    let log = Rc::new(RefCell::new(Vec::new()));

    // 1. Complex nested async with flattening, loops, short-circuit, borrows across await.
    let res = block_on_local(outer_complex(5, Rc::clone(&log)));
    // 5 + 10 + 20 + 30 + 40 + 50 + (3 + 77) = 235
    assert_eq!(res, 235);
    assert!(!log.borrow().contains(&999));
    assert!(!log.borrow().contains(&998));

    // 2. Cooperative 2-task interleaved execution proving true suspension!
    let ilog = Rc::new(RefCell::new(Vec::new()));
    let mut t1: Pin<Box<dyn Future<Output = u32>>> =
        Box::pin(task_interleave(1, Rc::clone(&ilog)));
    let mut t2: Pin<Box<dyn Future<Output = u32>>> =
        Box::pin(task_interleave(2, Rc::clone(&ilog)));
    let mut r1: Option<u32> = None;
    let mut r2: Option<u32> = None;
    let mut rounds = 0;
    while r1.is_none() || r2.is_none() {
        if r1.is_none() {
            if let Poll::Ready(v) = poll_once(t1.as_mut()) {
                r1 = Some(v);
            }
        }
        if r2.is_none() {
            if let Poll::Ready(v) = poll_once(t2.as_mut()) {
                r2 = Some(v);
            }
        }
        rounds += 1;
        assert!(rounds < 20);
    }
    assert_eq!(r1, Some(6));
    assert_eq!(r2, Some(9));
    assert_eq!(rounds, 4);
    // Verify genuine interleaving: t1 ran step 10 before t2 ran step 20, then t1 resumed 10, t2 resumed 20!
    {
        let lv = ilog.borrow();
        assert_eq!(lv[0], 10);
        assert_eq!(lv[1], 20);
        assert_eq!(lv[2], 10);
        assert_eq!(lv[3], 11);
        assert_eq!(lv[4], 20);
        assert_eq!(lv[5], 21);
    }

    // 3. Awaiting Pin<Box<dyn Future>> inside an async fn + ready! macro.
    let dyn_log = Rc::new(RefCell::new(Vec::new()));
    let boxed: Pin<Box<dyn Future<Output = i32>>> =
        Box::pin(inner_step(7, Rc::clone(&dyn_log)));
    let dyn_res = block_on_local(ReadyMacroFut(await_boxed_dyn(boxed, Rc::clone(&dyn_log))));
    // (7 + 10 + 20 + 90) * 3 = 381
    assert_eq!(dyn_res, 381);

    // 4. Poll<&i32> null-pointer niche and Poll<()> ZST.
    let anchor = 1234i32;
    let rref = block_on_local(return_ref_niche(&anchor, Rc::clone(&log)));
    assert_eq!(*rref, 1234);
    block_on_local(return_unit_zst(Rc::clone(&log)));

    // 5. Unpolled future drop -> drops captures exactly once.
    let drops = Rc::new(RefCell::new(Vec::new()));
    {
        let _unpolled = cancellable_async(
            DropSpy {
                id: 99,
                drops: Rc::clone(&drops),
            },
            Rc::clone(&drops),
        );
    }
    assert_eq!(drops.borrow().as_slice(), &[99]);

    // 6. Cancelled mid-suspension -> drops active sub-future (103), live local (101), capture (100);
    //    does NOT double-drop moved_local (102) and does NOT drop unreached (104)!
    drops.borrow_mut().clear();
    {
        let mut fut = cancellable_async(
            DropSpy {
                id: 100,
                drops: Rc::clone(&drops),
            },
            Rc::clone(&drops),
        );
        let p = unsafe { Pin::new_unchecked(&mut fut) };
        assert!(poll_once(p).is_pending());
        // Only moved_local (102) has dropped so far.
        assert_eq!(drops.borrow().as_slice(), &[102]);
    }
    assert_eq!(drops.borrow().as_slice(), &[102, 103, 101, 100]);

    // 7. Early return inside async fn -> drops live locals & capture once, no double-drop on drop(fut).
    drops.borrow_mut().clear();
    let er = block_on_local(early_ret_async(
        true,
        DropSpy {
            id: 200,
            drops: Rc::clone(&drops),
        },
        Rc::clone(&log),
    ));
    assert_eq!(er, 401);
    assert_eq!(drops.borrow().as_slice(), &[201, 200]);

    77
}
"#,
        77,
    );
}

#[test]
fn non_copy_closure_capture_escaping() {
    run_rust_both(
        r#"
#[inline(never)]
fn clobber_stack(seed: u64) -> u64 {
    let mut buf = [0u64; 32];
    let mut i = 0usize;
    while i < 32 {
        buf[i] = seed.wrapping_add(i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        i += 1;
    }
    buf[17]
}

trait MyParser {
    fn run(self, x: i32) -> i32;
}

impl<F: FnOnce(i32) -> i32> MyParser for F {
    fn run(self, x: i32) -> i32 {
        self(x)
    }
}

#[inline(never)]
fn invoke_logic<F: FnMut(i32)>(x: i32, mut logic: F) -> i32 {
    logic(x);
    logic(x + 1);
    x * 2
}

#[inline(never)]
fn make_parser(logic: impl FnMut(i32)) -> impl MyParser {
    // Non-`move` closure moving a `!Copy` non-`Drop` closure by value.
    |x: i32| invoke_logic(x, logic)
}

#[inline(never)]
fn make_mut_ref_updater<'a>(slot: &'a mut i32) -> impl FnMut(i32) + 'a {
    |delta: i32| {
        *slot += delta;
    }
}

fn main() -> i32 {
    let mut key: Option<i32> = None;
    let mut optional = false;
    let mut sum = 0i32;

    let parser = make_parser(|v: i32| {
        if key.is_none() {
            key = Some(v);
        } else {
            optional = true;
        }
        sum += v;
    });
    let _ = clobber_stack(0xdead_beef);
    let ret = parser.run(10);
    assert_eq!(ret, 20);
    assert_eq!(key, Some(10));
    assert!(optional);
    assert_eq!(sum, 21);

    let mut acc = 5i32;
    let mut updater = make_mut_ref_updater(&mut acc);
    let _ = clobber_stack(0xcafe_babe);
    updater(7);
    updater(3);
    assert_eq!(acc, 15);
    42
}
"#,
        42,
    );
}

#[test]
fn mutability_checks_and_diagnostic_gutter_alignment() {
    use crate::rust::compile_source;
    use crate::rust::span::LineMap;

    let compile = |src: &str| {
        let owned = String::from(src);
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(move || compile_source(&owned))
            .unwrap()
            .join()
            .unwrap()
    };

    // 1. Direct reassignment to initialized immutable local must fail.
    let bad_reassign = "fn main() {\n    println!(\"a\");\n    let a = 2;\n    a = 3;\n}\n";
    let errs = compile(bad_reassign).expect_err("immutable reassignment must fail");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("immutable variable `a`")),
        "unexpected error: {errs:?}"
    );

    // 2. Compound assignment, field assignment, index assignment, mutable borrow,
    //    double deferred init, and closure mutation of immutable locals must all fail.
    for (label, src) in [
        ("compound", "fn main() { let a = 2; a += 1; }"),
        (
            "field",
            "struct S { x: i32 } fn main() { let s = S { x: 1 }; s.x = 2; }",
        ),
        ("index", "fn main() { let a = [1, 2]; a[0] = 3; }"),
        ("addr_of_mut", "fn main() { let a = 2; let _r = &mut a; }"),
        (
            "deref_immut",
            "fn f(r: &i32) { *r = 3; } fn main() { f(&1); }",
        ),
        (
            "double_deferred",
            "fn main() { let a; a = 1; a = 2; let _ = a; }",
        ),
        (
            "destr_immut",
            "fn main() { let a = 1; let mut b = 2; (a, b) = (3, 4); }",
        ),
        (
            "closure_immut",
            "fn main() { let a = 2; let mut f = || { a = 3; }; f(); }",
        ),
        (
            "move_closure_immut",
            "fn main() { let a = 2; let mut f = move || { a = 3; }; f(); }",
        ),
        ("static_immut", "static X: i32 = 1; fn main() { X = 2; }"),
    ] {
        assert!(compile(src).is_err(), "case `{label}` must be rejected");
    }

    // 3. Valid deferred init (linear and branched), `&mut` deref through immutable ref,
    //    and `let mut` reassignments must all compile and run cleanly.
    run_rust_both(
        r#"
struct Pair { a: i32, b: i32 }
fn bump(r: &mut i32) { *r += 10; }
fn set_pair(p: &mut Pair) { p.a = 7; }
fn set_first(s: &mut [i32]) { s[0] = 9; }

fn main() -> i32 {
    let x;
    x = 5;
    let y;
    if x > 0 {
        y = 10;
    } else {
        y = 20;
    }
    let z;
    match y {
        10 => z = 3,
        _ => z = 4,
    }
    let d1;
    let d2;
    (d1, d2) = (1, 2);

    let mut n = x + y + z + d1 + d2;
    bump(&mut n);
    let mut p = Pair { a: 0, b: 1 };
    set_pair(&mut p);
    let mut arr = [0, 1];
    set_first(&mut arr);
    n + p.a + arr[0]
}
"#,
        47,
    );

    // 4. Diagnostic gutter vertical bars must align cleanly for any line-number width.
    let bad_ty = "fn main() {\n    println!(\"a\");\n    let mut a = 2;\n    a = \"abc\";\n}\n";
    let errs = compile(bad_ty).expect_err("type mismatch must fail");
    let map = LineMap::new(bad_ty);
    let rendered = errs[0].render_rich("<test>", bad_ty, &map);
    let pipe_cols: Vec<usize> = rendered
        .lines()
        .skip(1)
        .filter_map(|l| l.find('|'))
        .collect();
    assert_eq!(
        pipe_cols.len(),
        3,
        "expected 3 gutter lines in:\n{rendered}"
    );
    assert!(
        pipe_cols.iter().all(|&c| c == pipe_cols[0]),
        "misaligned gutter bars {pipe_cols:?} in:\n{rendered}"
    );
}

#[test]
fn test_std_core_abi_and_layout_guarantees() {
    run_rust_both(
        r#"
use std::cell::{Cell, UnsafeCell};
use std::io::{IoSlice, IoSliceMut};
use std::mem::{align_of, size_of, transmute, MaybeUninit};
use std::num::{NonZeroI64, NonZeroU32, NonZeroU8};
use std::os::fd::{BorrowedFd, OwnedFd};
use std::ptr::NonNull;

trait Foo {
    fn val(&self) -> i32;
}
struct Bar(i32);
impl Foo for Bar {
    fn val(&self) -> i32 { self.0 }
}

#[repr(C)]
enum ReprCEnum {
    A(u8),
    B(u64),
}

#[repr(C, u8)]
enum ReprCU8Enum {
    A(u16) = 3,
    B(u32) = 7,
}

#[repr(u8)]
enum ReprU8Enum {
    X(u8) = 1,
    Y(u32) = 2,
}

#[repr(transparent)]
struct WrapF64((), f64, [u8; 0]);

#[repr(transparent)]
enum SingleVarTransparent {
    Only((), i32),
}

extern "C" fn add_wrap(a: WrapF64, b: SingleVarTransparent) -> WrapF64 {
    let SingleVarTransparent::Only((), iv) = b;
    WrapF64((), a.1 + (iv as f64), [])
}

fn main() -> i32 {
    // Niche optimization sizes for guaranteed NPO types.
    assert_eq!(size_of::<Option<Box<i32>>>(), size_of::<*mut i32>());
    assert_eq!(size_of::<Option<NonNull<u8>>>(), size_of::<*mut u8>());
    assert_eq!(size_of::<Option<&u64>>(), size_of::<*const u64>());
    assert_eq!(size_of::<Option<&mut u64>>(), size_of::<*mut u64>());
    assert_eq!(size_of::<Option<fn(i32) -> i32>>(), size_of::<usize>());
    assert_eq!(size_of::<Option<NonZeroU8>>(), 1);
    assert_eq!(size_of::<Option<NonZeroU32>>(), 4);
    assert_eq!(size_of::<Option<NonZeroI64>>(), 8);
    assert_eq!(size_of::<Option<OwnedFd>>(), 4);
    assert_eq!(size_of::<Option<BorrowedFd>>(), 4);
    assert_eq!(size_of::<Option<Box<dyn Foo>>>(), 16);
    assert_eq!(size_of::<Option<&[u8]>>(), 16);
    assert_eq!(size_of::<Option<&str>>(), 16);
    assert_eq!(size_of::<Option<Option<NonZeroU8>>>(), 2);

    // Exact niche bit-patterns: 0 for NonNull/NonZero, -1 for OwnedFd/BorrowedFd.
    let none_nz: Option<NonZeroU32> = None;
    let raw_nz: u32 = unsafe { transmute(none_nz) };
    assert_eq!(raw_nz, 0);
    let none_bfd: Option<BorrowedFd> = None;
    let raw_bfd: i32 = unsafe { transmute(none_bfd) };
    assert_eq!(raw_bfd, -1);
    let some_bfd: Option<BorrowedFd> = Some(unsafe { BorrowedFd::borrow_raw(0) });
    let raw_some_bfd: i32 = unsafe { transmute(some_bfd) };
    assert_eq!(raw_some_bfd, 0);

    // Niche suppression inside interior-mutability / uninit wrappers.
    assert!(size_of::<Option<UnsafeCell<NonZeroU8>>>() > 1);
    assert!(size_of::<Option<Cell<NonZeroU8>>>() > 1);
    assert!(size_of::<Option<MaybeUninit<NonZeroU8>>>() > 1);

    // RFC 2195 repr(C) / repr(C, u8) / repr(u8) enums.
    assert_eq!(size_of::<ReprCEnum>(), 16);
    assert_eq!(align_of::<ReprCEnum>(), 8);
    assert_eq!(size_of::<ReprCU8Enum>(), 8);
    assert_eq!(align_of::<ReprCU8Enum>(), 4);
    assert_eq!(size_of::<ReprU8Enum>(), 8);
    let e = ReprCU8Enum::B(42);
    let tag: u8 = unsafe { *(&e as *const ReprCU8Enum as *const u8) };
    assert_eq!(tag, 7);

    // IoSlice / IoSliceMut match POSIX iovec layout.
    assert_eq!(size_of::<IoSlice>(), 16);
    assert_eq!(align_of::<IoSlice>(), 8);
    assert_eq!(size_of::<IoSliceMut>(), 16);
    assert_eq!(align_of::<IoSliceMut>(), 8);

    // repr(transparent) ABI call.
    let r = add_wrap(WrapF64((), 12.5, []), SingleVarTransparent::Only((), 30));
    assert_eq!(r.1 as i32, 42);
    r.1 as i32
}
"#,
        42,
    );
}

#[test]
fn test_async_disjoint_field_capture_and_unsized_drop_in_place() {
    run_rust_both(
        r#"
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

fn noop_waker() -> Waker {
    fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VT) }
    fn noop(_: *const ()) {}
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) }
}

fn block_on<F: Future>(mut fut: F) -> F::Output {
    let w = noop_waker();
    let mut cx = Context::from_waker(&w);
    let mut p = unsafe { Pin::new_unchecked(&mut fut) };
    loop {
        if let Poll::Ready(v) = p.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

static DROPS: AtomicI32 = AtomicI32::new(0);

struct DropCount(i32);
impl Drop for DropCount {
    fn drop(&mut self) {
        DROPS.fetch_add(self.0, Ordering::SeqCst);
    }
}

trait DynItem {
    fn get(&self) -> i32;
}
struct DynImpl {
    v: i32,
    _d: DropCount,
}
impl DynItem for DynImpl {
    fn get(&self) -> i32 { self.v }
}

struct Holder {
    a: DropCount,
    b: i32,
}

async fn yield_val(x: i32) -> i32 { x }

fn main() -> i32 {
    // 1. Disjoint field capture in async block must NOT capture unreferenced field `a`.
    let h = Holder { a: DropCount(100), b: 10 };
    let fut = async {
        let x = yield_val(h.b).await;
        x + 5
    };
    let moved_a = h.a;
    assert_eq!(DROPS.load(Ordering::SeqCst), 0);
    drop(moved_a);
    assert_eq!(DROPS.load(Ordering::SeqCst), 100);
    let r = block_on(fut);
    assert_eq!(r, 15);

    // 2. Unsized drop_in_place on Arc<dyn Trait>, Rc<dyn Trait>, and Box<[DropCount]>.
    {
        let a: Arc<dyn DynItem> = Arc::new(DynImpl { v: 7, _d: DropCount(1) });
        assert_eq!(a.get(), 7);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 101);
    {
        let rc: Rc<dyn DynItem> = Rc::new(DynImpl { v: 9, _d: DropCount(2) });
        assert_eq!(rc.get(), 9);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 103);
    {
        let mut arr = [DropCount(10), DropCount(20)];
        let slice_ptr: *mut [DropCount] = &mut arr[..];
        unsafe { std::ptr::drop_in_place(slice_ptr); }
        std::mem::forget(arr);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 133);
    r
}
"#,
        15,
    );
}

#[test]
fn test_openvmm_unit_test_fixes() {
    run_rust_both(
        r#"
use std::assert_matches;
use std::collections::VecDeque;
use std::future::Future;
use std::io::{BufRead, Read, Write};
use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

// 1. Forward recursive where-bound inference before struct default fallback.
struct DefaultRes;
struct NoRes;
trait MyEncoding<T, R> {}
trait DefaultEnc {
    type Encoding;
}
struct Enc;
struct Msg(i32);
impl DefaultEnc for Msg {
    type Encoding = Enc;
}
impl MyEncoding<Msg, NoRes> for Enc {}

struct Serialized<R = DefaultRes> {
    data: i32,
    _r: Vec<R>,
}
impl<R> Serialized<R> {
    fn from_msg<T: DefaultEnc>(m: T) -> Self
    where
        T::Encoding: MyEncoding<T, R>,
    {
        let _ = m;
        Serialized { data: 11, _r: Vec::new() }
    }
}

// 2. Self::to_le_bytes(self) inside trait impl for u32 must resolve to inherent method.
trait Observable: Copy {
    fn to_le_bytes(self) -> [u8; 4];
}
impl Observable for u32 {
    fn to_le_bytes(self) -> [u8; 4] {
        Self::to_le_bytes(self)
    }
}
fn call_obs<T: Observable>(x: T) -> [u8; 4] {
    x.to_le_bytes()
}

// 3. Extension trait assoc fn returning a different generic type.
struct BuilderBox<T>(Vec<T>);
impl<T> BuilderBox<T> {
    fn weak(&self) -> Option<T> {
        None
    }
    fn build(mut self, v: T) -> usize {
        self.0.push(v);
        self.0.len()
    }
}
fn take_opt(_: Option<i32>) {}
trait ArcExt<T> {
    fn new_builder() -> BuilderBox<T>;
}
impl<T> ArcExt<T> for Arc<T> {
    fn new_builder() -> BuilderBox<T> {
        BuilderBox(Vec::new())
    }
}

fn make_waker(tag: usize) -> Waker {
    fn clone(p: *const ()) -> RawWaker { RawWaker::new(p, &V) }
    fn noop(_: *const ()) {}
    static V: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    unsafe { Waker::from_raw(RawWaker::new(tag as *const (), &V)) }
}

struct ReadyVal(i32);
impl Future for ReadyVal {
    type Output = i32;
    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<i32> {
        Poll::Ready(self.0)
    }
}

fn main() -> i32 {
    // 1. Serialized::<NoRes> inferred via where bound (size_of::<NoRes>() == 0).
    let s = Serialized::from_msg(Msg(1));
    assert_eq!(s.data, 11);

    // 2. Primitive Self::to_le_bytes(self) does not infinitely recurse.
    let le = call_obs(0x0403_0201u32);
    assert_eq!(le, [1, 2, 3, 4]);

    // 3. Extension trait assoc fn on Arc returning BuilderBox<i32>.
    let b = Arc::new_builder();
    take_opt(b.weak());
    assert_eq!(b.build(99i32), 1);

    // 4. Main thread name & ThreadId accessible single-threaded.
    let cur = std::thread::current();
    assert_eq!(cur.name(), Some("main"));
    let _main_id = cur.id();

    // 5. Waker::will_wake + AssertUnwindSafe<F>: Future.
    let w1 = make_waker(1);
    let w2 = make_waker(1);
    assert!(w1.will_wake(&w2));
    let mut cx = Context::from_waker(&w1);
    let mut aus = AssertUnwindSafe(ReadyVal(5));
    let polled = unsafe { Pin::new_unchecked(&mut aus) }.poll(&mut cx);
    assert_matches!(polled, Poll::Ready(5));

    // 6. VecDeque<u8>: Read + BufRead + Write + untyped vec![0xa5; n] + symmetric &[u8] == Vec<u8>.
    let mut q: VecDeque<u8> = VecDeque::new();
    let src = vec![0xa5; 4];
    q.write_all(&src).unwrap();
    assert_eq!(q.fill_buf().unwrap().len(), 4);
    let mut dst = vec![0; 4];
    q.read_exact(&mut dst).unwrap();
    assert_eq!(dst.as_slice(), src);
    assert_eq!(&dst[..], src);

    // 7. Mixed &[u8; N] and &[u8] slice unsizing + ptr::dangling_mut.
    let joined = [&[0x12][..], &0x3456u16.to_ne_bytes(), &0x789abcdeu32.to_ne_bytes()].concat();
    assert_eq!(joined.len(), 7);
    assert!(!std::ptr::dangling_mut::<u64>().is_null());

    // 8. Tuple-let slice-to-array hint + array .contains(&u8).
    let (mut buf, len): ([u8; 3], usize) = ([0; 3], 3);
    buf[0] = 2;
    assert!([1, 2, 4, 8].contains(&buf[0]));
    assert_eq!(len, 3);

    s.data + 5 + (joined.len() as i32)
}
"#,
        23,
    );
}

#[test]
fn test_phase19_frontend_opt_regressions() {
    run_rust_both(
        r#"
use core::marker::PhantomData;
use core::ops::{Index, Range};

// 1. Generic trait impl on unit `()` with associated const (sharded-slab Pack<()> pattern).
trait Config {
    const SHIFT: usize;
}
struct DefaultCfg;
impl Config for DefaultCfg {
    const SHIFT: usize = 4;
}
trait Pack<C: Config> {
    const LEN: usize;
    type Prev: Pack<C>;
    const BITS: usize = Self::LEN + <Self::Prev as Pack<C>>::BITS;
}
impl<C: Config> Pack<C> for () {
    const LEN: usize = 3;
    type Prev = ();
    const BITS: usize = 3 + C::SHIFT;
}
struct Gen<C>(PhantomData<C>);
impl<C: Config> Pack<C> for Gen<C> {
    const LEN: usize = 4;
    type Prev = ();
}

// 2. Overlapping generic trait method on `Range<usize>` using `Self::Immut` (bitvec BitSliceIndex pattern).
struct MyBits<T, O>(T, PhantomData<O>);
struct Lsb;
trait MyBitsIndex<'a, T, O> {
    type Immut;
    fn index(self, bits: &'a MyBits<T, O>) -> Self::Immut;
}
impl<'a, T, O> MyBitsIndex<'a, T, O> for Range<usize> {
    type Immut = &'a MyBits<T, O>;
    fn index(self, bits: Self::Immut) -> Self::Immut {
        let _ = self;
        bits
    }
}
impl<T, O> Index<Range<usize>> for MyBits<T, O> {
    type Output = Self;
    fn index(&self, idx: Range<usize>) -> &Self::Output {
        idx.index(self)
    }
}

// 3. Builtin primitive assoc method guard (`try_from` must not speculatively type-check arg as primitive).
fn take_repeat(opt: Option<&String>) -> u16 {
    u16::try_from(opt.map_or(0, String::len)).unwrap_or(0)
}

fn main() -> i32 {
    assert_eq!(<() as Pack<DefaultCfg>>::BITS, 7);
    assert_eq!(<Gen<DefaultCfg> as Pack<DefaultCfg>>::BITS, 11);

    let b: MyBits<i32, Lsb> = MyBits(19, PhantomData);
    let sub = &b[0..1];
    assert_eq!(sub.0, 19);

    let s = String::from("hello");
    assert_eq!(take_repeat(Some(&s)), 5);
    assert_eq!(take_repeat(None), 0);

    sub.0 + (<Gen<DefaultCfg> as Pack<DefaultCfg>>::BITS as i32) + (take_repeat(Some(&s)) as i32)
}
"#,
        35,
    );
}

#[test]
fn test_phase20_firecracker_vmm_regressions() {
    run_rust_both(
        r#"
use std::collections::{HashMap, VecDeque};
use std::ops::Mul;
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}, mpsc};

static DROP_COUNT: AtomicUsize = AtomicUsize::new(0);

trait Emit {
    fn emit(&self, out: &mut Vec<u8>);
}

struct Leaf {
    data: Vec<u8>,
}

impl Drop for Leaf {
    fn drop(&mut self) {
        DROP_COUNT.fetch_add(1, Ordering::SeqCst);
    }
}

impl Emit for Leaf {
    fn emit(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.data);
    }
}

struct Node<'a> {
    children: Vec<&'a dyn Emit>,
}

impl Emit for Node<'_> {
    fn emit(&self, out: &mut Vec<u8>) {
        for c in &self.children {
            c.emit(out);
        }
    }
}

struct NonDebug(i32);

#[derive(Copy, Clone)]
struct ScaleVec(f32, f32);

impl Mul<f32> for ScaleVec {
    type Output = ScaleVec;
    fn mul(self, rhs: f32) -> ScaleVec {
        ScaleVec(self.0 * rhs, self.1 * rhs)
    }
}

impl Mul<ScaleVec> for ScaleVec {
    type Output = ScaleVec;
    fn mul(self, rhs: ScaleVec) -> ScaleVec {
        ScaleVec(self.0 * rhs.0, self.1 * rhs.1)
    }
}

struct WrapStr(String);

impl TryFrom<&str> for WrapStr {
    type Error = ();
    fn try_from(s: &str) -> Result<Self, ()> {
        Ok(WrapStr(String::from(s)))
    }
}

fn deser_stub<T>() -> Result<T, ()> {
    Err(())
}

fn seccomp_partial_map(run_err: bool) -> Result<HashMap<String, Arc<Vec<u64>>>, ()> {
    if run_err {
        return Ok(HashMap::new());
    }
    let result: HashMap<String, _> = deser_stub()?;
    Ok(result
        .into_iter()
        .map(|(k, v)| (k.to_lowercase(), Arc::new(v)))
        .collect())
}

fn labeled_block_break(hay: &[u8]) -> Result<(&[u8], &[u8]), &'static str> {
    let (a, b) = 'outer: {
        for i in 0..hay.len() {
            if hay[i] == b':' {
                break 'outer Ok(hay.split_at(i));
            }
        }
        Err("missing")
    }?;
    Ok((a, b))
}

fn opt_map_result_expect(opt: Option<&String>) -> Option<usize> {
    fn parse_len(s: &String) -> Result<usize, &'static str> {
        Ok(s.len())
    }
    opt.map(parse_len).map(|x| x.expect("ok"))
}

fn accept_slice(s: &[u8]) -> usize {
    s.len()
}

fn take_owned_box(v: Vec<u8>) -> usize {
    v.len()
}

fn main() -> i32 {
    // 1. vec![&Temp, ...] temporary lifetime promotion across nested vec! blocks.
    let mut out = Vec::new();
    Node {
        children: vec![
            &Leaf { data: vec![1, 2] },
            &Node {
                children: vec![&Leaf { data: vec![3, 4] }],
            },
        ],
    }
    .emit(&mut out);
    assert_eq!(out, &[1, 2, 3, 4][..]);
    assert_eq!(DROP_COUNT.load(Ordering::SeqCst), 2);

    // 2. str::split_terminator and rsplit_terminator edge cases.
    let a: Vec<&str> = "".split_terminator('/').collect();
    assert_eq!(a.len(), 0);
    let b: Vec<&str> = "a/b/".split_terminator('/').collect();
    assert_eq!(b, &["a", "b"][..]);
    let c: Vec<&str> = "a//".split_terminator('/').collect();
    assert_eq!(c, &["a", ""][..]);
    let d: Vec<&str> = "a/b/".rsplit_terminator('/').collect();
    assert_eq!(d, &["b", "a"][..]);
    let e: Vec<&str> = "x::y::".split_terminator("::").collect();
    assert_eq!(e, &["x", "y"][..]);

    // 3. VecDeque::iter_mut().rev() (DoubleEndedIterator + ExactSizeIterator) and remove/swap.
    let mut dq = VecDeque::new();
    dq.push_back(10);
    dq.push_back(20);
    dq.push_back(30);
    let mut rev_sum = 0;
    for x in dq.iter_mut().rev() {
        *x += 1;
        rev_sum = rev_sum * 100 + *x;
    }
    assert_eq!(rev_sum, 312111);
    dq.swap(0, 2);
    assert_eq!(dq.remove(1), Some(21));
    assert_eq!(dq.pop_front(), Some(31));

    // 4. mpsc Sender/Receiver/SendError Debug without T: Debug bound.
    let (tx, rx) = mpsc::channel::<NonDebug>();
    let _ = format!("{:?} {:?}", tx, rx);
    drop(rx);
    let err = tx.send(NonDebug(7)).unwrap_err();
    let _ = format!("{:?}", err);

    // 5. Option::get_or_insert_default + Option::map(fn_returning_result).map(|x| x.expect(...)).
    let mut slot: Option<Vec<u8>> = None;
    slot.get_or_insert_default().push(9);
    assert_eq!(slot.unwrap(), &[9][..]);
    let key = String::from("abcd");
    assert_eq!(opt_map_result_expect(Some(&key)), Some(4));

    // 6. Partial HashMap<String, _> + labeled block break + &vec![0; n] expecting &[u8].
    assert!(seccomp_partial_map(true).unwrap().is_empty());
    let (pre, post) = labeled_block_break(b"ab:cd").unwrap();
    assert_eq!(pre, b"ab");
    assert_eq!(post, b":cd");
    assert_eq!(accept_slice(&vec![0; 5]), 5);

    // 7. Non-Copy Box deref in if-let, reference cast hint, Vec::new + extend_from_slice assert_eq,
    //    and overloaded Mul<f32> float hint.
    let req = if true { Some(Box::new(vec![1u8, 2, 3])) } else { None };
    if let Some(req) = req {
        assert_eq!(take_owned_box(*req), 3);
    }
    assert_eq!((&"hi".try_into().unwrap() as &WrapStr).0.as_str(), "hi");
    let expected_bytes = [0x01, 0x02, 0x03];
    let mut buf = Vec::new();
    buf.extend_from_slice(&vec![1u8, 2, 3]);
    assert_eq!(&buf[..], &expected_bytes[..]);

    let sv = ScaleVec(2.0, -3.0);
    let bias = if sv.0 >= 0.0 { 1.0 } else { -1.0 };
    let scaled = sv * bias;
    assert_eq!(scaled.0 as i32, 2);

    // 8. core::arch::x86_64 pure-Rust SIMD semantics + const-generic/legacy-arg parity.
    unsafe {
        use core::arch::x86_64::*;
        let v = _mm_set_epi32(40, 30, 20, 10);
        assert_eq!(_mm_extract_epi32::<1>(v), 20);
        assert_eq!(_mm_extract_epi32(v, 2), 30);
        let sh = _mm_shuffle_epi32::<0b00_01_10_11>(v);
        assert_eq!(_mm_extract_epi32::<0>(sh), 40);
        let cl = _mm_clmulepi64_si128(_mm_set_epi64x(0, 0b1011), _mm_set_epi64x(0, 0b11), 0x00);
        assert_eq!(_mm_extract_epi64(cl, 0), 0b11101);
        let f = _mm_setr_ps(1.0, 2.0, 3.0, 4.0);
        let fs = _mm_shuffle_ps(f, f, 0b00_01_10_11);
        assert_eq!(_mm_cvtss_f32(fs) as i32, 4);
    }

    42
}
"#,
        42,
    );
}

#[test]
fn test_phase21_cloud_hypervisor_vmm_regressions() {
    run_rust_both(
        r#"
use std::collections::HashSet;
use std::io::{self, Write};
use std::marker::PhantomData;
use std::num::IntErrorKind;
use std::sync::atomic::{AtomicUsize, Ordering};

static BOX_DROPS: AtomicUsize = AtomicUsize::new(0);

struct Tracked {
    tag: u32,
    payload: Vec<u8>,
}

impl Drop for Tracked {
    fn drop(&mut self) {
        BOX_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

struct Holder {
    elem: Box<Tracked>,
}

fn transform_tracked(mut t: Tracked) -> Tracked {
    t.tag += 10;
    t.payload.push(99);
    t
}

fn rewrite_holder(mut h: Holder) -> Holder {
    *h.elem = transform_tracked(*h.elem);
    h
}

trait ZstProbe {
    fn probe_val(&self) -> u32;
}

struct ZstImpl;

impl ZstProbe for ZstImpl {
    fn probe_val(&self) -> u32 {
        77
    }
}

fn call_opt_dyn(p: Option<&dyn ZstProbe>) -> u32 {
    match p {
        Some(obj) => obj.probe_val(),
        None => 0,
    }
}

trait ReadBytes {
    fn read_bytes(&mut self) -> usize;
}

impl ReadBytes for &[u8] {
    fn read_bytes(&mut self) -> usize {
        self.len()
    }
}

struct MemSink;

impl MemSink {
    fn read_from<F>(&self, src: &mut F) -> usize
    where
        F: ReadBytes,
    {
        src.read_bytes()
    }
}

trait GetFeat<T> {
    fn get_feat(&self) -> Option<T>;
}

struct FeatA(u32);
struct FeatB(u32);
struct CpuInfo;

impl GetFeat<FeatA> for CpuInfo {
    fn get_feat(&self) -> Option<FeatA> {
        Some(FeatA(11))
    }
}

impl GetFeat<FeatB> for CpuInfo {
    fn get_feat(&self) -> Option<FeatB> {
        Some(FeatB(22))
    }
}

impl<A, B> GetFeat<(A, B)> for CpuInfo
where
    CpuInfo: GetFeat<A> + GetFeat<B>,
{
    fn get_feat(&self) -> Option<(A, B)> {
        match (self.get_feat(), self.get_feat()) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        }
    }
}

struct SeqWrap<A, T> {
    inner: A,
    _m: PhantomData<T>,
}

impl<A, T> SeqWrap<A, T> {
    fn new(inner: A) -> Self {
        Self {
            inner,
            _m: PhantomData,
        }
    }
}

impl<A: Iterator<Item = u32>, T: From<u32>> Iterator for SeqWrap<A, T> {
    type Item = Result<T, ()>;
    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next().map(|v| Ok(T::from(v)))
    }
}

struct WrapU32(u32);

impl From<u32> for WrapU32 {
    fn from(v: u32) -> Self {
        WrapU32(v)
    }
}

impl WrapU32 {
    fn into_inner(self) -> u32 {
        self.0
    }
}

fn collect_ok_u32<I: Iterator<Item = Result<u32, ()>>>(it: I) -> u32 {
    let mut sum = 0u32;
    for item in it {
        sum += item.unwrap();
    }
    sum
}

struct BitmapSum<I> {
    it: I,
}

impl<I: Iterator<Item = u64>> BitmapSum<I> {
    fn new<In: IntoIterator<IntoIter = I>>(src: In) -> Self {
        Self {
            it: src.into_iter(),
        }
    }

    fn total(self) -> u64 {
        let mut s = 0u64;
        for v in self.it {
            s += v;
        }
        s
    }
}

struct RangeAcc {
    total: u64,
}

impl RangeAcc {
    fn from_bitmap(bitmap: impl IntoIterator<Item = u64>, base: u64) -> Self {
        let mut total = base;
        for v in bitmap {
            total += v;
        }
        Self { total }
    }

    fn extend_bitmap(&mut self, bitmap: impl IntoIterator<Item = u64>, base: u64) {
        self.total += base;
        for v in bitmap {
            self.total += v;
        }
    }
}

struct VecEntry {
    addr: u64,
}

struct BoxTuple(Box<[u64]>);

fn write_msg(w: &mut dyn Write) -> io::Result<()> {
    w.write_all(b"ch-vmm")
}

fn main() -> i32 {
    // 1. Box<T> deref-move + shallow-init re-initialization (*b = f(*b), *h.elem = f(*h.elem)).
    {
        let mut b = Box::new(Tracked {
            tag: 1,
            payload: vec![1u8, 2],
        });
        *b = transform_tracked(*b);
        assert_eq!(b.tag, 11);
        assert_eq!(b.payload.len(), 3);

        let h = Holder {
            elem: Box::new(Tracked {
                tag: 5,
                payload: vec![7u8],
            }),
        };
        let h2 = rewrite_holder(h);
        assert_eq!(h2.elem.tag, 15);
        assert_eq!(h2.elem.payload.len(), 2);
    }
    assert_eq!(BOX_DROPS.load(Ordering::SeqCst), 2);

    // 2. ZST references are non-null so null-pointer niche Option<&dyn Trait> preserves Some.
    let z = ZstImpl;
    assert_ne!(&z as *const ZstImpl as usize, 0);
    assert_eq!(call_opt_dyn(Some(&z)), 77);
    assert_eq!(call_opt_dyn(None), 0);

    // 3. ParseIntError::kind() variants.
    assert_eq!("".parse::<u32>().unwrap_err().kind(), &IntErrorKind::Empty);
    assert_eq!(
        "12x".parse::<u32>().unwrap_err().kind(),
        &IntErrorKind::InvalidDigit
    );
    assert_eq!(
        "999".parse::<u8>().unwrap_err().kind(),
        &IntErrorKind::PosOverflow
    );
    assert_eq!(
        "-999".parse::<i8>().unwrap_err().kind(),
        &IntErrorKind::NegOverflow
    );

    // 5. HashSet set-algebra iterators.
    let mut s1 = HashSet::new();
    s1.insert(1u32);
    s1.insert(2u32);
    s1.insert(3u32);
    let mut s2 = HashSet::new();
    s2.insert(2u32);
    s2.insert(3u32);
    s2.insert(4u32);
    assert_eq!(s1.difference(&s2).copied().sum::<u32>(), 1);
    assert_eq!(s1.intersection(&s2).copied().sum::<u32>(), 5);
    assert_eq!(s1.union(&s2).copied().sum::<u32>(), 10);
    assert_eq!(s1.symmetric_difference(&s2).copied().sum::<u32>(), 5);

    // 6. Wrapper-return GetFeature<(A, B)> dispatch and nested match tuple scrutinee inference.
    let cpu = CpuInfo;
    let combined = match cpu.get_feat() {
        Some((FeatA(a), FeatB(b))) => a + b,
        None => 0,
    };
    assert_eq!(combined, 33);

    // 7. Type-inference regressions across CH workspace & tests.
    let sink = MemSink;
    assert_eq!(sink.read_from(&mut vec![0; 12].as_slice()), 12);

    let mapped_sum = collect_ok_u32(
        SeqWrap::new([3u32, 4, 5].into_iter())
            .map(|res: Result<WrapU32, ()>| res.map(WrapU32::into_inner)),
    );
    assert_eq!(mapped_sum, 12);

    let bt = BoxTuple([10, 20].into());
    assert_eq!(bt.0.len(), 2);
    assert_eq!(bt.0[0] + bt.0[1], 30);

    let addrs = vec![0x1000, 0x2000];
    let mut addr_sum = 0u64;
    for a in addrs {
        let e = VecEntry { addr: a };
        addr_sum += e.addr;
    }
    assert_eq!(addr_sum, 0x3000);

    let mut wbuf = Vec::new();
    write_msg(&mut wbuf).unwrap();
    assert_eq!(&wbuf[..], b"ch-vmm");

    let bm = BitmapSum::<_>::new([0b10, 0b100, 1]);
    assert_eq!(bm.total(), 7);

    let raw_in = [3, 4];
    let mut acc = RangeAcc::from_bitmap(raw_in, 10);
    assert_eq!(acc.total, 17);
    let slots = [(100, [5u64]), (200, [6])];
    for (base, bits) in slots {
        acc.extend_bitmap(bits, base);
    }
    assert_eq!(acc.total, 328);

    // 8. Extended core::arch::x86_64 SIMD and CRC32C intrinsics.
    unsafe {
        use core::arch::x86_64::*;
        let a = _mm_set_epi16(0, 0, 0, 0, 0, 0, 3, 2);
        let b = _mm_set_epi16(0, 0, 0, 0, 0, 0, 5, 4);
        let mad = _mm_madd_epi16(a, b);
        assert_eq!(_mm_extract_epi32::<0>(mad), 23);
        let sad = _mm_sad_epu8(_mm_set1_epi8(10), _mm_set1_epi8(4));
        assert_eq!(_mm_extract_epi64(sad, 0), 48);
        assert_eq!(_mm_extract_epi64(sad, 1), 48);
        let up = _mm_unpackhi_epi64(_mm_set_epi64x(11, 1), _mm_set_epi64x(22, 2));
        assert_eq!(_mm_extract_epi64(up, 0), 11);
        assert_eq!(_mm_extract_epi64(up, 1), 22);
        let c1 = _mm_crc32_u8(0, 0x31);
        let c2 = _mm_crc32_u64(0, 0x0102_0304_0506_0708);
        assert!(c1 != 0 && c2 != 0);
    }

    42
}
"#,
        42,
    );
}

#[test]
fn test_phase22_linux_openvmm_openhcl_regressions() {
    run_rust_both(
        r#"
use std::any::Any;
use std::future::Future;
use std::marker::PhantomData;
use std::mem::MaybeUninit;
use std::pin::Pin;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::{Context, Poll};

// 1. Associated-type return trait-bound propagation (serde_json Compound::end).
trait SerSeq {
    type Ok;
    type Error;
    fn elem(&mut self, v: i32) -> Result<(), Self::Error>;
    fn end(self) -> Result<Self::Ok, Self::Error>;
}
trait SerMap {
    type Ok;
    type Error;
    fn entry(&mut self, k: &str, v: i32) -> Result<(), Self::Error>;
    fn end(self) -> Result<Self::Ok, Self::Error>;
}
trait SerTupleVar {
    type Ok;
    type Error;
    fn field(&mut self, v: i32) -> Result<(), Self::Error>;
    fn end(self) -> Result<Self::Ok, Self::Error>;
}
macro_rules! tri {
    ($e:expr) => {
        match $e {
            Ok(val) => val,
            Err(err) => return Err(err),
        }
    };
}
trait MiniSer: Sized {
    type Ok;
    type Error;
    type Seq: SerSeq<Ok = Self::Ok, Error = Self::Error>;
    type Map: SerMap<Ok = Self::Ok, Error = Self::Error>;
    type Tv: SerTupleVar<Ok = Self::Ok, Error = Self::Error>;
    fn ser_seq(self) -> Result<Self::Seq, Self::Error>;
    fn ser_map(self) -> Result<Self::Map, Self::Error>;
    fn ser_tv(self) -> Result<Self::Tv, Self::Error>;
    fn collect_seq(self, xs: &[i32]) -> Result<Self::Ok, Self::Error> {
        let mut serializer = tri!(self.ser_seq());
        for &x in xs {
            tri!(serializer.elem(x));
        }
        serializer.end()
    }
}
struct JsonSink<'a>(&'a mut String);
struct JsonCompound<'a> {
    out: &'a mut String,
    first: bool,
}
impl<'a> SerMap for JsonCompound<'a> {
    type Ok = ();
    type Error = ();
    fn entry(&mut self, k: &str, v: i32) -> Result<(), ()> {
        if !self.first {
            self.out.push(',');
        }
        self.first = false;
        self.out.push_str(k);
        self.out.push(':');
        self.out.push_str(&v.to_string());
        Ok(())
    }
    fn end(self) -> Result<(), ()> {
        self.out.push('}');
        Ok(())
    }
}
impl<'a> SerSeq for JsonCompound<'a> {
    type Ok = ();
    type Error = ();
    fn elem(&mut self, v: i32) -> Result<(), ()> {
        if !self.first {
            self.out.push(',');
        }
        self.first = false;
        self.out.push_str(&v.to_string());
        Ok(())
    }
    fn end(self) -> Result<(), ()> {
        self.out.push(']');
        Ok(())
    }
}
impl<'a> SerTupleVar for JsonCompound<'a> {
    type Ok = ();
    type Error = ();
    fn field(&mut self, v: i32) -> Result<(), ()> {
        SerSeq::elem(self, v)
    }
    fn end(self) -> Result<(), ()> {
        self.out.push_str("]}");
        Ok(())
    }
}
impl<'a> MiniSer for JsonSink<'a> {
    type Ok = ();
    type Error = ();
    type Seq = JsonCompound<'a>;
    type Map = JsonCompound<'a>;
    type Tv = JsonCompound<'a>;
    fn ser_seq(self) -> Result<JsonCompound<'a>, ()> {
        self.0.push('[');
        Ok(JsonCompound { out: self.0, first: true })
    }
    fn ser_map(self) -> Result<JsonCompound<'a>, ()> {
        self.0.push('{');
        Ok(JsonCompound { out: self.0, first: true })
    }
    fn ser_tv(self) -> Result<JsonCompound<'a>, ()> {
        self.0.push_str("{\"V\":[");
        Ok(JsonCompound { out: self.0, first: true })
    }
}
fn run_ser_seq<S: MiniSer>(xs: &[i32], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(xs)
}
fn run_ser_map<S: MiniSer>(s: S) -> Result<S::Ok, S::Error> {
    let mut m = s.ser_map()?;
    m.entry("k", 7)?;
    m.end()
}
fn run_ser_tv<S: MiniSer>(s: S) -> Result<S::Ok, S::Error> {
    let mut tv = match MiniSer::ser_tv(s) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    tv.field(9)?;
    tv.end()
}

// 2. Default trait method subst shadowing (ArrayField<ByteField> + VecField<ByteField>)
//    and match-arm unbound `.cast()` deferral (mesh_protobuf / mesh_channel_core).
struct InplaceOpt<'a, T>(&'a mut MaybeUninit<T>, bool);
impl<'a, T> InplaceOpt<'a, T> {
    unsafe fn new_init_unchecked(slot: &'a mut MaybeUninit<T>) -> Self {
        Self(slot, true)
    }
    fn uninit(slot: &'a mut MaybeUninit<T>) -> Self {
        Self(slot, false)
    }
    fn set(&mut self, v: T) {
        self.0.write(v);
        self.1 = true;
    }
    fn get_or_insert(&mut self, v: T) -> &mut T {
        if !self.1 {
            self.0.write(v);
            self.1 = true;
        }
        unsafe { self.0.assume_init_mut() }
    }
    fn take(&mut self) -> Option<T> {
        if self.1 {
            self.1 = false;
            Some(unsafe { self.0.assume_init_read() })
        } else {
            None
        }
    }
}
macro_rules! inplace_some {
    ($v:ident) => {
        let mut $v = core::mem::MaybeUninit::new($v);
        let mut $v = unsafe { InplaceOpt::new_init_unchecked(&mut $v) };
    };
}
trait FieldDec<T, R>: Sized {
    fn read_field(item: &mut InplaceOpt<'_, T>, r: R) -> Result<(), ()>;
    fn read_field_in_seq(item: &mut InplaceOpt<'_, T>, r: R) -> Result<(), ()> {
        Self::read_field(item, r)
    }
}
struct ByteEnc;
impl<R> FieldDec<u8, R> for ByteEnc {
    fn read_field(item: &mut InplaceOpt<'_, u8>, _r: R) -> Result<(), ()> {
        item.set(5);
        Ok(())
    }
}
struct VecEnc<E>(E);
impl<T, R, E: FieldDec<T, R>> FieldDec<Vec<T>, R> for VecEnc<E> {
    fn read_field(item: &mut InplaceOpt<'_, Vec<T>>, r: R) -> Result<(), ()> {
        let vec = item.get_or_insert(Vec::new());
        let mut slot = MaybeUninit::uninit();
        let mut v = InplaceOpt(&mut slot, false);
        E::read_field_in_seq(&mut v, r)?;
        vec.push(v.take().unwrap());
        Ok(())
    }
}
struct ArrEnc<E>(E);
impl<T, R, E: FieldDec<T, R>, const N: usize> FieldDec<[T; N], R> for ArrEnc<E> {
    fn read_field(item: &mut InplaceOpt<'_, [T; N]>, r: R) -> Result<(), ()> {
        let vec = Vec::with_capacity(N);
        inplace_some!(vec);
        VecEnc::<E>::read_field_in_seq(&mut vec, r)?;
        let v = vec.take().unwrap();
        if v.len() == N {
            item.set(v.try_into().ok().unwrap());
        }
        Ok(())
    }
}
trait DefEnc {
    type Enc;
}
impl DefEnc for u8 {
    type Enc = ByteEnc;
}
impl<T: DefEnc, const N: usize> DefEnc for [T; N] {
    type Enc = ArrEnc<T::Enc>;
}
enum Payload<T> {
    Msg(T),
    Other,
}
fn decode_inplace<T: Default + Copy + DefEnc>(flag: bool) -> Result<T, ()>
where
    T::Enc: FieldDec<T, ()>,
{
    let mut storage: MaybeUninit<Payload<T>> = MaybeUninit::uninit();
    let mut item: Option<Payload<T>> = if flag {
        Some(Payload::Msg(T::default()))
    } else {
        None
    };
    let mut v = match item.as_mut() {
        Some(Payload::Msg(f0)) => {
            let p = f0 as *mut T;
            unsafe { InplaceOpt::new_init_unchecked(&mut *p.cast::<MaybeUninit<T>>()) }
        }
        _ => {
            let p = storage.as_mut_ptr().cast::<u8>();
            InplaceOpt::uninit(unsafe { &mut *p.cast() })
        }
    };
    <T::Enc as FieldDec<_, _>>::read_field_in_seq(&mut v, ())?;
    Ok(v.take().unwrap())
}

// 3. Const + runtime strict_sub_signed / strict_add_signed / strict_sub_unsigned.
const NOMINAL: u32 = 30000;
const LIMIT: i32 = 5000;
const LIMIT_LO: u32 = NOMINAL.strict_sub_signed(LIMIT);
const LIMIT_HI: u32 = NOMINAL.strict_add_signed(LIMIT);
const SUB_NEG: u32 = NOMINAL.strict_sub_signed(-5000);
const SIGNED_SUB_U: i32 = 10i32.strict_sub_unsigned(25u32);
const SIGNED_ADD_U: i32 = (-10i32).strict_add_unsigned(25u32);

// 4. Poll::Ready(Ok(v)) with v: ! combined across match arms (async-task).
struct NeverFut;
impl Future for NeverFut {
    type Output = !;
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<!> {
        Poll::Pending
    }
}
fn poll_catch<F: Future>(
    f: Pin<&mut F>,
    cx: &mut Context<'_>,
    propagate: bool,
) -> Poll<Result<F::Output, Box<dyn Any + Send>>> {
    let poll = if propagate {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            <F as Future>::poll(f, cx)
        })) {
            Ok(Poll::Ready(v)) => Poll::Ready(Ok(v)),
            Ok(Poll::Pending) => Poll::Pending,
            Err(e) => Poll::Ready(Err(e)),
        }
    } else {
        <F as Future>::poll(f, cx).map(Ok)
    };
    poll
}

// 5. Loop with `break None` + concrete `break Some(cancelled)` + `cancelled.into()`,
//    alongside generic `ArgReg<Num>` with explicit `From<*mut T>` + identity `.into()`.
#[derive(Debug, PartialEq)]
struct Cancelled(u32);
#[derive(Debug, PartialEq)]
enum WorkerErr {
    Cancelled(Cancelled),
}
impl From<Cancelled> for WorkerErr {
    fn from(c: Cancelled) -> Self {
        WorkerErr::Cancelled(c)
    }
}
fn run_cancel_loop(stop: bool) -> Result<bool, WorkerErr> {
    let cancelled = loop {
        if stop {
            break Some(Cancelled(9));
        }
        break None;
    };
    if let Some(cancelled) = cancelled {
        return Err(cancelled.into());
    }
    Ok(true)
}
struct Reg0;
struct Reg1;
struct ArgReg<Num>(usize, PhantomData<Num>);
impl<Num, T> From<*mut T> for ArgReg<Num> {
    fn from(p: *mut T) -> Self {
        ArgReg(p as usize, PhantomData)
    }
}
fn slice_mut_regs<N0, N1>(buf: &mut [u8]) -> (ArgReg<N0>, ArgReg<N1>) {
    (ArgReg(buf.as_mut_ptr() as usize, PhantomData), ArgReg(buf.len(), PhantomData))
}
fn take_regs(a0: ArgReg<Reg0>, a1: ArgReg<Reg1>) -> usize {
    a0.0 ^ a1.0
}

// 6. StructLit with `result: Ok(())` + subsequent `v.result?`, and nested-ref deref inference.
struct WrapVisitor<S, E> {
    ser: S,
    result: Result<(), E>,
}
fn test_struct_field_try(ok: bool) -> Result<u32, &'static str> {
    let mut v = WrapVisitor {
        ser: 40u32,
        result: Ok(()),
    };
    if !ok {
        v.result = Err("boom");
    }
    v.result?;
    Ok(v.ser + 2)
}
struct RawSer<W, F>(W, F);
enum RawCompound<'a, W, F> {
    Raw { ser: &'a mut RawSer<W, F> },
}
struct RawEmitter<'a, W, F>(&'a mut RawSer<W, F>);
impl<'a, W, F> RawEmitter<'a, W, F> {
    fn tag(self) -> u32 {
        7
    }
}
impl<'a, W, F> RawCompound<'a, W, F> {
    fn emit(&mut self) -> u32 {
        match self {
            RawCompound::Raw { ser } => RawEmitter(ser).tag(),
        }
    }
}

fn main() -> i32 {
    // UpperHex alternate prefix is lowercase `0x` with uppercase hex digits.
    assert_eq!(format!("{:#X}", 0xdead_beefu32), "0xDEADBEEF");
    assert_eq!(format!("{:#X}", 0x12ab_cdef_0001_0002u128), "0x12ABCDEF00010002");

    let mut j1 = String::new();
    run_ser_seq(&[1, 2, 3], JsonSink(&mut j1)).unwrap();
    assert_eq!(j1, "[1,2,3]");
    let mut j2 = String::new();
    run_ser_map(JsonSink(&mut j2)).unwrap();
    assert_eq!(j2, "{k:7}");
    let mut j3 = String::new();
    run_ser_tv(JsonSink(&mut j3)).unwrap();
    assert_eq!(j3, "{\"V\":[9]}");

    assert_eq!(decode_inplace::<[u8; 1]>(true).unwrap(), [5]);
    assert_eq!(decode_inplace::<[u8; 1]>(false).unwrap(), [5]);
    let mut vslot: MaybeUninit<[Vec<u8>; 1]> = MaybeUninit::uninit();
    let mut vopt = InplaceOpt(&mut vslot, false);
    <ArrEnc<VecEnc<ByteEnc>> as FieldDec<[Vec<u8>; 1], ()>>::read_field(&mut vopt, ()).unwrap();
    assert_eq!(vopt.take().unwrap()[0], vec![5u8]);

    assert_eq!(LIMIT_LO, 25000);
    assert_eq!(LIMIT_HI, 35000);
    assert_eq!(SUB_NEG, 35000);
    assert_eq!(SIGNED_SUB_U, -15);
    assert_eq!(SIGNED_ADD_U, 15);
    assert_eq!(NOMINAL.strict_add_signed(-1200).clamp(LIMIT_LO, LIMIT_HI), 28800);
    assert_eq!(0u32.checked_sub_signed(i32::MIN), Some(0x8000_0000));
    assert_eq!(0x8000_0000u32.checked_sub_signed(i32::MIN), None);

    let waker = std::task::Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut nf = NeverFut;
    assert!(matches!(poll_catch(unsafe { Pin::new_unchecked(&mut nf) }, &mut cx, true), Poll::Pending));
    assert!(matches!(poll_catch(unsafe { Pin::new_unchecked(&mut nf) }, &mut cx, false), Poll::Pending));

    assert_eq!(run_cancel_loop(false), Ok(true));
    assert_eq!(run_cancel_loop(true), Err(WorkerErr::Cancelled(Cancelled(9))));
    let mut buf = [1u8, 2, 3, 4];
    let (r0, r1) = slice_mut_regs(&mut buf);
    assert_ne!(take_regs(r0.into(), r1.into()), 0);

    assert_eq!(test_struct_field_try(true), Ok(42));
    assert_eq!(test_struct_field_try(false), Err("boom"));

    let mut rs = RawSer(1u32, 2u64);
    let mut rc = RawCompound::Raw { ser: &mut rs };
    assert_eq!(rc.emit(), 7);

    let atoms: Vec<AtomicU8> = std::iter::repeat_n(0, 4).map(AtomicU8::new).collect();
    assert_eq!(atoms.len(), 4);
    assert_eq!(atoms[0].load(Ordering::Relaxed), 0);

    42
}
"#,
        42,
    );
}

#[test]
fn test_phase23_windows_openvmm_regressions() {
    run_rust_both(
        r#"
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

// 1. Macro `:ty` opacity inside const / cast / generic positions.
macro_rules! make_typed_val {
    ($t:ty, $v:expr) => {{
        let x: $t = ($v) as $t;
        x
    }};
}

// 2. Rvalue static promotion through `Field` on `ConstBytes` (`(Port::ADDR.0)..=(Port::DATA.0)`).
#[derive(Copy, Clone)]
struct Port(u16);
impl Port {
    const ADDR: Port = Port(0x70);
    const DATA: Port = Port(0x71);
}
#[inline(never)]
fn get_static_port_regions() -> &'static [(&'static str, RangeInclusive<u16>)] {
    &[("io", (Port::ADDR.0)..=(Port::DATA.0))]
}
#[inline(never)]
fn clobber_stack(seed: u64) -> u64 {
    let mut buf = [seed; 64];
    for i in 0..64 {
        buf[i] = buf[i].wrapping_mul(6364136223846793005).wrapping_add(i as u64);
    }
    buf[63]
}

// 3. Tuple-struct `FieldName::Index` (`.0`) move capture inside non-`move` closure (no double-free).
static CLOCK_DROPS: AtomicUsize = AtomicUsize::new(0);
trait LocalClock {
    fn tick(&self) -> u64;
}
struct TrackedClock(u64);
impl LocalClock for TrackedClock {
    fn tick(&self) -> u64 {
        self.0
    }
}
impl Drop for TrackedClock {
    fn drop(&mut self) {
        CLOCK_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}
struct ResolvedClock(Box<dyn LocalClock>);
struct DeviceWithClock {
    clock: Box<dyn LocalClock>,
}
fn add_device<F: FnOnce() -> DeviceWithClock>(f: F) -> DeviceWithClock {
    f()
}

// 4. Unsized `dyn Trait` filtering in `Vec::new()` constructor inference + deferred-vec recheck.
trait BusDevice {
    fn id(&self) -> u32;
}
struct BusDevImpl(u32);
impl BusDevice for BusDevImpl {
    fn id(&self) -> u32 {
        self.0
    }
}
fn collect_bus_devs() -> Vec<Arc<BusDevImpl>> {
    let mut devs = Vec::new();
    let probe = devs.len();
    assert_eq!(probe, 0);
    devs.push(Arc::new(BusDevImpl(11)));
    devs.push(Arc::new(BusDevImpl(31)));
    devs
}

// 5. Local-exported extern fn resolving directly to locally defined `#[no_mangle] extern "C" fn`.
#[no_mangle]
pub extern "C" fn __phase23_local_export_anchor(x: u32) -> u32 {
    x + 5
}
extern "C" {
    #[link_name = "__phase23_local_export_anchor"]
    fn call_local_anchor(x: u32) -> u32;
}

// 6. Reused closure calling a monomorphized function inside a rechecked deferred-empty-vec block.
fn mono_add<T: Copy + core::ops::Add<Output = T>>(a: T, b: T) -> T {
    a + b
}
fn run_rechecked_closure_mono(flag: bool) -> i32 {
    let mut items = Vec::new();
    let _before = items.len();
    let bias: i32 = 10;
    if flag {
        let f = move |x: i32| mono_add(x, bias);
        items.push(Box::new(f) as Box<dyn Fn(i32) -> i32>);
    }
    (items[0])(32)
}

// 7. Custom DST struct `size_of_val`, `align_of_val`, `size_of_val_raw`, `align_of_val_raw`
//    (used by OpenVMM `HeaderVec` / Windows ALPC `RecvMessageBuffer::total_byte_capacity`).
#[repr(C)]
struct HeaderSlice<H, T: ?Sized> {
    head: H,
    tail: T,
}
#[repr(C)]
struct PortHdr {
    words: [u64; 5],
}
#[repr(C)]
struct SmallHead {
    tag: u8,
}
#[repr(C)]
struct DynWrap<T: ?Sized> {
    tag: u8,
    inner: T,
}
trait DummyDyn {
    fn v(&self) -> u64;
}
impl DummyDyn for u64 {
    fn v(&self) -> u64 { *self }
}
impl DummyDyn for u8 {
    fn v(&self) -> u64 { *self as u64 }
}

fn main() -> i32 {
    assert_eq!(make_typed_val!(u16, 0x1234), 0x1234u16);

    let regions = get_static_port_regions();
    assert_ne!(clobber_stack(0xdead_beef), 0);
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].0, "io");
    assert_eq!(*regions[0].1.start(), 0x70);
    assert_eq!(*regions[0].1.end(), 0x71);

    CLOCK_DROPS.store(0, Ordering::SeqCst);
    {
        let dev = {
            let resolved = ResolvedClock(Box::new(TrackedClock(99)));
            add_device(|| DeviceWithClock { clock: resolved.0 })
        };
        assert_eq!(CLOCK_DROPS.load(Ordering::SeqCst), 0);
        assert_eq!(dev.clock.tick(), 99);
    }
    assert_eq!(CLOCK_DROPS.load(Ordering::SeqCst), 1);

    let devs = collect_bus_devs();
    assert_eq!(devs.len(), 2);
    assert_eq!(devs[0].id() + devs[1].id(), 42);

    let mut chunks = [[1u8, 2, 3, 4], [5, 6, 7, 8]];
    assert_eq!(chunks.as_flattened(), &[1u8, 2, 3, 4, 5, 6, 7, 8]);
    chunks.as_flattened_mut()[7] = 9;
    assert_eq!(chunks[1][3], 9);

    assert_eq!(unsafe { call_local_anchor(37) }, 42);
    assert_eq!(run_rechecked_closure_mono(true), 42);

    let hs_fixed = HeaderSlice { head: PortHdr { words: [0; 5] }, tail: [0u8; 5] };
    let hs_dst: &HeaderSlice<PortHdr, [u8]> = &hs_fixed;
    assert_eq!(core::mem::size_of_val(hs_dst), 48);
    assert_eq!(core::mem::align_of_val(hs_dst), 8);
    assert_eq!(unsafe { core::mem::size_of_val_raw(hs_dst as *const _) }, 48);
    assert_eq!(unsafe { core::mem::align_of_val_raw(hs_dst as *const _) }, 8);

    let hs_raw = core::ptr::slice_from_raw_parts(&hs_fixed.head as *const PortHdr, 4096)
        as *const HeaderSlice<PortHdr, [u8]>;
    assert_eq!(unsafe { core::mem::size_of_val_raw(hs_raw) }, 40 + 4096);

    let sh_fixed = HeaderSlice { head: SmallHead { tag: 1 }, tail: [10u32, 20, 30] };
    let sh_dst: &HeaderSlice<SmallHead, [u32]> = &sh_fixed;
    assert_eq!(core::mem::size_of_val(sh_dst), 16);
    assert_eq!(core::mem::align_of_val(sh_dst), 4);

    let dw_u64 = DynWrap { tag: 1, inner: 77u64 };
    let dw_dyn_u64: &DynWrap<dyn DummyDyn> = &dw_u64;
    assert_eq!(core::mem::size_of_val(dw_dyn_u64), 16);
    assert_eq!(core::mem::align_of_val(dw_dyn_u64), 8);

    let dw_u8 = DynWrap { tag: 1, inner: 9u8 };
    let dw_dyn_u8: &DynWrap<dyn DummyDyn> = &dw_u8;
    assert_eq!(core::mem::size_of_val(dw_dyn_u8), 2);
    assert_eq!(core::mem::align_of_val(dw_dyn_u8), 1);

    // 8. ZST `[(); usize::MAX]` promotion / const-eval must not loop `usize::MAX` times.
    let huge_zst: &[()] = &[(); usize::MAX];
    assert_eq!(huge_zst.len(), usize::MAX);

    42
}
"#,
        42,
    );
}

#[test]
fn test_phase24_self_compile_inference_regressions() {
    run_rust_both(
        r#"
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

trait CastInto<T> {
    fn cast(self) -> T;
}
trait CastFrom<T> {
    fn cast_from(v: T) -> Self;
}
trait NumSuper: Copy + CastInto<usize> + CastInto<u16> + CastFrom<i64> + CastFrom<i8> {}

impl CastInto<usize> for u32 {
    fn cast(self) -> usize { self as usize }
}
impl CastInto<u16> for u32 {
    fn cast(self) -> u16 { self as u16 }
}
impl CastFrom<i64> for u32 {
    fn cast_from(v: i64) -> Self { (v + 100) as u32 }
}
impl CastFrom<i8> for u32 {
    fn cast_from(v: i8) -> Self { (v + 10) as u32 }
}
impl NumSuper for u32 {}

fn multi_supertrait_cast<N: NumSuper>(x: N) -> (usize, u16, N) {
    let a: usize = x.cast();
    let b: u16 = x.cast();
    let c: N = N::cast_from(2i8);
    (a, b, c)
}

#[derive(Clone, Copy)]
struct Stage(i32);
impl From<i32> for Stage {
    fn from(v: i32) -> Self { Stage(v) }
}
trait IntoVal {
    fn val(self) -> i32;
}
impl IntoVal for Stage {
    fn val(self) -> i32 { self.0 }
}
impl IntoVal for i32 {
    fn val(self) -> i32 { self }
}
fn inner_impl_tr(v: impl IntoVal) -> i32 { v.val() }
fn outer_impl_tr(stage: impl Into<Stage>) -> i32 {
    let stage = stage.into();
    inner_impl_tr(stage)
}

#[derive(Clone, Copy)]
struct DummyRange(i32, i32);
fn quotient(_a: DummyRange, _b: DummyRange, _f: bool) -> DummyRange {
    DummyRange(0, 0)
}
fn local_closure_shadows_fn(x: i32, y: i32) -> i32 {
    let quotient = |q: i32, by: i32| q / by;
    let r = DummyRange(1, 2);
    let _ = quotient(x, y);
    let _ = r.0;
    quotient(x, y)
}

mod hidden_push {
    pub trait ByteSink {
        fn push(&mut self, b: u8);
    }
}
fn inherent_push_not_hijacked(xs: &[i32]) -> Vec<i32> {
    let mut out = Vec::new();
    for &x in xs {
        out.push(x);
    }
    out
}

enum GArg {
    Type(i32),
    Other,
}
fn match_ergonomics_ref(opt: Option<&GArg>) -> i32 {
    if let Some(GArg::Type(v)) = opt {
        let p: &i32 = v;
        *p
    } else {
        0
    }
}

fn nested_if_let_tuple(a: Option<i32>, b: Option<i32>) -> (Option<i32>, i32) {
    if let Some(x) = a && x > 0 {
        (Some(x), 1)
    } else if let Some(y) = b {
        (None, y)
    } else {
        (None, 0)
    }
}

fn map_as_str_unwrap_or_ref_string<'a>(
    map: &'a HashMap<i32, String>,
    key: Option<i32>,
    fallback: &'a String,
) -> &'a str {
    key.and_then(|k| map.get(&k).map(String::as_str)).unwrap_or(fallback)
}

fn find_map_unwrap_or_default(xs: &[i32]) -> Vec<i32> {
    xs.iter()
        .find_map(|&x| if x > 10 { Some(vec![x, x + 1]) } else { None })
        .unwrap_or_default()
}

fn and_then_cloned(map: &HashMap<i32, Vec<i32>>, k: Option<i32>) -> Option<Vec<i32>> {
    k.and_then(|id| map.get(&id)).cloned()
}

fn main() -> i32 {
    let a_slice: Arc<[u32]> = Default::default();
    let a_str: Arc<str> = Default::default();
    let r_slice: Rc<[u32]> = Default::default();
    let r_str: Rc<str> = Default::default();
    assert!(a_slice.is_empty() && a_str.is_empty() && r_slice.is_empty() && r_str.is_empty());

    let (u, s, c) = multi_supertrait_cast(7u32);
    assert_eq!(u, 7);
    assert_eq!(s, 7);
    assert_eq!(c, 12);

    assert_eq!(outer_impl_tr(33i32), 33);
    assert_eq!(local_closure_shadows_fn(84, 2), 42);
    assert_eq!(inherent_push_not_hijacked(&[3, 4, 5]), vec![3, 4, 5]);

    let g = GArg::Type(19);
    assert_eq!(match_ergonomics_ref(Some(&g)), 19);
    assert_eq!(nested_if_let_tuple(Some(5), None), (Some(5), 1));
    assert_eq!(nested_if_let_tuple(None, Some(9)), (None, 9));

    let mut smap: HashMap<i32, String> = HashMap::new();
    smap.insert(1, String::from("hit"));
    let fb = String::from("miss");
    assert_eq!(map_as_str_unwrap_or_ref_string(&smap, Some(1), &fb), "hit");
    assert_eq!(map_as_str_unwrap_or_ref_string(&smap, Some(2), &fb), "miss");

    assert_eq!(find_map_unwrap_or_default(&[1, 15, 2]), vec![15, 16]);
    assert_eq!(find_map_unwrap_or_default(&[1, 2]), Vec::<i32>::new());

    let mut vmap: HashMap<i32, Vec<i32>> = HashMap::new();
    vmap.insert(3, vec![7, 8]);
    assert_eq!(and_then_cloned(&vmap, Some(3)), Some(vec![7, 8]));

    42
}
"#,
        42,
    );
}

#[test]
fn phase24_rustc_bringup_waves1_to_6() {
    run_rust_both(
        r#"
use core::borrow::Borrow;

// 1. decl_macro: single-arm and multi-arm.
pub macro add_one($x:expr) {
    $x + 1
}

pub macro choose {
    (a) => { 10i32 },
    (b, $v:expr) => { $v * 2 },
}

// 2. min_specialization, negative_impls, auto trait, extern_types, const_trait_impl.
trait Describe {
    fn code(&self) -> i32;
}
default impl<T> Describe for T {
    default fn code(&self) -> i32 { 1 }
}
impl Describe for i32 {
    fn code(&self) -> i32 { 7 }
}

unsafe auto trait SendLike {}
struct NoSendLike;
impl !SendLike for NoSendLike {}

extern "C" {
    pub type OpaqueHandle;
}

trait TagVal {
    fn tag(&self) -> i32;
}
struct Tagged(i32);
impl const TagVal for Tagged {
    fn tag(&self) -> i32 { self.0 }
}

// 3. pattern_type! built-in type macro.
type SmallU32 = core::pat::pattern_type!(u32 is 0..=255);

// 4. TAIT & impl_trait_in_assoc_type.
trait MakeSeq {
    type Seq: Iterator<Item = i32>;
    fn make(&self) -> Self::Seq;
}
struct Counter(i32);
impl MakeSeq for Counter {
    type Seq = impl Iterator<Item = i32>;
    fn make(&self) -> Self::Seq {
        (self.0..self.0 + 3).map(|x| x * 2)
    }
}

// 5. Equivalent/Borrow<Q> bound disambiguation with PartialEq::eq(self, key.borrow()).
trait Equiv2<K: ?Sized> {
    fn equiv2(&self, key: &K) -> bool;
}
impl<Q: ?Sized + Eq, K: ?Sized + Borrow<Q>> Equiv2<K> for Q {
    fn equiv2(&self, key: &K) -> bool {
        PartialEq::eq(self, key.borrow())
    }
}

fn check_if_let_chain(flag: bool, s: &str) -> i32 {
    if flag && let Ok(n) = s.parse() {
        let out: i32 = n;
        out + 1
    } else {
        0
    }
}

fn closure_unwrap_or_hint(flag: bool) -> i32 {
    let pick = || {
        let mut out = None;
        if flag {
            out = Some(11);
        }
        out
    };
    pick().unwrap_or(5)
}

fn main() -> i32 {
    assert_eq!(add_one!(5), 6);
    assert_eq!(choose!(a), 10);
    assert_eq!(choose!(b, 4), 8);

    assert_eq!(99i32.code(), 7);
    assert_eq!(true.code(), 1);
    assert_eq!(Tagged(13).tag(), 13);

    let _ptr: *const OpaqueHandle = core::ptr::null();
    let small: SmallU32 = 12;
    assert_eq!(small, 12u32);

    let seq_sum: i32 = Counter(1).make().sum();
    assert_eq!(seq_sum, 2 + 4 + 6);

    let chars: Vec<char> = ('a'..='d').rev().collect();
    assert_eq!(chars, vec!['d', 'c', 'b', 'a']);

    let ascii = b"rust".as_ascii().unwrap();
    assert_eq!(ascii.as_str(), "rust");
    assert_eq!(ascii[0].to_u8(), b'r');

    let owned = String::from("hello");
    assert!("hello".equiv2(&owned));
    assert!(!"world".equiv2(&owned));

    assert_eq!(check_if_let_chain(true, "41"), 42);
    assert_eq!(check_if_let_chain(false, "41"), 0);

    let boxed_slice: Box<[i32]> = vec![1, 2, 3].into_boxed_slice();
    let s: &[_] = &boxed_slice;
    assert_eq!(s.len(), 3);

    assert_eq!(closure_unwrap_or_hint(true), 11);
    assert_eq!(closure_unwrap_or_hint(false), 5);

    42
}
"#,
        42,
    );
}

#[test]
fn phase24_rustc_bringup_waves7_to_12() {
    run_rust_both(
        r#"
#![feature(
    macro_metavar_expr,
    macro_metavar_expr_concat,
    default_field_values,
    decl_macro,
    deref_patterns,
    gen_blocks,
    final_associated_functions,
    macro_derive,
    const_option_ops,
    variant_count,
    new_range_api
)]

use std::collections::HashMap;
use std::num::NonZero;
use std::ops::Deref;

// 1. macro_metavar_expr & macro_metavar_expr_concat with leading-zero preservation.
macro_rules! mk_codes {
    ($($num:literal),* $(,)?) => {
        $(
            const ${concat(E, $num)}: i32 = $num + ${index()} as i32;
        )*
        const CODE_COUNT: usize = ${count($num)};
        const CODE_LEN: usize = {
            let mut n = 0usize;
            $(
                ${ignore($num)}
                n = ${len()};
            )*
            n
        };
    };
}
mk_codes!(0001, 0002, 0003);

// 2. Const partial fn(_) cast & NonZero::new in const.
const FN_PTR: fn(i32) -> i32 = (|x| x + 1) as fn(_) -> _;
const NZ_SEVEN: NonZero<u32> = NonZero::new(7).unwrap();

// 3. Default field values.
struct Config {
    base: i32 = 10,
    scale: i32 = 3,
}
const DEF_CFG: Config = Config { .. };

// 4. decl_macro definition-site import resolution + local macro inside block.
pub fn magic_seed() -> i32 { 19 }
mod helpers {
    use crate::magic_seed;
    pub macro get_seed() {
        magic_seed()
    }
}

// 5. dyn Trait: Deref supertrait + auto-deref through &dyn Trait.
trait NamedBox: Deref<Target = str> {
    fn tag(&self) -> i32;
}
struct MyNamed(String);
impl Deref for MyNamed {
    type Target = str;
    fn deref(&self) -> &str { &self.0 }
}
impl NamedBox for MyNamed {
    fn tag(&self) -> i32 { 5 }
}
fn inspect_dyn(b: &dyn NamedBox) -> usize {
    b.len() + (b.tag() as usize)
}

// 6. deref_patterns through Box<T>.
enum Node {
    Leaf(i32),
    Wrap(Box<Node>),
}
fn peel_node(n: &Node) -> i32 {
    match n {
        Node::Leaf(v) => *v,
        Node::Wrap(Node::Leaf(v)) => *v * 10,
        Node::Wrap(Node::Wrap(Node::Leaf(v))) => *v * 100,
        _ => -1,
    }
}

// 7. final associated function & macro_derive rule header.
trait FinalBase {
    final fn fixed(&self) -> i32 { 23 }
}
impl FinalBase for i32 {}

macro_rules! MyAttr {
    derive() ($($t:tt)*) => {};
}

// 8. variant_count, core::range, gen block / iter! macro.
enum Color { R, G, B }
const COLOR_COUNT: usize = core::mem::variant_count::<Color>();

fn gen_sum() -> i32 {
    let g = gen {
        yield 4i32;
        yield 6i32;
    };
    g.sum()
}

fn main() -> i32 {
    assert_eq!(E0001, 1);
    assert_eq!(E0002, 3);
    assert_eq!(E0003, 5);
    assert_eq!(CODE_COUNT, 3);
    assert_eq!(CODE_LEN, 3);
    assert_eq!(FN_PTR(9), 10);
    assert_eq!(NZ_SEVEN.get(), 7);

    let cfg = Config { base: 20, .. };
    assert_eq!(cfg.base + cfg.scale + DEF_CFG.base, 33);
    assert_eq!(helpers::get_seed!(), 19);

    macro local_add($x:expr) { $x + 2 }
    assert_eq!(local_add!(5), 7);

    let nb = MyNamed(String::from("abcd"));
    assert_eq!(inspect_dyn(&nb), 9);

    let tree = Node::Wrap(Box::new(Node::Wrap(Box::new(Node::Leaf(3)))));
    assert_eq!(peel_node(&tree), 300);

    assert_eq!(0i32.fixed(), 23);
    assert_eq!(COLOR_COUNT, 3);
    assert_eq!(gen_sum(), 10);

    let r = core::range::Range { start: 1i32, end: 4i32 };
    assert!(r.contains(&2));
    assert!(!r.contains(&4));

    assert!([1, 2, 3].iter().eq_by([2, 4, 6].iter(), |a, b| *a * 2 == *b));
    assert_eq!(b"a\nb".escape_ascii().to_string(), "a\\nb");
    assert_eq!("hello".floor_char_boundary(3), 3);
    assert_eq!("hello".ceil_char_boundary(3), 3);

    let mut map: HashMap<i32, i32> = HashMap::new();
    assert_eq!(*map.try_insert(1, 10).unwrap(), 10);
    assert!(map.try_insert(1, 20).is_err());

    let mut pairs = 0i32;
    for &[a, b] in [1i32, 2, 4].array_windows() {
        pairs += b - a;
    }
    assert_eq!(pairs, 3);

    42
}
"#,
        42,
    );
}

#[test]
fn phase24_rustc_bringup_waves13_to_15() {
    run_rust_both(
        r#"
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::io::{BorrowedBuf, Read};
use std::mem::ManuallyDrop;
use std::num::NonZero;
use std::sync::Arc;

// 1. try_blocks + try bikeshed + yeet_expr + return/break escaping try block.
fn try_option(x: Option<i32>, y: Option<i32>) -> Option<i32> {
    try {
        let a = x?;
        let b = y?;
        if a < 0 {
            do yeet;
        }
        a + b
    }
}

fn try_bikeshed_result(ok: bool) -> Result<i32, &'static str> {
    let r = try bikeshed Result<i32, &'static str> {
        if !ok {
            do yeet "nope";
        }
        10
    };
    Ok(r? + 5)
}

fn try_return_escapes(early: bool) -> Result<i32, i32> {
    let _v: Result<i32, i32> = try {
        if early {
            return Ok(99);
        }
        7
    };
    _v
}

fn try_loop_break() -> i32 {
    let mut sum = 0i32;
    for i in 1i32..=5 {
        let r: Option<i32> = try {
            if i == 4 {
                break;
            }
            i
        };
        sum += r.unwrap_or(0);
    }
    sum
}

// 2. trait_alias.
trait ValLike = Copy + Clone + PartialEq;
fn dup_eq<T: ValLike>(x: T) -> bool {
    let y = x.clone();
    x == y
}

// 3. Const Option::or on None.
const OPT_OR: Option<i32> = None.or(Some(11));

// 4. Vec::into fn ref returning Arc<[u8]>.
fn vec_to_arc(v: Result<Vec<u8>, i32>) -> Result<Arc<[u8]>, i32> {
    v.map(Vec::into)
}

// 5. Box::new in map_err with dyn Display / generic Box.
fn map_err_box(r: Result<i32, i32>) -> Result<i32, Box<i32>> {
    r.map_err(Box::new)
}

fn main() -> i32 {
    assert_eq!(try_option(Some(3), Some(4)), Some(7));
    assert_eq!(try_option(Some(-1), Some(4)), None);
    assert_eq!(try_option(None, Some(4)), None);
    assert_eq!(try_bikeshed_result(true), Ok(15));
    assert_eq!(try_bikeshed_result(false), Err("nope"));
    assert_eq!(try_return_escapes(true), Ok(99));
    assert_eq!(try_return_escapes(false), Ok(7));
    assert_eq!(try_loop_break(), 6);
    assert!(dup_eq(12i32));
    assert_eq!(OPT_OR, Some(11));

    // ArrayWindows DoubleEndedIterator.
    let mut rev_acc = 0i32;
    for &[a, b] in [1i32, 3, 6].array_windows().rev() {
        rev_acc = rev_acc * 10 + (b - a);
    }
    assert_eq!(rev_acc, 32);

    // Arc::new_uninit_slice + BorrowedBuf + Read::read_buf_exact + assume_init.
    let mut bytes = Arc::new_uninit_slice(4);
    let mut buf = BorrowedBuf::from(Arc::get_mut(&mut bytes).unwrap());
    let mut src: &[u8] = b"rust";
    src.read_buf_exact(buf.unfilled()).unwrap();
    let bytes: Arc<[u8]> = unsafe { bytes.assume_init() };
    assert_eq!(&*bytes, b"rust");

    // Vec::into -> Arc<[u8]> and map_err(Box::new).
    let a = vec_to_arc(Ok(vec![1u8, 2, 3])).unwrap();
    assert_eq!(&*a, &[1u8, 2, 3]);
    assert_eq!(*map_err_box(Err(7)).unwrap_err(), 7);

    // Cow FromIterator, BTreeSet subset/superset/disjoint, NonZero<char>, mem::swap, ManuallyDrop.
    let cow_slice: Cow<[i32]> = [1i32, 2, 3].into_iter().collect();
    assert_eq!(&*cow_slice, &[1i32, 2, 3]);
    let mut s1 = BTreeSet::new();
    s1.insert(1i32);
    s1.insert(2i32);
    let mut s2 = BTreeSet::new();
    s2.insert(1i32);
    s2.insert(2i32);
    s2.insert(3i32);
    let mut s3 = BTreeSet::new();
    s3.insert(9i32);
    assert!(s1.is_subset(&s2));
    assert!(s2.is_superset(&s1));
    assert!(s1.is_disjoint(&s3));
    assert_eq!(NonZero::<char>::new('\0'), None);
    assert_eq!(NonZero::<char>::new('A').unwrap().get(), 'A');

    let mut prev = (0..=3usize).collect::<Vec<_>>();
    let mut cur = vec![0; 4];
    core::mem::swap(&mut prev, &mut cur);
    assert_eq!(cur[3], 3);

    let md: ManuallyDrop<Box<i32>> = ManuallyDrop::new(Box::new(5));
    assert_eq!(**md, 5);
    let _ = ManuallyDrop::into_inner(md);

    42
}
"#,
        42,
    );
}

#[test]
fn phase24_rustc_bringup_waves16_to_18() {
    run_rust_both(
        r#"
use std::collections::{BTreeSet, HashMap};
use std::mem::size_of;
use std::ops::ControlFlow;

// 1. const impl Default + #[derive_const(Default)] enum with #[default].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[derive_const(Default)]
enum Mode {
    Fast,
    #[default]
    Balanced,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Cfg {
    flags: u32,
    mode: Mode,
}

const impl Default for Cfg {
    fn default() -> Self {
        Self { flags: 7, mode: Mode::default() }
    }
}

const DEFAULT_CFG: Cfg = Cfg::default();

// 2. Multi-field struct niche + 2-variant enum with non-empty niche-tagged variant.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Pair<'a> {
    id: u64,
    r: &'a u8,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Args<'a> {
    base: &'a u8,
    extra: Option<Pair<'a>>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind<'a> {
    Small(&'a u8),
    Big(u64, Args<'a>),
}

const _: () = {
    assert!(size_of::<Option<Pair<'static>>>() == 16);
    assert!(size_of::<Args<'static>>() == 24);
    assert!(size_of::<Kind<'static>>() == 32);
};

// 3. Default GAT on trait.
trait KeyLike {
    type Cache<V> = Vec<V>;
}
struct SimpleKey;
impl KeyLike for SimpleKey {}

fn use_default_gat<K: KeyLike>(v: i32) -> K::Cache<i32>
where
    K::Cache<i32>: Default,
{
    let _ = v;
    Default::default()
}

fn main() -> i32 {
    // Verify const impl + derive_const.
    assert_eq!(DEFAULT_CFG.flags, 7);
    assert_eq!(DEFAULT_CFG.mode, Mode::Balanced);

    // Verify niche-packed 2-variant enum construction, pattern matching, Eq, and Ord.
    static A: u8 = 10;
    static B: u8 = 20;
    let k1 = Kind::Small(&A);
    let k2 = Kind::Small(&B);
    let k3 = Kind::Big(1, Args { base: &A, extra: None });
    let k4 = Kind::Big(1, Args { base: &A, extra: Some(Pair { id: 9, r: &B }) });
    assert!(k1 == Kind::Small(&A));
    assert!(k1 != k2);
    assert!(k1 != k3);
    assert!(k3 != k4);
    assert!(k1 < k3);
    assert!(k3 < k4);
    let v1 = match k1 {
        Kind::Small(p) => *p as u64,
        Kind::Big(n, _) => n,
    };
    let v4 = match k4 {
        Kind::Small(p) => *p as u64,
        Kind::Big(n, args) => n + args.extra.unwrap().id + *args.extra.unwrap().r as u64,
    };
    assert_eq!(v1, 10);
    assert_eq!(v4, 30);

    // Verify f16 IEEE-754 binary16 round-trip.
    let h = f16::from_f32(1.5);
    assert_eq!(h.to_bits(), 0x3e00u16);
    assert_eq!(f16::from_bits(0x3e00u16).to_f32(), 1.5f32);

    // Verify mutable range-slice indexing (`table[next..][huff] = val`).
    let mut table = [0u32; 6];
    let slice: &mut [u32] = &mut table;
    slice[2..][3] = 99;
    assert_eq!(table[5], 99);

    // Verify keyword format arg, BTreeSet::get, HashMap::reserve, ControlFlow, default GAT.
    let s = format!("{trait}", trait = "rust");
    assert_eq!(s.as_str(), "rust");
    let mut set = BTreeSet::new();
    set.insert(11i32);
    assert_eq!(set.get(&11), Some(&11));
    assert_eq!(set.get(&12), None);
    let mut map: HashMap<u32, u32> = HashMap::new();
    map.reserve(16);
    map.insert(1, 2);
    assert_eq!(map.get(&1), Some(&2));
    let cf: ControlFlow<i32, i32> = ControlFlow::Break(5);
    assert!(cf.is_break());
    assert!(!cf.is_continue());
    assert_eq!(cf.break_value(), Some(5));
    let c: Vec<i32> = use_default_gat::<SimpleKey>(1);
    assert!(c.is_empty());

    42
}
"#,
        42,
    );
}

#[test]
fn phase24_rustc_bringup_waves19_to_22() {
    run_rust_both(
        r#"
use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Write as IoWrite;
use std::mem::MaybeUninit;
use std::num::NonZeroU32;
use std::ptr;

// 1. #![feature(auto_traits)] + From<D> blanket bound.
pub unsafe auto trait MyAuto {}
struct AutoTarget(u32);
struct AutoPayload(u32);
impl<T: MyAuto> From<T> for AutoTarget {
    fn from(_: T) -> Self { AutoTarget(7) }
}

// 2. #![feature(type_alias_impl_trait)] + #[define_opaque].
#[derive(Copy, Clone)]
struct ErasedData<S: Copy> {
    data: MaybeUninit<S>,
}
trait Erasable: Copy {
    type Storage: Copy;
}
impl Erasable for u64 {
    type Storage = [u8; 8];
}
type Erased<T: Erasable> = ErasedData<impl Copy>;

#[define_opaque(Erased)]
fn erase_val<T: Erasable>(v: T) -> Erased<T> {
    ErasedData::<<T as Erasable>::Storage> {
        data: unsafe { core::mem::transmute_copy(&v) },
    }
}
#[define_opaque(Erased)]
fn restore_val<T: Erasable>(e: Erased<T>) -> T {
    let ErasedData { data }: ErasedData<<T as Erasable>::Storage> = e;
    unsafe { core::mem::transmute_copy(&data) }
}

// 3. Macro 2.0 #[rustc_macro_transparency = "semiopaque"] + same-module item capture.
struct LocalDefId(u32);
struct OwnerId(u32);
trait IntoKey<K> { fn into_key(self) -> K; }
impl IntoKey<LocalDefId> for OwnerId { fn into_key(self) -> LocalDefId { LocalDefId(self.0) } }
macro_rules! maybe_into_key {
    (LocalDefId) => { impl IntoKey<LocalDefId> };
    ($K:ty) => { $K };
}
#[rustc_macro_transparency = "semiopaque"]
pub macro emit_fn($name:ident, $k:tt) {
    fn $name(x: maybe_into_key!($k)) -> u32 { x.into_key().0 }
}
emit_fn!(accept_key, LocalDefId);

// 4. Specialized builder chain (`Builder::source(...).bump(...).patches(...)`).
struct Patch(u32);
struct Builder<T> { base: u32, items: Vec<T> }
impl<T> Builder<T> {
    fn source(base: u32) -> Self { Builder { base, items: Vec::new() } }
    fn bump(mut self, d: u32) -> Self { self.base += d; self }
}
impl Builder<Patch> {
    fn patches(mut self, ps: Vec<Patch>) -> Self { self.items = ps; self }
}

// 5. RPIT early return Ok(None) 2-pass recheck.
fn rpit_early(flag: bool) -> Result<Option<impl Iterator<Item = u32>>, ()> {
    if flag {
        return Ok(None);
    }
    Ok(Some([1u32, 2, 3].into_iter()))
}

// 6. const *const c_char from C-string literal.
const EMPTY_CSTR: *const core::ffi::c_char = c"".as_ptr();

// 7. Uninit or-pattern enum.
enum Tag { A, B }

// 8. Macro shadowing hygiene (exclude_outer_shadowed_idents).
macro_rules! div_shadow {
    ($v:expr) => {
        let mut divisor = $v;
        divisor += 1;
        let _ = divisor;
    };
}

// 9. dyn std::io::Write with write!.
fn write_to_dyn_io(w: &mut dyn IoWrite, n: u32) {
    let _ = write!(w, "n={n}");
}

fn main() -> i32 {
    // Auto trait.
    let at: AutoTarget = AutoPayload(1).into();
    assert_eq!(at.0, 7);

    // TAIT + #[define_opaque].
    let erased = erase_val(12345u64);
    assert_eq!(restore_val::<u64>(erased), 12345u64);

    // Macro 2.0 semiopaque.
    assert_eq!(accept_key(OwnerId(9)), 9);

    // Specialized builder chain.
    let b = Builder::source(10).bump(5).patches(vec![Patch(3), Patch(4)]);
    assert_eq!(b.base, 15);
    assert_eq!(b.items.len(), 2);

    // RPIT early return.
    assert!(rpit_early(true).unwrap().is_none());
    let sum: u32 = rpit_early(false).unwrap().unwrap().sum();
    assert_eq!(sum, 6);

    // Const C-string ptr.
    assert!(!EMPTY_CSTR.is_null());

    // Uninit or-pattern.
    let (Tag::A | Tag::B);

    // Shadowing hygiene.
    let divisor = 10u32;
    div_shadow!(20u32);
    assert_eq!(divisor, 10u32);

    // dyn std::io::Write.
    let mut buf: Vec<u8> = Vec::new();
    write_to_dyn_io(&mut buf, 42);
    assert_eq!(buf.as_slice(), b"n=42");

    // slice::split_first_chunk / last_chunk + NonZero + ptr::hash.
    let data: &[u8] = &[1, 2, 3, 4, 5, 6, 7, 8];
    let mut rem = data;
    let mut acc = 0u32;
    while let Some((chunk, rest)) = rem.split_first_chunk() {
        acc += u32::from_le_bytes(*chunk);
        rem = rest;
    }
    assert_eq!(acc, u32::from_le_bytes([1, 2, 3, 4]) + u32::from_le_bytes([5, 6, 7, 8]));
    let last4: &[u8; 4] = data.last_chunk().unwrap();
    assert_eq!(last4, &[5, 6, 7, 8]);
    let nz: NonZeroU32 = "7".parse().unwrap();
    assert_eq!(nz.checked_add(3).unwrap().get(), 10);
    assert_eq!(nz.saturating_add(5).get(), 12);

    // Cow<'static, _> partial annotation .into() in match + alias HashSet + str::split.
    let msg: Cow<'static, _> = match 1u8 {
        0 => "zero".into(),
        _ => String::from("one").into(),
    };
    assert_eq!(&*msg, "one");
    type MySet<V> = HashSet<V>;
    let mut hs = MySet::default();
    let feats: Cow<'static, str> = Cow::Borrowed("+a,-b,+c");
    for f in feats.split(',') {
        if let Some(f) = f.strip_prefix("+") {
            hs.insert(f);
        }
    }
    assert_eq!(hs.len(), 2);

    // for x in x shadowing vec inference + [].iter().map(f).
    let mut xs = Vec::new();
    xs.push(10u32);
    let mut total = 0u32;
    for xs in xs {
        total += xs;
    }
    assert_eq!(total, 10);
    let f = |x: &u32| *x + 1;
    let m = match true {
        true => [1u32, 2].iter().map(f),
        false => [].iter().map(f),
    };
    assert_eq!(m.sum::<u32>(), 5);

    // Option::into_flat_iter + Iterator::intersperse + core::ptr::hash.
    let flat: Vec<u32> = Some([1u32, 2]).into_flat_iter().collect();
    assert_eq!(flat, vec![1, 2]);
    let isp: Vec<u32> = [1u32, 2, 3].into_iter().intersperse(0).collect();
    assert_eq!(isp, vec![1, 0, 2, 0, 3]);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ptr::hash(&total as *const u32, &mut hasher);

    42
}
"#,
        42,
    );
}

#[test]
fn phase24_rustc_bringup_waves23_to_37() {
    run_rust_both(
        r#"
use std::ops::ControlFlow;

trait Visitor<'a> {
    type Result;
}
trait Visitable<'a, V: Visitor<'a>> {
    type Extra: Copy;
    fn visit(&'a self, v: &mut V, extra: Self::Extra) -> V::Result;
}
struct MiniVec<T>(Option<T>);
struct MiniIter<'a, T>(Option<&'a T>);
impl<'a, T> Iterator for MiniIter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        self.0.take()
    }
}
impl<'a, T> IntoIterator for &'a MiniVec<T> {
    type Item = &'a T;
    type IntoIter = MiniIter<'a, T>;
    fn into_iter(self) -> MiniIter<'a, T> {
        MiniIter(self.0.as_ref())
    }
}
impl<'a, V: Visitor<'a>, T> Visitable<'a, V> for Option<T>
where
    T: Visitable<'a, V>,
{
    type Extra = T::Extra;
    fn visit(&'a self, v: &mut V, extra: Self::Extra) -> V::Result {
        if let Some(this) = self {
            return this.visit(v, extra);
        }
        panic!()
    }
}
impl<'a, V: Visitor<'a>> Visitable<'a, V> for u32 {
    type Extra = ();
    fn visit(&'a self, _v: &mut V, _extra: Self::Extra) -> V::Result {
        panic!()
    }
}
impl<'a, V: Visitor<'a>, T1, T2> Visitable<'a, V> for (T1, T2)
where
    T1: Visitable<'a, V, Extra = ()>,
    T2: Visitable<'a, V, Extra = ()>,
{
    type Extra = ();
    fn visit(&'a self, _v: &mut V, _extra: Self::Extra) -> V::Result {
        panic!()
    }
}
impl<'a, V: Visitor<'a>, T> Visitable<'a, V> for MiniVec<(u32, u32)>
where
    &'a MiniVec<(u32, u32)>: IntoIterator<Item = &'a T>,
    T: 'a + Visitable<'a, V>,
{
    type Extra = <T as Visitable<'a, V>>::Extra;
    fn visit(&'a self, v: &mut V, extra: Self::Extra) -> V::Result {
        for i in self {
            let _ = i.visit(v, extra);
        }
        panic!()
    }
}
struct EmptyV;
impl<'a> Visitor<'a> for EmptyV {
    type Result = ();
}

trait Interner {}
struct Ctx;
impl Interner for Ctx {}
trait TypeVisitor<I: Interner> {
    type Result;
}
trait TypeVisitable<I: Interner> {
    fn visit_with<V: TypeVisitor<I>>(&self, visitor: &mut V) -> V::Result;
}
struct SpanMark(u32);
impl<I: Interner> TypeVisitable<I> for SpanMark {
    fn visit_with<V: TypeVisitor<I>>(&self, _visitor: &mut V) -> V::Result {
        panic!()
    }
}
struct FlagVisitor;
impl<I: Interner> TypeVisitor<I> for FlagVisitor {
    type Result = ControlFlow<u32, ()>;
}
fn forward_visit<I: Interner, V: TypeVisitor<I>>(s: &SpanMark, v: &mut V) -> V::Result {
    s.visit_with(v)
}

struct Holder<T, const A: bool, const B: bool>(T);
type HolderAlias<T, const A: bool, const B: bool> = Holder<T, A, B>;
impl<T, const A: bool, const B: bool> Holder<T, A, B> {
    fn new(v: T) -> Self {
        Holder(v)
    }
}
fn make_holder<const A: bool, const B: bool>(v: u32) -> u32 {
    let h = HolderAlias::<_, A, B>::new(v);
    h.0 + if A { 1 } else { 0 } + if B { 2 } else { 0 }
}

trait FixedEnc {
    type ByteArray;
    fn from_bytes(b: &Self::ByteArray) -> Self;
}
impl FixedEnc for u32 {
    type ByteArray = [u8; 4];
    fn from_bytes(b: &[u8; 4]) -> Self {
        u32::from_le_bytes(*b)
    }
}
fn decode_fixed<T: FixedEnc<ByteArray = [u8; 4]>>(bytes: &[u8]) -> T {
    if let Ok(fixed) = bytes.try_into() {
        FixedEnc::from_bytes(fixed)
    } else {
        let fixed = [0u8; 4];
        FixedEnc::from_bytes(&fixed)
    }
}

trait ProcessSlice<T> {
    fn process<F: FnOnce() -> u32>(self, fallback: F) -> u32;
}
impl ProcessSlice<u32> for &[u32] {
    fn process<F: FnOnce() -> u32>(self, fallback: F) -> u32 {
        if self.is_empty() { fallback() } else { self[0] }
    }
}

fn check_let_chain(x: Option<u32>) -> Result<u32, ()> {
    if let Some(x) = x && x > 0 {
        Ok(x)
    } else {
        Err(())
    }
}

fn main() -> i32 {
    if false {
        let x: Option<MiniVec<(u32, u32)>> = None;
        let mut v = EmptyV;
        Visitable::visit(&x, &mut v, ());
        let mut fv = FlagVisitor;
        let _cf: ControlFlow<u32, ()> = forward_visit::<Ctx, FlagVisitor>(&SpanMark(1), &mut fv);
    }

    assert_eq!(make_holder::<true, false>(10), 11);
    assert_eq!(decode_fixed::<u32>(&[7, 0, 0, 0]), 7);

    let data: &[u32] = &[12, 34];
    let value = if false { &[] as &[_] } else { data };
    assert_eq!(value.process(|| 99), 12);

    assert_eq!(check_let_chain(Some(5)), Ok(5));
    assert_eq!(check_let_chain(Some(0)), Err(()));

    let chained: Vec<u32> = [1u32, 2].into_iter().chain(None).collect();
    assert_eq!(chained, vec![1, 2]);
    assert_eq!("abc".bytes().len(), 3);

    let mut n = 0u32;
    let from_fn_sum: u32 = std::iter::from_fn(|| {
        if n < 3 {
            n += 1;
            Some(n)
        } else {
            None
        }
    })
    .sum();
    assert_eq!(from_fn_sum, 6);

    42
}
"#,
        42,
    );
}

#[test]
fn phase24_rustc_bringup_waves38_to_49() {
    run_rust_both(
        r#"
use std::ops::Index;
use std::path::{Path, PathBuf};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ValueMatch {
    Bool(bool),
    Num(u64),
    Other,
}

fn parse_match(s: &str) -> ValueMatch {
    s.parse::<bool>()
        .map(ValueMatch::Bool)
        .or_else(|_| s.parse::<u64>().map(ValueMatch::Num))
        .unwrap_or_else(|_| ValueMatch::Other)
}

fn reify_zst<R, F: Fn(u32) -> R + Copy>(_f: F) -> fn(u32) -> R {
    const {
        assert!(core::mem::size_of::<F>() == 0);
    }
    fn wrapper<R, F: Fn(u32) -> R + Copy>(x: u32) -> R {
        let f = unsafe { core::mem::conjure_zst::<F>() };
        f(x)
    }
    wrapper::<R, F>
}

fn inc_one(x: u32) -> u32 {
    x + 1
}

fn resolve_into_path(path: impl Into<PathBuf>) -> PathBuf {
    let path = path.into();
    if path.is_absolute() {
        path
    } else {
        let mut base = PathBuf::from("/tmp");
        base.push(path);
        base
    }
}

fn pick_dir(opt: &Option<PathBuf>) -> usize {
    let dir = if let Some(d) = opt {
        d
    } else {
        Path::new(".")
    };
    dir.as_os_str().len()
}

struct Frame<G, S, A> {
    node: G,
    successors: Option<S>,
    ann: A,
}

fn partial_vec_frame<G: Copy>(initial: G) -> usize {
    let mut stack: Vec<Frame<G, _, _>> = vec![Frame {
        node: initial,
        successors: None,
        ann: (),
    }];
    if let Some(f) = stack.last_mut() {
        f.successors.get_or_insert(vec![initial]);
    }
    stack[0].successors.as_ref().map_or(0, |v| v.len())
}

trait IdxLike: Copy {
    fn new(v: usize) -> Self;
    fn index(self) -> usize;
}
impl IdxLike for u32 {
    fn new(v: usize) -> Self { v as u32 }
    fn index(self) -> usize { self as usize }
}

struct MixedBitSet<T>(Vec<T>);
impl<T> MixedBitSet<T> {
    fn new_empty(_size: usize) -> Self { Self(Vec::new()) }
    fn insert(&mut self, v: T) { self.0.push(v); }
}

fn fill_bitset<T: IdxLike>(n: usize) -> usize {
    let mut set = MixedBitSet::new_empty(n);
    for i in (0..n).map(T::new) {
        set.insert(i);
    }
    set.0.len()
}

fn local_from_does_not_hijack_u32_from(b: u8) -> u32 {
    struct LocalRank(u32);
    impl From<LocalRank> for u32 {
        fn from(r: LocalRank) -> u32 { r.0 }
    }
    let _r = u32::from(LocalRank(7));
    u32::from(b)
}

struct DualIndex(u32);
impl Index<core::ops::RangeFull> for DualIndex {
    type Output = [u32];
    fn index(&self, _: core::ops::RangeFull) -> &[u32] { &[] }
}
impl Index<&u32> for DualIndex {
    type Output = u32;
    fn index(&self, _: &u32) -> &u32 { &self.0 }
}

fn main() -> i32 {
    assert_eq!(parse_match("true"), ValueMatch::Bool(true));
    assert_eq!(parse_match("7"), ValueMatch::Num(7));
    assert_eq!(parse_match("nope"), ValueMatch::Other);

    let fp = reify_zst(inc_one);
    assert_eq!(fp(41), 42);

    let p = resolve_into_path(Path::new("rel"));
    assert_eq!(p.to_str(), Some("/tmp/rel"));
    assert_eq!(pick_dir(&None), 1);
    assert_eq!(pick_dir(&Some(PathBuf::from("abcd"))), 4);

    assert_eq!(partial_vec_frame(9u8), 1);
    assert_eq!(fill_bitset::<u32>(5), 5);
    assert_eq!(local_from_does_not_hijack_u32_from(19), 19);

    assert_eq!("hello_world".trim_prefix("hello_"), "world");
    assert_eq!("hello_world".trim_suffix("_world"), "hello");
    let chained: Vec<u32> = core::iter::chain([1u32, 2], [3u32, 4]).collect();
    assert_eq!(chained, vec![1, 2, 3, 4]);

    let di = DualIndex(55);
    let k = 0u32;
    let vals: Vec<u32> = [&k].into_iter().map(|kk| di[kk]).collect();
    assert_eq!(vals, vec![55]);

    42
}
"#,
        42,
    );
}

#[test]
fn test_wave50_rustc_trait_solver_regressions() {
    run_rust_both(
        r#"
use std::collections::HashMap;
use std::ops::ControlFlow::{Break, Continue};

pub trait Interner: Copy {
    type Ty: Copy + Into<Self::Term> + Into<Self::GenericArg>;
    type Term: Copy;
    type GenericArg: Copy;
    type Predicate: Copy;
    type Clause: Copy;
}

pub trait SolverDelegate {
    type Interner: Interner;
}

pub trait Upcast<I, T> {
    fn upcast(self, cx: I) -> T;
}

#[derive(Copy, Clone)]
pub struct Goal<I, P> {
    pub cx: I,
    pub pred: P,
}

impl<I: Copy, P> Goal<I, P> {
    pub fn with<Q>(self, cx: I, p: impl Upcast<I, Q>) -> Goal<I, Q> {
        Goal { cx, pred: p.upcast(cx) }
    }
}

#[derive(Copy, Clone)]
pub enum GoalSource {
    ImplWhereBound,
}

#[derive(Copy, Clone)]
pub struct TraitRef<I>(pub I, pub u32);

impl<I: Interner> Upcast<I, I::Predicate> for TraitRef<I>
where
    I::Predicate: From<u32>,
{
    fn upcast(self, _: I) -> I::Predicate {
        I::Predicate::from(self.1)
    }
}

impl<I: Interner, P> Upcast<I, P> for P {
    fn upcast(self, _: I) -> P {
        self
    }
}

pub struct Alias<I: Interner, K>(pub I, pub K, pub u32);
#[derive(Copy, Clone)]
pub struct AliasTermKind<I>(pub I);
#[derive(Copy, Clone)]
pub struct AliasTyKind<I>(pub I);
pub type AliasTy<I> = Alias<I, AliasTyKind<I>>;
pub type AliasTerm<I> = Alias<I, AliasTermKind<I>>;

impl<I: Interner> AliasTy<I> {
    pub fn new(cx: I, kind: AliasTyKind<I>, _args: impl IntoIterator<Item: Into<I::GenericArg>>) -> AliasTy<I> {
        Alias(cx, kind, 1)
    }
}

impl<I: Interner> AliasTerm<I> {
    pub fn new(cx: I, kind: AliasTermKind<I>, _args: impl IntoIterator<Item: Into<I::GenericArg>>) -> AliasTerm<I> {
        Alias(cx, kind, 2)
    }
}

pub struct ProjectionClause<I: Interner> {
    pub projection_term: AliasTerm<I>,
    pub term: I::Term,
}

impl<I: Interner> Upcast<I, I::Clause> for ProjectionClause<I>
where
    I::Clause: From<u32>,
{
    fn upcast(self, _: I) -> I::Clause {
        I::Clause::from(self.projection_term.2)
    }
}

pub struct EvalCtxt<D>(pub D);

pub struct ReplaceProjectionWith<'a, I: Interner, D: SolverDelegate<Interner = I>> {
    pub ecx: &'a mut EvalCtxt<D>,
    pub mapping: &'a HashMap<u32, Vec<I::Term>>,
}

trait GoalKind<D, I = <D as SolverDelegate>::Interner>: Sized
where
    D: SolverDelegate<Interner = I>,
    I: Interner,
{
    fn collect_reqs(
        _ecx: &mut EvalCtxt<D>,
        reqs: impl IntoIterator<Item = (GoalSource, Goal<I, I::Predicate>)>,
    ) -> usize {
        reqs.into_iter().count()
    }

    fn run_goal(
        ecx: &mut EvalCtxt<D>,
        cx: I,
        goal: Goal<I, Self>,
        tr: TraitRef<I>,
        nested: Vec<I::Predicate>,
    ) -> usize
    where
        I::Predicate: From<u32>;
}

#[derive(Copy, Clone)]
struct TraitGoal<I>(I);

impl<D, I> GoalKind<D> for TraitGoal<I>
where
    D: SolverDelegate<Interner = I>,
    I: Interner,
{
    fn run_goal(
        ecx: &mut EvalCtxt<D>,
        cx: I,
        goal: Goal<I, Self>,
        tr: TraitRef<I>,
        nested: Vec<I::Predicate>,
    ) -> usize
    where
        I::Predicate: From<u32>,
    {
        let mut map: HashMap<_, Vec<_>> = HashMap::default();
        let _folder = ReplaceProjectionWith { ecx, mapping: &map };
        let _ = &mut map;
        Self::collect_reqs(
            ecx,
            [goal.with(cx, tr)]
                .into_iter()
                .chain(nested.into_iter().map(|pred| goal.with(cx, pred)))
                .map(|goal| (GoalSource::ImplWhereBound, goal)),
        )
    }
}

fn build_projection<I: Interner>(
    cx: I,
    k: AliasTermKind<I>,
    t1: I::Ty,
    t2: I::Ty,
    mode: u32,
) -> I::Clause
where
    I::Clause: From<u32>,
{
    let (projection_term, term) = if mode == 0 {
        (AliasTerm::new(cx, k, [t1]), t1.into())
    } else if mode == 1 {
        (AliasTerm::new(cx, k, [t1]), t1.into())
    } else if mode == 2 {
        (AliasTerm::new(cx, k, [t2]), t2.into())
    } else {
        panic!("bad mode")
    };
    let pred = ProjectionClause { projection_term, term }.upcast(cx);
    pred
}

pub enum Reason<T> {
    BitIncompat,
    Other(T),
}

pub enum Answer<R, T> {
    Yes,
    No(Reason<T>),
    If(R),
}

impl<R, T> Answer<R, T> {
    fn and(self, rhs: Answer<R, T>) -> Answer<R, T> {
        match (self, rhs) {
            (Answer::Yes, other) | (other, Answer::Yes) => other,
            (lhs, _) => lhs,
        }
    }
    fn or(self, rhs: Answer<R, T>) -> Answer<R, T> {
        match (self, rhs) {
            (Answer::Yes, _) | (_, Answer::Yes) => Answer::Yes,
            (_, rhs) => rhs,
        }
    }
}

enum Quantifier {
    ThereExists,
    ForAll,
}

impl Quantifier {
    fn apply<R, T, I>(&self, iter: I) -> Answer<R, T>
    where
        I: IntoIterator<Item = Answer<R, T>>,
    {
        let (init, try_fold_f): (_, fn(_, _) -> _) = match self {
            Self::ThereExists => (Answer::No(Reason::BitIncompat), |accum: Answer<R, T>, next| {
                match accum.or(next) {
                    Answer::Yes => Break(Answer::Yes),
                    maybe => Continue(maybe),
                }
            }),
            Self::ForAll => (Answer::Yes, |accum: Answer<R, T>, next| {
                let answer = accum.and(next);
                match answer {
                    Answer::No(_) => Break(answer),
                    maybe => Continue(maybe),
                }
            }),
        };
        let (Continue(result) | Break(result)) = iter.into_iter().try_fold(init, try_fold_f);
        result
    }
}

#[derive(Copy, Clone)]
struct Ctx;
#[derive(Copy, Clone)]
struct MyTy(u32);
#[derive(Copy, Clone)]
struct MyTerm(u32);
#[derive(Copy, Clone)]
struct MyArg(u32);
#[derive(Copy, Clone)]
struct MyPred(u32);
#[derive(Copy, Clone)]
struct MyClause(u32);

impl From<MyTy> for MyTerm {
    fn from(t: MyTy) -> Self { Self(t.0) }
}
impl From<MyTy> for MyArg {
    fn from(t: MyTy) -> Self { Self(t.0) }
}
impl From<u32> for MyPred {
    fn from(x: u32) -> Self { Self(x) }
}
impl From<u32> for MyClause {
    fn from(x: u32) -> Self { Self(x) }
}
impl Interner for Ctx {
    type Ty = MyTy;
    type Term = MyTerm;
    type GenericArg = MyArg;
    type Predicate = MyPred;
    type Clause = MyClause;
}

struct Del;
impl SolverDelegate for Del {
    type Interner = Ctx;
}

fn main() -> i32 {
    let mut ecx = EvalCtxt(Del);
    let n = <TraitGoal<Ctx> as GoalKind<Del>>::run_goal(
        &mut ecx,
        Ctx,
        Goal { cx: Ctx, pred: TraitGoal(Ctx) },
        TraitRef(Ctx, 1),
        vec![MyPred(2), MyPred(3)],
    );
    assert_eq!(n, 3);

    let c = build_projection(Ctx, AliasTermKind(Ctx), MyTy(10), MyTy(20), 2);
    assert_eq!(c.0, 2);

    let mut args: Vec<MyArg> = Vec::new();
    let opt_ty: Option<MyTy> = Some(MyTy(7));
    args.extend([MyArg(1)].into_iter().chain(opt_ty.map(|t| t.into())));
    assert_eq!(args.len(), 2);
    assert_eq!(args[1].0, 7);

    let items: Vec<Answer<u32, u64>> = vec![Answer::No(Reason::BitIncompat), Answer::Yes];
    let ans = Quantifier::ThereExists.apply(items.into_iter().map(|x| x));
    assert!(matches!(ans, Answer::Yes));

    42
}
"#,
        42,
    );
}

#[test]
fn test_phase24_wave51_rustc_midtier_regressions() {
    run_rust_both(
        r#"
#![feature(deref_patterns, iterator_try_collect, new_range_api, try_blocks)]

use core::cell::RefCell;
use core::marker::PhantomData;
use core::ops::{ControlFlow, Deref};
use core::range::RangeToInclusive;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Tag(u32);

struct IndexVec<I, T> {
    raw: Vec<T>,
    _m: PhantomData<I>,
}

impl<I, T> IndexVec<I, T> {
    fn new() -> Self {
        Self { raw: Vec::new(), _m: PhantomData }
    }
    fn with_capacity(n: usize) -> Self {
        Self { raw: Vec::with_capacity(n), _m: PhantomData }
    }
    fn push(&mut self, v: T) {
        self.raw.push(v);
    }
    fn len(&self) -> usize {
        self.raw.len()
    }
}

impl<I, T> FromIterator<T> for IndexVec<I, T> {
    fn from_iter<It: IntoIterator<Item = T>>(iter: It) -> Self {
        Self { raw: iter.into_iter().collect(), _m: PhantomData }
    }
}

struct DerefWrap<T>(Vec<T>);
impl<T> Deref for DerefWrap<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.raw_slice()
    }
}
impl<T> DerefWrap<T> {
    fn raw_slice(&self) -> &[T] {
        &self.0
    }
}

trait Score {
    fn score(&self) -> i32;
}
struct Item(i32);
impl Score for Item {
    fn score(&self) -> i32 {
        self.0
    }
}

fn check_nested_ref_lub<'a>(flag: bool, a: &'a &'a DerefWrap<i32>, b: &'a [i32]) -> &'a [i32] {
    if flag { a } else { b }
}

fn check_try_collect() -> Result<IndexVec<Tag, IndexVec<u32, i32>>, &'static str> {
    let groups: &[&[i32]] = &[&[1, 2], &[3, 4]];
    let out = groups
        .iter()
        .map(|g| g.iter().map(|&x| Ok::<i32, &'static str>(x * 2)).try_collect::<IndexVec<_, _>>())
        .try_collect::<IndexVec<Tag, _>>()?;
    Ok(out)
}

fn check_result_idxvec_collect() -> Result<IndexVec<Tag, i32>, &'static str> {
    let vals: &[i32] = &[5, 6];
    let out = vals
        .iter()
        .map(|&x| Ok::<i32, &'static str>(x + 1))
        .collect::<Result<IndexVec<Tag, _>, _>>()?;
    Ok(out)
}

fn check_tuple_block_coercion(flag: bool) -> (Box<dyn Score>, i32) {
    if flag {
        let b = Box::new(Item(7));
        (b, 1)
    } else {
        (Box::new(Item(9)), 2)
    }
}

fn check_guard_shadow_and_err_assign(opt: Option<u32>, xs: &[u32]) -> i32 {
    let mut picked = None;
    match xs {
        [a] if let Some(opt) = opt => {
            picked = Some((opt, *a));
        }
        _ => {}
    }

    struct LocalErr;
    let mut acc = if xs.is_empty() { Err(LocalErr) } else { Ok(None) };
    for &x in xs {
        if let Ok(cur) = acc {
            if let Some(prev) = cur {
                if prev != x {
                    acc = Err(LocalErr);
                }
            } else {
                acc = Ok(Some(x));
            }
        }
    }
    let a_val = match acc {
        Ok(Some(v)) => v as i32,
        _ => 0,
    };
    let p_val = match picked {
        Some((p, q)) => (p + q) as i32,
        None => 0,
    };
    a_val + p_val
}

fn check_try_block_deferred_init(v: Option<i32>) -> i32 {
    let slot;
    let res: Option<i32> = try {
        slot = v?;
        slot + 10
    };
    res.unwrap_or(0)
}

fn check_closure_ref_deref_merge(a: Option<Box<i32>>, b: &[i32]) -> i32 {
    let mut sum = 0;
    let mut visit = |p: &_, acc: &mut i32| {
        *acc += *p;
    };
    match 0u32 {
        0 => {
            if let Some(r) = a.as_ref() {
                visit(r, &mut sum);
            }
        }
        _ => {
            for r in b.iter() {
                visit(r, &mut sum);
            }
        }
    }
    sum
}

macro_rules! assign_status {
    ($st:ident = $v:expr) => {
        $st = $v;
    };
}

fn main() -> i32 {
    let r = RangeToInclusive { last: 9u128 };
    assert_eq!(r.last, 9);

    let cf: ControlFlow<i32, i32> = ControlFlow::Continue(4);
    assert_eq!(cf.map_continue(|x| x + 1).into_value(), 5);
    assert_eq!(true.ok_or(7i32), Ok(()));
    assert_eq!(false.ok_or_else(|| 7i32), Err(7i32));

    let rc = RefCell::new(3i32);
    let old = rc.replace_with(|v| *v + 4);
    assert_eq!(old, 3);
    assert_eq!(*rc.borrow(), 7);

    let bx: Box<[i32]> = vec![10, 20].into_boxed_slice();
    let bsum = match bx {
        [x, y] => x + y,
        _ => 0,
    };
    assert_eq!(bsum, 30);

    let w = DerefWrap(vec![1, 2, 3]);
    let wr = &w;
    let sl = check_nested_ref_lub(true, &wr, &[9]);
    assert_eq!(sl.len(), 3);

    let nested = check_try_collect().unwrap();
    assert_eq!(nested.len(), 2);
    assert_eq!(nested.raw[1].raw[1], 8);

    let flat = check_result_idxvec_collect().unwrap();
    assert_eq!(flat.raw[0], 6);

    let mut vinfo = IndexVec::<Tag, _>::with_capacity(2);
    vinfo.push(11u32);
    assert_eq!(vinfo.raw[0], 11);

    let (sc, n) = check_tuple_block_coercion(true);
    assert_eq!(sc.score() + n, 8);

    assert_eq!(check_guard_shadow_and_err_assign(Some(5), &[4]), 13);

    let cnt: Option<u64> = Some(0);
    assert!(Some(0) == cnt);

    assert_eq!(check_try_block_deferred_init(Some(12)), 22);
    assert_eq!(check_closure_ref_deref_merge(Some(Box::new(3)), &[4, 5]), 3);

    let mut st = 0i32;
    assign_status!(st = 42);
    st
}
"#,
        42,
    );
}

#[test]
fn test_rustc_mir_transform_and_hir_analysis_inference() {
    run_rust_both(
        r#"
use std::collections::VecDeque;
use core::marker::PhantomData;
use core::ops::Deref;

#[derive(Copy, Clone)]
struct Ctx;
#[derive(Copy, Clone)]
struct Clause(i32);
#[derive(Copy, Clone)]
struct Pred(i32);

trait UpcastFrom<I, T> {
    fn upcast_from(from: T, cx: I) -> Self;
}
trait Upcast<I, T> {
    fn upcast(self, cx: I) -> T;
}
impl<I, T, U: UpcastFrom<I, T>> Upcast<I, U> for T {
    fn upcast(self, cx: I) -> U {
        U::upcast_from(self, cx)
    }
}
impl UpcastFrom<Ctx, Clause> for Pred {
    fn upcast_from(c: Clause, _: Ctx) -> Self {
        Pred(c.0)
    }
}
impl UpcastFrom<Ctx, Clause> for Clause {
    fn upcast_from(c: Clause, _: Ctx) -> Self {
        c
    }
}

struct Oblig<O> {
    pred: O,
}
impl<O> Oblig<O> {
    fn new(cx: Ctx, p: impl Upcast<Ctx, O>) -> Oblig<O> {
        Oblig { pred: p.upcast(cx) }
    }
}
type PredOblig = Oblig<Pred>;

trait Elab<I> {}
impl Elab<Ctx> for PredOblig {}
impl Elab<Ctx> for Clause {}

struct ElabIter<I, O> {
    items: Vec<O>,
    idx: usize,
    _m: PhantomData<I>,
}
impl<I, O: Elab<I>> Iterator for ElabIter<I, O> {
    type Item = O;
    fn next(&mut self) -> Option<O> {
        if self.idx < self.items.len() {
            let v = core::mem::replace(&mut self.items[self.idx], unsafe { core::mem::zeroed() });
            self.idx += 1;
            Some(v)
        } else {
            None
        }
    }
}
fn elaborate<I, O: Elab<I>>(_cx: I, obs: impl IntoIterator<Item = O>) -> ElabIter<I, O> {
    ElabIter {
        items: obs.into_iter().collect(),
        idx: 0,
        _m: PhantomData,
    }
}

struct InnerCtxt;
impl InnerCtxt {
    fn register_obligations(&self, obs: impl IntoIterator<Item = PredOblig>) -> i32 {
        let mut s = 0;
        for o in obs {
            s += o.pred.0;
        }
        s
    }
}
struct OuterCtxt(InnerCtxt);
impl Deref for OuterCtxt {
    type Target = InnerCtxt;
    fn deref(&self) -> &InnerCtxt {
        &self.0
    }
}

#[derive(Clone)]
struct SmallBuf<A> {
    val: i32,
    _m: PhantomData<A>,
}
impl<A> SmallBuf<A> {
    fn new() -> Self {
        SmallBuf { val: 0, _m: PhantomData }
    }
    fn push(&mut self, v: i32) {
        self.val += v;
    }
}

fn check_queue_pat_scan(xs: impl IntoIterator<Item = (i32, i32)>) -> Vec<(i32, SmallBuf<[i32; 1]>)> {
    let mut out = vec![];
    let mut q: VecDeque<_> = xs
        .into_iter()
        .map(|(k, v)| {
            (k, {
                let mut b = SmallBuf::new();
                b.push(v);
                b
            })
        })
        .collect();
    while let Some((k, spans)) = q.pop_front() {
        if false {
            q.extend([(0, 1)].into_iter().map(|(nk, nv)| {
                let mut spans = spans.clone();
                spans.push(nv);
                (nk, spans)
            }));
        } else {
            out.push((k, spans));
        }
    }
    out
}

fn main() -> i32 {
    let cx = Ctx;
    let ocx = OuterCtxt(InnerCtxt);
    let clauses = [Clause(10), Clause(15)];

    let fm_obs: Vec<_> = clauses
        .iter()
        .copied()
        .filter_map(|c| Some(c).map(|c2| Oblig::new(cx, c2)))
        .collect();
    let el_obs: Vec<_> = elaborate(cx, clauses.iter().copied().map(|c| Oblig::new(cx, c))).collect();
    let mut ext = None;
    if false {
        ext = Some(Oblig::new(cx, Clause(1)));
    }
    let all: Vec<_> = el_obs.into_iter().chain(fm_obs).chain(ext).collect();
    let sum = ocx.register_obligations(all);

    let qres = check_queue_pat_scan([(1, 2), (3, 5)]);
    let qsum = qres[0].1.val + qres[1].1.val;

    struct Wrap(i32);
    let raw_boxes = vec![Box::new(10i32), Box::new(20i32)];
    let mapped_wraps: Vec<Wrap> = raw_boxes
        .iter()
        .map(|item| {
            let item = Wrap(**item + 1);
            item
        })
        .collect();
    let msum = mapped_wraps[0].0 + mapped_wraps[1].0;
    if sum == 50 && qsum == 7 && msum == 32 { 42 } else { 1 }
}
"#,
        42,
    );
}

#[test]
fn test_rustc_driver_wave53_59_regressions() {
    run_rust_both(
        r#"
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::CStr;
use std::fmt::Debug;
use std::iter;
use std::marker::PhantomData;

#[derive(Default)]
enum OutputKind {
    #[default]
    Human {
        color: bool = true,
        width: usize = 80,
    },
    Json,
}

#[derive(Default)]
struct ConfigDefaults {
    retries: u32 = 3,
    kind: OutputKind,
}

const CSTR_HELLO: &CStr = unsafe { CStr::from_bytes_with_nul_unchecked(b"hello\0") };

unsafe extern "C-unwind" fn add_unwind(a: i32, b: i32) -> i32 {
    a + b
}

trait IntoCb<F> {
    fn invoke(self, x: i32) -> i32;
}
impl<F: Fn(i32) -> i32> IntoCb<dyn Fn(i32) -> i32> for F {
    fn invoke(self, x: i32) -> i32 {
        self(x)
    }
}
impl<F: Fn(i32, i32) -> i32> IntoCb<dyn Fn(i32, i32) -> i32> for F {
    fn invoke(self, x: i32) -> i32 {
        self(x, 1)
    }
}
fn run_cb<F, A>(f: A, x: i32) -> i32
where
    A: IntoCb<F>,
{
    f.invoke(x)
}

#[derive(Clone)]
struct MiniIdxVec<I, T> {
    raw: Vec<T>,
    _m: PhantomData<I>,
}
impl<I, T> MiniIdxVec<I, T> {
    fn new() -> Self {
        MiniIdxVec {
            raw: Vec::new(),
            _m: PhantomData,
        }
    }
    fn len(&self) -> usize {
        self.raw.len()
    }
}
impl<I, T> FromIterator<T> for MiniIdxVec<I, T> {
    fn from_iter<It: IntoIterator<Item = T>>(it: It) -> Self {
        MiniIdxVec {
            raw: it.into_iter().collect(),
            _m: PhantomData,
        }
    }
}

// Competing generic `take(&mut self, h: Handle) -> T` must not shadow `Iterator::take`.
struct FakeHandle(u32);
struct FakeOwnedStore<T>(Vec<T>);
impl<T> FakeOwnedStore<T> {
    fn take(&mut self, _h: FakeHandle) -> T {
        self.0.pop().unwrap()
    }
}

fn with_cx<R>(f: impl FnOnce(i32) -> R) -> R {
    f(7)
}
fn dbg_fmt(d: &dyn Debug) -> bool {
    format!("{d:?}").len() > 0
}

fn main() -> i32 {
    // Default field values in derive(Default)
    let cfg = ConfigDefaults::default();
    let cfg_ok = match cfg.kind {
        OutputKind::Human { color, width } => cfg.retries == 3 && color && width == 80,
        OutputKind::Json => false,
    };

    // Option::flatten_ref / flatten_mut + SplitWhitespace::rev
    let nested: Option<Option<i32>> = Some(Some(9));
    let flat_r = nested.as_ref().flatten_ref();
    let mut nested_m: Option<Option<i32>> = Some(Some(4));
    let flat_m = nested_m.as_mut().flatten_mut();
    let words: Vec<&str> = "one two three".split_whitespace().rev().collect();
    let opt_str_ok = flat_r == Some(&9) && flat_m == Some(&mut 4) && words == vec!["three", "two", "one"];

    // CStr const eval + extern "C-unwind" transmute
    let fp: unsafe extern "C-unwind" fn(i32, i32) -> i32 = add_unwind;
    let raw_ptr: *const () = fp as *const ();
    let fp2: unsafe extern "C-unwind" fn(i32, i32) -> i32 = unsafe { std::mem::transmute(raw_ptr) };
    let ffi_ok = CSTR_HELLO.to_bytes() == b"hello" && unsafe { fp2(10, 5) } == 15;

    // Arity-sensitive trait-bound closure inference
    let cb_ok = run_cb::<dyn Fn(i32) -> i32, _>(|x| x + 2, 5) == 7;

    // Entry or_insert_with tuple-container inference
    let mut map = HashMap::new();
    let entry = map.entry(1i32).or_insert_with(|| (HashSet::default(), Vec::new()));
    entry.0.insert(10u32);
    entry.1.push(20u32);
    let map_ok = map.get(&1).is_some_and(|(s, v)| s.contains(&10) && v.len() == 1);

    // &with_cx(|x| ...) coerced to &dyn Debug without forcing closure return to dyn Debug
    let dbg_ok = dbg_fmt(&with_cx(|x| x * 3));

    // Binary op closure return hint + slice::from_raw_parts hint
    let depth = || 2 * 3;
    let arr = [10u8, 20, 30];
    let sl: &[u8] = unsafe { std::slice::from_raw_parts(arr.as_ptr(), 3) };
    let bin_sl_ok = sl.len() < depth();

    // iter::repeat(MiniIdxVec::new()).take(N).collect() with competing OwnedStore::take
    struct VarIdx;
    struct FieldIdx;
    let nested_iv: MiniIdxVec<VarIdx, MiniIdxVec<FieldIdx, u32>> =
        iter::repeat(MiniIdxVec::new()).take(3usize).collect();
    let mut fake = FakeOwnedStore(vec![1i32]);
    let iv_ok = nested_iv.len() == 3 && fake.take(FakeHandle(0)) == 1;

    // BTreeMap entry + or_insert_with(Default::default).insert
    let mut bm = BTreeMap::new();
    bm.entry(2u32).or_insert_with(HashSet::default).insert(99i32);
    let bm_ok = bm.get(&2).is_some_and(|s| s.contains(&99));

    if cfg_ok && opt_str_ok && ffi_ok && cb_ok && map_ok && dbg_ok && bin_sl_ok && iv_ok && bm_ok {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn test_rustc_live_runtime_fixes() {
    run_rust_both(
        r#"
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString, OsStr, OsString};
use std::fmt;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

// 1. ArenaAllocatable<IsCopy> vs concrete IsNotCopy disambiguation
struct IsCopy;
struct IsNotCopy;
trait Allocatable<C = IsNotCopy> {
    fn tag(&self) -> u32;
}
impl<T: Copy> Allocatable<IsCopy> for T {
    fn tag(&self) -> u32 { 1 }
}
struct Features {
    items: Vec<u32>,
}
impl Allocatable<IsNotCopy> for Features {
    fn tag(&self) -> u32 { 2 + self.items.len() as u32 }
}
fn alloc_one<T: Allocatable<C>, C>(v: T) -> u32 {
    v.tag()
}

// 2. Concrete trait impl forwarding to inherent method via Deref coercion
struct RawSlice {
    data: Vec<i32>,
}
impl std::ops::Deref for RawSlice {
    type Target = [i32];
    fn deref(&self) -> &[i32] { &self.data }
}
trait InternerLike {
    fn check_args(&self, args: &RawSlice) -> i32;
}
struct MyCtxt {
    bias: i32,
}
impl MyCtxt {
    fn check_args(&self, args: &[i32]) -> i32 {
        let mut s = self.bias;
        for x in args { s += *x; }
        s
    }
}
impl InternerLike for MyCtxt {
    fn check_args(&self, args: &RawSlice) -> i32 {
        self.check_args(args)
    }
}

// 3. Scrutinee temp drops before `else` in `if let`, and `extend_scope` across `if`/`match`
struct MiniLock {
    held: Cell<bool>,
}
struct MiniGuard<'a> {
    lock: &'a MiniLock,
    val: i32,
}
impl<'a> Drop for MiniGuard<'a> {
    fn drop(&mut self) {
        self.lock.held.set(false);
    }
}
impl MiniLock {
    fn lock(&self, v: i32) -> MiniGuard<'_> {
        assert!(!self.held.get(), "lock already held");
        self.held.set(true);
        MiniGuard { lock: self, val: v }
    }
}
impl<'a> MiniGuard<'a> {
    fn get(&self) -> Option<i32> {
        if self.val > 0 { Some(self.val) } else { None }
    }
}

// 4. Static rvalue promotion of `&[Cow::Borrowed(...)]`
fn static_cows() -> &'static [Cow<'static, str>] {
    &[Cow::Borrowed("alpha"), Cow::Borrowed("beta")]
}

// 5. Prelim const eval deferral on enum array before layout resolution
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum AsciiByte {
    A = 65,
    B = 66,
    C = 67,
    D = 68,
}
const BASE_4: [AsciiByte; 4] = [AsciiByte::A, AsciiByte::B, AsciiByte::C, AsciiByte::D];

// 7. BufWriter::drop flush into shared sink
struct SharedSink(Rc<RefCell<Vec<u8>>>);
impl Write for SharedSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// 8. Enclosing impl Trait in scope (`impl fmt::Display` picks `Display::fmt` over `Debug::fmt`)
struct Sym(&'static str);
impl fmt::Debug for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DEBUG:")?;
        f.write_str(self.0)
    }
}
impl fmt::Display for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
struct SymPrinter(Sym);
impl fmt::Display for SymPrinter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = Sym(self.0.0);
        s.fmt(f)
    }
}

// 9. No auto-deref move of droppable type out of &T into by-value trait method
trait ConsumeVal {
    fn consume_tag(self) -> i32;
}
impl ConsumeVal for Vec<i32> {
    fn consume_tag(self) -> i32 { 10 + self.len() as i32 }
}
impl ConsumeVal for &Vec<i32> {
    fn consume_tag(self) -> i32 { 20 + self.len() as i32 }
}

fn main() -> i32 {
    // 1. Cow From impls + no deref-move of droppable Vec
    let pb = PathBuf::from("/tmp/x");
    let cp: Cow<'_, Path> = Cow::from(&pb);
    let os = OsString::from("hello");
    let co: Cow<'_, OsStr> = Cow::from(&os);
    let cs = CString::new("abc").unwrap();
    let cc: Cow<'_, CStr> = Cow::from(&cs);
    let v = vec![1, 2, 3];
    let r = &v;
    let cow_ok = cp.to_str() == Some("/tmp/x")
        && co.to_str() == Some("hello")
        && cc.to_bytes() == b"abc"
        && r.consume_tag() == 23
        && v.len() == 3;

    // 2. ArenaAllocatable<IsCopy> vs IsNotCopy
    let arena_ok = alloc_one(7u32) == 1 && alloc_one(Features { items: vec![1, 2, 3] }) == 5;

    // 3. Concrete trait impl forwarding to inherent method with Deref coercion
    let cx = MyCtxt { bias: 10 };
    let raw = RawSlice { data: vec![1, 2, 3] };
    let deref_fwd_ok = <MyCtxt as InternerLike>::check_args(&cx, &raw) == 16;

    // 4. Static rvalue promotion of &[Cow::Borrowed(...)]
    let sc = static_cows();
    let promo_ok = sc.len() == 2 && &*sc[0] == "alpha" && &*sc[1] == "beta";

    // 5. if let drops guard before else + extend_scope across if
    let lk = MiniLock { held: Cell::new(false) };
    let lock_ok = if let Some(x) = lk.lock(0).get() {
        x == 99
    } else {
        let g2 = lk.lock(5);
        g2.val == 5
    };
    let rc = RefCell::new(vec![10i32, 20, 30]);
    let borrowed_ref: &Vec<i32> = if lock_ok { &rc.borrow() } else { &rc.borrow() };
    let ext_ok = borrowed_ref.len() == 3 && borrowed_ref[2] == 30;

    // 6. Array destructuring assignment with droppable elements (no double-free)
    let mut a = vec![1usize, 2];
    let mut b = vec![3usize, 4, 5];
    let mut c = vec![6usize];
    [a, b, c] = [b, c, a];
    let arr_ok = a == vec![3, 4, 5] && b == vec![6] && c == vec![1, 2];

    // 7. Box<dyn DoubleEndedIterator>::by_ref() vtable ABI
    let mut boxed_it: Box<dyn DoubleEndedIterator<Item = i32>> = Box::new(vec![10, 20, 30].into_iter());
    let mut sum = 0;
    for x in boxed_it.by_ref().rev().take(2) {
        sum += x;
    }
    let dyn_it_ok = sum == 50 && boxed_it.next() == Some(10);

    // 8. Prelim const eval deferral on enum array
    let const_ok = BASE_4[0] as u8 == 65 && BASE_4[3] as u8 == 68;

    // 9. BufWriter::drop flush + into_inner
    let sink = Rc::new(RefCell::new(Vec::new()));
    {
        let mut bw = BufWriter::new(SharedSink(sink.clone()));
        bw.write_all(b"hello ").unwrap();
    }
    {
        let mut bw2 = BufWriter::new(SharedSink(sink.clone()));
        bw2.write_all(b"world").unwrap();
        let _inner = bw2.into_inner().unwrap();
    }
    let bw_ok = sink.borrow().as_slice() == b"hello world";

    // 10. Enclosing impl Display in scope
    let disp = format!("{}", SymPrinter(Sym("swap")));
    let disp_ok = disp == "swap";

    if cow_ok
        && arena_ok
        && deref_fwd_ok
        && promo_ok
        && lock_ok
        && ext_ok
        && arr_ok
        && dyn_it_ok
        && const_ok
        && bw_ok
        && disp_ok
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn test_phase24_upstream_ui_waves_abc() {
    run_rust_both(
        r#"
use std::cell::Cell;
use std::mem::{self, ManuallyDrop};
use std::ptr::addr_of;

// 1. Guard temp drop scope (lock released before arm body)
struct GuardLock { held: Cell<bool> }
struct GuardToken<'a>(&'a GuardLock, bool);
impl<'a> Drop for GuardToken<'a> {
    fn drop(&mut self) { self.0.held.set(false); }
}
impl GuardLock {
    fn lock(&self) -> GuardToken<'_> {
        assert!(!self.held.get(), "guard temp leaked into arm body");
        self.held.set(true);
        GuardToken(self, true)
    }
}

// 2. #[repr(i128)] enum with discriminant > u64::MAX
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(i128)]
enum BigDisc {
    A(Box<u64>) = 0,
    B(usize) = u64::MAX as i128 + 1,
}

// 3. DST struct destructuring & packed(2) dyn Trait
struct DstFoo<T: ?Sized> { a: u16, b: T }
trait DstBar { fn get(&self) -> usize; }
impl DstBar for usize { fn get(&self) -> usize { *self } }

#[repr(C, packed(2))]
struct PackedDyn<T: ?Sized>(u8, ManuallyDrop<T>);

struct NestedP<T: ?Sized>([u8; 32], T);
type NestedAck<T> = NestedP<NestedP<T>>;

// 4. Multiple repr(align), packed(4) reordering, niches, tagless 1-variant enum
#[repr(align(4))]
#[repr(align(16))]
#[repr(align(8))]
struct AlignMax16(i32);

#[repr(packed(4))]
struct Pack4Reorder { a: u8, b: f32, c: i64, d: u16 }
#[repr(C, packed(4))]
struct Pack4C { a: u8, b: f32, c: i64, d: u16 }

#[repr(packed)]
struct Pack1<T: Copy>(T);

enum SmallE { A = 1, B = 2, C = 3 }
enum SingleWrap<T> { V(T) }
#[repr(u8)]
enum SingleWrapU8<T> { V(T) }
#[derive(Copy, Clone)]
enum ZstBig { Tag = 0xDEADBEE }
const ZST_VAL: usize = ZstBig::Tag as usize;

#[repr(align(16))]
enum AlignEnum16 { Foo { x: u32 }, Bar { y: u32 } }
#[repr(align(4))]
enum AlsoAlignEnum16 { Foo { inner: AlignEnum16 }, Bar }

fn f32_exact() -> f32 { 9007199791611905.0 }

fn main() -> i32 {
    // 1. Match guard temp drop
    let gl = Some(GuardLock { held: Cell::new(false) });
    let guard_ok = match gl {
        Some(ref z) if z.lock().1 => z.lock().1,
        _ => false,
    };

    // 2. let-else closure capture with Copy field on non-Copy enum (no double-free)
    enum CEnum { One, Two(usize), Three(String, isize) }
    let ce = CEnum::Three(String::from("three"), 42);
    let c1 = || { let CEnum::One = ce else { return true; }; false };
    let c2 = || { let CEnum::Two(_x) = ce else { return true; }; false };
    let c3 = || { let CEnum::Three(s, _) = ce else { return false; }; s == "three" };
    let closure_ok = c1() && c2() && c3();

    // 3. #[repr(i128)] enum eq, ord, and match
    let ba = BigDisc::A(Box::new(7));
    let bb = BigDisc::B(0);
    let i128_ok = ba != bb && ba < bb && matches!(bb, BigDisc::B(0));

    // 4. Identity cast is rvalue (not lvalue)
    let mut lv = 0i32;
    let rv = &(lv as i32);
    lv = 1;
    let cast_ok = (&lv as *const i32 != rv as *const i32) && *rv == 0;

    // 5. ASCII whitespace excludes \x0b + escape_unicode + concat! + exact f32 + cast_unsigned
    let ws: Vec<&str> = "a\x0Bb c".split_ascii_whitespace().collect();
    let esc: String = '\u{10401}'.escape_unicode().collect();
    let f32_s = f32_exact().to_string();
    let cat = concat!(1, 2, 3, 4f32, 4.0, 'a', true);
    let cu: u128 = i128::cast_unsigned(-1i128);
    let str_ok = ws == vec!["a\x0Bb", "c"]
        && esc == "\\u{10401}"
        && f32_s == "9007200000000000"
        && cat == "12344.0atrue"
        && cu == u128::MAX;

    // 6. RangeInclusive size_hint + Range Debug
    let mut ri = 0u8..=255u8;
    let ri_ok = ri.size_hint() == (256, Some(256))
        && ri.next() == Some(0)
        && ri.size_hint() == (255, Some(255))
        && format!("{:?}", 0..=10) == "0..=10"
        && format!("{:?}", ..=10) == "..=10";

    // 7. DST struct destructuring + packed(2) dyn Trait + turbofish Box deref size_of_val
    let df = DstFoo { a: 0, b: 11usize };
    let df_ref: &DstFoo<dyn DstBar> = &df;
    let &DstFoo { a: _, b: ref bar } = df_ref;
    let pd = PackedDyn(0, ManuallyDrop::new(1usize));
    let pd_s: &PackedDyn<usize> = &pd;
    let pd_u: &PackedDyn<dyn Send> = pd_s;
    let off_s = unsafe { addr_of!(pd_s.1).cast::<u8>().offset_from(addr_of!(pd_s.0)) };
    let off_u = unsafe { addr_of!(pd_u.1).cast::<u8>().offset_from(addr_of!(pd_u.0)) };
    let bx: Box<NestedAck<[u8; 0]>> = Box::new(NestedP([0; 32], NestedP([0; 32], [0; 0])));
    let sz_s = mem::size_of_val::<NestedAck<_>>(&bx);
    let by: Box<NestedAck<[u8]>> = bx;
    let sz_u = mem::size_of_val::<NestedAck<_>>(&by);
    let dst_ok = bar.get() == 11
        && mem::size_of_val(pd_s) == mem::size_of_val(pd_u)
        && mem::align_of_val(pd_s) == mem::align_of_val(pd_u)
        && off_s == off_u
        && sz_s == 64
        && sz_u == 64;

    // 8. Align/packed/niche/zst-enum layouts
    let z = ZstBig::Tag;
    let layout_ok = mem::align_of::<AlignMax16>() == 16
        && mem::size_of::<Pack4Reorder>() == 16
        && mem::size_of::<Pack4C>() == 20
        && mem::size_of::<Option<SmallE>>() == 1
        && mem::size_of::<Option<(Pack1<&()>, bool)>>() == 9
        && mem::align_of::<Option<(Pack1<&()>, bool)>>() == 1
        && mem::size_of::<SingleWrap<i32>>() == 4
        && mem::size_of::<SingleWrapU8<i32>>() > 4
        && mem::size_of::<AlsoAlignEnum16>() == 16
        && ZST_VAL == 0xDEADBEE
        && (z as usize) == 0xDEADBEE;

    // 9. Thin-ref fixed-size array rest binding (`ref tail @ ..` -> `&[T; 2]`)
    let arr = ["foo", "bar", "baz"];
    let rest_ok = match arr {
        [ref first, ref tail @ ..] => {
            *first == "foo" && tail.len() == 2 && tail[0] == "bar" && tail[1] == "baz"
        }
    };

    if guard_ok
        && closure_ok
        && i128_ok
        && cast_ok
        && str_ok
        && ri_ok
        && dst_ok
        && layout_ok
        && rest_ok
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn test_phase24_x86_simd_and_assoc_supertrait_bounds() {
    run_rust_both(
        r#"
use core::arch::x86_64::*;
use core::marker::PhantomData;
use core::ops::Add;

trait MultiLane<Lanes> {
    fn to_lanes(self) -> Lanes;
    fn from_lanes(lanes: Lanes) -> Self;
}

trait Vec4Bound<M: Machine>: MultiLane<[M::Lane; 4]> + Copy {}

trait Machine: Copy {
    type Lane: Copy + MultiLane<[u32; 4]> + Add<Output = Self::Lane>;
    type Wide: Vec4Bound<Self>;

    fn vec<V, A>(self, a: A) -> V
    where
        V: MultiLane<A>,
    {
        V::from_lanes(a)
    }
}

#[derive(Copy, Clone)]
struct TagA;

#[derive(Copy, Clone)]
struct LaneVec<T>([u32; 4], PhantomData<T>);

impl<T: Copy> Add for LaneVec<T> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        LaneVec(
            [
                self.0[0] + rhs.0[0],
                self.0[1] + rhs.0[1],
                self.0[2] + rhs.0[2],
                self.0[3] + rhs.0[3],
            ],
            PhantomData,
        )
    }
}

impl<T: Copy> MultiLane<[u32; 4]> for LaneVec<T> {
    fn to_lanes(self) -> [u32; 4] {
        self.0
    }
    fn from_lanes(x: [u32; 4]) -> Self {
        LaneVec(x, PhantomData)
    }
}

#[derive(Copy, Clone)]
struct Pair2<W>([W; 2]);

// Competing 2-lane MultiLane impl (mirrors ppv-lite86 `x2<W, G>`).
impl<W: Copy> MultiLane<[W; 2]> for Pair2<W> {
    fn to_lanes(self) -> [W; 2] {
        self.0
    }
    fn from_lanes(x: [W; 2]) -> Self {
        Pair2(x)
    }
}

type WideAvx<T> = Pair2<Pair2<LaneVec<T>>>;

impl<T: Copy> MultiLane<[LaneVec<T>; 4]> for WideAvx<T> {
    fn to_lanes(self) -> [LaneVec<T>; 4] {
        [self.0[0].0[0], self.0[0].0[1], self.0[1].0[0], self.0[1].0[1]]
    }
    fn from_lanes(x: [LaneVec<T>; 4]) -> Self {
        Pair2([Pair2([x[0], x[1]]), Pair2([x[2], x[3]])])
    }
}

#[derive(Copy, Clone)]
struct AvxMach<T>(PhantomData<T>);

impl<T: Copy> Vec4Bound<AvxMach<T>> for WideAvx<T> {}

impl<T: Copy> Machine for AvxMach<T> {
    type Lane = LaneVec<T>;
    type Wide = WideAvx<T>;
}

fn make_wide<Mach: Machine>(a: Mach::Lane, b: Mach::Lane) -> Mach::Wide {
    Mach::Wide::from_lanes([a, b, a, b])
}

fn run_mach<Mach: Machine>(m: Mach, base: Mach::Lane) -> u32 {
    // 1. Generic Add default Rhs=Self rhs_has inference (`base + incr`).
    let incr = m.vec([1u32, 2, 3, 4]);
    let sum = base + incr;

    // 2. Transitive supertrait bound args on associated type (`Mach::Wide: MultiLane<[Mach::Lane; 4]>`),
    //    including local initialized from helper returning `Mach::Wide` (`sd.to_lanes()[0]`).
    let k = m.vec([10u32, 20, 30, 40]);
    let sd = make_wide::<Mach>(sum, k);
    let lane0: Mach::Lane = sd.to_lanes()[0];
    let lanes = sd.to_lanes();
    lane0.to_lanes()[0] + lanes[1].to_lanes()[1]
}

fn find_tools_patterns(arch: u8, emu: bool, raw: &str) -> i32 {
    // 3. Match arm array-ref vs slice-ref LUB coercion.
    let hosts = match arch {
        0 => &["X86"],
        1 => &["X64"],
        2 => {
            if emu {
                &["ARM64", "X64", "X86"][..]
            } else {
                &["ARM64", "X86"]
            }
        }
        _ => return 0,
    };
    // 4. core::iter::once_with + flatten chained onto typed iterator inferring nested `None`.
    let extra: Vec<(usize, Option<u32>)> = core::iter::once((hosts.len(), Some(1u32)))
        .chain(core::iter::once_with(|| Some((hosts.len() + 1, None))).flatten())
        .collect();
    // 5. Shadowing `let Some(val) = val else { ... }` propagating `val > max_vers` back to `.parse().ok()`.
    let mut max_vers = 10;
    for s in [raw] {
        let val = Some(s).and_then(|x| x.trim_start_matches('v').replace('.', "").parse().ok());
        let Some(val) = val else { continue };
        if val > max_vers {
            max_vers = val;
        }
    }
    max_vers + (extra[0].0 as i32) + if extra.len() == 2 && extra[1].1.is_none() { 0 } else { 100 }
}

fn partial_array_from_fn<const N: usize>(xs: &[u32]) -> u32 {
    let mut it = xs.iter().copied();
    let mut input: [_; N] = core::array::from_fn(|_| it.next().unwrap());
    let mut sum = 0u32;
    for s in input[..N].iter() {
        sum += *s;
    }
    input[0] = sum;
    input[0]
}

fn main() -> i32 {
    let m: AvxMach<TagA> = AvxMach(PhantomData);
    let base: LaneVec<TagA> = m.vec([11u32, 0, 0, 0]);
    let mach_res = run_mach(m, base); // (11 + 1) + 20 = 32
    let ft_ok = find_tools_patterns(2, false, "v1.4") == 16
        && find_tools_patterns(2, true, "v2.0") == 23
        && find_tools_patterns(0, false, "v0.5") == 11;

    let simd_ok = unsafe {
        _mm256_zeroupper();
        let a = _mm_set_epi32(4, 3, 2, 1);
        let ins = _mm_insert_epi32(a, 99, 2);
        let mv = _mm_move_epi64(ins);
        let eq64 = _mm_cmpeq_epi64(_mm_set_epi64x(7, 5), _mm_set_epi64x(9, 5));
        let eq16 = _mm_cmpeq_epi16(_mm_set_epi16(1, 2, 3, 4, 5, 6, 7, 8), _mm_set_epi16(1, 0, 3, 0, 5, 0, 7, 8));
        let pk = _mm_packus_epi16(
            _mm_set_epi16(300, -5, 10, 20, 30, 40, 50, 60),
            _mm_set_epi16(0, 1, 2, 3, 4, 5, 6, 7),
        );
        let shl = _mm_shufflelo_epi16(_mm_set_epi16(8, 7, 6, 5, 4, 3, 2, 1), 0b00_01_10_11);
        let shh = _mm_shufflehi_epi16(_mm_set_epi16(8, 7, 6, 5, 4, 3, 2, 1), 0b00_01_10_11);
        let ulo32 = _mm_unpacklo_epi32(_mm_set_epi32(4, 3, 2, 1), _mm_set_epi32(40, 30, 20, 10));
        let uhi32 = _mm_unpackhi_epi32(_mm_set_epi32(4, 3, 2, 1), _mm_set_epi32(40, 30, 20, 10));
        let avx_a = _mm256_set_epi32(8, 7, 6, 5, 4, 3, 2, 1);
        let avx_b = _mm256_set_epi32(80, 70, 60, 50, 40, 30, 20, 10);
        let avx_ulo32 = _mm256_unpacklo_epi32(avx_a, avx_b);
        let avx_uhi32 = _mm256_unpackhi_epi32(avx_a, avx_b);
        let avx_ulo64 = _mm256_unpacklo_epi64(
            _mm256_set_epi64x(4, 3, 2, 1),
            _mm256_set_epi64x(40, 30, 20, 10),
        );
        let avx_uhi64 = _mm256_unpackhi_epi64(
            _mm256_set_epi64x(4, 3, 2, 1),
            _mm256_set_epi64x(40, 30, 20, 10),
        );
        _mm_extract_epi32(ins, 2) == 99
            && _mm_extract_epi32(mv, 1) == 2
            && _mm_extract_epi32(mv, 2) == 0
            && _mm_extract_epi64(eq64, 0) == -1
            && _mm_extract_epi64(eq64, 1) == 0
            && _mm_extract_epi16(eq16, 0) == 0xFFFF
            && _mm_extract_epi16(eq16, 2) == 0
            && _mm_extract_epi8(pk, 6) == 0
            && _mm_extract_epi8(pk, 7) == 255
            && _mm_extract_epi8(pk, 8) == 7
            && _mm_extract_epi16(shl, 0) == 4
            && _mm_extract_epi16(shl, 4) == 5
            && _mm_extract_epi16(shh, 4) == 8
            && _mm_extract_epi16(shh, 0) == 1
            && _mm_extract_epi32(ulo32, 1) == 10
            && _mm_extract_epi32(uhi32, 3) == 40
            && _mm256_extract_epi32(avx_ulo32, 5) == 50
            && _mm256_extract_epi32(avx_uhi32, 7) == 80
            && _mm256_extract_epi64(avx_ulo64, 3) == 30
            && _mm256_extract_epi64(avx_uhi64, 3) == 40
            && _mm256_extract_epi64(_mm256_mul_epu32(avx_a, avx_b), 0) == 10
            && _mm256_extract_epi32(_mm256_zextsi128_si256(a), 0) == 1
            && _mm256_extract_epi32(_mm256_zextsi128_si256(a), 4) == 0
            && _mm_cmpeq_epu8_mask(_mm_set1_epi8(7), _mm_set1_epi8(7)) == 0xFFFF
            && {
                let z0 = _mm512_set4_epi32(4, 3, 2, 1);
                let z1 = _mm512_setr_epi32(
                    10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
                );
                let z_ins = _mm512_inserti32x4(_mm512_zextsi128_si512(a), a, 2);
                let z_hi = _mm512_extracti64x4_epi64(z_ins, 1);
                let z_lo = _mm512_castsi512_si256(z1);
                let z_perm = _mm512_permutexvar_epi32(z0, z1);
                let z_tern = _mm512_ternarylogic_epi32(z0, z1, z0, 0x96);
                let z_vnni = _mm512_dpbusd_epi32(
                    _mm512_setzero_si512(),
                    _mm512_set_epi8(
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 4, 5,
                    ),
                    _mm512_set_epi8(
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 10, 10, 10, 10,
                    ),
                );
                let mut buf512 = [0u8; 64];
                _mm512_storeu_si512(buf512.as_mut_ptr().cast::<__m512i>(), z_vnni);
                let reloaded = _mm512_loadu_si512(buf512.as_ptr().cast::<__m512i>());
                let eq64m = _mm512_cmpeq_epu8_mask(z_vnni, reloaded);
                _mm256_extract_epi32(z_hi, 0) == 1
                    && _mm256_extract_epi32(z_lo, 0) == 10
                    && _mm256_extract_epi32(_mm512_castsi512_si256(z_perm), 0) == 11
                    && _mm256_extract_epi32(_mm512_castsi512_si256(z_tern), 0) == 10
                    && _mm256_extract_epi32(_mm512_castsi512_si256(reloaded), 0) == 140
                    && eq64m == u64::MAX
            }
    };
    let mut asm_ref = 0u64;
    if false {
        unsafe {
            core::arch::asm!("", in(reg) &mut asm_ref, options(nostack, nomem));
        }
    }
    let arr_ok = partial_array_from_fn::<3>(&[10, 20, 12]) == 42;

    if mach_res == 32 && ft_ok && simd_ok && arr_ok && asm_ref == 0 { 42 } else { 1 }
}
"#,
        42,
    );
}

#[test]
fn test_phase24_self_compile_inference_regressions_v2() {
    run_rust_both(
        r#"
use std::collections::BTreeMap;

struct Stamped<T>(T);
impl<T> From<T> for Stamped<T> {
    fn from(v: T) -> Self { Stamped(v) }
}
struct Wrap { f32s: Stamped<Vec<bool>> }
struct Out { f32: Vec<bool> }
fn f_stamped_if(out: Out, empty: bool) -> Wrap {
    let out_f32 = if empty && out.f32.iter().all(|&b| !b) {
        Vec::new()
    } else {
        let mut f = out.f32;
        if f.capacity() > f.len() + (f.len() >> 3) {
            f.shrink_to_fit();
        }
        f
    };
    Wrap { f32s: out_f32.into() }
}

fn sum_slice(s: &[i64]) -> i64 {
    let mut acc = 0i64;
    for &x in s { acc += x; }
    acc
}
fn f_take_slice(mut v: Vec<i64>) -> i64 {
    sum_slice(&core::mem::take(&mut v))
}

fn fn_rename(s: &String) -> Option<(&str, &String)> { Some((s.as_str(), s)) }
fn emit<'p>(m: &BTreeMap<&str, &'p String>, k: &'p str) -> &'p str {
    m.get(k).map_or(k, |&n| n.as_str())
}
fn f_btreemap_extend_non_copy(v: &[String]) -> usize {
    let mut renamed = BTreeMap::new();
    for s in v {
        renamed.extend(fn_rename(s));
    }
    emit(&renamed, "hi").len()
}

fn f_map_untyped_eq(image: &[u8]) -> Option<u32> {
    let u32_at =
        |o: usize| (image.get(o..o + 4)).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if u32_at(0) == Some(0xfeed_facf) {
        return Some(1);
    }
    u32_at(0)
}

struct Sec { name: String, offset: u64 }
fn f_closure_ref_add(sections: &[Sec], text_carve: &[(u64, u64, u64, String)]) -> u64 {
    let base = |name: &str| {
        (sections.iter())
            .find(|s| s.name == name)
            .map_or(0, |s| s.offset)
    };
    let carve: Vec<(u64, u64, u64)> = (text_carve.iter())
        .map(|(lo, hi, at, name)| (*lo, *hi, base(name) + at))
        .collect();
    base(".text") + carve[0].2
}

fn get(op: u32) -> i128 { op as i128 }
fn f_shadowed_get(w: u8, bytes: u8) -> i128 {
    let get = |i: usize| (i as i128) + i128::from(w);
    let lanes = (0..usize::from(bytes / w)).map(get);
    lanes.sum()
}

fn chain(_x: u32) -> Option<Vec<u32>> { None }
struct Layout { chain_of: Vec<u32> }
impl Layout {
    fn new(n: usize) -> Self {
        let mut chain_of = vec![0; n];
        let mut chain = 0;
        for b in 0..n {
            chain += 1;
            chain_of[b] = chain;
        }
        Layout { chain_of }
    }
}

fn main() -> i32 {
    let w = f_stamped_if(Out { f32: vec![true, false] }, false);
    let s1 = f_take_slice(vec![10, 20, 12]);
    let names = vec![String::from("hi")];
    let s2 = f_btreemap_extend_non_copy(&names);
    let bytes = 0xfeed_facfu32.to_le_bytes();
    let s3 = f_map_untyped_eq(&bytes).unwrap_or(0);
    let secs = vec![Sec { name: String::from(".text"), offset: 100 }];
    let carves = vec![(0u64, 4u64, 5u64, String::from(".text"))];
    let s4 = f_closure_ref_add(&secs, &carves);
    let s5 = f_shadowed_get(2, 8);
    let lay = Layout::new(3);
    if w.f32s.0.len() == 2 && s1 == 42 && s2 == 2 && s3 == 1 && s4 == 205 && s5 == 14 && lay.chain_of[2] == 3 {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn flowey_sema_and_track_caller() {
    run_rust_both(
        r#"
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::panic::Location;
use std::pin::Pin;

fn pin_unsized_sum(mut buf: [u8; 3]) -> u8 {
    let mut p: Pin<&mut [u8]> = Pin::new(&mut buf[..]);
    let p2 = p.as_mut();
    let s: &[u8] = p2.as_ref().get_ref();
    s[0] + s[1] + s[2]
}

fn join_os_strings(parts: &[OsString]) -> OsString {
    parts.join(OsStr::new(":"))
}

fn call_fnonce<F: FnOnce(u32) -> u32>(f: F, x: u32) -> u32 {
    f(x)
}

fn dyn_fn_box_ref() -> u32 {
    let f: Box<dyn Fn(u32) -> u32> = Box::new(|x| x + 7);
    call_fnonce(&f, 35)
}

fn btree_entry_and_cloned(flag: bool) -> (usize, Option<u32>, Option<u32>) {
    let mut m = BTreeMap::new();
    m.entry(1u32).or_insert(Vec::new()).push(10u32);
    let mut vmap = BTreeMap::new();
    vmap.insert(1u32, 42u32);
    let cloned = vmap.get(&1u32).cloned();
    let (a, b) = flag.then(|| (11u32, 22u32)).unzip();
    let name: Option<String> = Some(String::from("ok"));
    let mut shadow_len = 0usize;
    if let Some(name) = name {
        shadow_len = name.len();
    }
    (m[&1u32].len() + shadow_len, cloned, a.zip(b).map(|(x, y)| x + y))
}

#[track_caller]
fn tc_leaf() -> u32 {
    Location::caller().line()
}

#[track_caller]
fn tc_generic<T>(_x: T) -> u32 {
    tc_leaf()
}

fn tc_in_closure() -> u32 {
    let f = || tc_leaf();
    f()
}

fn main() -> i32 {
    let ps = pin_unsized_sum([10, 20, 12]);
    let joined = join_os_strings(&[OsString::from("a"), OsString::from("b")]);
    let df = dyn_fn_box_ref();
    let (n, cl, unz) = btree_entry_and_cloned(true);

    let l_direct = Location::caller().line();
    let l_leaf = tc_leaf();
    let l_gen = tc_generic(123u32);
    let l_clos = tc_in_closure();
    let l_after = tc_leaf();

    if ps == 42
        && joined == OsString::from("a:b")
        && df == 42
        && n == 3
        && cl == Some(42)
        && unz == Some(33)
        && l_leaf == l_direct + 1
        && l_gen == l_direct + 2
        && l_clos < l_direct
        && l_after == l_direct + 4
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn flowey_linux_and_windows_regressions() {
    run_rust_both(
        r#"
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::net::IpAddr;

#[derive(Copy, Clone, PartialEq, Eq)]
struct Handle(*mut core::ffi::c_void);
impl Handle {
    const NULL: Self = Self(core::ptr::null_mut());
    const INVALID: Self = Self(-1isize as _);
}

#[repr(C)]
struct FileTime {
    lo: u32,
    hi: u32,
}

struct Uid(u32);
struct UserInner {
    uid: Uid,
    name: String,
}
impl UserInner {
    fn new(uid: Uid, name: String) -> Self {
        Self { uid, name }
    }
}

unsafe fn read_ft(p: *mut FileTime) -> u32 {
    unsafe { (*p).lo }
}
unsafe fn write_count(out: *mut u32) -> Result<(), ()> {
    unsafe { *out = 7; }
    Ok(())
}
fn add_one(v: u32) -> u32 {
    v + 1
}

fn main() -> i32 {
    let data: &[u8] = b"123 (my (prog)) R";
    let mut it1 = data.splitn(2, |&b| b == b' ');
    let p0 = it1.next().unwrap();
    let mut it2 = it1.next().unwrap().rsplitn(2, |&b| b == b')');
    let tail = it2.next().unwrap();
    let head = it2.next().unwrap();

    let mut mut_buf = *b"a:b:c";
    let mut it3 = mut_buf.rsplitn_mut(2, |&b| b == b':');
    let m0 = it3.next().unwrap().len();
    let m1 = it3.next().unwrap().len();

    let br = BufReader::new(&b"one\ntwo\n"[..]);
    let lines: Vec<Vec<u8>> = br.split(b'\n').map(|r| r.unwrap()).collect();

    let mut users_map = HashMap::with_capacity(4);
    for raw in ["alice:1", "bob:2"] {
        let mut sp = raw.split(':');
        let name = sp.next().unwrap();
        let uid: u32 = sp.next().unwrap().parse().unwrap();
        users_map.insert(name.into(), Uid(uid));
    }
    let mut users = Vec::new();
    for (name, uid) in users_map {
        users.push(UserInner::new(uid, name));
    }

    let mut ft = unsafe { core::mem::zeroed() };
    let ft_lo = unsafe { read_ft(&mut ft as *mut FileTime) };

    let ip4 = IpAddr::from(0x01020304u32.to_ne_bytes());
    let ip6 = IpAddr::from([0u8; 16]);
    let ip6b = IpAddr::from([0u16; 8]);

    let mut hc = 0;
    let opt_hc: Option<usize> = unsafe {
        if let Err(_) = write_count(&mut hc) {
            None
        } else {
            Some(hc as _)
        }
    };

    let p = core::ptr::null_mut() as *mut u16;
    let raw_u32: u32 = 41;
    let bytes = raw_u32.to_ne_bytes();
    let from_raw = add_one(unsafe {
        core::slice::from_raw_parts(bytes.as_ptr() as *const _, 1)[0]
    });

    let m_inv = match Handle(-1isize as *mut core::ffi::c_void) {
        Handle::NULL | Handle::INVALID => 1,
        _ => 2,
    };
    let m_val = match Handle(16usize as *mut core::ffi::c_void) {
        Handle::NULL | Handle::INVALID => 1,
        _ => 2,
    };

    if p0 == b"123"
        && tail == b" R"
        && head == b"(my (prog)"
        && m0 == 1
        && m1 == 3
        && lines.len() == 2
        && lines[0] == b"one"
        && users.len() == 2
        && ft_lo == 0
        && ip4.is_ipv4()
        && ip6.is_ipv6()
        && ip6b.is_ipv6()
        && opt_hc == Some(7)
        && p.is_null()
        && from_raw == 42
        && m_inv == 1
        && m_val == 2
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn cli_tui_phase26_macos_regressions() {
    run_rust_both(
        r#"
use core::fmt;
use core::ops::Deref;
use std::cell::Cell;
use std::io::{Cursor, Write};
use std::sync::{Arc, Weak};

// 1. Display + Deref<Target = str> `.to_string()` must dispatch to Display, not str::to_string.
struct TaggedStr(String);
impl Deref for TaggedStr {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl fmt::Display for TaggedStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.0)
    }
}

// 2. pub use Trait as _; re-export.
mod trait_mod {
    pub trait Ext {
        fn doubled(&self) -> i32;
    }
    impl Ext for i32 {
        fn doubled(&self) -> i32 {
            *self * 2
        }
    }
}
mod reexport_mod {
    pub use super::trait_mod::Ext as _;
}

// 3. macro_rules! :expr hygiene with match-arm Err(e) shadowing (no double-free).
struct DropErr<'a>(&'a Cell<i32>);
impl<'a> Drop for DropErr<'a> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
macro_rules! alt_chain {
    ($err:expr, $next:expr) => {
        match $next {
            Ok(v) => Ok(v),
            Err(e) => {
                let _prev = $err;
                Err(e)
            }
        }
    };
}
fn run_alt_hygiene<'a>(c: &'a Cell<i32>) -> Result<i32, DropErr<'a>> {
    let first: Result<i32, DropErr<'a>> = Err(DropErr(c));
    match first {
        Ok(v) => Ok(v),
        Err(e) => alt_chain!(e, Err(DropErr(c))),
    }
}

// 4. Nested Result closure + .or_raise() + seeded/unseeded (_, u32) tuple.
struct Chunks;
struct Msg;
struct ErrWrap;
struct IoErr;
struct Handle;
impl Msg {
    fn raise(self) -> ErrWrap {
        ErrWrap
    }
}
trait OrRaise<T> {
    fn or_raise(self, f: impl FnOnce() -> Msg) -> Result<T, ErrWrap>;
}
impl<T, E> OrRaise<T> for Result<T, E> {
    fn or_raise(self, _f: impl FnOnce() -> Msg) -> Result<T, ErrWrap> {
        match self {
            Ok(v) => Ok(v),
            Err(_) => Err(ErrWrap),
        }
    }
}
impl Chunks {
    fn validated<T>(&self, f: impl FnOnce(usize) -> T) -> Result<T, ErrWrap> {
        Ok(f(12))
    }
}
impl Handle {
    fn write_all(&mut self, _d: &[u8]) -> Result<(), IoErr> {
        Ok(())
    }
    fn with_mut<T>(&mut self, f: impl FnOnce(&mut Handle) -> T) -> Result<T, IoErr> {
        Ok(f(self))
    }
}
fn nested_or_raise_checks(c: &Chunks, h: &mut Handle) -> Result<u32, ErrWrap> {
    let fan: usize = c
        .validated(|x| {
            if x == 0 {
                return Err(Msg.raise());
            }
            Ok(x)
        })?
        .or_raise(|| Msg)?;
    let (a, b): (_, u32) = c
        .validated(|x| {
            if x == 0 {
                return Err(Msg.raise());
            }
            Ok((x, x.try_into().expect("fit")))
        })?
        .or_raise(|| Msg)?;
    h.with_mut(|f| f.write_all(b"ok"))
        .or_raise(|| Msg)?
        .or_raise(|| Msg)?;
    Ok(fan as u32 + a as u32 + b)
}

// 5. RPIT early `return Err(e).with_context(...)` before `Ok(iter)`.
trait WithCtx<T> {
    fn with_context(self, f: impl FnOnce() -> &'static str) -> Result<T, &'static str>;
}
impl<T, E> WithCtx<T> for Result<T, E> {
    fn with_context(self, f: impl FnOnce() -> &'static str) -> Result<T, &'static str> {
        match self {
            Ok(v) => Ok(v),
            Err(_) => Err(f()),
        }
    }
}
fn rpit_early_ctx(fail: bool) -> Result<impl Iterator<Item = i32>, &'static str> {
    if fail {
        return Err(0u8).with_context(|| "failed");
    }
    Ok([1, 2, 3].into_iter())
}

// 6. `.collect::<AliasResult<Vec<_>>>().ok()?`
type AliasRes<T> = Result<T, &'static str>;
fn collect_alias_ok(xs: &[&str]) -> Option<Vec<u32>> {
    let parsed = xs
        .iter()
        .map(|s| s.parse::<u32>().map_err(|_| "bad"))
        .collect::<AliasRes<Vec<_>>>()
        .ok()?;
    Some(parsed)
}

fn static_ref_num() -> &'static i32 {
    &42
}

fn write_dyn(w: &mut dyn Write) -> usize {
    w.write(b"abc").unwrap()
}

fn main() -> i32 {
    use reexport_mod::*;

    let tagged = TaggedStr(String::from("hi"));
    let disp_s = tagged.to_string();

    let fptr = (|x: i32| x + 5) as fn(i32) -> i32;

    let drops = Cell::new(0);
    {
        let _r = run_alt_hygiene(&drops);
    }

    let utf8 = "a\u{00e9}b";
    let bad_slice = utf8.get(1..2);
    let ok_slice = utf8.get(1..3);

    let sep = '\u{27e6}';
    let joined = format!("foo{sep}bar{sep}baz");
    let sp: Vec<&str> = joined.split(sep).collect();
    let spn: Vec<&str> = joined.splitn(2, sep).collect();
    let rsp: Vec<&str> = joined.rsplit(sep).collect();
    let rspn: Vec<&str> = joined.rsplitn(2, sep).collect();

    let kana_alpha = '\u{30fc}'.is_alphabetic();

    let arc = Arc::new(99i32);
    let weak = Arc::downgrade(&arc);
    let raw = Weak::into_raw(weak);
    let weak2 = unsafe { Weak::from_raw(raw) };
    let upgraded = weak2.upgrade().map(|a| *a).unwrap_or(0);

    let big: u128 = 0x1234_5678_9abc_def0_0000_0000_0000_00ff;
    let hex_lo = format!("{:x}", big);
    let hex_hi = format!("{:X}", 255u128);
    let oct_s = format!("{:o}", 64u128);
    let bin_s = format!("{:b}", 10u128);

    let s_owned = String::from("deref_cast");
    let s_ref = &s_owned as &str;

    let mut cur = Cursor::new(Vec::<u8>::new());
    let wn = write_dyn(&mut cur);
    let mut v = Vec::new();
    v.extend(b"xyz");

    let mut opt_sum = 0i32;
    for (opt, k) in vec![(None, 1i32), (Some(10i32), 2i32)] {
        opt_sum += opt.unwrap_or(0) + k;
    }

    let c = Chunks;
    let mut h = Handle;
    let cg_sum = nested_or_raise_checks(&c, &mut h).unwrap_or(0);
    let rpit_sum: i32 = rpit_early_ctx(false).unwrap().sum();
    let rpit_err = rpit_early_ctx(true).is_err();
    let col_ok = collect_alias_ok(&["10", "20"]).unwrap_or_default();

    if disp_s == "[hi]"
        && 21i32.doubled() == 42
        && fptr(37) == 42
        && drops.get() == 2
        && bad_slice.is_none()
        && ok_slice == Some("\u{00e9}")
        && sp == vec!["foo", "bar", "baz"]
        && spn == vec!["foo", &format!("bar{sep}baz")]
        && rsp == vec!["baz", "bar", "foo"]
        && rspn == vec!["baz", &format!("foo{sep}bar")]
        && kana_alpha
        && upgraded == 99
        && hex_lo == "123456789abcdef000000000000000ff"
        && hex_hi == "FF"
        && oct_s == "100"
        && bin_s == "1010"
        && *static_ref_num() == 42
        && s_ref == "deref_cast"
        && wn == 3
        && cur.into_inner() == b"abc"
        && v == b"xyz"
        && opt_sum == 13
        && cg_sum == 36
        && rpit_sum == 6
        && rpit_err
        && col_ok == vec![10, 20]
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn cli_tui_phase26_cross_platform_regressions() {
    run_rust_both(
        r#"
use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::ffi::{CString, OsString};
use std::hash::{BuildHasherDefault, Hasher};
use std::marker::PhantomData;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

#[repr(align(128))]
struct CachePadded<T>(T);

trait Val {
    fn val(&self) -> u64;
}
impl Val for CachePadded<u64> {
    fn val(&self) -> u64 { self.0 }
}

// Competing foreign `Extend` impl on `Vec<u8>` (encode_unicode pattern).
struct ForeignChar(u8);
impl Extend<ForeignChar> for Vec<u8> {
    fn extend<T: IntoIterator<Item = ForeignChar>>(&mut self, iter: T) {
        for c in iter {
            self.push(c.0);
        }
    }
}

// Generic type alias trait impl specificity (ppv-lite86 MultiLane pattern).
trait MultiLane<L> {
    fn to_lanes(self) -> L;
}
#[derive(Copy, Clone)]
struct Pair<W, G>([W; 2], PhantomData<G>);
#[derive(Copy, Clone)]
struct Lane(u32);
#[derive(Copy, Clone)]
struct Half<NI>([Lane; 2], PhantomData<NI>);
#[derive(Copy, Clone)]
struct TagG0;
type Quad<NI> = Pair<Half<NI>, TagG0>;

impl<W: Copy, G> MultiLane<[W; 2]> for Pair<W, G> {
    fn to_lanes(self) -> [W; 2] { self.0 }
}
impl<NI: Copy> MultiLane<[Lane; 4]> for Quad<NI> {
    fn to_lanes(self) -> [Lane; 4] {
        [self.0[0].0[0], self.0[0].0[1], self.0[1].0[0], self.0[1].0[1]]
    }
}

// Unbound generic return in `match transmute(...)` inferred from sibling arm (rustix pattern).
fn fallback_fn(x: i32) -> i32 { x + 5 }
fn pick_fn(p: usize) -> i32 {
    let f = unsafe {
        match core::mem::transmute(p) {
            Some(callee) => callee,
            None => fallback_fn as fn(i32) -> i32,
        }
    };
    f(37)
}

// Early `let Ok(..) = .. else { return Vec::new() }` before tail `Vec` (sysinfo pattern).
fn fill_entries(x: i32, out: &mut Vec<i32>) {
    out.push(x * 2);
}
fn map_entries(xs: Vec<Result<i32, ()>>) -> Vec<i32> {
    xs.into_iter()
        .map(|entry| {
            let Ok(entry) = entry else { return Vec::new() };
            let mut entries = Vec::new();
            fill_entries(entry, &mut entries);
            entries
        })
        .flatten()
        .collect()
}

// Turbofish `.get::<Unit>()` inside closure must not be hijacked by `Cell::get`.
struct UnitW;
#[derive(Copy, Clone)]
struct Qty(f32);
impl Qty {
    fn get<U>(self) -> f32 { self.0 }
}

// `Vec::with_capacity` + `IntHashMap::default()` alias (bottom intel.rs pattern).
#[derive(Default)]
struct IntHasher<T>(PhantomData<T>);
impl<T> Hasher for IntHasher<T> {
    fn finish(&self) -> u64 { 0 }
    fn write(&mut self, _: &[u8]) {}
}
type IntHasherState<K> = BuildHasherDefault<IntHasher<K>>;
type IntHashMap<K, V> = HashMap<K, V, IntHasherState<K>>;

#[derive(Clone, Copy)]
struct Driver;
impl Driver {
    fn compute(&self) -> u32 { 7 }
}

fn build_int_maps() -> usize {
    let mut proc_vec = Vec::with_capacity(2);
    let devs = [(Driver, vec![1u8])];
    for (_k, driver) in devs.into_iter().flat_map(|(d, v)| v.into_iter().map(move |x| (x, d))) {
        let mut procs_map = IntHashMap::default();
        let gu = driver.compute();
        procs_map.insert(1i32, (9u64, gu));
        proc_vec.push(procs_map);
    }
    proc_vec.len()
}

// `Either::Left` / `Either::Right` bound to local then returned in tuple (bottom nvidia.rs pattern).
enum Either2<L, R> {
    Left(L),
    Right(R),
}
impl<L: Iterator<Item = i32>, R: Iterator<Item = i32>> Iterator for Either2<L, R> {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        match self {
            Either2::Left(l) => l.next(),
            Either2::Right(r) => r.next(),
        }
    }
}
fn pick_either_tuple(flag: bool) -> (impl Iterator<Item = i32>, usize) {
    let (it, n): (_, usize) = if flag {
        let devices = Either2::Left([10i32, 20].into_iter());
        (devices, 2usize)
    } else {
        let devices = Either2::Right([3i32, 4, 5].into_iter().map(|x| x * 2));
        (devices, 3usize)
    };
    (it, n)
}

fn box_err_from_fmt() -> Result<(), Box<dyn Error>> {
    let tag = "boom";
    Err(Box::from(format!("err: {tag}")))
}

fn uppercase_first(s: &mut str) {
    if let Some(r) = s.get_mut(0..1) {
        r.make_ascii_uppercase();
    }
}

fn main() -> i32 {
    // 1. Over-aligned 128-byte heap allocations across Box, Box<dyn>, Vec, VecDeque, Arc, Rc.
    let bx = Box::new(CachePadded(11u64));
    let bx_aligned = ((&*bx as *const CachePadded<u64>) as usize) % 128 == 0;
    let bx_dyn: Box<dyn Val> = Box::new(CachePadded(22u64));
    let dyn_ok = bx_dyn.val() == 22;
    let mut v_al: Vec<CachePadded<u64>> = Vec::with_capacity(2);
    v_al.push(CachePadded(1));
    v_al.push(CachePadded(2));
    v_al.push(CachePadded(3));
    v_al.shrink_to_fit();
    let vec_aligned = (v_al.as_ptr() as usize) % 128 == 0 && v_al.len() == 3;
    let mut dq: VecDeque<CachePadded<u64>> = VecDeque::with_capacity(2);
    dq.push_back(CachePadded(4));
    dq.push_back(CachePadded(5));
    let dq_aligned = ((&dq[0] as *const CachePadded<u64>) as usize) % 128 == 0;
    let arc_al = Arc::new(CachePadded(33u64));
    let arc_aligned = ((&*arc_al as *const CachePadded<u64>) as usize) % 128 == 0;
    let rc_al = Rc::new(CachePadded(44u64));
    let rc_aligned = ((&*rc_al as *const CachePadded<u64>) as usize) % 128 == 0;

    // 2. slice::as_rchunks / as_rchunks_mut.
    let mut nums = [1u32, 2, 3, 4, 5];
    let (rem, chunks) = nums.as_rchunks::<2>();
    let rchunks_ok = rem == &[1] && chunks == &[[2, 3], [4, 5]];
    let (rem_m, chunks_m) = nums.as_rchunks_mut::<2>();
    rem_m[0] = 9;
    chunks_m[1][1] = 8;
    let rchunks_mut_ok = nums == [9, 2, 3, 4, 8];

    // 3. str::get_mut, make_ascii_uppercase/lowercase, and &mut String -> &mut str coercion.
    let mut label = String::from("hello");
    uppercase_first(&mut label);
    let mut lower = String::from("AbC");
    lower.as_mut_str().make_ascii_lowercase();
    let str_ok = label == "Hello" && lower == "abc";

    // 4. PathBuf::as_mut_os_string, OsString::extend, From<CString> for Vec<u8>.
    let mut pb = PathBuf::from("dir");
    pb.as_mut_os_string().push("_ext");
    let mut os = OsString::from("a");
    os.extend([OsString::from("b"), OsString::from("c")]);
    let cs = CString::new("xyz").unwrap();
    let cbytes: Vec<u8> = cs.into();
    let ffi_ok = pb.to_str() == Some("dir_ext") && os == "abc" && cbytes == b"xyz";

    // 5. Box::from(format!(...)) -> Box<dyn Error>.
    let err_ok = box_err_from_fmt().unwrap_err().to_string() == "err: boom";

    // 6. Vec<u8>::extend with untyped repeat(0).
    let mut dst: Vec<u8> = vec![1];
    dst.extend(core::iter::repeat(0).take(3));
    let ext_ok = dst == vec![1, 0, 0, 0];

    // 7. Generic type alias trait impl specificity.
    let q: Quad<()> = Pair([Half([Lane(1), Lane(2)], PhantomData), Half([Lane(3), Lane(4)], PhantomData)], PhantomData);
    let lanes = q.to_lanes();
    let lane_sum = lanes[0].0 + lanes[1].0 + lanes[2].0 + lanes[3].0;

    // 8. match transmute(...) inferred from sibling arm.
    let fn_res = pick_fn(0);

    // 9. Early let-else return Vec::new() inside closure.
    let mapped = map_entries(vec![Err(()), Ok(5), Ok(6)]);

    // 10. Turbofish .get::<UnitW>() inside Option::map closure.
    let q_ok = Some(Qty(5.0f32))
        .map(|p| if p.get::<UnitW>() < 10.0 { Qty(0.0) } else { p })
        .unwrap()
        .0 == 0.0;

    // 11. Vec::with_capacity + IntHashMap::default().
    let im_len = build_int_maps();

    // 12. Either2::Left/Right bound in tuple branches.
    let (it0, n0) = pick_either_tuple(true);
    let (it1, n1) = pick_either_tuple(false);
    let e_ok = n0 == 2 && it0.sum::<i32>() == 30 && n1 == 3 && it1.sum::<i32>() == 24;

    if bx_aligned
        && dyn_ok
        && vec_aligned
        && dq_aligned
        && arc_aligned
        && rc_aligned
        && rchunks_ok
        && rchunks_mut_ok
        && str_ok
        && ffi_ok
        && err_ok
        && ext_ok
        && lane_sum == 10
        && fn_res == 42
        && mapped == vec![10, 12]
        && q_ok
        && im_len == 1
        && e_ok
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );

    // Cross-target x86_64 Linux codegen: SIMD intrinsics + xacquire/xrelease inline asm.
    let x86_src = r#"
use core::arch::x86_64::*;

pub unsafe fn simd_and_hle(p: *mut usize, hi: *mut __m128i, lo: *mut __m128i) -> i32 {
    let v128 = _mm_set1_epi8(5);
    let sub = _mm_subs_epu8(v128, _mm_set1_epi8(2));
    let tz128 = _mm_testz_si128(sub, sub);
    let v256 = _mm256_set1_epi16(12);
    let tz256 = _mm256_testz_si256(v256, v256);
    let added = _mm256_add_epi16(v256, _mm256_slli_epi16(v256, 2));
    let sh = _mm256_srai_epi16(added, 1);
    let pk = _mm256_packus_epi16(sh, sh);
    let eq = _mm256_cmpeq_epi32(pk, pk);
    _mm256_storeu2_m128i(hi, lo, eq);
    let sd = _mm_sqrt_pd(_mm_set_sd(9.0));
    let ss = _mm_sqrt_ss(_mm_set_ss(4.0));
    let shuf = _mm_shuffle_pd(sd, sd, 1);
    let f16 = _mm_cvtps_ph(ss, _MM_FROUND_TO_NEAREST_INT);
    let f32v = _mm_cvtph_ps(f16);
    let f32v8 = _mm256_cvtph_ps(f16);
    let _f16_8 = _mm256_cvtps_ph(f32v8, _MM_FROUND_TO_NEAREST_INT);
    let mut old: usize = 0;
    core::arch::asm!(
        "xacquire lock cmpxchg [{}], {}",
        in(reg) p,
        in(reg) 1usize,
        inout("rax") old,
    );
    core::arch::asm!(
        "xrelease mov [{}], {}",
        in(reg) p,
        in(reg) 0usize,
    );
    tz128 + tz256 + (_mm_cvtsd_f64(shuf) as i32) + (_mm_cvtss_f32(f32v) as i32) + (old as i32)
}

fn main() {}
"#;
    // Cross-target Windows aarch64: over-aligned alloc + Path::components Prefix + Child AsRawHandle.
    let win_src = r#"
use std::path::{Component, Path, PathBuf, Prefix};
use std::os::windows::io::AsRawHandle;

#[repr(align(128))]
pub struct Aligned(pub u64);

pub fn win_checks(c: &std::process::Child) -> (usize, bool) {
    let b = Box::new(Aligned(7));
    let mut it = Path::new(r"C:\Users\demo").components();
    let has_c = matches!(
        it.next(),
        Some(Component::Prefix(p)) if p.kind() == Prefix::Disk(b'C')
    );
    let mut pb = PathBuf::from("C:");
    pb.push("\\");
    pb.push("Users");
    let _h = c.as_raw_handle();
    ((&*b as *const Aligned) as usize, has_c && pb.to_str() == Some(r"C:\Users"))
}

fn main() {}
"#;
    super::with_large_stack(move || {
        use super::format_errors;
        use crate::rust::{CompileOptions, compile_source_with_options};
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

        for (src, target) in [
            (x86_src, Target::LinuxX64),
            (win_src, Target::WindowsAarch64),
        ] {
            let opts = CompileOptions::default().with_target(target);
            let prog = compile_source_with_options(src, &opts).unwrap_or_else(|e| {
                panic!("compile failed for {target:?}:\n{}", format_errors(src, &e));
            });
            let mut nopts = NativeOptions::new().with_optimize();
            nopts.output_kind = OutputKind::Relocatable;
            nopts.verify_ssa = true;
            let obj = emit_native_with_options(&prog, target, nopts)
                .unwrap_or_else(|e| panic!("emit_native failed for {target:?}: {e}"));
            assert!(!obj.is_empty());
        }
    });
}

#[test]
fn cli_tui_phase26_batch9b_regressions() {
    let src = r#"
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

// 1. Rayon-style nested Consumer where FilterMapConsumer binds `U` only via where-clause Fn bound.
trait Consumer<Item>: Sized {
    type Result;
    fn full(&self) -> bool;
}
trait UnindexedConsumer<I>: Consumer<I> {}
struct ListVecConsumer;
impl<T> Consumer<T> for ListVecConsumer {
    type Result = Vec<T>;
    fn full(&self) -> bool { false }
}
impl<T> UnindexedConsumer<T> for ListVecConsumer {}
struct FilterMapConsumer<'p, C, P> { base: C, op: &'p P }
impl<'p, T, U, C, P> Consumer<T> for FilterMapConsumer<'p, C, P>
where
    C: Consumer<U>,
    P: Fn(T) -> Option<U> + Sync + 'p,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<'p, T, U, C, P> UnindexedConsumer<T> for FilterMapConsumer<'p, C, P>
where
    C: UnindexedConsumer<U>,
    P: Fn(T) -> Option<U> + Sync + 'p,
{}
struct FilterConsumer<'p, C, P> { base: C, op: &'p P }
impl<'p, T, C, P: 'p> Consumer<T> for FilterConsumer<'p, C, P>
where
    C: Consumer<T>,
    P: Fn(&T) -> bool + Sync,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<'p, T, C, P: 'p> UnindexedConsumer<T> for FilterConsumer<'p, C, P>
where
    C: UnindexedConsumer<T>,
    P: Fn(&T) -> bool + Sync,
{}
struct FlattenConsumer<C> { base: C }
impl<T, C> Consumer<T> for FlattenConsumer<C>
where
    C: UnindexedConsumer<T::Item>,
    T: IntoIterator,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<T, C> UnindexedConsumer<T> for FlattenConsumer<C>
where
    C: UnindexedConsumer<T::Item>,
    T: IntoIterator,
{}
struct MapConsumer<'f, C, F> { base: C, op: &'f F }
impl<'f, T, R, C, F> Consumer<T> for MapConsumer<'f, C, F>
where
    C: Consumer<F::Output>,
    F: Fn(T) -> R + Sync,
    R: Send,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<'f, T, R, C, F> UnindexedConsumer<T> for MapConsumer<'f, C, F>
where
    C: UnindexedConsumer<F::Output>,
    F: Fn(T) -> R + Sync,
    R: Send,
{}
trait UnindexedProducer { type Item; }
struct Prod;
impl UnindexedProducer for &Prod { type Item = i32; }
fn bridge<P, C>(_p: P, c: C) -> bool
where
    P: UnindexedProducer,
    C: UnindexedConsumer<P::Item>,
{
    c.full()
}

// 2. Vec<u8>::extend(enclosing.take()) with untyped `None` and foreign `Extend<ForeignChar> for Vec<u8>`.
struct ForeignChar(u8);
impl core::iter::Extend<ForeignChar> for Vec<u8> {
    fn extend<T: IntoIterator<Item = ForeignChar>>(&mut self, iter: T) {
        for c in iter { self.push(c.0); }
    }
}
fn test_extend_untyped_option() -> Vec<u8> {
    let mut scratch: Vec<u8> = Vec::new();
    let mut enclosing = None;
    scratch.extend(enclosing.take());
    enclosing = Some(b'[');
    scratch.extend(enclosing.take());
    scratch
}

// 3. windows_core::Param<T> where-clause inference for bare `None` inside `fn -> Option<Connection>`.
struct IWbemContext(u32);
struct Connection(u32);
trait Param<T> {
    fn is_some(&self) -> bool;
}
impl<T> Param<T> for Option<&T> {
    fn is_some(&self) -> bool { Option::is_some(self) }
}
fn connect_server<P5>(pctx: P5) -> Result<u32, ()>
where
    P5: Param<IWbemContext>,
{
    Ok(if pctx.is_some() { 1 } else { 7 })
}
fn open_connection() -> Option<Connection> {
    let v = connect_server(None).ok()?;
    Some(Connection(v))
}

// 4. Bare trait object `Box<Iterator<Item = PathBuf>>` with `iter::empty()`.
#[allow(bare_trait_objects)]
fn bare_iter(empty: bool) -> Box<Iterator<Item = PathBuf>> {
    if empty {
        return Box::new(core::iter::empty());
    }
    Box::new(vec![PathBuf::from("alpha"), PathBuf::from("beta")].into_iter())
}

// 5. Shadowed `let mut path = PathBuf::from(path);` inside `Option::and_then(...).map(|path| ...)`.
struct RegKey;
impl RegKey {
    fn open(&self, _k: &OsStr) -> Result<RegKey, ()> { Ok(RegKey) }
    fn query_str(&self, _name: &str) -> Result<OsString, ()> { Ok(OsString::from("bin")) }
}
fn max_ver(_k: &RegKey) -> Option<(OsString, RegKey)> { Some((OsString::from("1"), RegKey)) }
struct Tool { tool: PathBuf, env: Vec<(OsString, OsString)> }
fn find_tool() -> Option<Tool> {
    let key = "root";
    RegKey
        .open(key.as_ref())
        .ok()
        .and_then(|key| max_ver(&key).and_then(|(_v, key)| key.query_str("p").ok()))
        .map(|path| {
            let mut path = PathBuf::from(path);
            path.push("tool.exe");
            let mut tool = Tool { tool: path, env: Vec::new() };
            tool.env.push(("K".into(), "V".into()));
            tool
        })
}

// 6. `let v: Vec<_> = input.into();` via unique `From<BStrOwned> for Vec<u8>`.
struct BStrOwned(Vec<u8>);
impl From<BStrOwned> for Vec<u8> {
    fn from(b: BStrOwned) -> Vec<u8> { b.0 }
}
fn convert_bstr(input: BStrOwned) -> usize {
    let v: Vec<_> = input.into();
    v.len()
}

fn main() -> i32 {
    let f1 = |x: i32| -> Vec<u32> { vec![x as u32] };
    let f2 = |x: &u32| -> bool { *x > 0 };
    let f3 = |x: u32| -> Option<u64> { Some(x as u64) };
    let c = MapConsumer {
        base: FlattenConsumer {
            base: FilterConsumer {
                base: FilterMapConsumer { base: ListVecConsumer, op: &f3 },
                op: &f2,
            },
        },
        op: &f1,
    };
    let p = Prod;
    assert!(!bridge(&p, c));

    assert_eq!(test_extend_untyped_option(), vec![b'[']);

    let os = OsString::from("hello");
    let bs = os.into_encoded_bytes();
    assert_eq!(bs.len(), 5);
    let os2 = unsafe { OsString::from_encoded_bytes_unchecked(bs) };
    assert_eq!(os2.to_str(), Some("hello"));

    assert_eq!(open_connection().unwrap().0, 7);

    let names: Vec<PathBuf> = bare_iter(false).filter_map(|p| Some(p)).collect();
    assert_eq!(names.len(), 2);
    assert_eq!(bare_iter(true).count(), 0);

    let t = find_tool().unwrap();
    assert_eq!(t.env.len(), 1);
    assert_eq!(convert_bstr(BStrOwned(vec![1, 2, 3, 4])), 4);
    0
}
"#;
    run_rust_both(src, 0);

    let win_src = r#"
use std::io::IsTerminal;
use std::os::windows::io::{BorrowedHandle, OwnedHandle};
use std::path::Path;

pub fn win_batch9b(bh: BorrowedHandle<'_>, oh: &OwnedHandle) -> bool {
    let p1 = Path::new("C:").parent().is_none();
    let p2 = Path::new("\\").parent().is_none();
    let p3 = Path::new("C:foo").parent() == Some(Path::new("C:"));
    let p4 = Path::new("C:foo").file_name().and_then(|s| s.to_str()) == Some("foo");
    let _ = bh.is_terminal();
    let _ = oh.is_terminal();
    p1 && p2 && p3 && p4
}

fn main() {}
"#;
    super::with_large_stack(move || {
        use super::format_errors;
        use crate::rust::{CompileOptions, compile_source_with_options};
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

        let opts = CompileOptions::default().with_target(Target::WindowsAarch64);
        let prog = compile_source_with_options(win_src, &opts).unwrap_or_else(|e| {
            panic!(
                "compile failed for WindowsAarch64:\n{}",
                format_errors(win_src, &e)
            );
        });
        let mut nopts = NativeOptions::new().with_optimize();
        nopts.output_kind = OutputKind::Relocatable;
        nopts.verify_ssa = true;
        let obj = emit_native_with_options(&prog, Target::WindowsAarch64, nopts)
            .unwrap_or_else(|e| panic!("emit_native failed for WindowsAarch64: {e}"));
        assert!(!obj.is_empty());
    });
}

#[test]
fn cli_tui_phase26_batch9c_regressions() {
    let src = r#"
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// 1. FnOnce::Output associated type on closure in `where` clause (rayon-1.12.0 MapConsumer).
trait Consumer<T> {
    fn full(&self) -> bool { false }
}
struct Sink;
impl Consumer<u64> for Sink {
    fn full(&self) -> bool { true }
}
struct MapC<'f, C, F> { base: C, op: &'f F }
impl<'f, T, R, C, F> Consumer<T> for MapC<'f, C, F>
where
    C: Consumer<F::Output>,
    F: Fn(T) -> R,
{
    fn full(&self) -> bool { self.base.full() }
}
fn check_consumer<C: Consumer<u32>>(c: C) -> bool {
    c.full()
}

// 2. `&Default::default()` passed to `P: Param<BSTR>` (windows-0.57.0 ConnectServer).
mod wc {
    pub trait TypeKind { type TypeKind; }
    pub struct CloneType;
    pub trait Type<T>: Sized {}
    pub struct Bstr(pub u32);
    impl Default for Bstr { fn default() -> Self { Bstr(11) } }
    impl TypeKind for Bstr { type TypeKind = CloneType; }
    impl Type<Bstr> for Bstr {}
    pub trait Param<T: TypeKind, C = <T as TypeKind>::TypeKind>: Sized where T: Type<T> {
        fn param(self) -> u32;
    }
    impl<T: TypeKind<TypeKind = CloneType> + Type<T>> Param<T, CloneType> for &T {
        fn param(self) -> u32 { 7 }
    }
    impl<T: TypeKind + Type<T>> Param<T> for Option<&T> {
        fn param(self) -> u32 { 0 }
    }
}
struct Loc;
impl Loc {
    fn connect<P0, P1>(&self, user: P0, ctx: P1) -> Result<u32, ()>
    where
        P0: wc::Param<wc::Bstr>,
        P1: wc::Param<wc::Bstr>,
    {
        Ok(user.param() + ctx.param())
    }
}
struct Conn(u32);
fn open_conn(l: &Loc) -> Option<Conn> {
    let v = l.connect(&Default::default(), None).ok()?;
    Some(Conn(v))
}

// 3. In-scope trait preference for primitive assoc fn (two versions of encode_unicode::CharExt).
mod v1 {
    pub enum OldErr { Bad }
    pub trait CharExt {
        fn from_pair(x: u16) -> Result<char, OldErr>;
    }
    impl CharExt for char {
        fn from_pair(_x: u16) -> Result<char, OldErr> { Err(OldErr::Bad) }
    }
}
mod v2 {
    pub enum NewErr { MissingSecond }
    pub trait CharExt {
        fn from_pair(x: u16) -> Result<char, NewErr>;
    }
    impl CharExt for char {
        fn from_pair(x: u16) -> Result<char, NewErr> {
            if x == 0 { Err(NewErr::MissingSecond) } else { Ok('A') }
        }
    }
}
mod consumer_v2 {
    use super::v2::{CharExt, NewErr};
    pub fn check() -> bool {
        matches!(char::from_pair(0), Err(NewErr::MissingSecond))
    }
}

// 4. Untyped RangeFrom with `.take_while(|&i| *ptr.offset(i) != 0).count()` (sysinfo-0.29.11).
unsafe fn wide_len(ptr: *const u16) -> usize {
    (0..).take_while(|&i| *ptr.offset(i) != 0).count()
}

fn main() -> i32 {
    let f = |x: u32| -> u64 { x as u64 + 1 };
    assert!(check_consumer(MapC { base: Sink, op: &f }));

    let l = Loc;
    assert_eq!(open_conn(&l).unwrap().0, 7);

    assert!(consumer_v2::check());

    let buf: [u16; 4] = [65, 66, 67, 0];
    assert_eq!(unsafe { wide_len(buf.as_ptr()) }, 3);

    // 5. Component-based Path / PathBuf PartialEq, Ord, and Hash.
    assert_eq!(Path::new("/a/b/"), Path::new("/a/./b"));
    assert_eq!(PathBuf::from("/a/b/"), PathBuf::from("/a//b"));
    let mut set = HashSet::new();
    set.insert(PathBuf::from("/x/y/"));
    assert!(set.contains(&PathBuf::from("/x/./y")));

    // 6. proc_macro TokenStream trailing-dot float literal (`256.,`).
    let ts: proc_macro::TokenStream = "x / 256., y".parse().unwrap();
    let rendered = ts.to_string();
    assert!(rendered.contains("256."));
    assert!(!rendered.contains("256 ."));

    // 7. x86_64 AVX2/SSE pure-Rust intrinsics used by zune-jpeg / moxcms.
    unsafe {
        use core::arch::x86_64::*;
        let a = _mm256_set1_epi32(10);
        let b = _mm256_set1_epi32(20);
        let bl = _mm256_blend_epi32::<0b1010_1010>(a, b);
        assert_eq!(_mm256_extract_epi32(bl, 0), 10);
        assert_eq!(_mm256_extract_epi32(bl, 1), 20);
        let sh = _mm256_srai_epi32::<2>(_mm256_set1_epi32(-16));
        assert_eq!(_mm256_extract_epi32(sh, 0), -4);
        let f = 3.5f32;
        let bf = _mm_broadcast_ss(&f);
        assert_eq!(f32::from_bits(_mm_extract_ps::<2>(bf) as u32), 3.5f32);
        let lo = _mm256_unpacklo_epi16(_mm256_set1_epi16(1), _mm256_set1_epi16(2));
        let packed = _mm256_packs_epi32(_mm256_set1_epi32(40000), _mm256_set1_epi32(-40000));
        assert_eq!(_mm256_extract_epi32(lo, 0), 0x0002_0001);
        assert_eq!(_mm256_extract_epi32(packed, 0), 0x7fff_7fff);
    }

    0
}
"#;
    run_rust_both(src, 0);
}

#[test]
fn cli_tui_phase26_batch9d_regressions() {
    let src = r#"
use std::any::Any;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::marker::PhantomData;

// 1. VecDeque binary_search / binary_search_by_key / partition_point.
fn test_vecdeque_search() {
    let mut dq = VecDeque::new();
    dq.push_back((10u32, "a"));
    dq.push_back((20u32, "b"));
    dq.push_back((30u32, "c"));
    dq.pop_front();
    dq.push_back((40u32, "d"));
    assert_eq!(dq.binary_search_by_key(&30u32, |x| x.0), Ok(1));
    assert_eq!(dq.binary_search_by_key(&25u32, |x| x.0), Err(1));
    assert_eq!(dq.partition_point(|x| x.0 < 30), 1);
    let mut nums = VecDeque::new();
    for v in [1i32, 3, 5, 7] {
        nums.push_back(v);
    }
    assert_eq!(nums.binary_search(&5), Ok(2));
    assert_eq!(nums.binary_search(&4), Err(2));
}

// 2. `.collect::<SmallVec<[_; INLINE_ARGS]>>()` array infer element.
const INLINE_ARGS: usize = 4;
struct SmallVec<A> {
    data: Vec<u32>,
    _m: PhantomData<A>,
}
impl<const N: usize> FromIterator<u32> for SmallVec<[u32; N]> {
    fn from_iter<I: IntoIterator<Item = u32>>(iter: I) -> Self {
        SmallVec { data: iter.into_iter().collect(), _m: PhantomData }
    }
}
fn test_smallvec_collect() {
    let sv: SmallVec<[u32; INLINE_ARGS]> = [1u32, 2, 3]
        .into_iter()
        .map(|x| x * 2)
        .collect::<SmallVec<[_; INLINE_ARGS]>>();
    assert_eq!(sv.data, vec![2, 4, 6]);
}

// 3. `Option<impl Iterator<Item = u8> + '_>` returning `Some(PropIter::new(&self.val))`.
struct PropIter<'a, T> {
    data: &'a [u8],
    _m: PhantomData<T>,
}
impl<'a, T> PropIter<'a, T> {
    fn new(data: &'a [u8]) -> Self {
        PropIter { data, _m: PhantomData }
    }
}
impl<'a> Iterator for PropIter<'a, u8> {
    type Item = u8;
    fn next(&mut self) -> Option<u8> {
        let (&first, rest) = self.data.split_first()?;
        self.data = rest;
        Some(first)
    }
}
struct Reply {
    fmt: u8,
    val: Vec<u8>,
}
impl Reply {
    fn value8(&self) -> Option<impl Iterator<Item = u8> + '_> {
        if self.fmt == 8 {
            Some(PropIter::new(&self.val))
        } else {
            None
        }
    }
}

// 4. `let padding0 = &[0; 3][..n]; ([req.into(), data, padding0.into()], vec![])` with Cow<[u8]>.
fn build_req<'a>(data: Cow<'a, [u8]>) -> ([Cow<'a, [u8]>; 3], Vec<u8>) {
    let req: [u8; 2] = [1, 2];
    let n = (4 - ((req.len() + data.len()) % 4)) % 4;
    let padding0 = &[0; 3][..n];
    ([Cow::Owned(req.to_vec()), data, padding0.into()], vec![])
}

// 5. `TryParse::try_parse(event)?.0` + `<$t>::from_ne_bytes(bytes)` via try_into.
#[derive(Debug, PartialEq)]
struct ParseErr;
trait TryParse: Sized {
    fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr>;
}
macro_rules! impl_tp {
    ($t:ty) => {
        impl TryParse for $t {
            fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
                let len = core::mem::size_of::<$t>();
                let bytes = value.get(..len).ok_or(ParseErr)?.try_into().unwrap();
                Ok((<$t>::from_ne_bytes(bytes), &value[len..]))
            }
        }
    };
}
impl_tp!(u16);
impl_tp!(u32);
struct BtnEv(u16);
impl TryParse for BtnEv {
    fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
        let (v, r) = u16::try_parse(value)?;
        Ok((BtnEv(v), r))
    }
}
enum Ev {
    Btn(BtnEv),
}
fn parse_ev(raw: &[u8]) -> Result<Ev, ParseErr> {
    Ok(Ev::Btn(TryParse::try_parse(raw)?.0))
}

// 6. `let msg = msg.map_fd(|v| match v {});` diverging closure inferring target from later use.
enum Void {}
struct Msg<Fd> {
    id: u32,
    fd: Option<Fd>,
}
impl<Fd> Msg<Fd> {
    fn map_fd<G, F: FnMut(Fd) -> G>(self, mut f: F) -> Msg<G> {
        Msg { id: self.id, fd: self.fd.map(|x| f(x)) }
    }
}
fn consume_msg(m: Msg<i32>) -> u32 {
    m.id + m.fd.unwrap_or(0) as u32
}
fn test_map_fd_never() -> u32 {
    let m: Msg<Void> = Msg { id: 9, fd: None };
    let m = m.map_fd(|v| match v {});
    consume_msg(m)
}

// 7. nom-8 style `super::be_uint(bound).parse_complete(input)` returning `impl Parser<I, Output = Uint, Error = E>`.
mod nom8 {
    use std::marker::PhantomData;
    pub enum Err<E> { Error(E) }
    pub struct Error<I>(pub I);
    pub type IResult<I, O, E> = Result<(I, O), Err<E>>;
    pub trait Parser<I> {
        type Output;
        type Error;
        fn parse_complete(&mut self, input: I) -> IResult<I, Self::Output, Self::Error>;
    }
    struct BeUint<Uint, E> {
        bound: usize,
        _u: PhantomData<Uint>,
        _e: PhantomData<E>,
    }
    impl<Uint: From<u8>, E> Parser<&[u8]> for BeUint<Uint, E> {
        type Output = Uint;
        type Error = E;
        fn parse_complete(&mut self, input: &[u8]) -> IResult<&[u8], Uint, E> {
            Ok((&input[self.bound..], Uint::from(input[0])))
        }
    }
    fn be_uint_inner<Uint: From<u8>, E>(bound: usize) -> impl Parser<&[u8], Output = Uint, Error = E> {
        BeUint { bound, _u: PhantomData, _e: PhantomData }
    }
    pub fn be_u16_c(input: &[u8]) -> IResult<&[u8], u16, Error<&[u8]>> {
        be_uint_inner(1).parse_complete(input)
    }
}

// 8. `let map_malformed = |_| malformed();` with unhinted `.parse().map_err(map_malformed)?`.
#[derive(Debug, PartialEq)]
struct BadDisp;
struct ParsedDisp {
    display: u16,
    screen: u16,
}
fn parse_disp(d: &str, s: &str) -> Result<ParsedDisp, BadDisp> {
    let malformed = || BadDisp;
    let map_malformed = |_| malformed();
    let (display, screen) = (
        d.parse().map_err(map_malformed)?,
        s.parse().map_err(map_malformed)?,
    );
    Ok(ParsedDisp { display, screen })
}

// 9. QualifiedPath `trait_args` in `downcast_ref()` hint + `subst_stack` `State` isolation.
mod wl_sim {
    use std::any::Any;
    pub struct Seat(pub u32);
    pub trait Dispatch<I, U, State = Self> {
        fn event(state: &mut State, iface: &I, data: &U);
    }
    pub struct Obj(Box<dyn Any>);
    impl Obj {
        pub fn data_as_any(&self) -> &dyn Any { &*self.0 }
    }
    pub fn queue_cb<I, U: 'static, State: Dispatch<I, U, State>>(
        data: &mut State,
        iface: &I,
        obj: &Obj,
    ) {
        let udata = obj.data_as_any().downcast_ref().expect("bad udata");
        <State as Dispatch<I, U, State>>::event(data, iface, udata);
    }
    pub mod common {
        use super::{Dispatch, Seat};
        pub struct State { pub seen: u32 }
        impl<S> Dispatch<Seat, (), S> for State
        where
            S: Dispatch<Seat, ()> + AsMut<State>,
        {
            fn event(parent: &mut S, seat: &Seat, _data: &()) {
                parent.as_mut().seen = seat.0;
            }
        }
    }
    pub mod watch {
        use super::{common, Dispatch, Obj, Seat};
        pub struct Dev;
        pub struct State {
            pub common: common::State,
            pub dev_seat: u32,
        }
        impl Dispatch<Seat, ()> for State {
            fn event(state: &mut Self, seat: &Seat, data: &()) {
                <common::State as Dispatch<Seat, (), Self>>::event(state, seat, data);
            }
        }
        impl Dispatch<Dev, Seat> for State {
            fn event(state: &mut Self, _dev: &Dev, seat: &Seat) {
                state.dev_seat = seat.0;
            }
        }
        impl AsMut<common::State> for State {
            fn as_mut(&mut self) -> &mut common::State { &mut self.common }
        }
        pub fn run() -> (u32, u32) {
            let mut st = State { common: common::State { seen: 0 }, dev_seat: 0 };
            let obj_unit = Obj(Box::new(()));
            let obj_seat = Obj(Box::new(Seat(77)));
            super::queue_cb::<Seat, (), State>(&mut st, &Seat(11), &obj_unit);
            super::queue_cb::<Dev, Seat, State>(&mut st, &Dev, &obj_seat);
            (st.common.seen, st.dev_seat)
        }
    }
}

fn main() -> i32 {
    test_vecdeque_search();
    test_smallvec_collect();
    let r = Reply { fmt: 8, val: vec![3, 4, 5] };
    let got: Vec<u8> = r.value8().unwrap().collect();
    assert_eq!(got, vec![3, 4, 5]);
    let (parts, _) = build_req(Cow::Borrowed(&[9u8]));
    assert_eq!(parts[2].len(), 1);
    let raw = 0x1234u16.to_ne_bytes();
    let Ev::Btn(b) = parse_ev(&raw).unwrap();
    assert_eq!(b.0, 0x1234);
    assert_eq!(test_map_fd_never(), 9);
    let (_, v) = nom8::be_u16_c(&[42u8, 99]).ok().unwrap();
    assert_eq!(v, 42u16);
    let pd = parse_disp("12", "3").unwrap();
    assert_eq!((pd.display, pd.screen), (12, 3));
    assert_eq!(wl_sim::watch::run(), (11, 77));

    // 10. Nested tuple pattern with `TryParse::try_parse` (`x11rb` `properties.rs:224`).
    {
        impl<A: TryParse, B: TryParse> TryParse for (A, B) {
            fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
                let (a, rem) = A::try_parse(value)?;
                let (b, rem) = B::try_parse(rem)?;
                Ok(((a, b), rem))
            }
        }
        struct Aspect {
            num: u16,
            den: u16,
        }
        impl Aspect {
            fn new(num: u16, den: u16) -> Self {
                Aspect { num, den }
            }
        }
        impl TryParse for Aspect {
            fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
                let ((numerator, denominator), remaining) = TryParse::try_parse(value)?;
                let result = Aspect::new(numerator, denominator);
                Ok((result, remaining))
            }
        }
        let mut buf = Vec::new();
        buf.extend_from_slice(&16u16.to_ne_bytes());
        buf.extend_from_slice(&9u16.to_ne_bytes());
        let (asp, rem) = Aspect::try_parse(&buf).unwrap();
        assert_eq!((asp.num, asp.den, rem.len()), (16, 9, 0));
    }

    // 11. Component-based cross-type `PartialEq` between `Cow<OsStr>`/`OsStr`/`Cow<Path>` and `Path`/`PathBuf`.
    {
        use std::ffi::{OsStr, OsString};
        use std::path::{Path, PathBuf};
        let cow_os: Cow<'_, OsStr> = Cow::Borrowed(OsStr::new("/a/./b/"));
        let pb = PathBuf::from("/a/b");
        assert_eq!(cow_os, pb);
        assert_eq!(pb, cow_os);
        assert_eq!(cow_os, Path::new("/a//b"));
        assert_eq!(OsStr::new("/a/./b/"), pb);
        assert_eq!(OsString::from("/a/./b/"), Path::new("/a/b"));
        let cow_p: Cow<'_, Path> = Cow::Borrowed(Path::new("/a/./b/"));
        assert_eq!(cow_p, pb);
    }

    0
}
"#;
    run_rust_both(src, 0);

    // Cross-target Windows check: `snprintf` and `printf` stay unbound external
    // symbols (satisfied from `libc/lib/printf_ext.c` -> `ucrtbase.dll`) rather
    // than binding directly to `msvcrt.dll`, and `fmaf` binds to `ucrtbase.dll`.
    let win_src = r#"
unsafe extern "C" {
    fn fmaf(a: f32, b: f32, c: f32) -> f32;
}
fn main() {
    let s = format!("{:.1}", 111.05f64);
    println!("{} {:.1}", s, 1.5f64);
    eprintln!("err {:.1}", 2.5f64);
    let _ = unsafe { fmaf(1.0, 2.0, 3.0) };
}
"#;
    super::with_large_stack(move || {
        use super::format_errors;
        use crate::rust::{CompileOptions, compile_source_with_options};
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let opts = CompileOptions::default().with_target(target);
            let prog = compile_source_with_options(win_src, &opts).unwrap_or_else(|e| {
                panic!(
                    "compile failed for {target:?}:\n{}",
                    format_errors(win_src, &e)
                );
            });
            for dylib in &prog.dylibs {
                for b in &dylib.bindings {
                    assert!(
                        !matches!(
                            b.real_symbol.as_str(),
                            "snprintf" | "_snprintf" | "printf" | "fprintf" | "sprintf"
                        ),
                        "{target:?}: unexpected direct DLL binding {} -> {}",
                        dylib.path,
                        b.real_symbol
                    );
                }
            }
            assert!(
                prog.dylibs.iter().any(|d| d.path.contains("ucrtbase")
                    && d.bindings.iter().any(|b| b.real_symbol == "fmaf")),
                "{target:?}: expected fmaf bound to ucrtbase"
            );
            assert!(
                prog.extern_function_imports
                    .iter()
                    .any(|(_, n)| n == "snprintf"),
                "{target:?}: expected unbound external snprintf for printf_ext.c"
            );
            assert!(
                prog.extern_function_imports
                    .iter()
                    .any(|(_, n)| n == "printf"),
                "{target:?}: expected unbound external printf for printf_ext.c"
            );
            let mut nopts = NativeOptions::new().with_optimize();
            nopts.output_kind = OutputKind::Relocatable;
            nopts.verify_ssa = true;
            let obj = emit_native_with_options(&prog, target, nopts)
                .unwrap_or_else(|e| panic!("emit_native failed for {target:?}: {e}"));
            assert!(!obj.is_empty());
        }
    });
}

#[test]
fn zed_util_async_drops_and_generics() {
    let src = r#"
use std::collections::HashMap;
use std::future::Future;
use std::mem;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

struct YieldOnce(bool);
impl Future for YieldOnce {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}

fn block_on_simple<F: Future>(mut fut: F) -> F::Output {
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker { RawWaker::new(p, &VT) }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(core::ptr::null(), &VT)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = unsafe { Pin::new_unchecked(&mut fut) };
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

struct Tracked {
    drops: Arc<AtomicUsize>,
    val: i32,
}
impl Drop for Tracked {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}
struct Holder {
    opt: Option<Tracked>,
}

async fn async_mutex_and_match_ref(m: &Mutex<Vec<i32>>, drops: Arc<AtomicUsize>) -> i32 {
    let mut sum = 0;
    for _ in 0..2 {
        YieldOnce(false).await;
        // Temporary MutexGuard inside `mem::take(&mut *m.lock().unwrap())` must drop at `;`.
        let mut taken = mem::take(&mut *m.lock().unwrap());
        sum += taken.iter().copied().sum::<i32>();
        taken.push(10);
        // Second lock in the same loop iteration must not self-deadlock.
        m.lock().unwrap().append(&mut taken);
    }
    let mut holder = Holder {
        opt: Some(Tracked { drops, val: 7 }),
    };
    if let Some(ref mut t) = holder.opt {
        YieldOnce(false).await;
        t.val += 5;
    }
    let taken_val = holder.opt.take().unwrap().val;
    sum + taken_val
}

struct RecNode<T> {
    val: T,
    next: Option<Box<RecNode<T>>>,
}

struct OrFut<A, B>(A, B);
impl<A: Future, B: Future<Output = A::Output>> Future for OrFut<A, B> {
    type Output = A::Output;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        unsafe {
            let this = self.get_unchecked_mut();
            if let Poll::Ready(v) = Pin::new_unchecked(&mut this.0).poll(cx) {
                return Poll::Ready(v);
            }
            match Pin::new_unchecked(&mut this.1).poll(cx) {
                Poll::Ready(v) => Poll::Ready(v),
                Poll::Pending => Poll::Pending,
            }
        }
    }
}

async fn never_finishes() -> ! {
    loop {
        YieldOnce(false).await;
    }
}

fn main() -> i32 {
    let m = Mutex::new(vec![1, 2, 3]);
    let drops = Arc::new(AtomicUsize::new(0));
    let res = block_on_simple(async_mutex_and_match_ref(&m, drops.clone()));
    assert_eq!(res, 6 + 16 + 12);
    assert_eq!(drops.load(Ordering::SeqCst), 1);

    // QualifiedPath with wildcards.
    let mut map = <HashMap<_, Vec<_>>>::new();
    map.insert("k", vec![1i32, 2]);
    assert_eq!(map.get("k").unwrap().len(), 2);

    // str::match_indices with char array and slice::select_nth_unstable.
    let hits: Vec<(usize, &str)> = "a-b+c".match_indices(&['-', '+']).collect();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0], (1, "-"));
    assert_eq!(hits[1], (3, "+"));

    let mut nums = [9i32, 2, 7, 1, 5];
    let (_, med, _) = nums.select_nth_unstable(2);
    assert_eq!(*med, 5);

    // Recursive generic ADT layout.
    let n = RecNode {
        val: 10u64,
        next: Some(Box::new(RecNode { val: 20u64, next: None })),
    };
    assert_eq!(n.val + n.next.unwrap().val, 30);

    // Future<Output = !> satisfies Future<Output = i32>.
    let v = block_on_simple(OrFut(async { 42i32 }, never_finishes()));
    assert_eq!(v, 42);

    0
}
"#;
    run_rust_both(src, 0);
}

#[test]
fn zed_rope_gpui_bringup_regressions() {
    let src = r#"
use std::marker::PhantomData;
use std::mem;

trait BaseCollect {
    type Item;
}
trait SubHomogeneous: BaseCollect {}
impl<A> BaseCollect for (A, A) {
    type Item = A;
}
impl<A> SubHomogeneous for (A, A) {}

trait UnrelatedPair {
    type Item;
}
impl<A, B> UnrelatedPair for (A, B) {
    type Item = u8;
}

struct PairWin<I, T> {
    iter: I,
    _t: PhantomData<T>,
}
impl<I, T> Iterator for PairWin<I, T>
where
    I: Iterator<Item = T::Item>,
    T: SubHomogeneous + Clone,
    T::Item: Clone,
{
    type Item = T;
    fn next(&mut self) -> Option<T> {
        let _ = self.iter.next()?;
        None
    }
}

trait SeekT<S, D> {
    fn hit(&self) -> i32;
}
struct EndMark<D>(PhantomData<D>);
impl<D> EndMark<D> {
    fn new() -> Self {
        Self(PhantomData)
    }
}
impl<S, D> SeekT<S, D> for EndMark<D> {
    fn hit(&self) -> i32 {
        7
    }
}
struct Cur<S, D>(PhantomData<(S, D)>);
impl<S, D> Cur<S, D> {
    fn slice<Target>(&mut self, end: &Target) -> i32
    where
        Target: SeekT<S, D>,
    {
        end.hit()
    }
    fn suffix(&mut self) -> i32 {
        self.slice(&EndMark::new())
    }
}

trait Domain {
    fn ordered() -> i32;
}
struct IntSet<T>(PhantomData<T>);
impl<T: Domain> IntSet<T> {
    fn iter(&self) -> impl Iterator<Item = T> + '_ {
        let _ = T::ordered();
        core::iter::empty()
    }
    fn first(&self) -> Option<T> {
        self.iter().next()
    }
}
#[derive(Clone, Copy, PartialEq)]
enum SampleFmt {
    Uint,
    Float,
}
fn sample_from_u16(v: u16) -> SampleFmt {
    if v == 1 { SampleFmt::Uint } else { SampleFmt::Float }
}
fn find_uint_vec<T: TryFrom<u64>>() -> Result<Option<Vec<T>>, ()> {
    Ok(Some(vec![T::try_from(1u64).ok().unwrap()]))
}
fn decode_sample_fmt() -> Result<SampleFmt, ()> {
    let fmt = match find_uint_vec()? {
        Some(vals) => {
            let fmts: Vec<_> = vals.into_iter().map(sample_from_u16).collect();
            let Some(first) = fmts.first().copied() else {
                return Err(());
            };
            if !fmts.iter().all(|&s| s == first) {
                return Err(());
            }
            first
        }
        None => SampleFmt::Uint,
    };
    Ok(fmt)
}

struct M1;
struct M2;
struct Prov;
trait DataProv<M> {
    type Out;
    fn load(&self) -> Self::Out;
}
impl DataProv<M1> for Prov {
    type Out = i32;
    fn load(&self) -> i32 {
        11
    }
}
impl DataProv<M2> for Prov {
    type Out = u64;
    fn load(&self) -> u64 {
        22
    }
}

fn rpit_match_none(inp: Option<i32>) -> Result<Option<impl Fn() -> i32>, ()> {
    let val = match inp {
        None => return Ok(None),
        Some(v) => v,
    };
    Ok(Some(move || val + 1))
}

fn main() -> i32 {
    // 1. Default for core::slice::Iter and IterMut via mem::take.
    let arr = [10i32, 20];
    let mut it = arr.iter();
    let taken = mem::take(&mut it);
    assert_eq!(taken.count(), 2);
    assert_eq!(it.count(), 0);
    let mut arr_m = [3i32, 4];
    let mut it_m = arr_m.iter_mut();
    let taken_m = mem::take(&mut it_m);
    assert_eq!(taken_m.count(), 2);
    assert_eq!(it_m.count(), 0);

    // 2. Supertrait assoc type bound in satisfies_param_bounds.
    let v: Vec<(usize, usize)> = vec![(1, 2)];
    let pw = PairWin {
        iter: v.into_iter(),
        _t: PhantomData::<((usize, usize), (usize, usize))>,
    };
    assert_eq!(pw.filter_map(|p| Some(p.0.0)).count(), 0);

    // 3. Ref-wrapped trait-bound-arg ctor inference (&EndMark::new()).
    let mut c: Cur<u32, u64> = Cur(PhantomData);
    assert_eq!(c.suffix(), 7);

    // 4. Reverse generic impl method scan respects impl trait bounds.
    assert!(decode_sample_fmt().unwrap() == SampleFmt::Uint);

    // 5. Multi-impl generic trait disambiguation by expected return type.
    let p = Prov;
    let a: i32 = p.load();
    let b: u64 = p.load();
    assert_eq!(a, 11);
    assert_eq!(b, 22);

    // 6. Match arm bare None does not shadow local in hint_env + RPIT closure.
    assert!(rpit_match_none(None).unwrap().is_none());
    let f = rpit_match_none(Some(41)).unwrap().unwrap();
    assert_eq!(f(), 42);

    0
}
"#;
    run_rust_both(src, 0);
}

#[test]
fn zed_settings_waves_21_to_43_regressions() {
    let src = r#"
use core::future::Future;
use core::mem::ManuallyDrop;
use core::ops::{Deref, DerefMut};
use core::pin::Pin;
use core::sync::atomic::{AtomicI32, Ordering};
use core::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
use std::borrow::Borrow;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

// 1. `core::mem::transmute` used via fn-item / generic ref-cast wrapper.
#[repr(transparent)]
struct WrapU32(u32);
fn ref_cast_mut(x: &mut u32) -> &mut WrapU32 {
    let f: unsafe fn(&mut u32) -> &mut WrapU32 = core::mem::transmute;
    unsafe { f(x) }
}

// 2. `Arc::new_cyclic` refcount invariant when `T` holds `Weak<T>` and another `Arc`.
struct CyclicNode {
    this: Weak<CyclicNode>,
    payload: Arc<String>,
}

// 3. Async `if let ... && ...` chains and `let ... else` with `Drop` values.
struct YieldOnce<T> {
    yielded: bool,
    val: Option<T>,
}
impl<T> YieldOnce<T> {
    fn new(v: T) -> Self {
        Self {
            yielded: false,
            val: Some(v),
        }
    }
}
impl<T> Unpin for YieldOnce<T> {}
impl<T> Future for YieldOnce<T> {
    type Output = T;
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        if !self.yielded {
            self.yielded = true;
            return Poll::Pending;
        }
        Poll::Ready(self.val.take().unwrap())
    }
}

fn block_on<F: Future>(fut: F) -> F::Output {
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(core::ptr::null(), &VTABLE)
    }
    fn noop(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(core::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = Box::pin(fut);
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

async fn async_let_chains() -> (Vec<String>, Vec<String>, usize, String) {
    let mut out1 = Vec::new();
    if let Ok(s) = YieldOnce::new(Ok::<String, ()>(String::from("alpha"))).await
        && !s.is_empty()
    {
        out1.push(s);
    }

    let mut out2 = Vec::new();
    if out1.len() == 1
        && let Ok(s) = YieldOnce::new(Ok::<String, ()>(String::from("beta"))).await
    {
        out2.push(s);
    }

    let mut ref_len = 0usize;
    if let Ok(ref s) = YieldOnce::new(Ok::<String, ()>(String::from("gamma"))).await
        && s.starts_with('g')
    {
        ref_len = s.len();
    }

    let Ok(le) = YieldOnce::new(Ok::<String, ()>(String::from("delta"))).await else {
        return (out1, out2, ref_len, String::new());
    };
    (out1, out2, ref_len, le)
}

// 4. `#[used] #[link_section]` constructor static inside an uncalled function.
static CTOR_RAN: AtomicI32 = AtomicI32::new(0);
#[allow(dead_code)]
fn __uncalled_ctor_holder() {
    extern "C" fn init_fn() {
        CTOR_RAN.fetch_add(1, Ordering::SeqCst);
    }
    const _: () = {
        #[cfg(target_os = "macos")]
        #[used]
        #[link_section = "__DATA,__mod_init_func"]
        static CTOR: extern "C" fn() = init_fn;

        #[cfg(target_os = "linux")]
        #[used]
        #[link_section = ".init_array"]
        static CTOR: extern "C" fn() = init_fn;

        #[cfg(target_os = "windows")]
        #[used]
        #[link_section = ".CRT$XCU"]
        static CTOR: extern "C" fn() = init_fn;
    };
}

// 5. `Borrow<Q>` through `Deref::Target`, `ManuallyDrop<Box<...>>` tuple struct init.
#[derive(Hash, PartialEq, Eq)]
struct KeyInner(u32);
#[derive(Hash, PartialEq, Eq)]
struct KeyWrap(KeyInner);
impl Deref for KeyWrap {
    type Target = KeyInner;
    fn deref(&self) -> &KeyInner {
        &self.0
    }
}
impl Borrow<KeyInner> for KeyWrap {
    fn borrow(&self) -> &KeyInner {
        &self.0
    }
}

struct StoreInner<T>(T);
struct Store<T> {
    inner: ManuallyDrop<Box<StoreInner<T>>>,
}
struct StoreCtxMut<'a, T>(&'a mut StoreInner<T>);
impl<T> Store<T> {
    fn ctx_mut(&mut self) -> StoreCtxMut<'_, T> {
        StoreCtxMut(&mut self.inner)
    }
}

fn rpit_early_ok(flag: bool) -> Result<impl Iterator<Item = i32>, &'static str> {
    if flag {
        return Ok([1, 2].into_iter());
    }
    Err("nope")
}

fn main() -> i32 {
    // 1. transmute via fn item
    let mut n = 10u32;
    let w = ref_cast_mut(&mut n);
    w.0 += 32;
    assert_eq!(n, 42);

    // 2. Arc::new_cyclic drop without UAF
    let shared = Arc::new(String::from("alive"));
    {
        let node: Arc<CyclicNode> = Arc::new_cyclic(|w| CyclicNode {
            this: w.clone(),
            payload: shared.clone(),
        });
        assert!(node.this.upgrade().is_some());
        assert_eq!(Arc::strong_count(&shared), 2);
    }
    assert_eq!(Arc::strong_count(&shared), 1);
    assert_eq!(shared.as_str(), "alive");

    // 3. Async let-chains & let-else
    let (o1, o2, rlen, le) = block_on(async_let_chains());
    assert_eq!(o1, vec![String::from("alpha")]);
    assert_eq!(o2, vec![String::from("beta")]);
    assert_eq!(rlen, 5);
    assert_eq!(le, "delta");

    // 4. Uncalled-fn link_section constructor ran before main
    assert_eq!(CTOR_RAN.load(Ordering::SeqCst), 1);

    // 5. Deref-through Borrow lookup & ManuallyDrop<Box<...>> tuple struct init & RPIT Ok
    let mut map: HashMap<KeyWrap, i32> = HashMap::new();
    map.insert(KeyWrap(KeyInner(7)), 99);
    let probe = KeyWrap(KeyInner(7));
    assert_eq!(map.get(&*probe), Some(&99));

    let mut st = Store {
        inner: ManuallyDrop::new(Box::new(StoreInner(41i32))),
    };
    st.ctx_mut().0 .0 += 1;
    assert_eq!(st.inner.0, 42);
    unsafe { ManuallyDrop::drop(&mut st.inner) };

    let sum: i32 = rpit_early_ok(true).unwrap().sum();
    assert_eq!(sum, 3);
    assert!(rpit_early_ok(false).is_err());

    0
}
"#;
    run_rust_both(src, 0);
}
