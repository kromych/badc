//! Sizes, niches, and discriminants of types, and types without an end.

use super::*;

#[test]
fn types_that_contain_themselves_by_value() {
    expect_compile_err(
        "struct A { x: u32, a: A } fn main() {}",
        "recursive type `A` has infinite size",
    );
    expect_compile_err(
        "enum L { C(i32, L), N } fn main() {}",
        "recursive type `L` has infinite size",
    );
    expect_compile_err(
        "struct A { b: B } struct B { a: Option<A> } fn main() {}",
        "recursive types `A` and `B` have infinite size",
    );
    expect_compile_err(
        "struct X { y: Y } struct Y { z: Z } struct Z { x: Option<X> } fn main() {}",
        "recursive types `X`, `Y` and `Z` have infinite size",
    );
    // Also if no program uses the type, if the array is empty, and inside library types.
    expect_compile_err(
        "struct G<T> { x: T, next: Option<G<T>> } fn main() {}",
        "recursive type `G` has infinite size",
    );
    expect_compile_err(
        "struct A { a: [A; 0] } fn main() {}",
        "recursive type `A` has infinite size",
    );
    expect_compile_err(
        "union U { a: std::mem::ManuallyDrop<(u8, U)>, b: u8 } fn main() {}",
        "recursive type `U` has infinite size",
    );
    expect_compile_err(
        "struct A { m: std::mem::MaybeUninit<A> } fn main() {}",
        "recursive type `A` has infinite size",
    );
    expect_compile_err(
        "struct S1(S2); struct S2(S3); struct S3(S4); struct S4(S5); struct S5(S6); struct S6(S1);
         fn main() {}",
        "recursive types `S1`, `S2`, `S3`, `S4`, `S5` and 1 more have infinite size",
    );
}

#[test]
fn types_that_contain_themselves_through_a_projection_or_a_constant() {
    expect_compile_err(
        "trait T { type Out; } struct B; impl T for B { type Out = A; }
         struct A { x: <B as T>::Out }
         fn main() { println!(\"{}\", size_of::<A>()); }",
        "cycle detected when computing layout of `A`",
    );
    expect_compile_err(
        "trait T { type Out; } struct B; struct G<X: T> { x: X::Out }
         impl T for B { type Out = G<B>; }
         fn main() { println!(\"{}\", size_of::<G<B>>()); }",
        "cycle detected when computing layout of `G<B>`",
    );
    expect_compile_err(
        "struct S { x: [u8; size_of::<S>()] } fn main() {}",
        "the size of `S` depends on it",
    );
}

#[test]
fn types_that_point_to_themselves() {
    let src = r#"
use std::marker::PhantomData;
use std::mem::{ManuallyDrop, MaybeUninit, offset_of, size_of};
struct Wrap<T>(T);
struct Thin<T>(*const T);
struct A(Wrap<Thin<A>>);
struct B(Thin<Wrap<B>>);
#[allow(dead_code)]
struct Many {
    boxed: Option<Box<Many>>,
    weak: std::rc::Weak<Many>,
    function: fn(Many) -> Many,
    raw: *const (u8, Many),
    marker: PhantomData<Many>,
    none: [Box<Many>; 0],
}
#[allow(dead_code)]
enum E { One(Box<E>), Many(&'static [E]), Zero }
#[allow(dead_code)]
struct Tail<X: ?Sized> { n: u16, p: Option<std::rc::Rc<Tail<[u8]>>>, x: X }
// The length depends on the size of a pointer to the type.
#[allow(dead_code)]
struct Sized8 { bytes: [u8; size_of::<Option<Box<Sized8>>>()], next: Option<Box<Sized8>> }
#[allow(dead_code)]
struct Two<X> { a: X, b: Option<Box<Two<Inner>>> }
#[allow(dead_code)]
struct Inner(u8, u32);
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!((size_of::<A>(), size_of::<B>()), (8, 8));
    assert_eq!(size_of::<Many>(), 32);
    assert!(size_of::<E>() >= 16);
    assert_eq!(size_of::<&Tail<[u8]>>(), 16);
    assert_eq!(offset_of!(Tail<u64>, x), 24);
    assert_eq!((size_of::<Sized8>(), size_of::<Two<u8>>()), (16, 16));
    assert_eq!(size_of::<Option<ManuallyDrop<Box<A>>>>(), 8);
    assert_eq!(size_of::<Option<MaybeUninit<Box<A>>>>(), 16);
    42
}
"#;
    run_rust_both(src, 42);
}

/// A type has the niche of a library type because of its declaration there, not of its name.
#[test]
fn user_types_named_like_library_types_with_a_niche() {
    let src = r#"
#[repr(transparent)]
#[derive(Debug, Clone, Copy)]
struct NonZeroU8(u8);
#[derive(Debug, Clone, Copy)]
struct NonNull { pointer: *const u8 }
#[repr(transparent)]
#[derive(Debug, Clone, Copy)]
struct OwnedFd { fd: i32 }
#[allow(dead_code)]
struct Cell(&'static u8);
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert!(matches!(Some(NonZeroU8(0)), Some(NonZeroU8(0))));
    assert!(matches!(Some(NonNull { pointer: std::ptr::null() }), Some(p) if p.pointer.is_null()));
    assert!(matches!(Some(OwnedFd { fd: -1 }), Some(OwnedFd { fd: -1 })));
    let sizes = [
        size_of::<Option<NonZeroU8>>(),
        size_of::<Option<NonNull>>(),
        size_of::<Option<OwnedFd>>(),
        size_of::<Option<Cell>>(),
    ];
    assert_eq!(sizes, [2, 16, 8, 8]);
    42
}
"#;
    run_rust_both(src, 42);
}

#[test]
fn niches_of_library_types() {
    let src = r#"
use std::cell::{Cell, UnsafeCell};
use std::mem::{ManuallyDrop, MaybeUninit, transmute};
use std::num::{NonZero, NonZeroI64, NonZeroU128};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!((size_of::<Option<Box<i32>>>(), size_of::<Option<Box<[u8]>>>()), (8, 16));
    assert_eq!((size_of::<Option<NonNull<u8>>>(), size_of::<Option<NonNull<str>>>()), (8, 16));
    assert_eq!((size_of::<Option<Rc<u8>>>(), size_of::<Option<Arc<str>>>()), (8, 16));
    assert_eq!((size_of::<Option<NonZeroI64>>(), size_of::<Option<NonZeroU128>>()), (8, 16));
    assert_eq!(size_of::<Option<ManuallyDrop<&u8>>>(), 8);
    // What is inside of these can have any bits.
    assert_eq!((size_of::<Option<Cell<bool>>>(), size_of::<Option<UnsafeCell<&u8>>>()), (2, 16));
    assert_eq!(size_of::<Option<MaybeUninit<&u8>>>(), 16);
    let none: Option<NonZero<char>> = None;
    assert_eq!(unsafe { transmute::<Option<NonZero<char>>, u32>(none) }, 0);
    assert_eq!(NonZero::new('a').map(|c| c.get()), Some('a'));
    42
}
"#;
    run_rust_both(src, 42);
}

#[test]
fn discriminants_from_expressions_and_of_generic_enums() {
    let src = r#"
#[repr(u8)]
enum E { A = 1, B = E::A as u8 + 1, C }
#[repr(u64)]
#[allow(dead_code)]
enum Big<T> { Low(T) = 7, High = 0xFFFF_FFFF_FFFF_FFF0, Next }
impl<T> Big<T> {
    fn tag(&self) -> u64 { unsafe { *(self as *const Self as *const u64) } }
}
const SIZE: usize = size_of::<Late>();
struct Late { bytes: [u8; Late2::Three as usize], len: [u16; size_of::<Late2>()] }
enum Late2 { Three = 3 }
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!((E::B as u8, E::C as u8), (2, 3));
    assert_eq!(Big::Low(5u8).tag(), 7);
    assert_eq!(Big::<u8>::High.tag(), 0xFFFF_FFFF_FFFF_FFF0);
    assert_eq!(Big::<u32>::Next.tag(), 0xFFFF_FFFF_FFFF_FFF1);
    let late = Late { bytes: [1; 3], len: [] };
    assert_eq!((SIZE, late.bytes.len(), late.len.len()), (4, 3, 0));
    42
}
"#;
    run_rust_both(src, 42);
}

/// Each state holds the next one, so that all of them have to be laid out from the inside.
#[test]
fn states_of_async_functions_that_await_one_another() {
    let src = r#"
use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};
struct Pause(bool);
impl Future for Pause {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.0 { return Poll::Ready(()); }
        self.0 = true;
        Poll::Pending
    }
}
macro_rules! chain {
    ($($name:ident => $next:ident)*) => { $(
        async fn $name(x: u64) -> u64 {
            let kept = [x; 3];
            Pause(false).await;
            let inner = $next(x + 1).await;
            kept[0] * 1000 + kept[2] + inner % 1000
        }
    )* };
}
chain! {
    outer => level1 level1 => level2 level2 => level3 level3 => level4 level4 => level5
    level5 => level6 level6 => level7 level7 => level8 level8 => level9 level9 => level10
    level10 => level11 level11 => level12 level12 => level13 level13 => level14
    level14 => level15 level15 => level16 level16 => level17 level17 => level18
    level18 => level19 level19 => level20 level20 => last
}
async fn last(x: u64) -> u64 { Pause(false).await; x }
async fn boxed(n: u32) -> u32 { if n == 0 { 0 } else { Box::pin(boxed(n - 1)).await + 1 } }
fn run<F: Future>(f: F) -> (F::Output, u32) {
    let (mut f, mut polls) = (pin!(f), 1);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return (v, polls),
            Poll::Pending => polls += 1,
        }
    }
}
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // The sum of 1..=21 and the value of `last`.
    assert_eq!(run(outer(1)), (1000 + (1..=21).sum::<u64>() + 22, 23));
    assert_eq!(run(boxed(5)), (5, 1));
    42
}
"#;
    run_rust_both(src, 42);
}

#[test]
fn an_async_function_that_awaits_itself_needs_a_box() {
    expect_compile_err(
        "async fn f(n: u32) -> u32 { if n == 0 { 0 } else { f(n - 1).await + 1 } }
fn main() { let _ = f(3); }",
        ":1:1: error: recursion in an async fn requires boxing",
    );
    expect_compile_err(
        "async fn f(n: u32) -> u32 { if n == 0 { 0 } else { g(n - 1).await + 1 } }
async fn g(n: u32) -> u32 { f(n).await }
fn main() { let _ = f(3); }",
        ":1:1: error: recursion in an async fn requires boxing",
    );
}

/// The place of an error in a declaration is the start of the item, with its visibility.
#[test]
fn places_of_errors_in_declarations() {
    expect_compile_err(
        "mod m {
    #[derive(Clone)]
    pub(crate) struct A { a: Option<A> }
}
fn main() {}",
        ":3:5: error: recursive type `A` has infinite size",
    );
    expect_compile_err(
        "struct S;
impl S {
    #[inline]
    pub async fn f(&self, n: u32) -> u32 { if n == 0 { 0 } else { self.f(n - 1).await } }
}
fn main() { let _ = S.f(3); }",
        ":4:5: error: recursion in an async fn requires boxing",
    );
}

/// The length of the array is computed before any layout is asked for.
#[test]
fn constants_that_read_values_of_types_without_a_layout_yet() {
    let src = r#"
use std::mem::{transmute, zeroed};
struct Buffer {
    bytes: [u8; TEXT.len()],
    words: [u16; HEADER.parts.1 as usize],
    more: [u8; ZERO.parts.0 as usize + FLAT],
}
struct Text { bytes: [u8; 6], len: usize }
impl Text {
    const fn len(&self) -> usize { self.len + self.bytes[5] as usize }
}
const TEXT: &Text = &Text { bytes: [1; 6], len: 4 };
#[repr(C)]
struct Header { kind: u8, parts: (u32, u32) }
static HEADER: Header = Header { kind: 1, parts: (2, 3) };
const ZERO: Header = unsafe { zeroed() };
#[repr(C)]
struct Pair { low: u16, high: u16 }
const FLAT: usize = unsafe { transmute::<Pair, [u8; 4]>(Pair { low: 7, high: 0 }) }[0] as usize;
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let b = Buffer { bytes: [1; 5], words: [2; 3], more: [3; 7] };
    assert_eq!((b.bytes.len(), b.words.len(), b.more.len()), (5, 3, 7));
    assert_eq!((size_of::<Buffer>(), HEADER.kind), (18, 1));
    42
}
"#;
    run_rust_both(src, 42);
}

/// The operand of a transmutation is made in the memory of the result, which is never that of the
/// place it is assigned to: the operand can read that one.
#[test]
fn a_transmuted_value_reads_the_place_it_is_assigned_to() {
    let src = r#"
use std::mem::transmute;
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C, align(16))]
struct Lanes([u32; 4]);
const ZERO: Lanes = Lanes([0; 4]);
#[inline(never)]
fn reverse(x: &mut Lanes) {
    *x = unsafe { transmute([x.0[3], x.0[2], x.0[1], x.0[0]]) };
}
#[inline(never)]
fn splat(x: &mut Lanes) { *x = unsafe { transmute([x.0[2]; 4]) }; }
#[inline(never)]
fn swap(mut pair: (u64, u64)) -> (u64, u64) {
    pair = unsafe { transmute([pair.1, pair.0]) };
    pair
}
#[inline(never)]
fn mix(mut x: [Lanes; 2]) -> [Lanes; 2] {
    x[0] = unsafe { transmute([x[1].0[0], x[0].0[0], x[0].0[1], x[1].0[3]]) };
    x[1] = unsafe { transmute([x[0].0[0], x[1].0[0], x[1].0[1], 9]) };
    x
}
fn main() -> std::process::ExitCode {
    let mut x = Lanes([1, 2, 3, 4]);
    reverse(&mut x);
    assert_eq!(x, Lanes([4, 3, 2, 1]));
    assert_eq!(mix([x, Lanes([5, 6, 7, 8])]), [Lanes([5, 4, 3, 8]), Lanes([5, 5, 6, 9])]);
    splat(&mut x);
    assert_eq!((x, swap((1, 2))), (Lanes([2; 4]), (2, 1)));
    let mut zero = ZERO;
    zero.0[1] = 5;
    assert_eq!((zero, ZERO), (Lanes([0, 5, 0, 0]), Lanes([0; 4])));
    42.into()
}
"#;
    run_rust_both(src, 42);
}

#[test]
fn private_types_do_not_pass_through_glob_imports() {
    let src = r#"
mod a {
    struct Pair<T>(T);
    enum Either<T> { Left(T) }
    pub fn size() -> usize {
        let Either::Left(x) = Either::Left(Pair(1u8));
        size_of_val(&x) + x.0 as usize
    }
}
mod b {
    pub struct Pair<T>(pub T, pub T);
    #[allow(dead_code)]
    pub enum Either<T> { Left(T), Right(T) }
}
use a::*;
use b::*;
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!((size_of::<Pair<u32>>(), size_of::<Either<u8>>(), size()), (8, 2, 2));
    42
}
"#;
    run_rust_both(src, 42);
}
