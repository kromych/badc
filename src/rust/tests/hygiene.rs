//! The locals and labels in the body of a macro are those of its definition, and those in its
//! arguments are those of the invocation.

use super::*;

#[test]
fn locals_of_a_body_and_of_its_arguments() {
    let src = r#"
macro_rules! twice { ($e:expr) => {{ let x = 10; $e + x }}; }
struct P { x: i32, y: i32 }
macro_rules! make { ($e:expr) => {{ let x = 1; let y = $e; P { x, y } }}; }
macro_rules! open { ($p:expr, $e:expr) => {{ let P { x, y } = $p; x * 100 + y * 10 + $e }}; }
macro_rules! fields { ($p:expr, $e:expr) => { match $p { P { x, y: z } => x * 100 + z * 10 + $e } }; }
macro_rules! inner { ($a:ident, $b:expr) => {{ let t = $a; let $a = $b; $a * 10 + t }}; }
macro_rules! outer { ($e:expr) => {{ let t = 2; inner!(t, $e + t) }}; }
macro_rules! call { ($e:expr) => { (|a: i32, b: i32| a * b + $e)(3, 4) }; }
macro_rules! swap { ($a:ident, $b:ident) => { let tmp = $a; $a = $b; $b = tmp; }; }
macro_rules! names { ($($n:ident),*) => {{ let ($($n,)*) = ($(stringify!($n),)*); [$($n),*] }}; }
macro_rules! or_else { ($o:expr, $d:expr) => { if let Some(v) = $o { v } else { $d } }; }

fn main() {
    let (x, y, z, t, v) = (5, 7, 9, 7, 8);
    let p = make!(x + y);
    let (a, b) = (5, 6);
    let (mut tmp, mut other) = (1, 2);
    swap!(tmp, other);
    let found = [
        twice!(x), p.x, p.y, open!(P { x: 1, y: 2 }, x), fields!(P { x: 1, y: 2 }, x + z),
        outer!(t), call!(a + b), tmp, other, or_else!(None::<i32>, v), or_else!(Some(3), v),
    ];
    let expected = [15, 1, 12, 125, 134, 92, 23, 2, 1, 8, 3];
    if found != expected || names!(a, b, c) != ["a", "b", "c"] { std::process::exit(1) }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}

#[test]
fn a_body_names_the_local_at_the_definition() {
    let src = r#"
fn main() {
    let x = 1;
    macro_rules! get { () => { x } }
    let first = get!();
    let x = 2;
    let second = (get!(), x);
    let third = { let x = 3; (get!(), x) };
    macro_rules! add { ($v:ident) => { $v += x } }
    let mut sum = 40;
    { let x = 50; add!(sum); sum += x - 50; }
    let get_shown = |x: i32| format!("{x}{}", get!());
    macro_rules! nested { ($v:ident) => { macro_rules! read { () => { ($v, x) } } } }
    let v = 9;
    nested!(v);
    let (v, x) = (v + 1, x + 1);
    let found = (first, second, third, sum, get_shown(7), read!(), v, x);
    if found != (1, (1, 2), (1, 3), 42, "71".to_string(), (9, 2), 10, 3) { std::process::exit(1) }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}

/// Constants, functions, fields, and methods have no hygiene: a local of the invocation does not
/// hide them in the body.
#[test]
fn items_that_a_body_names() {
    let src = r#"
const LIMIT: i32 = 3;
struct S { len: usize }
impl S { fn count(&self) -> usize { self.len } }
fn helper() -> i32 { 1 }
mod other { pub const HIDDEN: i32 = 5; pub fn hidden() -> i32 { HIDDEN } }

macro_rules! kind { ($v:expr) => { match $v { LIMIT => "limit", N if N < 0 => "negative", _ => "other" } } }
macro_rules! up { ($v:expr) => {{ let N = 1; $v + N }} }
macro_rules! next { ($v:expr) => { match $v { None => None, Some(v) => Some(v + 1) } } }
macro_rules! sizes { ($s:expr) => {{ let len = 3; let count = 4; $s.len + $s.count() + len + count }} }
macro_rules! shadowed { () => {{ let helper = helper() + 1; helper }} }
macro_rules! build { ($n:expr) => {{ let len = $n; S { len: len + 1 } }} }
macro_rules! call_helper { () => { helper() } }
macro_rules! read_const { () => {{ use other::*; HIDDEN + hidden() }} }

#[allow(non_snake_case)]
fn main() {
    let N = 20;
    let s = S { len: 2 };
    if (kind!(3), kind!(-1), kind!(N)) != ("limit", "negative", "other") { std::process::exit(1) }
    let empty = match None::<i32> { None => next!(None::<i32>), some => some };
    if (up!(N), next!(Some(1)), empty) != (21, Some(2), None) { std::process::exit(2) }
    if (sizes!(s), shadowed!(), build!(5).len) != (11, 2, 6) { std::process::exit(3) }
    let helper = 7;
    if call_helper!() + helper != 8 { std::process::exit(4) }
    let hidden = { let hidden = 1; read_const!() + hidden };
    if hidden != 11 { std::process::exit(5) }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}

#[test]
fn variables_in_format_strings() {
    let src = r#"
macro_rules! show { ($v:expr) => {{ let val = $v; format!("<{val}>") }} }
macro_rules! wide { ($v:expr) => {{ let w = 6; format!("{:>w$}|{a}", $v, w = w, a = w) }} }
macro_rules! both { ($f:literal) => {{ let val = 1; format!($f) + &val.to_string() }} }
fn main() {
    let val = 4;
    if show!(val + 1) != "<5>" || wide!(val) != "     4|6" || both!("{val}") != "41" {
        std::process::exit(1)
    }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}

#[test]
fn labels_of_a_body() {
    let src = r#"
macro_rules! first { ($it:expr, $c:expr) => {{ let mut r = None; 'l: for i in $it { if $c(i) { r = Some(i); break 'l; } } r }}; }
macro_rules! repeat { ($n:expr, $body:expr) => {{ let mut k = 0; 'l: while k < $n { k += 1; if k == 3 { continue 'l; } $body } k }}; }
macro_rules! leave { ($l:lifetime) => { break $l }; }
fn main() {
    let i = 100;
    let found = first!([1, 2, 3, 4], |v| v > 2 && v < i);
    let mut k = 0;
    // The label in the argument is the one around the invocation.
    let count = 'l: loop {
        repeat!(10, { k += 1; if k == 5 { break 'l k; } });
        break 0;
    };
    'l: loop { loop { leave!('l) } }
    if found != Some(3) || count != 5 { std::process::exit(1) }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}

/// The names of items in the body of a `macro` item mean what they mean at its definition.
#[test]
fn items_in_macro_items() {
    let src = r#"
#![feature(decl_macro)]
mod m {
    use std::{cmp::max as larger, str};
    pub mod part { pub fn one() -> i32 { 1 } }
    const LIMIT: i32 = 30;
    pub union Bits { pub i: i32, pub u: u32 }
    pub unsafe extern "C" fn helper(x: i32) -> i32 { x + 2 }
    macro inner($($t:tt)*) { $($t)* }
    pub macro outer($e:expr) {{
        fn text(s: &str) -> &str { str::from_utf8(s.as_bytes()).unwrap() }
        let LIMIT_ = $e + text("").len() as i32;
        inner!(larger(LIMIT, LIMIT_) + part::one() + unsafe { helper(2) + Bits { u: 3 }.i })
    }}
}
use m::outer;
fn main() {
    let (one, larger) = (|| 100, 4);
    let helper = |x: i32| x + 1000;
    if one() + helper(larger) != 1104 || outer!(larger + 27) != 39 { std::process::exit(1) }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}

/// A `macro` item in a function sees the variables before it, and the ones at the invocation
/// only if it has no hygiene.
#[test]
fn variables_in_macro_items() {
    let src = r#"
#![feature(decl_macro, rustc_attrs)]
fn step() -> i32 { 1000 }
#[rustc_macro_transparency = "transparent"]
macro add_to($name:ident) {{ let extra = 5; total += extra + $name; }}
fn main() {
    let mut total = 1;
    let step = |x: i32| x * 2;
    macro grow($($e:expr),*) { $( total += step($e); )* }
    {
        let (total, step) = (50, 7);
        grow!(total, step);
        assert_eq!((total, step), (50, 7));
    }
    let part = 4;
    add_to!(part);
    // 1 + 100 + 14 + 5 + 4, and the variable of the transparent macro stays in its block.
    if total != 124 || self::step() != 1000 { std::process::exit(1) }
    std::process::exit(42)
}
"#;
    run_rust_both(src, 42);
}
