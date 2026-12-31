//! Frame-shape checks over the badc binary's output: the return address
//! stays where the caller left it, so every instruction of a function has
//! it at a fixed offset from the CFA, and the parameters are homed inside
//! the frame rather than above it.
//!
//! x86_64: the prologue is `push rbp; mov rbp, rsp; sub rsp, N` behind the
//! entry instructions, the epilogue `leave` / `pop rbp` directly ahead of
//! the `ret` or the tail jump, and a frameless leaf touches rsp only
//! through balanced pushes. The DWARF check reads the rules the linked
//! image carries.
//!
//! aarch64: nothing ahead of the `stp x29, x30` frame record names an
//! argument register or moves sp by a `sub`, and the epilogue drops the
//! frame before restoring the record.
//!
//! The disassembler is `llvm-objdump`, then `objdump`, on PATH; the CFI
//! dumper `dwarfdump`, then `llvm-dwarfdump`. A missing tool skips the
//! check that needs it.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

/// The compiler under test with the register-pressure caps of a `codegen_test`
/// run cleared: the frame shapes asserted here hold over the full banks.
fn badc() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_badc"));
    cmd.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
    cmd
}

fn tempdir(name: &str) -> TempDir {
    TempDir::new(&format!("badc-frame-test-{name}"))
}

fn run(cmd: &mut Command, what: &str) -> std::process::Output {
    let out = cmd.output().expect(what);
    if !out.status.success() {
        panic!(
            "{what} failed: status={} stdout={:?} stderr={:?}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    out
}

/// Return the executable bytes of one ELF object without depending on
/// a cross disassembler. These probes each define one function.
fn linux_code(dir: &Path, target: &str, flags: &[&str], source: &str) -> (Vec<u8>, Vec<u8>) {
    let src = dir.join("probe.c");
    let obj = dir.join("probe.o");
    std::fs::write(&src, source).unwrap();
    run(
        badc()
            .arg(format!("--target=linux-{target}"))
            .args(["-q", "-c"])
            .args(flags)
            .arg("-o")
            .arg(&obj)
            .arg(&src),
        "compile a hardened function",
    );
    let bytes = std::fs::read(obj).unwrap();
    assert_eq!(&bytes[..6], b"\x7fELF\x02\x01");
    let u16_at = |i| u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap()) as usize;
    let u64_at = |i| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap()) as usize;
    let section = (0..u16_at(60))
        .map(|i| u64_at(40) + i * u16_at(58))
        .find(|&at| u64_at(at + 8) & 4 != 0 && u64_at(at + 32) != 0)
        .expect("an executable section");
    let start = u64_at(section + 24);
    (bytes[start..start + u64_at(section + 32)].to_vec(), bytes)
}

#[test]
fn aarch64_shadow_stack_tracks_lr_saves_and_precedes_authentication() {
    const PUSH: u32 = 0xf800_865e; // str x30, [x18], #8
    const POP: u32 = 0xf85f_8e5e; // ldr x30, [x18, #-8]!
    const RET: u32 = 0xd65f_03c0;
    const SCS: &str = "-fsanitize=shadow-call-stack";
    let dir = tempdir("shadow-call-stack");
    let probe = |flags: &[&str], body: &str| {
        let src = format!("extern long sink(long);\n{body}");
        let (code, obj) = linux_code(&dir, "aarch64", flags, &src);
        let words: Vec<u32> = code
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&w| u32::from_le_bytes(w))
            .collect();
        let cfi = obj.windows(5).any(|w| w == [0x16, 18, 2, 0x82, 0x78]);
        (words, cfi)
    };
    let body = "long f(long n) { return sink(n) + 3; }";
    for opt in ["-O0", "-O2"] {
        let (words, cfi) = probe(
            &[opt, SCS, "-ffixed-x18", "-fasynchronous-unwind-tables"],
            body,
        );
        assert_eq!(words[0], PUSH, "{words:x?}");
        assert!(words.ends_with(&[POP, RET]), "{words:x?}");
        assert!(cfi, "the unwinder must recover the caller's x18");
    }
    let (signed, _) = probe(
        &[
            "-O2",
            SCS,
            "-mbranch-protection=pac-ret",
            "-fomit-frame-pointer",
        ],
        body,
    );
    assert!(signed.starts_with(&[0xd503_233f, PUSH]), "{signed:x?}");
    assert!(signed.ends_with(&[POP, 0xd503_23bf, RET]), "{signed:x?}");

    let off = probe(&["-O2", SCS, "-fno-sanitize=shadow-call-stack"], body);
    assert_eq!(off, probe(&["-O2"], body));
    for exempt in [
        "long f(long n) { return n + 3; }",
        r#"__attribute__((no_sanitize("shadow-call-stack"))) long f(long n) { return sink(n) + 3; }"#,
        r#"__attribute__((__no_sanitize__("address", "shadow-call-stack"))) long f(long);
           long f(long n) { return sink(n) + 3; }"#,
    ] {
        let (words, cfi) = probe(&["-O2", SCS], exempt);
        assert!(
            !words.contains(&PUSH) && !words.contains(&POP) && !cfi,
            "{exempt} {words:x?}"
        );
    }
    // A call followed by a sibling transfer must pop first, without
    // disturbing the argument registers. A plain leaf tail needs no slot.
    let (tail, _) = probe(&["-O2", SCS], "long f(long n) { return sink(sink(n)); }");
    assert!(tail.contains(&PUSH), "{tail:x?}");
    assert!(
        tail.windows(2).any(|w| w[0] == POP && w[1] >> 26 == 5),
        "{tail:x?}"
    );
}

/// Read the consecutive xor reg32, reg32 instructions ending an x86
/// return, or mov xN, #0 on AArch64. No toolchain dependency.
fn cleared_gprs(code: &[u8], target: &str) -> u32 {
    let mut mask = 0;
    if target == "aarch64" {
        let (last, body) = code.as_chunks::<4>().0.split_last().unwrap();
        assert_eq!(u32::from_le_bytes(*last), 0xd65f_03c0, "{code:x?}");
        for &word in body.iter().rev() {
            let word = u32::from_le_bytes(word);
            if word & !31 != 0xd280_0000 {
                break;
            }
            mask |= 1 << (word & 31);
        }
    } else {
        let mut body = code.strip_suffix(&[0xc3]).unwrap();
        while let [rest @ .., 0x31 | 0x33, rr] = body {
            if rr & 0xc0 != 0xc0 || (rr >> 3) & 7 != rr & 7 {
                break;
            }
            let mut reg = rr & 7;
            body = rest;
            if let Some(shorter) = rest.strip_suffix(&[0x45]) {
                body = shorter;
                reg += 8;
            }
            mask |= 1 << reg;
        }
    }
    mask
}

#[test]
fn clear_call_used_registers_keeps_results_and_reserved_registers() {
    let dir = tempdir("zero-call-used");
    const USED: &str = "-fzero-call-used-regs=used-gpr";
    const SKIP: &str = "-fzero-call-used-regs=skip";
    for target in ["x64", "aarch64"] {
        let x86 = target == "x64";
        let compile = |flags: &[&str], body: &str| {
            let src = format!("extern long sink(long);\n{body}");
            linux_code(&dir, target, flags, &src).0
        };
        let cleared = |flags: &[&str], body: &str| {
            let code = compile(flags, body);
            cleared_gprs(&code, target)
        };
        let add = "long f(long a, long b) { return a + b; }";
        let opts = ["-O2", USED];
        assert_eq!(compile(&["-O2"], add), compile(&["-O2", USED, SKIP], add));
        assert_eq!(cleared(&opts, add), if x86 { 0xc0 } else { 2 });
        assert_eq!(cleared(&opts, "long f(void) { return 123; }"), 0);
        let tail = "long f(long n) { return sink(n); }";
        assert_eq!(compile(&opts, tail), compile(&["-O2"], tail));
        let call = "long f(long n) { return sink(n)+1; }";
        let volatile = if x86 { 0xfc7 } else { 0x3ffff };
        let pair =
            "struct Pair {long a,b;}; struct Pair f(long n){return (struct Pair){sink(n),n};}";
        let reserved = if x86 { "-ffixed-r9" } else { "-ffixed-x9" };
        let big =
            "struct Big { long a,b,c; }; struct Big f(long n){return (struct Big){sink(n),n,n};}";
        let fp = "double f(long n) { return (double)sink(n); }";
        let void = "void f(long n) { sink(n); }";
        if x86 {
            // Even a leaf division produces a remainder in rdx.
            assert_ne!(
                cleared(&opts, "long f(long a,long b) { return a / b; }") & 4,
                0
            );
            let ms = "__attribute__((ms_abi)) long f(long n) { return sink(n) + 1; }";
            assert_eq!(cleared(&opts, ms), volatile & !0xc1);
            let thunk = compile(&["-O2", USED, "-mfunction-return=thunk-extern"], call);
            // The pop into r11 is followed by its clear before the jmp.
            assert!(
                thunk.ends_with(&[0x45, 0x31, 0xdb, 0xe9, 0, 0, 0, 0]),
                "{thunk:x?}"
            );
        } else {
            let signed = compile(
                &[
                    "-O2",
                    USED,
                    "-fsanitize=shadow-call-stack",
                    "-mbranch-protection=standard",
                ],
                call,
            );
            assert_eq!(cleared_gprs(&signed, target), volatile & !1);
            let pop_auth = [0xf85f8e5e_u32.to_le_bytes(), 0xd50323bf_u32.to_le_bytes()];
            assert!(signed.as_chunks::<4>().0.windows(2).any(|w| w == pop_auth));
        }
        for o in ["-O0", "-O2"] {
            let flags = [o, USED, "-fno-optimize-sibling-calls"];
            assert_eq!(cleared(&flags, call), volatile & !1, "{target} {o}");
            assert_eq!(
                cleared(&flags, pair),
                volatile & !if x86 { 5 } else { 3 },
                "{target} {o}"
            );
            assert_eq!(cleared(&flags, void), volatile, "{target} {o}");
            assert_eq!(cleared(&flags, fp), volatile, "{target} {o}");
            // rax holds the address of a result in memory (System V ABI 3.2.3), and no
            // register does for AAPCS64 6.9.
            let address = if x86 { 1 } else { 0 };
            assert_eq!(cleared(&flags, big), volatile & !address, "{target} {o}");
            assert_eq!(
                cleared(&[o, USED, reserved], call),
                volatile & !1 & !(1 << 9),
                "{target} {o}"
            );
        }
    }
}

/// Every parameter shape the x86_64 prologue homes: register scalars in
/// both banks, stack-passed scalars, a register-passed and a memory-passed
/// aggregate, an out-pointer return, a variadic callee, an alloca frame,
/// an address-taken parameter, an assigned parameter, a leaf.
const SHAPES: &str = r#"
#include <stdarg.h>
struct Small { long a, b; };
struct Big { long a, b, c, d; };
int leaf(int a, int b) { return a + b; }
long regs(long a, long b, double d, float f, char c) { return a + b + (long)d + (long)f + c; }
long stack7(long a, long b, long c, long d, long e, long f, long g, long h) {
    return a + b + c + d + e + f + g + h;
}
long *addr(long a) { static long *p; p = &a; return p; }
long small(struct Small s, long x) { return s.a + s.b + x; }
long big(long x, struct Big s, long y) { return x + s.a + s.b + s.c + s.d + y; }
struct Big ret_big(long x, long y) { struct Big s; s.a = x; s.b = y; s.c = x + y; s.d = 0; return s; }
long vsum(int n, ...) {
    va_list ap; long t = 0;
    va_start(ap, n);
    for (int i = 0; i < n; i++) t += va_arg(ap, long);
    va_end(ap);
    return t;
}
long dyn(long n, long v) { long *p = __builtin_alloca(n * 8); p[0] = v; return p[0] + n; }
long modify(long a, long b) { a += b; b = a * 2; return a + b; }
long tail(long a, long b) { return regs(a, b, 1.0, 2.0f, 3); }
int main(void) {
    struct Small s = {1, 2};
    struct Big g = {1, 2, 3, 4};
    long r = leaf(1, 2) + regs(1, 2, 3.0, 4.0f, 5) + stack7(1, 2, 3, 4, 5, 6, 7, 8) + *addr(9)
        + small(s, 3) + big(1, g, 2) + ret_big(3, 4).c + vsum(3, 1L, 2L, 3L) + dyn(2, 5)
        + modify(1, 2) + tail(1, 2);
    return r == 1 + 2 + 15 + 36 + 9 + 6 + 13 + 7 + 6 + 7 + 9 + 3 + 6 ? 0 : 1;
}
"#;

/// Every parameter shape the aarch64 prologue homes: register scalars in
/// both banks, parameters past the eight argument registers, an
/// address-taken parameter, aggregates in registers and on the stack, an
/// out-pointer return, a variadic callee, an alloca frame, a leaf.
const A64_SHAPES: &str = r#"
#include <stdarg.h>
struct Small { long a, b; };
struct Big { long a, b, c, d; };
int leaf(int a, int b) { return a + b; }
long regs(long a, long b, double d, float f, char c) { return a + b + (long)d + (long)f + c; }
long stack10(long a, long b, long c, long d, long e, long f, long g, long h, long i, long j) {
    return a + b + c + d + e + f + g + h + i + j;
}
long *addr(long a) { static long *p; p = &a; return p; }
long small(struct Small s, long x) { return s.a + s.b + x; }
long big(long x, struct Big s, long y) { return x + s.a + s.b + s.c + s.d + y; }
struct Big ret_big(long x, long y) { struct Big s; s.a = x; s.b = y; s.c = x + y; s.d = 0; return s; }
long vsum(int n, ...) {
    va_list ap; long t = 0;
    va_start(ap, n);
    for (int i = 0; i < n; i++) t += va_arg(ap, long);
    va_end(ap);
    return t;
}
long dyn(long n, long v) { long *p = __builtin_alloca(n * 8); p[0] = v; return p[0] + n; }
long modify(long a, long b) { a += b; b = a * 2; return a + b; }
int main(void) {
    struct Small s = {1, 2};
    struct Big g = {1, 2, 3, 4};
    long r = leaf(1, 2) + regs(1, 2, 3.0, 4.0f, 5)
        + stack10(1, 2, 3, 4, 5, 6, 7, 8, 9, 10) + *addr(9)
        + small(s, 3) + big(1, g, 2) + ret_big(3, 4).c + vsum(3, 1L, 2L, 3L) + dyn(2, 5)
        + modify(1, 2);
    return r == 1 + 2 + 15 + 55 + 9 + 6 + 13 + 7 + 6 + 7 + 9 ? 0 : 1;
}
"#;

/// Disassemble `obj` with the first of `llvm-objdump` / `objdump` on PATH
/// that decodes it. `anchor` is a function the output must name, so a tool
/// that cannot decode the object's format is passed over. `None` when
/// neither is installed or neither decodes it.
fn disassemble_named(obj: &Path, anchor: &str) -> Option<String> {
    for tool in ["llvm-objdump", "objdump"] {
        let Ok(out) = Command::new(tool)
            .args(["-d", "--no-show-raw-insn"])
            .arg(obj)
            .output()
        else {
            continue;
        };
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() && text.contains(anchor) {
            return Some(canonical_text(&text));
        }
    }
    None
}

/// One spelling for the two places the disassemblers differ, so a check
/// that matches operand text sees the same string whichever produced it:
/// llvm-objdump writes `#0x10` where GNU objdump writes `#16`, and
/// llvm-objdump separates operands with `, ` where GNU objdump writes a
/// bare comma. Immediates become hex and every operand comma gets its
/// space.
fn canonical_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    let b = hex_immediates(text);
    let bytes = b.as_bytes();
    for (i, &c) in bytes.iter().enumerate() {
        out.push(c as char);
        // A comma inside a disassembly line always separates operands.
        if c == b',' && bytes.get(i + 1).is_some_and(|n| !n.is_ascii_whitespace()) {
            out.push(' ');
        }
    }
    out
}

fn hex_immediates(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'#' {
            out.push(b[i] as char);
            i += 1;
            continue;
        }
        let mut j = i + 1;
        let neg = b.get(j) == Some(&b'-');
        if neg {
            j += 1;
        }
        let start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        // A hex immediate already carries `0x`; leave it and anything
        // that is not a plain decimal run alone.
        if start == j || b.get(j) == Some(&b'x') {
            out.push('#');
            i += 1;
            continue;
        }
        let v: u64 = text[start..j].parse().expect("a run of ascii digits");
        out.push('#');
        if neg {
            out.push('-');
        }
        out.push_str(&format!("0x{v:x}"));
        i = j;
    }
    out
}

fn disassemble(obj: &Path) -> Option<String> {
    disassemble_named(obj, "<stack7>:")
}

/// `(name, [(mnemonic, operands)])` per function of a disassembly.
fn functions(dis: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for line in dis.lines() {
        if let Some(rest) = line.split_once(" <").map(|(_, r)| r)
            && let Some(name) = rest.strip_suffix(">:")
        {
            out.push((name.to_string(), Vec::new()));
            continue;
        }
        let Some((addr, body)) = line.split_once(':') else {
            continue;
        };
        let addr = addr.trim();
        if addr.is_empty() || !addr.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let body = body.trim();
        let (mnemonic, operands) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
        if let Some((_, insts)) = out.last_mut() {
            insts.push((mnemonic.to_string(), operands.trim().to_string()));
        }
    }
    out
}

fn moves_rsp(mnemonic: &str, operands: &str) -> bool {
    (mnemonic.starts_with("sub") || mnemonic.starts_with("add")) && operands.ends_with("%rsp")
}

/// The frame rules over one function's instructions.
fn check_function(name: &str, insts: &[(String, String)], what: &str) {
    // The frame record: `push %rbp` and `mov %rsp, %rbp`, or Win64's block,
    // which ends in `lea d(%rsp), %rbp`. With no frame pointer, rbp is pushed
    // as any callee-saved register.
    let win64 = what.starts_with("windows");
    let frame_at = (0..insts.len()).find(|&k| {
        let sets_rbp = insts
            .get(k + 1)
            .is_some_and(|(m, o)| m.starts_with("mov") && o == "%rsp, %rbp");
        let block = insts[k + 1..]
            .iter()
            .any(|(m, o)| m.starts_with("lea") && o.ends_with("(%rsp), %rbp"));
        insts[k].0.starts_with("push") && insts[k].1 == "%rbp" && (win64 && block || sets_rbp)
    });
    match frame_at {
        Some(k) => {
            for (m, o) in &insts[..k] {
                assert!(
                    m == "endbr64" || m.starts_with("nop") || m.starts_with("call"),
                    "{what}: {name}: `{m} {o}` ahead of `push %rbp`"
                );
            }
        }
        None => {
            // With no frame pointer, rsp descends only in the prologue's run
            // of pushes and `sub`s, and each `add` leads only pops and `add`s
            // to the return or the tail jump.
            let entry = insts
                .iter()
                .position(|(m, _)| {
                    !(m == "endbr64" || m.starts_with("nop") || m.starts_with("call"))
                })
                .unwrap_or(0);
            let prologue_end = entry
                + insts[entry..]
                    .iter()
                    .take_while(|(m, o)| {
                        m.starts_with("push") || (m.starts_with("sub") && moves_rsp(m, o))
                    })
                    .count();
            let first_push = insts.iter().position(|(m, _)| m.starts_with("push"));
            for (j, (m, o)) in insts.iter().enumerate() {
                assert!(
                    !(m.starts_with("pop") && first_push.is_none_or(|p| j < p)),
                    "{what}: {name}: `{m} {o}` pops with nothing pushed"
                );
                let opens = j < prologue_end && m.starts_with("sub");
                let closes = m.starts_with("add")
                    && insts[j + 1..]
                        .iter()
                        .take_while(|(m, _)| !(m.starts_with("ret") || m.starts_with("jmp")))
                        .all(|(m, o)| {
                            m.starts_with("pop") || (m.starts_with("add") && moves_rsp(m, o))
                        });
                assert!(
                    (!moves_rsp(m, o) || opens || closes) && m != "leave",
                    "{what}: {name}: `{m} {o}` moves rsp outside the frame's entry and exits"
                );
            }
        }
    }
    for (j, (m, o)) in insts.iter().enumerate() {
        if m == "leave" || (frame_at.is_some() && m.starts_with("pop") && o == "%rbp") {
            let next = insts.get(j + 1).map(|(m, _)| m.as_str()).unwrap_or("");
            assert!(
                next.starts_with("ret") || next.starts_with("jmp"),
                "{what}: {name}: `{next}` between the frame teardown and the return"
            );
        }
    }
}

#[test]
fn x86_64_prologue_and_epilogue_keep_the_return_address_in_place() {
    let dir = tempdir("shape");
    let src = dir.join("shapes.c");
    std::fs::write(&src, SHAPES).expect("write source");
    let mut checked = 0;
    for target in ["linux-x64", "windows-x64"] {
        for opt in [&[][..], &["-O"][..], &["-O", "-fno-omit-frame-pointer"][..]] {
            let obj = dir.join(format!("shapes-{target}{}.o", opt.join("")));
            run(
                badc()
                    .arg(format!("--target={target}"))
                    .args(opt)
                    .arg("-c")
                    .arg("-o")
                    .arg(&obj)
                    .arg(&src),
                "compile shapes",
            );
            let Some(dis) = disassemble(&obj) else {
                common::skip(&format!("no disassembler for {target} on PATH"));
                return;
            };
            let what = format!("{target} {}", opt.join(" "));
            let funcs = functions(&dis);
            assert!(funcs.len() >= 12, "{what}: {} functions found", funcs.len());
            for (name, insts) in &funcs {
                check_function(name, insts, &what);
            }
            // The stack-passed parameters are read where the caller left
            // them, above the return address: through rbp, or with no frame
            // pointer through rsp, past the frame and the return address,
            // and on Win64 past the four home slots.
            let stack7 = &funcs.iter().find(|(n, _)| n == "stack7").unwrap().1;
            let sets_rbp =
                (stack7.iter()).any(|(_, o)| o == "%rsp, %rbp" || o.ends_with("(%rsp), %rbp"));
            let below = stack7
                .iter()
                .take_while(|(m, o)| m.starts_with("push") || moves_rsp(m, o))
                .map(|(m, o)| match m.starts_with("push") {
                    true => 8,
                    false => immediate(o),
                })
                .sum::<u64>();
            let incoming = match (target, sets_rbp) {
                ("linux-x64", true) => "0x18(%rbp)".to_string(),
                ("linux-x64", false) => format!("{:#x}(%rsp)", below + 16),
                (_, true) => "0x48(%rbp)".to_string(),
                (_, false) => format!("{:#x}(%rsp)", below + 64),
            };
            assert!(
                stack7.iter().any(|(_, o)| o.starts_with(incoming.as_str())),
                "{what}: stack7 does not read its last parameter at {incoming}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 6);
}

/// The value of an AT&T `$imm, reg` operand pair's immediate.
fn immediate(operands: &str) -> u64 {
    let imm = operands
        .trim_start_matches('$')
        .split(',')
        .next()
        .unwrap_or("");
    match imm.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).unwrap_or(0),
        None => imm.parse().unwrap_or(0),
    }
}

/// Whether `operands` names an argument register. The parameter homes are
/// the only reason an aarch64 prologue would name one, and they belong
/// inside the frame; `x8` carries the indirect-result pointer, which is
/// stored into a body local.
fn names_arg_reg(operands: &str) -> bool {
    operands
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|t| {
            let Some(n) = t
                .strip_prefix(['x', 'w', 'd', 's', 'q', 'v'])
                .and_then(|r| r.parse::<u32>().ok())
            else {
                return false;
            };
            n < 8 && t.len() == 2
        })
}

#[test]
fn aarch64_homes_the_parameters_inside_the_frame() {
    let dir = tempdir("a64shape");
    let src = dir.join("shapes.c");
    std::fs::write(&src, A64_SHAPES).expect("write source");
    let mut checked = 0;
    for target in ["linux-aarch64", "macos-aarch64", "windows-arm64"] {
        for opt in [&[][..], &["-O"][..]] {
            let obj = dir.join(format!("shapes-{target}{}.o", opt.join("")));
            run(
                badc()
                    .arg(format!("--target={target}"))
                    .args(opt)
                    .arg("-c")
                    .arg("-o")
                    .arg(&obj)
                    .arg(&src),
                "compile shapes",
            );
            let Some(dis) = disassemble_named(&obj, "stack10>:") else {
                common::skip(&format!("no disassembler for {target} on PATH"));
                return;
            };
            let what = format!("{target} {}", opt.join(" "));
            let funcs = functions(&dis);
            assert!(funcs.len() >= 11, "{what}: {} functions found", funcs.len());
            for (name, insts) in &funcs {
                // A variadic callee reserves its register save area above
                // the frame record, where the cursor `va_list` walks it and
                // the caller's stack arguments as one region.
                if name.trim_start_matches('_') == "vsum" {
                    continue;
                }
                check_a64_function(name, insts, &what);
            }
            // The parameters past the argument registers are read where the
            // caller left them, above the frame record.
            let stack10 = &funcs
                .iter()
                .find(|(n, _)| n.trim_start_matches('_') == "stack10")
                .unwrap()
                .1;
            for incoming in ["x29, #0x10", "x29, #0x18"] {
                assert!(
                    stack10.iter().any(|(_, o)| o.contains(incoming)),
                    "{what}: stack10 does not read a parameter at [{incoming}]"
                );
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 6);
}

/// The aarch64 frame rules over one function's instructions: the frame
/// record is the first thing the prologue writes bar the callee-saved
/// registers it folds into the same allocation, and the epilogue drops the
/// frame before restoring the record.
fn check_a64_function(name: &str, insts: &[(String, String)], what: &str) {
    let record_at = insts
        .iter()
        .position(|(m, o)| m.starts_with("stp") && o.starts_with("x29, x30"));
    // A function with no record is a full leaf: it never touches sp.
    let Some(k) = record_at else {
        for (m, o) in insts {
            assert!(
                !o.starts_with("sp,") && !o.contains("[sp"),
                "{what}: {name}: `{m} {o}` moves sp with no frame record"
            );
        }
        return;
    };
    for (m, o) in &insts[..k] {
        assert!(
            !names_arg_reg(o),
            "{what}: {name}: `{m} {o}` homes a parameter ahead of the frame record"
        );
        assert!(
            !m.starts_with("sub") || !o.starts_with("sp"),
            "{what}: {name}: `{m} {o}` reserves stack ahead of the frame record"
        );
    }
    let (m, o) = insts
        .get(k + 1)
        .expect("an instruction after the frame record");
    assert!(
        (m == "mov" || m == "add") && o.starts_with("x29, sp"),
        "{what}: {name}: `{m} {o}` follows the frame record instead of setting fp"
    );
    // Between restoring the record and leaving the function nothing may
    // drop stack: the frame is already gone.
    for (j, (m, o)) in insts.iter().enumerate() {
        if !m.starts_with("ldp") || !o.starts_with("x29, x30") {
            continue;
        }
        for (m2, o2) in &insts[j + 1..] {
            if m2.starts_with("ret") || m2 == "b" || m2.starts_with("br") {
                break;
            }
            assert!(
                !m2.starts_with("add") || !o2.starts_with("sp,"),
                "{what}: {name}: `{m2} {o2}` drops stack after the frame record is restored"
            );
        }
    }
}

/// Parameters every ABI carries in registers, read once each and neither
/// assigned to nor address-taken: the body's own entry store fills each
/// home at the declared width, so the prologue writes none of them a
/// second time at the full register width. `many` overflows the Win64
/// integer bank, which leaves two parameters read where the caller left
/// them.
const HOME_SHAPES: &str = r#"
long widths(char a, short b, int c, long d) { return (long)a + b + c + d; }
double banks(int a, double b, float c, long d) { return a + b + (double)c + d; }
long many(long a, long b, long c, long d, long e, long f) {
    return a + b + c + d + e + f;
}
"#;

/// The frame addresses `insts` stores to, in order. An aarch64 store
/// whose address the emit materialized in x16 / x17 names that register;
/// the `sub` / `add` that built it from x29 is the instruction before it,
/// so `staged` resolves the store to the key a direct `stur` produces. A
/// store relative to sp is a home only when it writes argument registers:
/// the frame record and the callee-saved area are left out.
fn frame_stores(insts: &[(String, String)]) -> Vec<String> {
    let mut staged: Option<(&str, String)> = None;
    let mut out: Vec<String> = Vec::new();
    for (m, o) in insts {
        let address = staged.take();
        if (m == "sub" || m == "add")
            && let Some((rd, rest)) = o.split_once(", ")
            && let Some(off) = rest.strip_prefix("x29, #")
        {
            let sign = if m == "sub" { "-" } else { "" };
            staged = Some((rd, format!("x29, #{sign}{off}")));
            continue;
        }
        if m.starts_with("mov") {
            // AT&T order puts the destination last, so a load's trailing
            // operand is a register and only a store's names memory.
            if let Some((_, dst)) = o.split_once(", ")
                && dst.contains("(%rbp")
            {
                out.push(dst.replace(",%riz", ""));
            }
            continue;
        }
        if m.starts_with("st")
            && let Some(open) = o.rfind('[')
            && let Some(close) = o[open..].find(']')
        {
            let inner = &o[open + 1..open + close];
            if inner.starts_with("x29") || (inner.starts_with("sp") && stores_arguments(o)) {
                out.push(inner.to_string());
            } else if let Some((reg, addr)) = address
                && reg == inner
            {
                out.push(addr);
            }
        }
    }
    out
}

/// Whether every register an aarch64 store names before its address is an
/// argument register (`x0`..`x7`, `v0`..`v7` at any width).
fn stores_arguments(operands: &str) -> bool {
    let regs = operands.split('[').next().unwrap_or("");
    regs.split(',')
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .all(|r| {
            let mut c = r.chars();
            matches!(c.next(), Some('x' | 'w' | 'b' | 'h' | 's' | 'd' | 'q'))
                && matches!(c.as_str(), "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7")
        })
}

#[test]
fn each_parameter_home_is_written_once() {
    let dir = tempdir("homes");
    let src = dir.join("homes.c");
    std::fs::write(&src, HOME_SHAPES).expect("write source");
    let mut checked = 0;
    for target in [
        "linux-x64",
        "linux-aarch64",
        "macos-aarch64",
        "windows-x64",
        "windows-arm64",
    ] {
        for opt in [&[][..], &["-O"][..]] {
            let obj = dir.join(format!("homes-{target}{}.o", opt.join("")));
            run(
                badc()
                    .arg(format!("--target={target}"))
                    .args(opt)
                    .arg("-c")
                    .arg("-o")
                    .arg(&obj)
                    .arg(&src),
                "compile homes",
            );
            let Some(dis) = disassemble_named(&obj, "many>:") else {
                common::skip(&format!("no disassembler for {target} on PATH"));
                return;
            };
            let what = format!("{target} {}", opt.join(" "));
            let funcs = functions(&dis);
            assert_eq!(funcs.len(), 3, "{what}: {} functions found", funcs.len());
            for (name, insts) in &funcs {
                let stores = frame_stores(insts);
                for (i, addr) in stores.iter().enumerate() {
                    assert!(
                        !stores[..i].contains(addr),
                        "{what}: {name}: writes {addr} twice: {stores:?}"
                    );
                }
                // Every register-carried parameter is homed at -O0, and
                // four of `many`'s six reach a register under every ABI.
                if opt.is_empty() && name.trim_start_matches('_') == "many" {
                    assert!(
                        stores.len() >= 4,
                        "{what}: many homes {} parameters",
                        stores.len()
                    );
                }
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 10);
}

/// The file holding the DWARF of the image `exe`: on macOS its dSYM's, as
/// `dsymutil` places it.
fn debug_file(exe: &Path) -> PathBuf {
    let mut bundle = exe.as_os_str().to_owned();
    bundle.push(".dSYM");
    let name = exe.file_name().expect("image file name");
    let dwarf = Path::new(&bundle)
        .join("Contents/Resources/DWARF")
        .join(name);
    if dwarf.exists() {
        dwarf
    } else {
        exe.to_path_buf()
    }
}

/// `--debug-frame` text of `path` from `dwarfdump` or `llvm-dwarfdump`.
fn debug_frame(path: &Path) -> Option<String> {
    for tool in ["dwarfdump", "llvm-dwarfdump"] {
        if let Ok(out) = Command::new(tool)
            .arg("--debug-frame")
            .arg(debug_file(path))
            .output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            if text.contains("FDE") {
                return Some(text);
            }
        }
    }
    None
}

#[test]
fn x86_64_debug_frame_follows_each_prologue_instruction() {
    let dir = tempdir("cfi");
    let src = dir.join("shapes.c");
    std::fs::write(&src, SHAPES).expect("write source");
    for opt in [&[][..], &["-O", "-fno-omit-frame-pointer"][..], &["-O"][..]] {
        let exe = dir.join(format!("shapes{}", opt.join("")));
        run(
            badc()
                .arg("--target=linux-x64")
                .arg("-g")
                .args(opt)
                .arg("-o")
                .arg(&exe)
                .arg(&src),
            "link shapes",
        );
        let Some(text) = debug_frame(&exe) else {
            common::skip("no DWARF dumper on PATH");
            return;
        };
        let what = opt.join(" ");
        let fdes = text.matches("FDE cie=").count();
        let framed = text.matches("DW_CFA_def_cfa_register: RBP").count();
        // With no frame pointer only the variadic and the alloca frames keep rbp.
        let (min_framed, min_pointerless) = match opt.len() {
            0 => (12, 0),
            1 => (2, 4),
            _ => (6, 0),
        };
        assert!(
            framed >= min_framed,
            "{what}: {framed} framed FDEs of {fdes}:\n{text}"
        );
        let mut pointerless = 0;
        for fde in text.split("FDE cie=").skip(1) {
            if fde.contains("DW_CFA_def_cfa_register: RBP") {
                // Past `push rbp` the CFA moves to rsp + 16 with rbp saved
                // below it.
                assert!(fde.contains("DW_CFA_def_cfa_offset: +16"), "{what}:\n{fde}");
                assert!(fde.contains("DW_CFA_offset: RBP -16"), "{what}:\n{fde}");
            } else if fde.contains("DW_CFA_def_cfa_offset") {
                // The CFA follows rsp down through the prologue and back to
                // the entry's rsp + 8 at the end of each exit.
                pointerless += 1;
                let exits = fde.matches("DW_CFA_remember_state").count();
                let back = fde.matches("DW_CFA_def_cfa_offset: +8\n").count();
                assert!(back >= exits.max(1), "{what}:\n{fde}");
            }
        }
        assert!(
            pointerless >= min_pointerless,
            "{what}: {pointerless} with no frame pointer:\n{text}"
        );
        // The coarse post-prologue rule never appears.
        assert!(!text.contains("DW_CFA_def_cfa: RBP"), "{what}:\n{text}");
        // A frameless leaf keeps the entry rule throughout: at -O `leaf`,
        // `regs` and `modify` have no frame.
        if !opt.is_empty() {
            assert!(
                fdes > framed + 2,
                "{what}: {framed} framed of {fdes}:\n{text}"
            );
        }
    }
}

/// The CFA program of the FDE starting at function `name`, located through
/// the address a disassembly of the same image gives it.
fn fde_of(dis: &str, frames: &str, name: &str) -> String {
    let tail = format!(" <{name}>:");
    let addr = dis
        .lines()
        .find_map(|l| l.strip_suffix(tail.as_str()))
        .and_then(|a| u64::from_str_radix(a.trim(), 16).ok())
        .unwrap_or_else(|| panic!("no `{name}` in the disassembly"));
    let head = format!("pc={addr:08x}...");
    let at = frames
        .find(&head)
        .unwrap_or_else(|| panic!("no FDE at {addr:#x}:\n{frames}"));
    let rest = &frames[at..];
    let end = rest.find(" FDE ").unwrap_or(rest.len());
    rest[..end].to_string()
}

/// An aarch64 function built without a frame record keeps the CIE's entry
/// rule (CFA = sp, the return address in x30) throughout its FDE, in a
/// single-unit image and through a link, beside a framed function that
/// takes the frame-record rules past its prologue. Signing the leaf's
/// return address flags the signed state after `paciasp`.
#[test]
fn aarch64_frameless_leaf_keeps_the_entry_rule() {
    let dir = tempdir("cfi-a64");
    let leaf = "__attribute__((noinline)) int leaf(int x) { return x * 3 + 1; }\n";
    let caller = "int leaf(int x);\n\
                  __attribute__((noinline)) int framed(int x) { return leaf(x) + leaf(x + 1); }\n\
                  int main(void) { return framed(2) == 18 ? 0 : 1; }\n";
    std::fs::write(dir.join("leaf.c"), leaf).expect("write leaf.c");
    std::fs::write(dir.join("caller.c"), caller).expect("write caller.c");
    std::fs::write(dir.join("both.c"), format!("{leaf}{caller}")).expect("write both.c");
    let image = |name: &str, flags: &[&str], inputs: &[&str]| {
        let exe = dir.join(name);
        run(
            badc()
                .args(["--target=linux-aarch64", "-O", "-g"])
                .args(flags)
                .arg("-o")
                .arg(&exe)
                .args(inputs.iter().map(|i| dir.join(i))),
            name,
        );
        exe
    };
    for unit in ["leaf", "caller"] {
        image(&format!("{unit}.o"), &["-c"], &[&format!("{unit}.c")]);
    }
    let images = [
        (image("single", &[], &["both.c"]), false),
        (image("linked", &[], &["leaf.o", "caller.o"]), false),
        (
            image("signed", &["-mbranch-protection=pac-ret+leaf"], &["both.c"]),
            true,
        ),
    ];
    for (exe, signed) in images {
        let (Some(dis), Some(frames)) = (disassemble_named(&exe, "<leaf>:"), debug_frame(&exe))
        else {
            common::skip("no aarch64 disassembler or DWARF dumper on PATH");
            return;
        };
        let what = exe.display();
        let leaf = fde_of(&dis, &frames, "leaf");
        assert!(!leaf.contains("DW_CFA_def_cfa"), "{what}: leaf\n{leaf}");
        assert!(!leaf.contains("DW_CFA_offset"), "{what}: leaf\n{leaf}");
        assert_eq!(
            leaf.contains("DW_CFA_AARCH64_negate_ra_state"),
            signed,
            "{what}: leaf\n{leaf}"
        );
        let framed = fde_of(&dis, &frames, "framed");
        assert!(
            framed.contains("DW_CFA_def_cfa: W29 +16") && framed.contains("DW_CFA_offset: W30 -8"),
            "{what}: framed\n{framed}"
        );
    }
}

/// Privileged-mode inline asm: indirect call sites through a table member
/// binding the stack pointer (`"+r"` on a register variable), a feature
/// test through a link-time memory operand beside an immediate, register
/// outputs into locals, and self-initialized output locals.
const PRIVILEGED_ASM: &str = r#"
struct ops_t { void *pad[7]; unsigned long long (*read_msr)(unsigned int); };
extern struct ops_t ops;
struct cpuinfo { int pad[11]; unsigned int cap[24]; };
extern struct cpuinfo cpu0;
register unsigned long stack_pointer asm("rsp");
static inline unsigned long long read_msr_op(unsigned int msr)
{
    unsigned long eax = eax, edx = edx, ecx = ecx, edi = edi, esi = esi;
    asm volatile("call *%[opptr]"
                 : "=a" (eax), "=d" (edx), "=c" (ecx), "=D" (edi), "=S" (esi),
                   "+r" (stack_pointer)
                 : [type] "i" (7), [opptr] "m" (ops.read_msr), "D" ((unsigned long)msr)
                 : "memory", "cc", "r8", "r9", "r10", "r11");
    return ((unsigned long long)edx << 32) | (unsigned int)eax;
}
unsigned long long one(unsigned int a) { return read_msr_op(a); }
unsigned long long eight(unsigned int a)
{
    unsigned long long v = read_msr_op(a);
    v += read_msr_op(a + 1); v += read_msr_op(a + 2); v += read_msr_op(a + 3);
    v += read_msr_op(a + 4); v += read_msr_op(a + 5); v += read_msr_op(a + 6);
    return v + read_msr_op(a + 7);
}
int has(void)
{
    asm goto("testb $1, %[cap]\n jnz %l[yes]\n jmp %l[no]\n"
             : : [cap] "m" (((const char *)cpu0.cap)[25]) : : yes, no);
yes:
    return 1;
no:
    return 0;
}
unsigned long rdgs(void)
{
    unsigned long gsbase;
    asm volatile("swapgs" ::: "memory");
    asm volatile("rdgsbase %0" : "=r" (gsbase) :: "memory");
    asm volatile("swapgs" ::: "memory");
    return gsbase;
}
void wrgs(unsigned long gsbase)
{
    asm volatile("swapgs" ::: "memory");
    asm volatile("wrgsbase %0" :: "r" (gsbase) : "memory");
    asm volatile("swapgs" ::: "memory");
}
__attribute__((__noinline__, __section__(".noinstr.text")))
unsigned long rdgs_inactive(void)
{
    unsigned long gsbase;
    asm volatile("swapgs" ::: "memory");
    asm volatile("rdgsbase %0" : "=r" (gsbase));
    asm volatile("swapgs" ::: "memory");
    return gsbase;
}
unsigned long read_inactive(void) { return rdgs_inactive(); }
void fill(char *p);
unsigned long guarded(void)
{
    char buf[16];
    fill(buf);
    return buf[3];
}
__attribute__((no_stack_protector)) unsigned long unguarded(void)
{
    char buf[16];
    fill(buf);
    return buf[3];
}
"#;

/// The frame reports of `PRIVILEGED_ASM` under kernel-code-model flags, by
/// function.
fn privileged_asm_frames(dir: &Path) -> std::collections::BTreeMap<String, (u64, String)> {
    frame_reports(
        dir,
        "kasm",
        PRIVILEGED_ASM,
        &[
            "--target=linux-x64",
            "-mcmodel=kernel",
            "-mno-sse",
            "-fno-pic",
            "-fcf-protection=branch",
            "-fstack-protector-strong",
            "-mstack-protector-guard=tls",
            "-mstack-protector-guard-reg=gs",
            "-mstack-protector-guard-symbol=__ref_stack_chk_guard",
            "-ftrivial-auto-var-init=zero",
            "-fpatchable-function-entry=16,16",
        ],
    )
}

/// The `-Wframe-larger-than=0` reports of `source` compiled at `-O` with
/// `args`, by function: the frame bytes and the region breakdown.
fn frame_reports(
    dir: &Path,
    stem: &str,
    source: &str,
    args: &[&str],
) -> std::collections::BTreeMap<String, (u64, String)> {
    let src = dir.join(format!("{stem}.c"));
    std::fs::write(&src, source).expect("write source");
    let out = badc()
        .args(["-O", "-c", "-Wframe-larger-than=0"])
        .args(args)
        .arg("-o")
        .arg(dir.join(format!("{stem}.o")))
        .arg(&src)
        .output()
        .expect("run badc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut frames = std::collections::BTreeMap::new();
    for line in stderr.lines().filter(|l| l.contains("B4005")) {
        let (_, rest) = line.split_once("function `").expect("a function name");
        let (name, rest) = rest.split_once("`: stack frame of ").expect("a size");
        let (bytes, rest) = rest.split_once(" bytes").expect("a byte count");
        let parts = rest
            .split_once("bound: ")
            .map(|(_, p)| p.split(" [B4005]").next().unwrap_or("").to_string())
            .unwrap_or_default();
        frames.insert(name.to_string(), (bytes.parse().expect("a number"), parts));
    }
    frames
}

/// Inline-asm operands move between their registers and their places
/// without a frame slot: the frame holds the locals and the saved
/// registers alone, a statement that binds rsp without naming it shares
/// the region, so the frame does not grow with the statement count, a
/// link-time memory operand needs no register, a register output into a
/// local is no address-taking for the canary, and a statement without
/// locals keeps the function a frameless leaf.
#[test]
fn x86_64_inline_asm_operands_take_no_frame_scratch() {
    let dir = tempdir("kasm");
    let frames = privileged_asm_frames(&dir);
    for (name, (bytes, parts)) in &frames {
        assert!(
            !parts.contains("inline-asm scratch"),
            "{name}: {bytes} bytes: {parts}"
        );
        // `-fstack-protector-strong` guards the character array of
        // `guarded`; `no_stack_protector` takes the guard off `unguarded`.
        assert_eq!(
            parts.contains("canary"),
            name == "guarded",
            "{name}: {bytes} bytes: {parts}"
        );
    }
    let one = frames.get("one").expect("`one` has a frame");
    let eight = frames.get("eight").expect("`eight` has a frame");
    // The eight inlined copies share the five output locals; the sum
    // across the sites keeps a callee-saved register or two, since each
    // site clobbers every caller-saved one.
    let locals = |parts: &str| {
        parts
            .split(", ")
            .find(|p| p.ends_with("in locals"))
            .map(String::from)
    };
    assert_eq!(locals(&one.1), locals(&eight.1), "{frames:?}");
    assert!(eight.0 <= one.0 + 16, "{frames:?}");
    // Five output locals, the saved frame pointer, and at most two
    // callee-saved registers.
    assert!(one.0 <= 48 + 8 + 16, "{frames:?}");
    // A register output into a scalar local is the statement's value, so
    // the local takes no slot: the gsbase switch, under these flags, keeps
    // no frame at all.
    for leaf in ["has", "wrgs", "rdgs", "rdgs_inactive"] {
        assert!(
            !frames.contains_key(leaf),
            "{leaf} keeps no frame: {frames:?}"
        );
    }
}

/// An automatic object aligned above the 8-byte slot is reserved once, in
/// the over-aligned region: a 528-byte object aligned 16 -- an AArch64
/// FP/SIMD register save area -- takes the frame a same-size 8-aligned
/// one does, and two in disjoint blocks share one region block.
#[test]
fn an_over_aligned_object_is_reserved_once() {
    const SRC: &str = r#"
struct st16 { _Alignas(16) unsigned char v[512]; unsigned int fpsr, fpcr; };
struct st8 { unsigned long long v[66]; };
void use16(struct st16 *);
void use8(struct st8 *);
void one16(void) { struct st16 s; use16(&s); }
void one8(void) { struct st8 s; use8(&s); }
void two16(int c) { if (c) { struct st16 a; use16(&a); } else { struct st16 b; use16(&b); } }
"#;
    let dir = tempdir("overaligned");
    for (target, record) in [("linux-aarch64", 16), ("linux-x64", 8)] {
        let arg = format!("--target={target}");
        let frames = frame_reports(&dir, "overaligned", SRC, &[arg.as_str()]);
        for f in ["one16", "one8", "two16"] {
            let (bytes, parts) = frames
                .get(f)
                .unwrap_or_else(|| panic!("{target} {f}: {frames:?}"));
            assert_eq!(*bytes, 528 + record, "{target} {f}: {parts}");
            if f != "one8" {
                assert!(
                    parts.contains("528 in an over-aligned region") && !parts.contains("locals"),
                    "{target} {f}: {parts}"
                );
            }
        }
    }
}

/// Every edge that leaves a block ends the lifetimes of the objects it
/// declared (C99 6.2.4p2), so two 512-byte arrays in disjoint blocks share
/// one 512-byte cell whether the blocks fall through, return, break,
/// continue or any goto out, and when a path never enters the first block. A
/// `for` statement is a block (C99 6.8.5p5): a scoped-guard macro may
/// declare its 528-byte state in one, left by `return` or by `break`, and
/// the two states take one over-aligned region block.
#[test]
fn an_object_left_by_any_edge_shares_its_storage() {
    const SRC: &str = r#"
void g(char *);
int fall(int c) { if (c) { char a[512]; g(a); } else { char b[512]; g(b); } return 0; }
int ret(int c) { if (c) { char a[512]; g(a); return 1; } else { char b[512]; g(b); return 2; } }
void skip(int c) { if (c) { char a[512]; g(a); } { char b[512]; g(b); } }
void sw(int k) { switch (k) { case 0: { char a[512]; g(a); } case 1: { char b[512]; g(b); break; } } }
void brk(int n) { for (int i = 0; i < n; i++) { char a[512]; g(a); if (a[0]) break; } { char b[512]; g(b); } }
void cont(int n) {
    for (int i = 0; i < n; i++) { char a[512]; g(a); if (a[0]) continue; g(a + 1); }
    { char b[512]; g(b); }
}
void jump(int c) { { char a[512]; g(a); if (c) goto out; g(a + 1); } out: { char b[512]; g(b); } }
void asmjump(int c) {
    { char a[512]; g(a); if (c) asm goto("" :::: out); g(a + 1); }
out: { char b[512]; g(b); }
}
void cjump(int c) {
    void *t = &&out;
    { char a[512]; g(a); if (c) goto *t; again: g(a + 1); if (a[0]) goto again; }
out: { char b[512]; g(b); }
}
struct st { _Alignas(16) unsigned char v[512]; unsigned int fpsr, fpcr; };
void use_st(struct st *);
int ksimd(int c) {
    if (c) { for (struct st s;;) { use_st(&s); return 1; } }
    else { for (struct st t;;) { use_st(&t); break; } }
    return 0;
}
"#;
    let dir = tempdir("scope_exits");
    for target in ["linux-aarch64", "linux-x64"] {
        let arg = format!("--target={target}");
        let frames = frame_reports(&dir, "scope_exits", SRC, &[arg.as_str()]);
        let shapes = [
            "fall", "ret", "skip", "sw", "brk", "cont", "jump", "cjump", "asmjump",
        ];
        for f in shapes {
            let (bytes, parts) = frames
                .get(f)
                .unwrap_or_else(|| panic!("{target} {f}: {frames:?}"));
            let locals = parts.split(", ").find(|p| p.ends_with(" in locals"));
            assert_eq!(
                locals,
                Some("512 in locals"),
                "{target} {f}: {bytes} bytes: {parts}"
            );
        }
        let (bytes, parts) = frames
            .get("ksimd")
            .unwrap_or_else(|| panic!("{target} ksimd: {frames:?}"));
        let region = parts
            .split(", ")
            .find(|p| p.ends_with(" in an over-aligned region"));
        assert_eq!(
            region,
            Some("528 in an over-aligned region"),
            "{target} ksimd: {bytes} bytes: {parts}"
        );
    }
}

/// The SIMD intrinsic wrappers are `static inline` bodies of one
/// instruction over a pair of by-value vector parameters and a vector
/// return. At -O each splices into its caller on the flat path: the
/// caller holds the instruction on its values and no call, and no wrapper
/// body is emitted: the SSA dump and the frame reports name the unit's own
/// functions only.
#[test]
fn simd_wrappers_inline_at_opt() {
    let dir = tempdir("simd-inline");
    let src = dir.join("k.c");
    std::fs::write(
        &src,
        "#include <x86intrin.h>\n\
         __m128i t(__m128i a, __m128i b) { return _mm_add_epi32(a, b); }\n\
         __m128i chain(__m128i a, __m128i b, __m128i c) {\n\
             __m128i x = _mm_add_epi32(a, b);\n\
             __m128i y = _mm_xor_si128(x, c);\n\
             __m128i z = _mm_shuffle_epi8(y, a);\n\
             return _mm_sub_epi32(z, b);\n\
         }\n",
    )
    .expect("write source");
    let out = run(
        badc()
            .args(["-q", "-O", "-c", "--target=linux-x64", "--dump-ssa"])
            .arg("-Wframe-larger-than=0")
            .arg("-o")
            .arg(dir.join("k.o"))
            .arg(&src),
        "compile the unit at -O",
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    let chain = stderr
        .split("; name=")
        .find(|s| s.starts_with("chain\n"))
        .expect("chain is dumped");
    assert!(!chain.contains(" Call {"), "chain keeps a call:\n{chain}");
    for op in ["paddd128", "pxor128", "pshufb128", "psubd128"] {
        assert!(
            chain.contains(&format!("SimdVal {{ op=__builtin_ia32_{op},")),
            "chain lacks {op}:\n{chain}"
        );
    }
    let mut dumped: Vec<&str> = stderr
        .split("; name=")
        .skip(1)
        .filter_map(|s| s.lines().next())
        .collect();
    dumped.sort_unstable();
    assert_eq!(dumped, ["chain", "t"], "{stderr}");
    let reports: Vec<&str> = stderr.lines().filter(|l| l.contains("B4005")).collect();
    assert!(
        reports
            .iter()
            .all(|l| l.contains("function `t`") || l.contains("function `chain`")),
        "{reports:?}"
    );
}

/// Compile `source` at -O for `target` with the SSA dump and a frame report
/// for every function; returns the compiler's stderr.
fn dump_opt(source: &str, target: &str, name: &str) -> String {
    let dir = tempdir(name);
    let src = dir.join("k.c");
    std::fs::write(&src, source).expect("write source");
    let out = run(
        badc()
            .args(["-q", "-O", "-c", "--dump-ssa", "-Wframe-larger-than=0"])
            .arg(format!("--target={target}"))
            .arg("-o")
            .arg(dir.join("k.o"))
            .arg(&src),
        "compile at -O",
    );
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The SSA of function `name` and its frame report line.
fn function_dump<'a>(stderr: &'a str, name: &str) -> (&'a str, &'a str) {
    let body = stderr
        .split("; name=")
        .find(|s| s.starts_with(&format!("{name}\n")))
        .unwrap_or_else(|| panic!("{name} is not dumped:\n{stderr}"));
    let report = stderr
        .lines()
        .find(|l| l.contains("B4005") && l.contains(&format!("function `{name}`")))
        .unwrap_or_else(|| panic!("{name} has no frame report:\n{stderr}"));
    (body, report)
}

/// A function whose vectors are values: no object address and no 16-byte
/// copy remain, a 128-bit phi carries the loop, and the frame holds no
/// locals and no over-aligned region.
fn assert_vectors_in_registers(body: &str, report: &str) {
    for form in ["LocalAddr(", "Mcpy {"] {
        assert!(!body.contains(form), "{form} remains:\n{body}");
    }
    assert!(
        body.lines()
            .any(|l| l.contains("Phi {") && l.contains("kind=V128")),
        "no 128-bit phi:\n{body}"
    );
    for region in ["in locals", "over-aligned region"] {
        assert!(!report.contains(region), "{report}");
    }
}

/// NEON intrinsic chains at -O: the loop's vectors live in SIMD registers,
/// the two live across the call spill whole, the wrapper bodies inline
/// away, and the constant broadcast is one constant vector, each lane's
/// conversion of its constant being one value. A vector whose address
/// reaches a call stays an object.
#[test]
fn neon_vectors_live_in_registers_at_opt() {
    let stderr = dump_opt(
        "#include <arm_neon.h>\n\
         unsigned sum16(const unsigned char *p);\n\
         void take(uint8x16_t *v);\n\
         unsigned gen(int disks, unsigned long bytes, unsigned char **dptr) {\n\
             unsigned acc = 0;\n\
             const uint8x16_t x1d = vdupq_n_u8(0x1d);\n\
             for (unsigned long d = 0; d < bytes; d += 16) {\n\
                 uint8x16_t wp = vld1q_u8(&dptr[disks - 1][d]), wq = wp;\n\
                 for (int z = disks - 2; z >= 0; z--) {\n\
                     uint8x16_t wd = vld1q_u8(&dptr[z][d]);\n\
                     uint8x16_t w2 = (uint8x16_t)vshrq_n_s8((int8x16_t)wq, 7);\n\
                     wp = veorq_u8(wp, wd);\n\
                     wq = veorq_u8(veorq_u8(vshlq_n_u8(wq, 1), vandq_u8(w2, x1d)), wd);\n\
                 }\n\
                 acc += sum16(dptr[0] + d);\n\
                 vst1q_u8(&dptr[disks - 1][d], wp);\n\
                 vst1q_u8(&dptr[disks - 2][d], wq);\n\
             }\n\
             return acc;\n\
         }\n\
         void escape(const unsigned char *p) {\n\
             uint8x16_t v = vld1q_u8(p);\n\
             take(&v);\n\
         }\n",
        "linux-aarch64",
        "neon-registers",
    );
    let (body, report) = function_dump(&stderr, "gen");
    assert_vectors_in_registers(body, report);
    assert!(
        body.contains("VecConst") && !body.contains("VecInsert"),
        "the broadcast is lane by lane:\n{body}"
    );
    assert!(report.contains("in spill slots"), "{report}");
    assert!(
        !stderr.contains("; name=veorq_u8"),
        "a wrapper stays out of line"
    );
    let (body, report) = function_dump(&stderr, "escape");
    assert!(
        body.contains("LocalAddr("),
        "the escaping vector is promoted:\n{body}"
    );
    assert!(report.contains("over-aligned region"), "{report}");
}

/// x86_64 inline asm with `x` operands at -O: plain and read-write outputs
/// carry their 128-bit values, so the chain's frame holds no vector object.
#[test]
fn x86_64_asm_vector_operands_live_in_registers_at_opt() {
    let stderr = dump_opt(
        "typedef unsigned char u8x16 __attribute__((vector_size(16)));\n\
         static inline u8x16 load16(const unsigned char *p) {\n\
             u8x16 r;\n\
             __asm__(\"movdqu %1, %0\" : \"=x\"(r) : \"m\"(p[0]));\n\
             return r;\n\
         }\n\
         static inline void store16(unsigned char *p, u8x16 v) {\n\
             __asm__(\"movdqu %1, %0\" : \"=m\"(p[0]) : \"x\"(v));\n\
         }\n\
         static inline u8x16 xor16(u8x16 a, u8x16 b) {\n\
             u8x16 r;\n\
             __asm__(\"movdqa %1, %0\\n\\tpxor %2, %0\" : \"=x\"(r) : \"x\"(a), \"x\"(b));\n\
             return r;\n\
         }\n\
         static inline u8x16 shl1(u8x16 a) {\n\
             u8x16 r = a;\n\
             __asm__(\"paddb %0, %0\" : \"+x\"(r));\n\
             return r;\n\
         }\n\
         unsigned sum16(const unsigned char *p);\n\
         unsigned chain(unsigned char *p, unsigned char *q, int n) {\n\
             u8x16 acc = load16(p);\n\
             unsigned s = 0;\n\
             for (int i = 0; i < n; i++) {\n\
                 acc = xor16(shl1(acc), load16(q));\n\
                 s += sum16(q);\n\
             }\n\
             store16(p, acc);\n\
             return s;\n\
         }\n",
        "linux-x64",
        "x64-asm-registers",
    );
    let (body, report) = function_dump(&stderr, "chain");
    assert_vectors_in_registers(body, report);
    assert!(
        body.lines()
            .any(|l| l.contains("InlineAsm {") && l.contains("args=[-")),
        "no asm value output:\n{body}"
    );
    assert!(
        body.lines()
            .any(|l| l.contains("paddb") && !l.contains("args=[-")),
        "the read-write operand carries no input value:\n{body}"
    );
}

/// A caller whose pre-inline frame is past the inliner's absolute bound
/// still absorbs the NEON wrappers: once its vectors are values a splice
/// leaves no frame cell, so none of the calls stays out of line, and with
/// the wrappers' asm operands in their values' registers the function
/// takes no frame at all.
#[test]
fn neon_wrappers_inline_into_a_large_frame() {
    let mut source = String::from(
        "#include <arm_neon.h>\n\
         void fold(unsigned char *out, const unsigned char *p) {\n\
             uint8x16_t w = vld1q_u8(p);\n",
    );
    for i in 1..=150 {
        source.push_str(&format!("    w = veorq_u8(w, vld1q_u8(p + {i}));\n"));
    }
    source.push_str("    vst1q_u8(out, w);\n}\n");
    let stderr = dump_opt(&source, "linux-aarch64", "neon-large-frame");
    let body = stderr
        .split("; name=")
        .find(|s| s.starts_with("fold\n"))
        .unwrap_or_else(|| panic!("fold is not dumped:\n{stderr}"));
    assert!(!body.contains("Call {"), "a wrapper call remains:\n{body}");
    let report = stderr.lines().find(|l| l.contains("function `fold`"));
    assert!(report.is_none(), "{report:?}");
}

/// Functions with a short character array, a large one, a variable-length
/// array, an `alloca` buffer, an `int` array, and a variable-length array
/// opted out of the protector.
const SSP_NOTES: &str = "void use(char *);
void small(void) { char b[4]; use(b); }
void big(void) { char b[64]; use(b); }
void vla(int n) { char b[n]; use(b); }
void al(int n) { char *b = __builtin_alloca(n); use(b); }
int ints(void) { int a[8]; use((char *)a); return a[1]; }
__attribute__((no_stack_protector)) void off(int n) { char b[n]; use(b); }
";

/// `-Wstack-protector` notes, by line: under
/// `-fstack-protector` a function whose character arrays are all shorter
/// than `--param ssp-buffer-size=`, which it leaves unprotected, and in every
/// mode a variable-length buffer, which lies below the other locals. A
/// function opted out takes none, and without the option there are none.
#[test]
fn stack_protector_notes_the_buffers_gcc_notes() {
    let dir = tempdir("ssp-notes");
    let src = dir.join("ssp.c");
    std::fs::write(&src, SSP_NOTES).expect("write source");
    let notes = |args: &[&str]| -> Vec<String> {
        let out = badc()
            .args(["--target=linux-x64", "-O", "-c", "-o"])
            .arg(dir.join("ssp.o"))
            .args(args)
            .arg(&src)
            .output()
            .expect("run badc");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stderr)
            .lines()
            .filter(|l| l.contains("[B4009]"))
            .map(|l| l.split_once("ssp.c:").map_or(l, |(_, r)| r).to_string())
            .collect()
    };
    let vla = |line: u32| {
        format!(
            "{line}: warning: stack protector not protecting local variables: variable length \
             buffer [B4009] [-Wstack-protector]"
        )
    };
    let small = "2: warning: stack protector not protecting function: all local arrays are less \
                 than 8 bytes long [B4009] [-Wstack-protector]";
    assert_eq!(
        notes(&["-fstack-protector", "-Wstack-protector"]),
        [small.to_string(), vla(4), vla(5)]
    );
    for mode in ["-fstack-protector-strong", "-fstack-protector-all"] {
        assert_eq!(
            notes(&[mode, "-Wstack-protector"]),
            [vla(4), vla(5)],
            "{mode}"
        );
    }
    assert!(notes(&["-fstack-protector"]).is_empty());
}

/// The driver's stack holds the walk of the deepest expression tree the
/// parser accepts. A sum of 20,000 `int` terms is a tree 40,000 deep, built
/// in a loop the nesting limit does not count: it compiled in a release
/// build and overflowed the stack in a debug one. One past the limit is
/// refused by name.
#[test]
fn a_long_operator_chain_compiles_and_one_past_the_limit_is_refused() {
    let dir = tempdir("operator-chain");
    let unit = |terms: usize| {
        let sum = vec!["x"; terms].join(" + ");
        format!("int f(int x) {{ return {sum}; }}\n")
    };
    let src = dir.join("chain.c");
    std::fs::write(&src, unit(20_000)).expect("write source");
    let obj = dir.join("chain.o");
    run(
        badc().args(["-q", "-c"]).arg(&src).arg("-o").arg(&obj),
        "compile a long chain",
    );
    assert!(obj.metadata().is_ok_and(|m| m.len() > 0), "no object");
    std::fs::write(&src, unit(40_000)).expect("write source");
    let refused = badc()
        .args(["-q", "-c"])
        .arg(&src)
        .arg("-o")
        .arg(&obj)
        .output()
        .expect("run badc");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success()
            && stderr.contains("expression nesting too deep: more than 65536")
            && stderr.contains("[B4002]"),
        "{stderr}"
    );
}

/// Over all fixtures the packed frames need a few cells more at most than the
/// estimate by which the inliner bounds them.
#[test]
fn packed_frames_stay_near_the_inliners_estimate() {
    if !cfg!(feature = "codegen_test") {
        return;
    }
    const MOST_OVER: i64 = 16;
    let dir = tempdir("estimate");
    let fixtures = std::fs::read_dir("tests/fixtures/c").expect("the fixtures");
    let sources: Vec<PathBuf> = (fixtures.map(|e| e.expect("a fixture").path()))
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .collect();
    let cells = |line: &str, before: &str, after: &str| -> Option<(String, i64)> {
        let (name, rest) = line.strip_prefix(before)?.rsplit_once(": ")?;
        let numbers = rest
            .split(|c: char| !c.is_ascii_digit())
            .filter(|n| !n.is_empty());
        rest.ends_with(after).then(|| {
            (
                name.into(),
                numbers.map(|n| n.parse::<i64>().unwrap()).sum(),
            )
        })
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (over, checked) = (
        std::sync::Mutex::new(Vec::new()),
        std::sync::atomic::AtomicUsize::new(0),
    );
    let check = || {
        while let Some(src) = sources.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            for target in ["linux-x64", "linux-aarch64"] {
                let stem = src.file_stem().unwrap().to_string_lossy();
                let out = badc()
                    .env("BADC_LOG_INLINE", "1")
                    .args(["-q", "-w", "-O", "-c"])
                    .arg(format!("--target={target}"))
                    .arg(src)
                    .arg("-o")
                    .arg(dir.join(format!("{stem}.{target}.o")))
                    .output()
                    .expect("run badc");
                let log = String::from_utf8_lossy(&out.stderr);
                let mut estimates = std::collections::HashMap::new();
                for line in log.lines() {
                    if let Some((name, estimate)) = cells(line, "[inline] frame of ", " of bodies")
                    {
                        estimates.insert(name, estimate);
                    } else if let Some((name, packed)) =
                        cells(line, "[inline] packed frame of ", " cells")
                        && let Some(&estimate) = estimates.get(&name)
                    {
                        checked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if packed > estimate + MOST_OVER {
                            let line = format!("{target} {stem} {name}: {packed}, not {estimate}");
                            over.lock().unwrap().push(line);
                        }
                    }
                }
            }
        }
    };
    std::thread::scope(|s| (0..4).for_each(|_| drop(s.spawn(check))));
    let over = over.into_inner().unwrap();
    assert!(over.is_empty(), "{}", over.join("\n"));
    assert!(checked.into_inner() > 1000);
}
