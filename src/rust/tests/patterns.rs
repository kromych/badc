//! Patterns, the paths in them, and the macro fragments that they are made of.

use super::*;

#[test]
fn range_patterns_of_every_kind() {
    let src = r#"
mod m { pub const LO: u8 = 3; pub const HI: u8 = 9; }
struct K;
impl K { const A: i32 = 5; const B: i32 = 8; }
trait T { const Z: i32; }
impl T for K { const Z: i32 = 6; }
struct G<const N: i32>;
impl<const N: i32> G<N> { const V: i32 = N * 2; }

fn f(x: u8) -> i32 {
    match x { ..=2 => 0, m::LO..m::HI => 1, m::HI => 2, 10..=20 => 3, 200.. => 5, _ => 4 }
}
fn g(x: i32) -> i32 {
    match x {
        ..-5 => 0, -5..=-1 => 1, K::A => 2, <K as T>::Z..=K::B => 3, G::<6>::V.. => 5, _ => 4,
    }
}
fn h(x: char) -> i32 { match x { 'a'..='f' => 1, 'g'.. => 2, ..'0' => 3, _ => 4 } }
fn i(x: f64) -> i32 { match x { ..0.0 => 1, 0.0..=1.5 => 2, 1.5.. => 3, _ => 4 } }

fn digits(values: impl Iterator<Item = i32>) -> i64 {
    values.fold(0, |all, v| all * 10 + i64::from(v))
}

fn main() { std::process::exit(run()) }
fn run() -> i32 {
    let a = digits([0u8, 2, 3, 8, 9, 10, 20, 21, 199, 200, 255].into_iter().map(f));
    let b = digits([-9, -5, -1, 0, 5, 6, 8, 11, 12, 13].into_iter().map(g));
    let c = digits(['a', 'f', 'g', 'z', ' ', '1', 'A'].into_iter().map(h));
    let d = digits([-1.0, 0.0, 1.5, 2.0, f64::NAN].into_iter().map(i));
    if a != 112334455 { return 1; }
    if b != 114233455 { return 2; }
    if c != 1122344 { return 3; }
    if d != 12234 { return 4; }
    42
}
"#;
    run_rust_both(src, 42);
}

/// A substituted expression, literal, or type can be the end of a range, a path can name a
/// structure, and a pattern goes on after a substituted one.
#[test]
fn patterns_from_macro_fragments() {
    let src = r#"
struct K;
impl K { const A: i32 = 5; const B: i32 = 8; }
struct P { a: i32, b: i32 }
struct S(i32, i32);

macro_rules! between { ($a:expr, $b:expr, $x:expr) => { match $x { $a..=$b => 1, $b.. => 2, _ => 3 } } }
macro_rules! from { ($a:literal, $x:expr) => { match $x { $a.. => 1, _ => 3 } } }
macro_rules! named { ($t:ty, $x:expr) => { match $x { <$t>::A..=<$t>::B => 1, _ => 3 } } }
macro_rules! field { ($t:path, $x:expr) => {{ let $t { a, .. } = $x; a }} }
macro_rules! second { ($t:path, $x:expr) => {{ let $t(_, b) = $x; b }} }
macro_rules! also { ($p:pat, $x:expr) => { match $x { $p | 100 => 1, _ => 0 } } }
macro_rules! is { ($x:expr, $p:pat $(if $g:expr)?) => { match $x { $p $(if $g)? => 1, _ => 0 } } }
macro_rules! any { ($x:expr, $($p:pat_param)|+) => { is!($x, $($p)|+ if $x != 4) } }

fn main() { std::process::exit(run()) }
fn run() -> i32 {
    if [between!(3, 7, 5), between!(3, 7, 9), between!(-3, 7, -9)] != [1, 2, 3] { return 1; }
    if [from!(3, 5), from!(-3, -5), named!(K, 7), named!(K, 9)] != [1, 3, 1, 3] { return 2; }
    if field!(P, P { a: 4, b: 5 }) + second!(S, S(1, 2)) != 6 { return 3; }
    if [also!(1..=3, 100), also!(1..=3, 2), also!(1..=3, 4)] != [1, 1, 0] { return 4; }
    if [any!(1, 1 | 4), any!(4, 1 | 4), any!(5, 1 | 4)] != [1, 0, 0] { return 5; }
    42
}
"#;
    run_rust_both(src, 42);
}

/// The path of a tuple struct pattern names a value, so a type parameter does not hide it.
#[test]
fn a_constructor_with_the_name_of_a_type_parameter() {
    let src = r#"
enum Repr<Packed> { Packed(Packed), Align(u32) }
impl<Packed: Copy> Repr<Packed> {
    fn pick(&self) -> Option<&Packed> {
        use Repr::*;
        match self { Packed(p) => Some(p), Align(_) => None }
    }
    fn align(&self) -> u32 {
        use Repr::*;
        if let Align(n) = self { *n } else { 0 }
    }
}

fn main() { std::process::exit(run()) }
fn run() -> i32 {
    let (a, b): (Repr<u8>, Repr<u8>) = (Repr::Packed(40), Repr::Align(2));
    if b.pick().is_some() { return 1; }
    i32::from(*a.pick().unwrap()) + b.align() as i32
}
"#;
    run_rust_both(src, 42);
}

/// `>>`, `>=`, `&&`, and the like are two tokens where the grammar expects their first character.
#[test]
fn operators_that_are_two_tokens() {
    let src = r#"
trait Id { type T; }
impl<A> Id for A { type T = A; }
struct W<T>(T);
impl<T> W<W<T>> { fn inner(self) -> T { self.0.0 } }
impl W<<W<u8> as Id>::T> { fn byte(&self) -> u8 { self.0.0 } }
fn double(x: &&mut i32) -> i32 { **x * 2 }
macro_rules! inside { ($o:ident < $t:ty >) => { stringify!($o, $t) } }
macro_rules! var { ($n:ident : $t:ty = $e:expr) => { let $n: $t = $e; } }
macro_rules! args { ($($t:ty),* > $rest:tt) => { [$(core::mem::size_of::<$t>()),*, $rest] } }
fn main() {
    let v: Vec<Vec<u8>>= vec![vec![1]];
    let add = |_: i32||y: i32| y + 1;
    let inner = <<W<W<i32>> as Id>::T as Id>::T::inner;
    let mut n = 4;
    let refs = &&5;
    let &&five = refs;
    var!(o: Option<Option<u8>>= Some(Some(6)));
    let found = [v[0][0] as i32, add(1)(2), double(&&mut n), inner(W(W(7))), W(W(8u8)).byte() as i32, five, o.unwrap().unwrap() as i32];
    if found != [1, 3, 8, 7, 8, 5, 6] { std::process::exit(1) }
    if inside!(Vec<Vec<u8>>) != "Vec, Vec<u8>" { std::process::exit(2) }
    if args!(u8, Option<Box<u8>>> 3) != [1, 8, 3] { std::process::exit(3) }
    let none = || || 9;
    if none()() != 9 || !(true&&!false||false) { std::process::exit(4) }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}
