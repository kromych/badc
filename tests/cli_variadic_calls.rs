//! A C variadic function called from every frontend: the variadic
//! arguments take the target convention's placement whatever the caller's
//! language -- the stack at an 8-byte stride on Apple arm64, the vector
//! register count in `al` under System V x86-64, a double in both its XMM
//! and integer register on Windows x64, and the integer registers on
//! Windows arm64.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

fn badc() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_badc"));
    cmd.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
    cmd
}

fn exe_path(dir: &Path, stem: &str) -> PathBuf {
    if cfg!(windows) {
        dir.join(format!("{stem}.exe"))
    } else {
        dir.join(stem)
    }
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

fn run(mut cmd: Command, what: &str) {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{what} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Argument `i` is `i + 1`, plus one half where bit `i` of `dmask` marks a
/// double; `vcheck` returns how many arguments differ. `vagg` reads a
/// structure of shape `kind` (two doubles, three floats, four doubles, an
/// int and a double, three 64-bit integers), then a double and an int; each
/// `*_agg` returns a mask of the shapes that arrive wrong.
const VCHECK_C: &str = r#"
#include <stdarg.h>
#include <stdio.h>

struct P2 { double x, y; };
struct F3 { float a, b, c; };
struct D4 { double a, b, c, d; };
struct MX { int i; double d; };
struct I24 { long long a, b, c; };

int vagg(int kind, ...)
{
    va_list ap;
    int bad = 0;
    va_start(ap, kind);
    if (kind == 1) {
        struct P2 s = va_arg(ap, struct P2);
        bad = s.x != 1.5 || s.y != 2.5;
    } else if (kind == 2) {
        struct F3 s = va_arg(ap, struct F3);
        bad = s.a != 1.5f || s.b != 2.5f || s.c != 3.5f;
    } else if (kind == 3) {
        struct D4 s = va_arg(ap, struct D4);
        bad = s.a != 1.5 || s.b != 2.5 || s.c != 3.5 || s.d != 4.5;
    } else if (kind == 4) {
        struct MX s = va_arg(ap, struct MX);
        bad = s.i != 7 || s.d != 2.5;
    } else {
        struct I24 s = va_arg(ap, struct I24);
        bad = s.a != 1 || s.b != 2 || s.c != 3;
    }
    bad += va_arg(ap, double) != 3.5;
    bad += va_arg(ap, int) != 7;
    va_end(ap);
    return bad != 0;
}

int c_agg(void)
{
    struct P2 p = {1.5, 2.5};
    struct F3 f = {1.5f, 2.5f, 3.5f};
    struct D4 d = {1.5, 2.5, 3.5, 4.5};
    struct MX m = {7, 2.5};
    struct I24 i = {1, 2, 3};
    return vagg(1, p, 3.5, 7) | vagg(2, f, 3.5, 7) << 1 | vagg(3, d, 3.5, 7) << 2
        | vagg(4, m, 3.5, 7) << 3 | vagg(5, i, 3.5, 7) << 4;
}

int vcheck(int n, unsigned dmask, ...)
{
    va_list ap;
    int bad = 0;
    va_start(ap, dmask);
    for (int i = 0; i < n; i++) {
        if (dmask >> i & 1)
            bad += va_arg(ap, double) != i + 1.5;
        else
            bad += va_arg(ap, int) != i + 1;
    }
    va_end(ap);
    return bad;
}

int c_probe(void)
{
    return vcheck(4, 0xa, 1, 2.5, 3, 4.5) + vcheck(3, 0x3, 1.5, 2.5, 3)
        + vcheck(20, 0xaaaaa, 1, 2.5, 3, 4.5, 5, 6.5, 7, 8.5, 9, 10.5, 11, 12.5,
                 13, 14.5, 15, 16.5, 17, 18.5, 19, 20.5);
}

int c3_probe(void);
int zig_probe(void);
int hare_probe(void);
int c3_agg(void);
int zig_agg(void);
int hare_agg(void);

int other_probes(void)
{
    static const char *names[] = {"C", "C3", "Zig", "Hare"};
    int s[4] = {c_probe(), c3_probe(), zig_probe(), hare_probe()};
    int a[4] = {c_agg(), c3_agg(), zig_agg(), hare_agg()};
    int bits = 0;
    for (int i = 0; i < 4; i++) {
        printf("%s scalar %d shapes %d\n", names[i], s[i], a[i]);
        bits |= (s[i] != 0 || a[i] != 0) << i;
    }
    return bits;
}
"#;

const C3_PROBE: &str = r#"
module probe;
extern fn int vcheck(int n, uint dmask, ...);
fn int c3_probe() @export("c3_probe")
{
	return vcheck(4, 0xa, 1, 2.5, 3, 4.5) + vcheck(3, 0x3, 1.5, 2.5, 3)
		+ vcheck(20, 0xaaaaa, 1, 2.5, 3, 4.5, 5, 6.5, 7, 8.5, 9, 10.5, 11, 12.5,
			13, 14.5, 15, 16.5, 17, 18.5, 19, 20.5);
}

struct Pd2 { double x; double y; }
struct Fl3 { float a; float b; float c; }
struct Dd4 { double a; double b; double c; double d; }
struct Mx { int i; double d; }
struct Iw24 { long a; long b; long c; }
extern fn int vagg(int kind, ...);
fn int c3_agg() @export("c3_agg")
{
	Pd2 p = { 1.5, 2.5 };
	Fl3 f = { 1.5, 2.5, 3.5 };
	Dd4 d = { 1.5, 2.5, 3.5, 4.5 };
	Mx m = { 7, 2.5 };
	Iw24 i = { 1, 2, 3 };
	return vagg(1, p, 3.5, 7) | vagg(2, f, 3.5, 7) << 1 | vagg(3, d, 3.5, 7) << 2
		| vagg(4, m, 3.5, 7) << 3 | vagg(5, i, 3.5, 7) << 4;
}
"#;

const ZIG_PROBE: &str = r#"
extern fn vcheck(n: c_int, dmask: c_uint, ...) c_int;
fn i(x: c_int) c_int {
    return x;
}
fn d(x: f64) f64 {
    return x;
}
export fn zig_probe() c_int {
    return vcheck(4, 0xa, i(1), d(2.5), i(3), d(4.5)) +
        vcheck(3, 0x3, d(1.5), d(2.5), i(3)) +
        vcheck(20, 0xaaaaa, i(1), d(2.5), i(3), d(4.5), i(5), d(6.5), i(7), d(8.5), i(9), d(10.5),
            i(11), d(12.5), i(13), d(14.5), i(15), d(16.5), i(17), d(18.5), i(19), d(20.5));
}
const P2 = extern struct { x: f64, y: f64 };
const F3 = extern struct { a: f32, b: f32, c: f32 };
const D4 = extern struct { a: f64, b: f64, c: f64, d: f64 };
const MX = extern struct { i: c_int, d: f64 };
const I24 = extern struct { a: c_longlong, b: c_longlong, c: c_longlong };
extern fn vagg(kind: c_int, ...) c_int;
export fn zig_agg() c_int {
    const s: f64 = 3.5;
    const n: c_int = 7;
    return vagg(1, P2{ .x = 1.5, .y = 2.5 }, s, n) |
        vagg(2, F3{ .a = 1.5, .b = 2.5, .c = 3.5 }, s, n) << 1 |
        vagg(3, D4{ .a = 1.5, .b = 2.5, .c = 3.5, .d = 4.5 }, s, n) << 2 |
        vagg(4, MX{ .i = 7, .d = 2.5 }, s, n) << 3 |
        vagg(5, I24{ .a = 1, .b = 2, .c = 3 }, s, n) << 4;
}
"#;

const HARE_PROBE: &str = r#"
@symbol("vcheck") fn vcheck(n: int, dmask: uint, ...) int;
export fn hare_probe() int = {
	return vcheck(4, 0xa, 1i, 2.5f64, 3i, 4.5f64) + vcheck(3, 0x3, 1.5f64, 2.5f64, 3i)
		+ vcheck(20, 0xaaaaa, 1i, 2.5f64, 3i, 4.5f64, 5i, 6.5f64, 7i, 8.5f64, 9i,
			10.5f64, 11i, 12.5f64, 13i, 14.5f64, 15i, 16.5f64, 17i, 18.5f64, 19i,
			20.5f64);
};

type p2 = struct { x: f64, y: f64 };
type f3 = struct { a: f32, b: f32, c: f32 };
type d4 = struct { a: f64, b: f64, c: f64, d: f64 };
type mx = struct { i: int, d: f64 };
type i24 = struct { a: i64, b: i64, c: i64 };
@symbol("vagg") fn vagg(kind: int, ...) int;
export fn hare_agg() int = {
	const p = p2 { x = 1.5, y = 2.5 };
	const f = f3 { a = 1.5, b = 2.5, c = 3.5 };
	const d = d4 { a = 1.5, b = 2.5, c = 3.5, d = 4.5 };
	const m = mx { i = 7, d = 2.5 };
	const i = i24 { a = 1, b = 2, c = 3 };
	return vagg(1, p, 3.5f64, 7i) | vagg(2, f, 3.5f64, 7i) << 1
		| vagg(3, d, 3.5f64, 7i) << 2 | vagg(4, m, 3.5f64, 7i) << 3
		| vagg(5, i, 3.5f64, 7i) << 4;
};
"#;

const M2_DEF: &str = r#"
DEFINITION MODULE FOR "C" Probes;
TYPE
  P2 = RECORD x, y: REAL END;
  F3 = RECORD a, b, c: SHORTREAL END;
  D4 = RECORD a, b, c, d: REAL END;
  MX = RECORD i: INTEGER; d: REAL END;
  I24 = RECORD a, b, c: LONGINT END;
PROCEDURE vcheck(n: INTEGER; dmask: CARDINAL; ...): INTEGER;
PROCEDURE vagg(kind: INTEGER; ...): INTEGER;
PROCEDURE other_probes(): INTEGER;
END Probes.
"#;

/// The exit status is `2 * other_probes() + m2`: bit 0 Modula-2, then C,
/// C3, Zig and Hare.
const M2_MAIN: &str = r#"
MODULE VarCalls;
IMPORT Probes;
VAR
  bad, n: INTEGER;
  s: REAL;
  p: Probes.P2;
  f: Probes.F3;
  d: Probes.D4;
  m: Probes.MX;
  i: Probes.I24;
BEGIN
  bad := Probes.vcheck(4, 0AH, 1, 2.5, 3, 4.5) + Probes.vcheck(3, 3, 1.5, 2.5, 3)
    + Probes.vcheck(20, 0AAAAAH, 1, 2.5, 3, 4.5, 5, 6.5, 7, 8.5, 9, 10.5, 11,
                    12.5, 13, 14.5, 15, 16.5, 17, 18.5, 19, 20.5);
  s := 3.5; n := 7;
  p.x := 1.5; p.y := 2.5;
  f.a := 1.5; f.b := 2.5; f.c := 3.5;
  d.a := 1.5; d.b := 2.5; d.c := 3.5; d.d := 4.5;
  m.i := 7; m.d := 2.5;
  i.a := 1; i.b := 2; i.c := 3;
  bad := bad + Probes.vagg(1, p, s, n) + Probes.vagg(2, f, s, n) + Probes.vagg(3, d, s, n)
    + Probes.vagg(4, m, s, n) + Probes.vagg(5, i, s, n);
  IF bad # 0 THEN bad := 1 END;
  HALT(Probes.other_probes() * 2 + bad)
END VarCalls.
"#;

#[test]
fn a_variadic_c_function_reads_the_arguments_of_every_frontend() {
    let dir = TempDir::new("badc-cli-variadic-calls");
    let vcheck = write(&dir, "vcheck.c", VCHECK_C);
    let c3 = write(&dir, "probe.c3", C3_PROBE);
    let zig = write(&dir, "probe.zig", ZIG_PROBE);
    let hare = write(&dir, "probe.ha", HARE_PROBE);
    let def = write(&dir, "Probes.def", M2_DEF);
    let main = write(&dir, "VarCalls.mod", M2_MAIN);
    for (tag, opt) in [("o0", &["-O0"][..]), ("opt", &["-O", "--verify-ssa"][..])] {
        let obj = |stem: &str| dir.join(format!("{stem}_{tag}.o"));
        let (c3_o, zig_o, hare_o) = (obj("c3"), obj("zig"), obj("hare"));
        for (mode, src, o, lang) in [
            (None, &c3, &c3_o, "C3"),
            (None, &zig, &zig_o, "Zig"),
            (Some("--hare"), &hare, &hare_o, "Hare"),
        ] {
            let mut cmd = badc();
            cmd.args(mode).args(opt).arg("-c").arg(src).arg("-o").arg(o);
            run(cmd, lang);
        }
        let bin = exe_path(&dir, &format!("varcalls_{tag}"));
        let mut cmd = badc();
        cmd.args(opt)
            .args([&def, &main, &vcheck, &c3_o, &zig_o, &hare_o])
            .arg("-o")
            .arg(&bin);
        run(cmd, "link");
        let out = Command::new(&bin).output().unwrap();
        let status = out.status.code();
        let failed: Vec<&str> = ["Modula-2", "C", "C3", "Zig", "Hare"]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| status.is_some_and(|s| (s >> i) & 1 != 0))
            .map(|(_, lang)| lang)
            .collect();
        assert_eq!(
            status,
            Some(0),
            "{tag}: wrong variadic arguments from {failed:?}\n{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

/// The instructions of `listing` from the last label or call before the
/// call to `vcheck` through that call, whitespace collapsed.
fn call_sequence(listing: &str) -> Vec<String> {
    let mut seq = Vec::new();
    for line in listing.lines() {
        let Some((offset, rest)) = line.split_once(':') else {
            continue;
        };
        if offset.trim().is_empty() || !offset.trim().chars().all(|c| c.is_ascii_hexdigit()) {
            seq.clear();
            continue;
        }
        // The encoded bytes, then the instruction after a run of spaces.
        let Some(text) = rest.trim().split("  ").filter(|s| !s.is_empty()).nth(1) else {
            continue;
        };
        let text = text.split("//").next().unwrap();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let call = text.starts_with("callq ") || text.starts_with("bl ");
        if call && text.ends_with("vcheck") {
            seq.push(text);
            return seq;
        }
        if call {
            seq.clear();
        } else {
            seq.push(text);
        }
    }
    panic!("no call to vcheck in:\n{listing}");
}

#[test]
fn a_variadic_call_takes_the_target_placement_from_every_frontend() {
    let dir = TempDir::new("badc-cli-variadic-placement");
    let sources: [(&str, Vec<PathBuf>, &[&str]); 5] = [
        (
            "C",
            vec![write(
                &dir,
                "a.c",
                "int vcheck(int, unsigned, ...);\n\
                 int probe_a(void) { return vcheck(4, 0xa, 1, 2.5, 3, 4.5); }\n",
            )],
            &[],
        ),
        (
            "C3",
            vec![write(
                &dir,
                "a.c3",
                "module pa;\nextern fn int vcheck(int n, uint dmask, ...);\n\
                 fn int probe_a() @export(\"probe_a\") => vcheck(4, 0xa, 1, 2.5, 3, 4.5);\n",
            )],
            &[],
        ),
        (
            "Zig",
            vec![write(
                &dir,
                "a.zig",
                "extern fn vcheck(n: c_int, dmask: c_uint, ...) c_int;\n\
                 export fn probe_a() c_int {\n    return vcheck(4, 0xa, @as(c_int, 1), \
                 @as(f64, 2.5), @as(c_int, 3), @as(f64, 4.5));\n}\n",
            )],
            &[],
        ),
        (
            "Hare",
            vec![write(
                &dir,
                "a.ha",
                "@symbol(\"vcheck\") fn vcheck(n: int, dmask: uint, ...) int;\n\
                 export fn probe_a() int = vcheck(4, 0xa, 1i, 2.5f64, 3i, 4.5f64);\n",
            )],
            &["--hare"],
        ),
        (
            "Modula-2",
            vec![
                write(
                    &dir,
                    "PA.def",
                    "DEFINITION MODULE FOR \"C\" PA;\n\
                     PROCEDURE vcheck(n: INTEGER; dmask: CARDINAL; ...): INTEGER;\nEND PA.\n",
                ),
                write(
                    &dir,
                    "ProbeA.mod",
                    "MODULE ProbeA;\nIMPORT PA;\nBEGIN\n  \
                     HALT(PA.vcheck(4, 0AH, 1, 2.5, 3, 4.5))\nEND ProbeA.\n",
                ),
            ],
            &[],
        ),
    ];
    // What C's sequence for `vcheck(4, 0xa, 1, 2.5, 3, 4.5)` carries.
    let targets: [(&str, &[&str]); 4] = [
        ("linux-x64", &["movb $0x2, %al"]),
        (
            "macos-aarch64",
            &[
                "[sp]",
                "str d0, [sp, #0x8]",
                "[sp, #0x10]",
                "str d1, [sp, #0x18]",
            ],
        ),
        ("windows-x64", &["movq %xmm3, %r9", "0x28(%rsp)"]),
        (
            "windows-arm64",
            &["mov x3, #0x4004000000000000", "mov x5, #0x4012000000000000"],
        ),
    ];
    for (target, markers) in targets {
        let mut reference: Option<Vec<String>> = None;
        for (lang, files, mode) in &sources {
            let out = badc()
                .args(*mode)
                .arg(format!("--target={target}"))
                .args(["-O", "-S", "-o", "-"])
                .args(files)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{lang} for {target}:\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let seq = call_sequence(&String::from_utf8_lossy(&out.stdout));
            match &reference {
                None => {
                    for m in markers {
                        assert!(
                            seq.iter().any(|i| i.contains(m)),
                            "{target}: C's call lacks `{m}`:\n{}",
                            seq.join("\n")
                        );
                    }
                    reference = Some(seq);
                }
                Some(c) => assert_eq!(&seq, c, "{target}: {lang}'s call differs from C's"),
            }
        }
    }
}

/// `vstruct` reads a structure of `size` bytes, then a double and an int,
/// and returns whether any arrives wrong; size 9 is two floats.
const VSTRUCT_C: &str = r#"
#include <stdarg.h>

struct S4 { int a; };
struct S8 { int a, b; };
struct S12 { int a, b, c; };
struct S16 { long long a, b; };
struct F8 { float x, y; };

int vstruct(int size, ...)
{
    va_list ap;
    int bad = 0;
    va_start(ap, size);
    if (size == 4) {
        struct S4 s = va_arg(ap, struct S4);
        bad = s.a != -7;
    } else if (size == 8) {
        struct S8 s = va_arg(ap, struct S8);
        bad = s.a != -7 || s.b != 8;
    } else if (size == 12) {
        struct S12 s = va_arg(ap, struct S12);
        bad = s.a != -7 || s.b != 8 || s.c != 9;
    } else if (size == 16) {
        struct S16 s = va_arg(ap, struct S16);
        bad = s.a != -7 || s.b != 0x123456789;
    } else {
        struct F8 s = va_arg(ap, struct F8);
        bad = s.x != 1.5f || s.y != -2.5f;
    }
    bad += va_arg(ap, double) != 3.5;
    bad += va_arg(ap, int) != 7;
    va_end(ap);
    return bad != 0;
}
"#;

const VSTRUCT_CALLER: &str = r#"
struct S4 { int a; };
struct S8 { int a, b; };
struct S12 { int a, b, c; };
struct S16 { long long a, b; };
struct F8 { float x, y; };

int vstruct(int size, ...);

int main(void)
{
    struct S4 s4 = {-7};
    struct S8 s8 = {-7, 8};
    struct S12 s12 = {-7, 8, 9};
    struct S16 s16 = {-7, 0x123456789};
    struct F8 f8 = {1.5f, -2.5f};
    return vstruct(4, s4, 3.5, 7) | vstruct(8, s8, 3.5, 7) << 1
        | vstruct(12, s12, 3.5, 7) << 2 | vstruct(16, s16, 3.5, 7) << 3
        | vstruct(9, f8, 3.5, 7) << 4;
}
"#;

/// The C compilers besides badc that build `vstruct` here: `cc` and a
/// `clang` that is not it.
fn host_compilers() -> Vec<&'static str> {
    if cfg!(windows) {
        return Vec::new();
    }
    let version = |cc: &str| {
        Command::new(cc)
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let cc = version("cc");
    let mut found: Vec<&str> = cc.iter().map(|_| "cc").collect();
    if !cc.is_some_and(|v| v.contains("clang")) && version("clang").is_some() {
        found.push("clang");
    }
    found
}

/// A structure in the variadic part of a call is passed as the target passes
/// it, through a binding as through a declaration, to a callee built by badc
/// and by the host compilers: a structure of at most eight bytes with no
/// floating-point member as one integer, a larger one in two registers, on
/// the stack, or by reference as the convention places it.
#[test]
fn a_variadic_structure_crosses_a_binding_as_a_declaration() {
    let dir = TempDir::new("badc-cli-variadic-structs");
    let (lib_name, symbol) = if cfg!(windows) {
        ("vstruct.dll", "vstruct")
    } else if cfg!(target_os = "macos") {
        ("libvstruct.dylib", "_vstruct")
    } else {
        ("libvstruct.so", "vstruct")
    };
    for cc in std::iter::once("badc").chain(host_compilers()) {
        let sub = dir.join(cc);
        std::fs::create_dir_all(&sub).unwrap();
        let src = write(&sub, "vstruct.c", VSTRUCT_C);
        let lib = sub.join(lib_name);
        let mut cmd = if cc == "badc" {
            let mut c = badc();
            c.args(["-shared", "--export-all"]);
            c
        } else if cfg!(target_os = "macos") {
            let mut c = Command::new(cc);
            c.arg("-dynamiclib").arg("-install_name").arg(&lib);
            c
        } else {
            let mut c = Command::new(cc);
            c.args(["-shared", "-fPIC"]);
            c
        };
        cmd.arg(&src).arg("-o").arg(&lib);
        run(cmd, &format!("{cc} builds the callee"));
        let dylib = if cfg!(windows) {
            lib_name.to_string()
        } else {
            lib.display().to_string()
        };
        let bound = format!(
            "#pragma dylib(vs, \"{dylib}\")\n#pragma binding(vs::vstruct, \"{symbol}\")\n\
             {VSTRUCT_CALLER}"
        );
        for (form, text) in [("declaration", VSTRUCT_CALLER), ("binding", &bound[..])] {
            let main = write(&sub, &format!("{form}.c"), text);
            for (tag, opt) in [("o0", &["-O0"][..]), ("opt", &["-O", "--verify-ssa"][..])] {
                let bin = exe_path(&sub, &format!("{form}_{tag}"));
                let mut cmd = badc();
                cmd.args(opt).arg(&main);
                if form == "declaration" {
                    cmd.arg(&lib);
                }
                cmd.arg("-o").arg(&bin);
                run(cmd, &format!("{cc} {form} {tag}: link"));
                let out = Command::new(&bin)
                    .current_dir(&sub)
                    .env("LD_LIBRARY_PATH", &sub)
                    .env("DYLD_LIBRARY_PATH", &sub)
                    .output()
                    .unwrap();
                let wrong: Vec<&str> = ["4", "8", "12", "16", "two floats"]
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| out.status.code().is_some_and(|s| (s >> i) & 1 != 0))
                    .map(|(_, s)| s)
                    .collect();
                assert_eq!(
                    out.status.code(),
                    Some(0),
                    "callee by {cc}, call through a {form}, {tag}: wrong structures {wrong:?}"
                );
            }
        }
    }
}
