//! Calls between badc and the host's C compilers. A callee and its caller are
//! units of their own; each compiler builds both, badc links every pair, and
//! the program returns the number of the first check that fails.

use std::process::Command;

mod common;
use common::TempDir;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    Badc,
    Gcc,
    Clang,
}

/// The first program of each family among the usual names. A Windows host has
/// badc alone.
fn compilers() -> Vec<(Family, &'static str)> {
    let mut found = vec![(Family::Badc, env!("CARGO_BIN_EXE_badc"))];
    let names: &[&str] = if cfg!(windows) {
        &[]
    } else {
        &["cc", "gcc", "clang"]
    };
    for name in names {
        let Ok(out) = Command::new(name).arg("--version").output() else {
            continue;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let family = if text.contains("clang") {
            Family::Clang
        } else if text.contains("Free Software Foundation") {
            Family::Gcc
        } else {
            continue;
        };
        if out.status.success() && !found.iter().any(|&(f, _)| f == family) {
            found.push((family, name));
        }
    }
    found
}

fn run(cmd: &mut Command, what: &str) {
    cmd.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
    let out = cmd.output().unwrap_or_else(|e| panic!("{what}: {e}"));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{what} failed:\n{text}");
}

/// Builds `callee` and `caller`, each after `shared`, with every compiler
/// `with` admits, unoptimized and optimized, and runs all pairs.
fn every_pair_agrees(shared: &str, callee: &str, caller: &str, with: impl Fn(Family) -> bool) {
    let dir = TempDir::new("badc-host-calls");
    let units = [("callee", callee), ("caller", caller)];
    for (unit, text) in units {
        std::fs::write(dir.join(format!("{unit}.c")), format!("{shared}{text}")).unwrap();
    }
    let mut builds = Vec::new();
    for (family, program) in compilers() {
        let levels = match family {
            Family::Badc => ["-O0", "-O"],
            Family::Gcc | Family::Clang => ["-O0", "-O2"],
        };
        for level in levels.into_iter().filter(|_| with(family)) {
            let build = format!("{family:?}{level}");
            for (unit, _) in units {
                let mut cmd = Command::new(program);
                cmd.args([level, "-w", "-c"]);
                // badc links a position-independent executable, for which
                // not every host's compiler builds by default.
                if family != Family::Badc {
                    cmd.arg("-fPIC");
                }
                if family != Family::Badc && cfg!(target_arch = "x86_64") {
                    cmd.arg("-mavx2");
                }
                cmd.arg(dir.join(format!("{unit}.c"))).arg("-o");
                cmd.arg(dir.join(format!("{unit}.{build}.o")));
                run(&mut cmd, &format!("{build} {unit}"));
            }
            builds.push(build);
        }
    }
    let mut wrong = Vec::new();
    for a in &builds {
        for b in &builds {
            let bin = dir.join(format!("{a}-{b}.exe"));
            let mut link = Command::new(env!("CARGO_BIN_EXE_badc"));
            link.arg(dir.join(format!("callee.{a}.o")));
            link.arg(dir.join(format!("caller.{b}.o")));
            link.arg("-o").arg(&bin);
            run(&mut link, &format!("link callee {a}, caller {b}"));
            let status = Command::new(&bin).status().unwrap();
            if !status.success() {
                wrong.push(format!("callee {a}, caller {b}: {status}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The attribute names the target's own convention where it has an effect
/// at all: on Windows, and outside x86-64.
const MS_ABI: &str = "\
#ifdef __x86_64__
#define MS __attribute__((ms_abi))
#else
#define MS
#endif
";

/// The Microsoft x64 convention passes a type of more than eight bytes by
/// reference, a `long double` in the x87 format too.
#[test]
fn a_long_double_argument_of_an_ms_abi_function_agrees_with_the_host() {
    let callee = r#"
MS double first(long double x, int a) { return (double)x * 10 + a; }
MS double fourth(int a, double b, int c, long double x) { return (double)x * 1000 + a * 100 + b * 10 + c; }
MS double on_stack(int a, double b, int c, double d, long double x, float e, long double y) {
    return (double)x * 100 + (double)y * 10 + e + (a + b + c + d) * 1000;
}
MS int misaligned(int a, long double x) {
    return (int)((unsigned long long)&x % _Alignof(long double)) + a + (x != 3);
}
"#;
    let caller = r#"
MS double first(long double x, int a);
MS double fourth(int a, double b, int c, long double x);
MS double on_stack(int a, double b, int c, double d, long double x, float e, long double y);
MS int misaligned(int a, long double x);
volatile long double v = 4;
int main(void) {
    if (first(v, 2) != 42) return 1;
    if (fourth(2, 3.0, 4, v - 3) != 1234) return 2;
    if (on_stack(1, 2.0, 3, 4.0, v + 1, 6.0f, v + 3) != 10576) return 3;
    if (misaligned(0, v - 1)) return 4;
    return 0;
}
"#;
    every_pair_agrees(MS_ABI, callee, caller, |_| true);
}

/// The result is written through the hidden pointer, which rax returns. clang
/// has this rule for MinGW alone and returns `st(0)` on other targets.
#[test]
fn a_long_double_result_of_an_ms_abi_function_agrees_with_gcc() {
    let callee = r#"
MS long double half(long double x) { return x / 2; }
MS long double weigh(int a, long double x, double b) { return x * a + b; }
"#;
    let caller = r#"
MS long double half(long double x);
MS long double weigh(int a, long double x, double b);
volatile long double v = 5;
MS long double (*volatile pointer)(long double) = half;
int main(void) {
    long double y = half(v);
    if (y != 2.5L) return 1;
    if (weigh(3, half(half(v * 4)), 1.5) != 16.5L) return 2;
    if (pointer(pointer(v + 3)) != 2) return 3;
    return 0;
}
"#;
    every_pair_agrees(MS_ABI, callee, caller, |f| f != Family::Clang);
}

/// The variable arguments of an `ms_abi` function, read there and in a
/// function of the target's convention that gets a copy of the list. gcc's
/// `va_arg` reads a type passed by reference in place.
#[test]
fn the_variable_arguments_of_an_ms_abi_function_agree_with_clang() {
    let shared = r#"
#include <stdarg.h>
#ifdef __x86_64__
typedef __builtin_ms_va_list list;
#define list_start __builtin_ms_va_start
#define list_copy __builtin_ms_va_copy
#define list_end __builtin_ms_va_end
#else
typedef va_list list;
#define list_start va_start
#define list_copy va_copy
#define list_end va_end
#endif
struct s1 { char v[1]; };
struct s3 { char v[3]; };
struct s8 { int v[2]; };
struct s12 { int v[3]; };
struct s40 { long long v[5]; };
double rest(int n, list ap);
#define READ(sum, ap) \
    sum = sum * 10 + va_arg(ap, struct s12).v[1]; \
    sum = sum * 10 + (double)va_arg(ap, long double); \
    sum = sum * 10 + va_arg(ap, struct s8).v[1]; \
    sum = sum * 10 + va_arg(ap, double); \
    sum = sum * 10 + va_arg(ap, struct s3).v[2]; \
    sum = sum * 10 + va_arg(ap, struct s40).v[4]; \
    sum = sum * 10 + va_arg(ap, struct s1).v[0];
"#;
    let callee = r#"
MS double both(int n, ...) {
    list ap, copy;
    double sum = 0;
    list_start(ap, n);
    list_copy(copy, ap);
    for (int i = 0; i < n; i++) { READ(sum, ap) }
    sum -= rest(n, copy);
    list_end(copy);
    list_end(ap);
    return sum;
}
"#;
    let caller = r#"
MS double both(int n, ...);
static double seen;
double rest(int n, list ap) {
    double sum = 0;
    for (int i = 0; i < n; i++) { READ(sum, ap) }
    seen = sum;
    return sum - 1;
}
int main(void) {
    struct s1 a = { { 7 } };
    struct s3 b = { { 0, 0, 5 } };
    struct s8 c = { { 0, 3 } };
    struct s12 d = { { 0, 1, 0 } };
    struct s40 e = { { 0, 0, 0, 0, 6 } };
    volatile long double two = 2;
    double same = both(2, d, two, c, 4.0, b, e, a, d, two, c, 4.0, b, e, a);
    return seen != 12345671234567.0 ? 1 : same != 1 ? 2 : 0;
}
"#;
    let shared = format!("{MS_ABI}{shared}");
    every_pair_agrees(&shared, callee, caller, |f| f != Family::Gcc);
}
