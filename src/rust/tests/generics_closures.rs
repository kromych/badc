//! Monomorphized generics, const generics, closures, RPIT, and cross-target
//! generic codegen tests.

use crate::rust::{CompileOptions, compile_source_with_options};
use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

use super::{expect_compile_err, format_errors, run_rust_both, with_large_stack};

#[test]
fn generic_functions_inference_turbofish_and_fn_ptrs() {
    run_rust_both(
        r#"
fn identity<T>(x: T) -> T {
    x
}

fn swap_pair<A, B>(a: A, b: B) -> (B, A) {
    (b, a)
}

fn pick_second<T>(_a: T, b: T) -> T {
    b
}

fn countdown<T>(n: i32, acc: i32, tag: T) -> i32 {
    if n <= 0 {
        acc
    } else {
        countdown(n - 1, acc + n, tag)
    }
}

fn main() -> i32 {
    let a = identity(10);
    let b = identity::<i64>(20) as i32;
    let (s1, s2) = swap_pair::<_, i64>(3i32, 4);
    let c = pick_second(100, 5i64) as i32;
    let f: fn(i32) -> i32 = identity;
    let g = identity::<i64>;
    let r = countdown(4, 0, true);
    a + b + (s1 as i32) + s2 + c + f(7) + (g(8) as i32) + r
}
"#,
        10 + 20 + 4 + 3 + 5 + 7 + 8 + 10,
    );
}

#[test]
fn generic_structs_impls_aliases_and_recursion() {
    run_rust_both(
        r#"
struct Pair<A, B> {
    first: A,
    second: B,
}

impl<A, B> Pair<A, B> {
    fn new(first: A, second: B) -> Self {
        Pair { first, second }
    }

    fn from_swapped(second: B, first: A) -> Self {
        Self::new(first, second)
    }

    fn swap(self) -> Pair<B, A> {
        Pair { first: self.second, second: self.first }
    }

    fn replace_first<C>(self, next: C) -> Pair<C, B> {
        Pair { first: next, second: self.second }
    }
}

struct Wrap<T>(T);

type IntPair<T> = Pair<i32, T>;

struct Tagged<T, U = i32> {
    val: T,
    tag: U,
}

struct Node<T> {
    val: T,
    next: *const Node<T>,
}

fn sum_list(mut p: *const Node<i32>) -> i32 {
    let mut acc = 0;
    while !p.is_null() {
        unsafe {
            acc += (*p).val;
            p = (*p).next;
        }
    }
    acc
}

struct Acc {
    base: i32,
}

impl Acc {
    fn combine<T, F: Fn(i32, T) -> i32>(&self, x: T, f: F) -> i32 {
        f(self.base, x)
    }
}

fn main() -> i32 {
    let p1 = Pair::new(10i32, 20i64);
    let p2 = Pair::<i32, i64>::from_swapped(5, 7);
    let p3 = Pair { first: 100, ..p1 };
    let sw = p2.swap();
    let rep = sw.replace_first(3i8);
    let ip: IntPair<i64> = Pair::new(2, 4);
    let w1 = Wrap(6);
    let w2 = Wrap::<i64>(8);
    let tg: Tagged<i32> = Tagged { val: 9, tag: 11 };

    let n3 = Node { val: 3, next: null::<Node<i32>>() };
    let n2 = Node { val: 2, next: &n3 as *const Node<i32> };
    let n1 = Node { val: 1, next: &n2 as *const Node<i32> };
    let list_sum = sum_list(&n1 as *const Node<i32>);

    let acc = Acc { base: 4 };
    let comb = acc.combine(5i64, |b, x| b + (x as i32));

    p3.first
        + (p3.second as i32)
        + (rep.first as i32)
        + rep.second
        + ip.first
        + (ip.second as i32)
        + w1.0
        + (w2.0 as i32)
        + tg.val
        + tg.tag
        + list_sum
        + comb
}
"#,
        100 + 20 + 3 + 7 + 2 + 4 + 6 + 8 + 9 + 11 + 6 + 9,
    );
}

#[test]
fn generic_enums_patterns_and_exhaustiveness() {
    run_rust_both(
        r#"
enum Option<T> {
    None,
    Some(T),
}

enum Result<T, E> {
    Ok(T),
    Err(E),
}

enum Msg<T> {
    Quit,
    Pair(T, T),
    Named { x: T, y: T },
}

use Option::*;

fn unwrap_or<T>(o: Option<T>, def: T) -> T {
    match o {
        Some(v) => v,
        None => def,
    }
}

fn inspect_ref(o: &Option<i32>) -> i32 {
    match o {
        None => -1,
        Some(v) => *v * 2,
    }
}

fn flatten_i32(oo: Option<Option<i32>>) -> i32 {
    match oo {
        Some(Some(v)) => v,
        Some(None) => 10,
        None => 20,
    }
}

fn eval_res(r: Result<i32, i64>) -> i32 {
    match r {
        Result::Ok(v) => v,
        Result::Err(e) => -(e as i32),
    }
}

fn eval_msg<T>(m: Msg<T>, f: impl Fn(T, T) -> i32) -> i32 {
    match m {
        Msg::Quit => 0,
        Msg::Pair(a, b) => f(a, b),
        Msg::Named { x, y } => f(x, y) + 1,
    }
}

fn main() -> i32 {
    let a = unwrap_or(Some(15), 0);
    let b = unwrap_or(Option::<i32>::None, 7);
    let o_ref = Some(6);
    let o_none: Option<i32> = None;
    let c = inspect_ref(&o_ref) + inspect_ref(&o_none);
    let d = flatten_i32(Some(Some(5))) + flatten_i32(Some(None)) + flatten_i32(None);
    let r1: Result<i32, i64> = Result::Ok(12);
    let r2: Result<i32, i64> = Result::Err(3);
    let e = eval_res(r1) + eval_res(r2);
    let m = eval_msg(Msg::Pair(2i32, 3), |x, y| x * y)
        + eval_msg(Msg::Named { x: 4i32, y: 5 }, |x, y| x + y)
        + eval_msg(Msg::<i32>::Quit, |x, y| x + y);
    a + b + c + d + e + m
}
"#,
        15 + 7 + (12 - 1) + (5 + 10 + 20) + (12 - 3) + (6 + 10),
    );

    // Non-exhaustive match on a monomorphized generic enum must still be rejected with witness!
    expect_compile_err(
        r#"
enum Option<T> { None, Some(T) }
fn bad(o: Option<i32>) -> i32 {
    match o {
        Option::Some(v) => v,
    }
}
fn main() -> i32 { bad(Option::Some(1)) }
"#,
        "Option<i32>::None",
    );
}

#[test]
fn const_generics_arrays_and_assoc_consts() {
    run_rust_both(
        r#"
struct FixedVec<T, const N: usize> {
    data: [T; N],
    len: usize,
}

impl<T, const N: usize> FixedVec<T, N> {
    const CAP: usize = N;

    fn new(fill: T) -> Self {
        FixedVec { data: [fill; N], len: 0 }
    }

    fn push(&mut self, val: T) {
        if self.len < N {
            self.data[self.len] = val;
            self.len += 1;
        }
    }

    fn sum_i32(&self) -> i32 where Self: Copy {
        0
    }

    fn get(&self, idx: usize) -> T {
        self.data[idx]
    }
}

fn array_sum<const N: usize>(arr: &[i32; N]) -> i32 {
    let mut s = 0;
    let mut i: usize = 0;
    while i < N {
        s += arr[i];
        i += 1;
    }
    s
}

struct Pad<const N: usize = 6> {
    buf: [u8; N],
}

fn main() -> i32 {
    let mut v: FixedVec<i32, 4> = FixedVec::new(0);
    v.push(10);
    v.push(20);
    v.push(30);
    let cap = FixedVec::<i32, 4>::CAP as i32;
    let arr = [1, 2, 3, 4, 5];
    let asum = array_sum(&arr);
    let pad: Pad = Pad { buf: [0u8; 6] };
    v.get(0) + v.get(1) + v.get(2) + cap + asum + (pad.buf.len() as i32)
}
"#,
        10 + 20 + 30 + 4 + 15 + 6,
    );
}

#[test]
fn closures_non_capturing_fn_coercion_and_early_return() {
    run_rust_both(
        r#"
fn apply_fp(x: i32, f: fn(i32) -> i32) -> i32 {
    f(x)
}

struct Handler {
    cb: fn(i32) -> i32,
}

fn main() -> i32 {
    let inline_res = (|x: i32| x + 1)(41);
    let zero_arg = || 7i32;
    let fp: fn(i32) -> i32 = |x| x * 3;
    let via_arg = apply_fp(5, |v| v + 2);
    let h = Handler { cb: |n| n - 1 };
    let abs_or_double = |x: i32| {
        if x < 0 {
            return -x;
        }
        x * 2
    };
    let pair_fn = |(a, b): (i32, i32)| a * 10 + b;

    inline_res
        + zero_arg()
        + fp(4)
        + via_arg
        + (h.cb)(10)
        + abs_or_double(-6)
        + abs_or_double(4)
        + pair_fn((2, 3))
}
"#,
        42 + 7 + 12 + 7 + 9 + 6 + 8 + 23,
    );
}

#[test]
fn closures_capturing_by_ref_mut_move_and_nested() {
    run_rust_both(
        r#"
fn call_by_ref<F: Fn(i32) -> i32>(f: &F, x: i32) -> i32 {
    f(x)
}

fn call_by_mut<F: FnMut(i32)>(f: &mut F, x: i32) {
    f(x);
}

fn main() -> i32 {
    // Immutable by-ref capture.
    let offset = 10;
    let add_off = |x: i32| x + offset;
    let r1 = add_off(5) + call_by_ref(&add_off, 7);

    // Mutable by-mut-ref capture.
    let mut total = 0;
    let mut accum = |x: i32| {
        total += x;
    };
    accum(3);
    call_by_mut(&mut accum, 8);
    accum(9);

    // `move` capture copies outer value at creation time.
    let mut k = 5;
    let moved = move |x: i32| x + k;
    k = 99;
    let r2 = moved(10);

    // Nested closures capturing from multiple outer scopes.
    let outer_val = 3;
    let outer = |b: i32| {
        let inner = |c: i32| outer_val + b + c;
        inner(10)
    };
    let r3 = outer(7);

    r1 + total + r2 + r3 + (k - 99)
}
"#,
        (15 + 17) + (3 + 8 + 9) + 15 + 20,
    );
}

#[test]
fn higher_order_generics_option_map_fold_and_impl_fn() {
    run_rust_both(
        r#"
enum Option<T> {
    None,
    Some(T),
}

impl<T> Option<T> {
    fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> {
        match self {
            Option::Some(v) => Option::Some(f(v)),
            Option::None => Option::None,
        }
    }

    fn unwrap_or(self, def: T) -> T {
        match self {
            Option::Some(v) => v,
            Option::None => def,
        }
    }
}

fn apply_twice<T, F>(x: T, f: F) -> T
where
    F: Fn(T) -> T,
{
    f(f(x))
}

fn apply_impl(x: i32, f: impl Fn(i32) -> i32) -> i32 {
    f(x)
}

fn slice_fold<T, A, F: FnMut(A, T) -> A>(xs: &[T], mut acc: A, mut f: F) -> A {
    let mut i: usize = 0;
    while i < xs.len() {
        acc = f(acc, xs[i]);
        i += 1;
    }
    acc
}

fn for_each<T>(xs: &[T], mut f: impl FnMut(T)) {
    let mut i: usize = 0;
    while i < xs.len() {
        f(xs[i]);
        i += 1;
    }
}

fn main() -> i32 {
    let offset = 3;
    let a = Option::Some(10)
        .map(|v| v * 2 + offset)
        .map(|v| v + 1)
        .unwrap_or(0);
    let b = Option::<i32>::None.map(|v| v * 10).unwrap_or(5);
    let c = apply_twice(4, |x| x * 2 + 1);
    let d = apply_impl(6, |x| x + offset);

    let arr = [1, 2, 3, 4];
    let scale = 2;
    let folded = slice_fold(&arr, 0, |acc, x| acc + x * scale);

    let mut side_sum = 0;
    for_each(&arr, |x| {
        side_sum += x * 3;
    });

    a + b + c + d + folded + side_sum
}
"#,
        24 + 5 + 19 + 9 + 20 + 30,
    );
}

#[test]
fn rpit_returning_closures_concrete_and_generic() {
    run_rust_both(
        r#"
fn make_adder(k: i32) -> impl Fn(i32) -> i32 {
    move |x| x + k
}

fn apply_twice<T, F: Fn(T) -> T>(x: T, f: F) -> T {
    f(f(x))
}

fn make_linear<T>(a: i32, b: i32, _tag: T) -> impl Fn(i32) -> i32 {
    move |x| a * x + b
}

struct Scale {
    factor: i32,
}

impl Scale {
    fn to_fn(&self) -> impl Fn(i32) -> i32 {
        let f = self.factor;
        move |x| x * f
    }
}

fn main() -> i32 {
    let direct = make_adder(5)(37);
    let add10 = make_adder(10);
    let stored = add10(2);
    let higher = apply_twice(10, make_adder(7));
    let lin = make_linear(3, 4, true);
    let sc = Scale { factor: 6 };
    let mul6 = sc.to_fn();
    direct + stored + higher + lin(5) + mul6(4)
}
"#,
        42 + 12 + 24 + 19 + 24,
    );
}

#[test]
fn generics_closures_edge_cases_zst_large_envs_and_currying() {
    run_rust_both(
        r#"
enum Option<T> {
    None,
    Some(T),
}

impl<T> Option<T> {
    fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> {
        match self {
            Option::Some(v) => Option::Some(f(v)),
            Option::None => Option::None,
        }
    }

    fn and_then<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U> {
        match self {
            Option::Some(v) => f(v),
            Option::None => Option::None,
        }
    }

    fn unwrap_or(self, def: T) -> T {
        match self {
            Option::Some(v) => v,
            Option::None => def,
        }
    }
}

struct Mapper<F> {
    op: F,
}

impl<F: Fn(i32) -> i32> Mapper<F> {
    fn new(op: F) -> Self {
        Mapper { op }
    }

    fn run(&self, x: i32) -> i32 {
        (self.op)(x)
    }
}

struct Buf<T, const N: usize> {
    data: [T; N],
}

fn wrap_buf<T, const N: usize>(data: [T; N]) -> Buf<T, N> {
    Buf { data }
}

fn make_zst_closure() -> impl Fn(i32) -> i32 {
    |x| x * 3
}

fn make_large_closure(a: i64, b: i64, c: i64, d: i64) -> impl Fn(i64) -> i64 {
    move |x| x + a + b + c + d
}

fn apply_generic<T, F: Fn(T) -> T>(x: T, f: F) -> T {
    f(x)
}

fn call_rpit_from_generic<T>(x: i32, _tag: T) -> i32 {
    let f = make_zst_closure();
    f(x)
}

fn main() -> i32 {
    // Non-capturing ZST closure via RPIT and generic parameter.
    let z = apply_generic(4, make_zst_closure()) + call_rpit_from_generic(5, true);

    // Large (>16 byte, 32-byte) capturing closure returned by value and passed by value.
    let big = make_large_closure(1, 2, 3, 4);
    let big_res = apply_generic(10i64, big) as i32;

    // Closure stored in a generic struct and invoked via inherent generic method.
    let bias = 7;
    let m = Mapper::new(move |x: i32| x + bias);
    let m_res = m.run(5);

    // Multi-level generic chaining: `and_then` + `map`.
    let chained = Option::Some(6)
        .and_then(|v| if v > 0 { Option::Some(v * 2) } else { Option::None })
        .map(|v| v + 3)
        .unwrap_or(0);

    // Const generic propagation across generic functions and structs.
    let buf = wrap_buf([2, 4, 6]);
    let bsum = buf.data[0] + buf.data[1] + buf.data[2];

    // Curried nested `move` closures.
    let base = 10;
    let curried = move |a: i32| move |b: i32| base + a + b;
    let cur_res = curried(3)(4);

    z + big_res + m_res + chained + bsum + cur_res
}
"#,
        (12 + 15) + 20 + 12 + 15 + 12 + 17,
    );
}

#[test]
fn cross_target_relocatable_generics_and_closures() {
    let src = r#"
enum Option<T> {
    None,
    Some(T),
}

impl<T> Option<T> {
    fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> {
        match self {
            Option::Some(v) => Option::Some(f(v)),
            Option::None => Option::None,
        }
    }

    fn unwrap_or(self, def: T) -> T {
        match self {
            Option::Some(v) => v,
            Option::None => def,
        }
    }
}

fn make_large(a: i64, b: i64, c: i64) -> impl Fn(i64) -> i64 {
    move |x| x + a + b + c
}

#[no_mangle]
pub extern "C" fn compute(n: i32) -> i32 {
    let f = make_large(1, 2, 3);
    let bias = f(n as i64) as i32;
    Option::Some(n).map(|v| v + bias).unwrap_or(0)
}

fn main() -> i32 {
    compute(18)
}
"#;
    with_large_stack(move || {
        for target in [
            Target::LinuxX64,
            Target::LinuxAarch64,
            Target::MacOSAarch64,
            Target::WindowsX64,
            Target::WindowsAarch64,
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
            assert!(
                obj.starts_with(b"\x7fELF"),
                "expected ELF relocatable object for {target:?}"
            );
        }
    });
}
