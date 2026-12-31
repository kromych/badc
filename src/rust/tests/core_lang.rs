//! Core language, ADTs, exhaustiveness, patterns, macros, slices, strings,
//! 128-bit integers, modules, `cfg`, and cross-target relocatable emission tests.

use super::*;

#[test]
fn arithmetic_loops_and_labeled_breaks() {
    run_rust_both(
        r#"
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let mut sum: i32 = 0;
    for i in 1..=10 {
        sum += i;
    }
    let found: i32 = 'outer: loop {
        let mut j = 0;
        while j < 10 {
            if j == 7 {
                break 'outer j * 3;
            }
            j += 1;
        }
        break 0;
    };
    let blk: i32 = 'b: {
        if sum == 55 {
            break 'b 10;
        }
        0
    };
    sum + found + blk
}
"#,
        55 + 21 + 10,
    );
}

#[test]
fn nested_tuple_indexing_and_literals() {
    run_rust_both(
        r##"
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let nested = ((10i32, 20i32), (30i32, 40i32));
    let hex = 0x10_i32;
    let bin = 0b1010_i32;
    let oct = 0o10_i32;
    let raw = r#"hello"#;
    let c = 'A' as i32;
    nested.0.1 + nested.1.0 + hex + bin + oct + (raw.len() as i32) + (c - 65)
}
"##,
        20 + 30 + 16 + 10 + 8 + 5,
    );
}

#[test]
fn adt_enums_and_exhaustive_match() {
    run_rust_both(
        r#"
enum Shape {
    Unit,
    Circle(i32),
    Rect { w: i32, h: i32 },
}

fn area_proxy(s: Shape) -> i32 {
    match s {
        Shape::Unit => 1,
        Shape::Circle(r) => r * r * 3,
        Shape::Rect { w, h } => w * h,
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let a = area_proxy(Shape::Unit);
    let b = area_proxy(Shape::Circle(4));
    let c = area_proxy(Shape::Rect { w: 6, h: 7 });
    a + b + c
}
"#,
        1 + 48 + 42,
    );
}

#[test]
fn c_like_enum_discriminants_and_or_patterns() {
    run_rust_both(
        r#"
#[repr(i32)]
enum Status {
    Ok = 0,
    Warn = 10,
    Err = 20,
    Fatal = 30,
}

fn score(s: Status) -> i32 {
    match s {
        Status::Ok => 1,
        Status::Warn | Status::Err => 5,
        Status::Fatal => 9,
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let d = Status::Err as i32;
    score(Status::Ok) + score(Status::Warn) + score(Status::Err) + score(Status::Fatal) + d
}
"#,
        1 + 5 + 5 + 9 + 20,
    );
}

#[test]
fn exhaustive_match_nested_and_ranges() {
    run_rust_both(
        r#"
fn classify_u8(x: u8) -> i32 {
    match x {
        0 => 1,
        1..=99 => 2,
        100..=199 => 3,
        200..=255 => 4,
    }
}

fn classify_i8(x: i8) -> i32 {
    match x {
        -128..0 => 10,
        0 => 20,
        1..=127 => 30,
    }
}

fn pair_bool(a: bool, b: bool) -> i32 {
    match (a, b) {
        (true, true) => 1,
        (true, false) => 2,
        (false, true | false) => 3,
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    classify_u8(0)
        + classify_u8(42)
        + classify_u8(150)
        + classify_u8(255)
        + classify_i8(-5)
        + classify_i8(0)
        + classify_i8(5)
        + pair_bool(true, false)
        + pair_bool(false, true)
}
"#,
        1 + 2 + 3 + 4 + 10 + 20 + 30 + 2 + 3,
    );
}

#[test]
fn non_exhaustive_matches_rejected_with_witnesses() {
    // Missing C-like enum variant.
    expect_compile_err(
        r#"
enum Color { Red, Green, Blue }
fn f(c: Color) -> i32 {
    match c {
        Color::Red => 1,
        Color::Green => 2,
    }
}
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 { f(Color::Red) }
"#,
        "Color::Blue",
    );

    // Missing payload ADT variant.
    expect_compile_err(
        r#"
enum Msg { Quit, Move(i32, i32), Write { len: i32 } }
fn f(m: Msg) -> i32 {
    match m {
        Msg::Quit => 0,
        Msg::Move(x, y) => x + y,
    }
}
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 { f(Msg::Quit) }
"#,
        "Msg::Write",
    );

    // Missing nested tuple bool case.
    expect_compile_err(
        r#"
fn f(a: bool, b: bool) -> i32 {
    match (a, b) {
        (true, _) => 1,
        (false, false) => 2,
    }
}
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 { f(true, true) }
"#,
        "(false, true)",
    );

    // Integer range gap.
    expect_compile_err(
        r#"
fn f(x: u8) -> i32 {
    match x {
        0..=99 => 1,
        101..=255 => 2,
    }
}
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 { f(0) }
"#,
        "100",
    );

    // Guarded arm does not guarantee exhaustiveness.
    expect_compile_err(
        r#"
fn f(b: bool) -> i32 {
    match b {
        true => 1,
        false if 1 == 1 => 2,
    }
}
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 { f(true) }
"#,
        "false",
    );

    // Missing empty slice case.
    expect_compile_err(
        r#"
fn f(s: &[i32]) -> i32 {
    match s {
        [x, ..] => *x,
    }
}
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 { let a = [1]; f(&a) }
"#,
        "[]",
    );
}

#[test]
fn match_ergonomics_at_bindings_and_guards() {
    run_rust_both(
        r#"
enum Opt {
    None,
    Some(i32),
}

fn inspect(o: &Opt) -> i32 {
    match o {
        Opt::Some(v @ 10..=20) if *v % 2 == 0 => *v + 100,
        Opt::Some(v) => *v,
        Opt::None => -1,
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let a = Opt::Some(14);
    let mut b = Opt::Some(15);
    if let Opt::Some(v) = &mut b {
        *v += 5;
    }
    let c = Opt::None;
    inspect(&a) + inspect(&b) + inspect(&c)
}
"#,
        114 + 120 - 1,
    );
}

#[test]
fn if_let_while_let_and_let_else() {
    run_rust_both(
        r#"
enum Step {
    Val(i32),
    Done,
}

struct Counter {
    cur: i32,
}

impl Counter {
    fn next(&mut self) -> Step {
        if self.cur <= 0 {
            Step::Done
        } else {
            let v = self.cur;
            self.cur -= 1;
            Step::Val(v)
        }
    }
}

fn unwrap_or_ten(s: Step) -> i32 {
    let Step::Val(x) = s else {
        return 10;
    };
    x * 2
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let mut c = Counter { cur: 5 };
    let mut acc = 0;
    while let Step::Val(n) = c.next() {
        acc += n;
    }
    let mut bonus = 0;
    if let Step::Val(k) = Step::Val(7) {
        bonus = k;
    }
    acc + bonus + unwrap_or_ten(Step::Val(4)) + unwrap_or_ten(Step::Done)
}
"#,
        15 + 7 + 8 + 10,
    );
}

#[test]
fn macro_rules_precedence_repetitions_and_recursion() {
    run_rust_both(
        r#"
macro_rules! mul2 {
    ($e:expr) => {
        $e * 2
    };
}

macro_rules! sum {
    () => { 0i32 };
    ($x:expr) => { $x };
    ($head:expr, $($tail:expr),+ $(,)?) => {
        $head + sum!($($tail),+)
    };
}

macro_rules! make_pair_struct {
    ($name:ident, $t:ty) => {
        struct $name {
            a: $t,
            b: $t,
        }
        impl $name {
            fn total(&self) -> $t {
                self.a + self.b
            }
        }
    };
}

make_pair_struct!(Pair, i32);

macro_rules! inc_all {
    ($($v:ident),*) => {
        $(
            $v += 1;
        )*
    };
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // `:expr` wrapping must preserve precedence: (1 + 2) * 2 == 6, NOT 1 + (2 * 2) == 5.
    let prec = mul2!(1 + 2);
    let s = sum!(1, 2, 3, 4, 5,);
    let p = Pair { a: 10, b: 12 };
    let mut x = 3;
    let mut y = 4;
    inc_all!(x, y);
    let tag = stringify!(hello_world);
    let joined = concat!("ab", "cde");
    let m = if matches!(prec, 6) { 1 } else { 0 };
    let has_badc = if cfg!(badc) { 1 } else { 0 };
    prec + s + p.total() + x + y + (tag.len() as i32) + (joined.len() as i32) + m + has_badc
}
"#,
        6 + 15 + 22 + 4 + 5 + 11 + 5 + 1 + 1,
    );
}

#[test]
fn structs_methods_associated_consts_and_unions() {
    run_rust_both(
        r#"
#[repr(C)]
struct Vec2 {
    x: i32,
    y: i32,
}

impl Vec2 {
    const SCALE: i32 = 2;

    fn new(x: i32, y: i32) -> Self {
        Vec2 { x, y }
    }

    fn dot(&self, other: &Vec2) -> i32 {
        self.x * other.x + self.y * other.y
    }

    fn scale_in_place(&mut self, k: i32) {
        self.x *= k;
        self.y *= k;
    }
}

#[repr(C)]
union Bits {
    i: u32,
    b: [u8; 4],
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let mut a = Vec2::new(3, 4);
    a.scale_in_place(Vec2::SCALE);
    let b = Vec2 { x: 1, ..a };
    let u = Bits { i: 0x01020304 };
    let low = unsafe { u.b[0] } as i32;
    a.dot(&b) + low
}
"#,
        (6 + 8 * 8) + 4,
    );
}

#[test]
fn slices_subslice_and_recursive_slice_match() {
    run_rust_both(
        r#"
fn sum_slice(s: &[i32]) -> i32 {
    match s {
        [] => 0,
        [first, rest @ ..] => *first + sum_slice(rest),
    }
}

fn first_plus_last(s: &[i32]) -> i32 {
    match s {
        [] => 0,
        [only] => *only * 2,
        [a, .., b] => *a + *b,
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let arr = [10i32, 20, 30, 40, 50];
    let mid = &arr[1..4];
    let head = &arr[..=1];
    sum_slice(mid) + first_plus_last(&arr) + first_plus_last(head)
}
"#,
        (20 + 30 + 40) + (10 + 50) + (10 + 20),
    );
}

#[test]
fn str_matching_and_bytes() {
    run_rust_both(
        r#"
fn code_for(s: &str) -> i32 {
    match s {
        "alpha" => 10,
        "beta" => 20,
        _ => 99,
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let a = "alpha";
    let b = "beta";
    let eq = if a == "alpha" && a != b { 1 } else { 0 };
    code_for(a) + code_for(b) + code_for("gamma") + (a.len() as i32) + eq
}
"#,
        10 + 20 + 99 + 5 + 1,
    );
}

#[test]
fn int128_and_builtin_int_methods() {
    run_rust_both(
        r#"
fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let big: u128 = (1u128 << 70) + 12345u128;
    let q: u128 = big / 1000u128;
    let r: u128 = big % 1000u128;
    let back: u128 = q * 1000u128 + r;
    let ok128: i32 = if back == big { 10 } else { 0 };

    let neg: i128 = -100000000000000000000000i128;
    let sq: i128 = neg / 1000000000000000000000i128;
    let ok_s128: i32 = if sq == -100i128 { 20 } else { 0 };

    let ones = 0b101101u32.count_ones() as i32;
    let wrap = 250u8.wrapping_add(10) as i32;
    let sat = 5u8.saturating_sub(20) as i32;
    let rot = 0x8000_0001u32.rotate_left(1);
    let rot_ok: i32 = if rot == 3 { 7 } else { 0 };
    ok128 + ok_s128 + ones + wrap + sat + rot_ok
}
"#,
        10 + 20 + 4 + 4 + 7,
    );
}

#[test]
fn floats_fn_pointers_consts_and_modules() {
    run_rust_both(
        r#"
mod math {
    pub const FACTOR: i32 = 3;

    pub fn triple(x: i32) -> i32 {
        x * FACTOR
    }
}

use math::triple;

static mut ACCUM: i32 = 10;

fn apply(f: fn(i32) -> i32, x: i32) -> i32 {
    f(x)
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let f: f64 = 1.5 + 2.25;
    let fi: i32 = (f * 4.0) as i32;
    let g: f32 = 2.5f32 * 2.0f32;
    let gi: i32 = g as i32;
    unsafe {
        ACCUM += apply(triple, 5);
        fi + gi + ACCUM
    }
}
"#,
        15 + 5 + 25,
    );
}

#[test]
fn cfg_and_test_mode() {
    let src = r#"
#[cfg(my_flag)]
fn val() -> i32 { 42 }

#[cfg(not(my_flag))]
fn val() -> i32 { 7 }

#[test]
fn check_val() {
    assert_eq!(val(), 42);
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    val()
}
"#;
    if reference::requested() {
        return reference::check(src, None, &["--cfg", "my_flag"]).unwrap();
    }
    with_large_stack(move || {
        let opts = CompileOptions::default().with_cfg_flag("my_flag");
        let prog = compile_source_with_options(src, &opts).unwrap_or_else(|e| {
            panic!("{e}");
        });
        assert_eq!(Vm::new(prog).run().unwrap(), 42);

        let test_opts = CompileOptions::default()
            .with_cfg_flag("my_flag")
            .with_test_mode(true);
        // Its output would come between that of the tests here, so it does not run.
        let test_prog = compile_source_with_options(src, &test_opts).unwrap_or_else(|e| {
            panic!("{e}");
        });
        assert!(
            test_prog
                .symbols
                .iter()
                .any(|s| s.name.contains("check_val"))
        );
    });
}

#[test]
fn cross_target_relocatable_emission() {
    let src = r#"
enum Op {
    Add(i32, i32),
    Neg(i32),
}

#[unsafe(no_mangle)]
pub extern "C" fn eval_op(tag: i32, a: i32, b: i32) -> i32 {
    let op = if tag == 0 { Op::Add(a, b) } else { Op::Neg(a) };
    match op {
        Op::Add(x, y) => x + y,
        Op::Neg(x) => -x,
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    eval_op(0, 20, 22)
}
"#;
    compile_for(
        &[
            Target::LinuxX64,
            Target::LinuxAarch64,
            Target::MacOSAarch64,
            Target::WindowsX64,
            Target::WindowsAarch64,
        ],
        src,
    );
}

#[test]
fn features_of_other_processors() {
    compile_for(
        &[Target::LinuxX64, Target::WindowsX64],
        r#"
use std::arch::x86_64::*;
#[target_feature(enable = "sse4.1")]
fn sum(a: __m128i) -> __m128i { _mm_add_epi8(a, a) }
#[target_feature(enable = "avx2")]
fn twice(a: __m128i) -> __m128i { sum(sum(a)) }
fn main() {
    let a = unsafe { twice(_mm_setzero_si128()) };
    let _ = a;
}
"#,
    );
}

/// Windows x64 returns `__m128` in xmm0, and a structure of one through the
/// hidden pointer.
#[test]
fn results_of_16_bytes_in_a_register_on_windows_x64() {
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    let src = r#"
use std::arch::x86_64::*;
#[repr(C)]
pub struct Held<T> { v: T }
#[unsafe(no_mangle)]
pub extern "C" fn vector(v: __m128) -> __m128 { v }
#[unsafe(no_mangle)]
pub extern "C" fn held_vector(v: __m128) -> Held<__m128> { Held { v } }
#[unsafe(no_mangle)]
pub extern "win64" fn win64_vector(v: __m128i) -> __m128i { v }
#[unsafe(no_mangle)]
pub extern "C" fn integer(v: u128) -> u128 { v }
#[unsafe(no_mangle)]
pub extern "C" fn held_integer(v: i128) -> Held<i128> { Held { v } }
#[unsafe(no_mangle)]
pub extern "win64" fn win64_integer(v: i128) -> i128 { v }
fn main() {}
"#;
    if reference::requested() {
        return;
    }
    with_large_stack(move || {
        for (target, structure) in [(Target::WindowsX64, false), (Target::LinuxX64, true)] {
            let opts = CompileOptions::default().with_target(target);
            let prog = compile_source_with_options(src, &opts).expect("compiles");
            let funcs = produce_ssa_funcs(&prog, target, false, true).expect("ssa");
            for value in ["vector", "integer"] {
                for (prefix, in_register) in [("", true), ("held_", structure), ("win64_", true)] {
                    let name = format!("{prefix}{value}");
                    let f = funcs.iter().find(|f| f.name == name).expect(value);
                    assert_eq!(f.ret_agg.is_some(), in_register, "{target:?} {name}");
                }
            }
        }
    });
}

/// Instances of a function with the same code are one, unless a debugger shows their types. A
/// function with a symbol of its own stays.
#[test]
fn instances_with_the_same_code_are_one_function() {
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    let src = r#"
use std::hint::black_box;
struct Name<'a>(&'a str);
#[inline(never)]
fn pass<T>(x: T) -> T { black_box(x) }
#[inline(never)]
fn twice<T>(x: T) -> T { pass(pass(x)) }
#[unsafe(no_mangle)]
pub extern "C" fn one_symbol(x: u32) -> u32 { x }
#[unsafe(no_mangle)]
pub extern "C" fn other_symbol(x: u32) -> u32 { x }
fn main() {
    let (byte, text, name) = (1u8, String::new(), Name(""));
    twice(&byte);
    twice(&text);
    twice(&name);
    twice(Some(&name));
    twice(1.5f64);
}
"#;
    if reference::requested() {
        return;
    }
    with_large_stack(move || {
        for (has_debug_info, instances) in [(false, 2), (true, 5)] {
            let opts = CompileOptions {
                debug_info: has_debug_info,
                ..Default::default()
            };
            let prog = compile_source_with_options(src, &opts).expect("compiles");
            let funcs = produce_ssa_funcs(&prog, opts.target, false, true).expect("ssa");
            let named = |part: &str| funcs.iter().filter(|f| f.name.contains(part)).count();
            assert_eq!(named("twice"), instances);
            assert_eq!(named("_symbol"), 2);
        }
    });
}

#[test]
fn features_that_a_target_does_not_have() {
    if reference::requested() {
        return;
    }
    with_large_stack(|| {
        for (target, feature) in [(Target::LinuxX64, "neon"), (Target::LinuxAarch64, "avx")] {
            let source =
                format!("#[target_feature(enable = \"{feature}\")] fn f() {{}} fn main() {{}}");
            let options = CompileOptions::default().with_target(target);
            let errors = compile_source_with_options(&source, &options).expect_err(feature);
            let wanted = format!("the feature named `{feature}` is not valid for this target");
            assert!(format!("{errors}").contains(&wanted), "{errors}");
        }
    });
}

#[test]
fn symbols_have_ascii_names() {
    let message = "`#[no_mangle]` requires ASCII identifier";
    expect_compile_err("#[unsafe(no_mangle)] pub fn \u{e9}() {}", message);
    expect_compile_err("#[unsafe(no_mangle)] pub static \u{e9}: u8 = 1;", message);
}

/// A function of the system that no C header declares has a library in the source of `std`. So the
/// link has to find only functions that badc's C library defines.
#[test]
fn std_names_the_library_of_each_function_of_the_system() {
    const SOURCE: &str = r#"
use std::io::{self, IsTerminal, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::{Condvar, Mutex, mpsc, RwLock};
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs, process, thread};
thread_local!(static T: std::cell::RefCell<String> = std::cell::RefCell::new(String::new()));
fn files() -> io::Result<()> {
    let dir = env::temp_dir().join("badc-names");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("a"), "a")?;
    fs::copy(dir.join("a"), dir.join("b"))?;
    fs::rename(dir.join("b"), dir.join("c"))?;
    fs::hard_link(dir.join("a"), dir.join("d"))?;
    let file = fs::File::open(dir.join("a"))?;
    file.sync_data()?;
    file.set_times(fs::FileTimes::new().set_modified(SystemTime::now()))?;
    file.try_clone()?.metadata()?.permissions();
    file.lock()?;
    for entry in fs::read_dir(&dir)? { entry?.file_type()?; }
    fs::canonicalize(&dir)?;
    fs::remove_dir_all(&dir)
}
fn network() -> io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let mut stream = TcpStream::connect(listener.local_addr()?)?;
    stream.set_read_timeout(Some(Duration::from_millis(1)))?;
    stream.write_all(b"x")?;
    listener.accept()?.0.read(&mut [0])?;
    UdpSocket::bind("localhost:0")?.local_addr()?;
    Ok(())
}
fn threads() {
    T.with(|t| t.borrow_mut().push('x'));
    let (send, receive) = mpsc::channel();
    let work = thread::Builder::new().name("w".into()).stack_size(1 << 20);
    work.spawn(move || { thread::sleep(Duration::from_millis(1)); send.send(1).unwrap() }).unwrap();
    println!("{:?} {:?}", receive.recv(), thread::available_parallelism());
    let (lock, ready) = (Mutex::new(false), Condvar::new());
    drop(ready.wait_timeout(lock.lock().unwrap(), Duration::from_millis(1)));
    drop(RwLock::new(1).read());
}
fn main() {
    println!("{:?} {:?}", files(), network());
    threads();
    println!("{:?}", process::Command::new("true").arg("x").env("A", "b").output());
    println!("{:?} {:?} {:?}", env::current_exe(), env::current_dir(), env::vars().count());
    println!("{:?} {}", Instant::now().elapsed(), io::stdout().is_terminal());
    println!("{}", io::Error::from_raw_os_error(2));
    let x = env::args().count() as f64;
    println!("{} {} {}", x.mul_add(x, x), x.sinh(), (x as f32).mul_add(2.0, 1.0));
    println!("{:?}", std::collections::HashMap::from([(1, 2)]));
}
"#;
    for target in [Target::MacOSAarch64, Target::LinuxX64, Target::LinuxAarch64] {
        with_large_stack(move || {
            let options = CompileOptions::default().with_target(target);
            let program = compile_source_with_options(SOURCE, &options).expect("the program");
            let foreign = program.symbols.iter();
            let foreign = foreign.filter(|s| !s.defined_here && s.is_fun_entity());
            for symbol in foreign {
                let definition = alloc::format!(" {}(", symbol.name);
                let mut sources = crate::runtime::embedded_libc().iter();
                let is_ours = sources.any(|(_, source)| source.contains(&definition));
                assert!(is_ours, "{target:?}: `{}` has no library", symbol.name);
            }
        });
    }
}
