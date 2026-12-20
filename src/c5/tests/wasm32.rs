//! Standalone WebAssembly (`wasm32`) binary emission tests:
//! WAT `-S` listing, V8 validation (`WebAssembly.validate` / `WebAssembly.Module`),
//! execution under Node.js, edge cases, and freestanding fixture corpus parity
//! at `-O0` and `-O`.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use super::{Compiler, fixture_tables, load_fixture};
use crate::c5::codegen::{NativeOptions, OutputKind, Target};
use crate::c5::compiler::{AutoVarInit, CompileOptions};
use crate::c5::diag::Code;
use crate::c5::object::{NativeEmit, emit_native_reporting};

const NODE_HARNESS_JS: &str = r#"
const readline = require('readline');
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });

function buildImports(preset) {
  if (preset === 'host_add') {
    return {
      host: {
        add_pair: (a, b) => (a | 0) + (b | 0),
        mul_d: (a, b) => a * b,
      },
    };
  }
  return {};
}

function stageArgv(inst, argv) {
  const mem = inst.exports.memory;
  let base = inst.exports.__heap_base ? (inst.exports.__heap_base.value >>> 0) : 65536;
  base = (base + 15) & ~15;
  const need = base + 4096;
  if (mem.buffer.byteLength < need) {
    const pages = Math.ceil((need - mem.buffer.byteLength) / 65536);
    mem.grow(pages);
  }
  const u8 = new Uint8Array(mem.buffer);
  const dv = new DataView(mem.buffer);
  const ptrs = [];
  let cur = base + (argv.length + 1) * 4;
  for (const s of argv) {
    const enc = Buffer.from(s, 'utf8');
    ptrs.push(cur);
    u8.set(enc, cur);
    u8[cur + enc.length] = 0;
    cur += enc.length + 1;
  }
  for (let i = 0; i < ptrs.length; i++) {
    dv.setUint32(base + i * 4, ptrs[i], true);
  }
  dv.setUint32(base + ptrs.length * 4, 0, true);
  return base;
}

rl.on('line', (line) => {
  if (!line) return;
  let req;
  try {
    req = JSON.parse(line);
  } catch (e) {
    process.stdout.write(JSON.stringify({ ok: false, kind: 'parse', msg: String(e) }) + '\n');
    return;
  }
  try {
    const bytes = Buffer.from(req.wasm, 'base64');
    if (!WebAssembly.validate(bytes)) {
      let detail = 'WebAssembly.validate returned false';
      try { new WebAssembly.Module(bytes); } catch (ce) { detail = ce.message || String(ce); }
      process.stdout.write(JSON.stringify({ ok: false, kind: 'CompileError', msg: detail }) + '\n');
      return;
    }
    const mod = new WebAssembly.Module(bytes);
    const inst = new WebAssembly.Instance(mod, buildImports(req.imports || ''));
    if (typeof inst.exports.__wasm_call_ctors === 'function') {
      inst.exports.__wasm_call_ctors();
    }
    const entryName = req.entry || 'main';
    const fn = inst.exports[entryName];
    if (typeof fn !== 'function') {
      process.stdout.write(JSON.stringify({ ok: false, kind: 'MissingExport', msg: 'no export ' + entryName }) + '\n');
      return;
    }
    let res;
    if (Array.isArray(req.args)) {
      res = fn(...req.args);
    } else if (fn.length >= 2) {
      const argv = Array.isArray(req.argv) && req.argv.length > 0 ? req.argv : ['prog'];
      const argvPtr = stageArgv(inst, argv);
      res = fn(argv.length, argvPtr);
    } else if (fn.length === 1) {
      const argv = Array.isArray(req.argv) && req.argv.length > 0 ? req.argv : ['prog'];
      res = fn(argv.length);
    } else {
      res = fn();
    }
    process.stdout.write(JSON.stringify({ ok: true, ret: res === undefined ? 0 : (Number(res) | 0) }) + '\n');
  } catch (e) {
    const kind = e && e.name ? String(e.name) : 'Error';
    const msg = e && e.message ? String(e.message) : String(e);
    process.stdout.write(JSON.stringify({ ok: false, kind, msg }) + '\n');
  }
});
"#;

#[derive(Debug)]
enum NodeRunResult {
    Ok(i32),
    Err { kind: String, msg: String },
}

struct NodeRunner {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl NodeRunner {
    fn spawn() -> Option<Self> {
        if !super::requires("node", super::node_runs()) {
            return None;
        }
        let mut child = Command::new("node")
            .arg("-e")
            .arg(NODE_HARNESS_JS)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("failed to spawn `node` (Node.js is required for wasm32 tests)");
        let stdin = child.stdin.take().expect("node stdin");
        let stdout = BufReader::new(child.stdout.take().expect("node stdout"));
        Some(Self {
            child,
            stdin,
            stdout,
        })
    }

    fn run(
        &mut self,
        wasm: &[u8],
        entry: &str,
        argv: &[&str],
        args: Option<&[i64]>,
        imports: &str,
    ) -> NodeRunResult {
        let b64 = encode_base64(wasm);
        let argv_json: Vec<String> = argv
            .iter()
            .map(|s| format!("\"{}\"", escape_json(s)))
            .collect();
        let args_field = match args {
            Some(vs) => {
                let list: Vec<String> = vs.iter().map(|v| v.to_string()).collect();
                format!(",\"args\":[{}]", list.join(","))
            }
            None => String::new(),
        };
        let req = format!(
            "{{\"wasm\":\"{b64}\",\"entry\":\"{}\",\"argv\":[{}],\"imports\":\"{}\"{args_field}}}\n",
            escape_json(entry),
            argv_json.join(","),
            escape_json(imports),
        );
        self.stdin
            .write_all(req.as_bytes())
            .expect("write to node stdin");
        self.stdin.flush().expect("flush node stdin");

        let mut line = String::new();
        self.stdout
            .read_line(&mut line)
            .expect("read from node stdout");
        parse_node_reply(line.trim())
    }
}

impl Drop for NodeRunner {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

fn parse_node_reply(line: &str) -> NodeRunResult {
    if line.contains("\"ok\":true") {
        let idx = line.find("\"ret\":").expect("missing ret field") + 6;
        let rest = &line[idx..];
        let end = rest
            .find(|c: char| !c.is_ascii_digit() && c != '-')
            .unwrap_or(rest.len());
        let ret: i32 = rest[..end].parse().expect("parse ret i32");
        return NodeRunResult::Ok(ret);
    }
    let extract_str = |key: &str| -> String {
        let pat = format!("\"{key}\":\"");
        let Some(start) = line.find(&pat).map(|i| i + pat.len()) else {
            return String::new();
        };
        let mut out = String::new();
        let mut chars = line[start..].chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == '"' {
                break;
            } else {
                out.push(c);
            }
        }
        out
    };
    NodeRunResult::Err {
        kind: extract_str("kind"),
        msg: extract_str("msg"),
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const LUT: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            LUT[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            LUT[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn emit_wasm(src: &str, optimize: bool, listing: bool) -> NativeEmit {
    let opts = CompileOptions {
        freestanding: true,
        ..Default::default()
    };
    let prog = Compiler::with_options(src.to_string(), Target::Wasm32, opts)
        .compile()
        .unwrap_or_else(|e| panic!("failed to compile wasm32 source: {e}"));
    let native = NativeOptions {
        output_kind: OutputKind::Executable,
        optimize,
        listing,
        ..Default::default()
    };
    emit_native_reporting(prog, Target::Wasm32, native, None)
        .unwrap_or_else(|e| panic!("failed to emit wasm32 (opt={optimize}): {e}"))
}

fn run_wasm_src(runner: &mut NodeRunner, src: &str, optimize: bool) -> i32 {
    let emitted = emit_wasm(src, optimize, false);
    match runner.run(&emitted.image, "main", &["test"], None, "") {
        NodeRunResult::Ok(v) => v,
        NodeRunResult::Err { kind, msg } => {
            let wat = emit_wasm(src, optimize, true).listing;
            panic!("wasm32 execution failed (opt={optimize}): {kind}: {msg}\nWAT:\n{wat}");
        }
    }
}

/// A variadic call nested in another call's arguments finishes with the
/// shared outgoing area before the outer call fills it.
#[test]
fn nested_calls_share_the_outgoing_varargs_area() {
    let src = r#"
        #include <stdarg.h>
        __attribute__((noinline)) int sum(int n, ...) {
            va_list ap;
            va_start(ap, n);
            int s = 0;
            while (n--) s += va_arg(ap, int);
            va_end(ap);
            return s;
        }
        __attribute__((noinline)) long long wide(int n, ...) {
            va_list ap;
            va_start(ap, n);
            long long s = 0;
            while (n--) s += va_arg(ap, long long);
            va_end(ap);
            return s;
        }
        int main(void) {
            int (*volatile indirect)(int, ...) = sum;
            if (sum(2, 7, sum(1, 42)) != 49) return 1;
            if (sum(3, 7, 16, 2 * indirect(1, 42)) != 107) return 2;
            if (wide(2, 10LL, wide(2, 15LL, 19LL)) != 44) return 3;
            return 0;
        }
    "#;
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    for optimize in [false, true] {
        assert_eq!(
            run_wasm_src(&mut runner, src, optimize),
            0,
            "opt={optimize}"
        );
    }
}

#[test]
fn wasm32_smoke_leaf_zero_stack_pointer_and_determinism() {
    let src = r#"
        __attribute__((export_name("add")))
        int add(int a, int b) {
            return a + b;
        }
        int main(void) {
            return add(19, 23);
        }
    "#;
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    for opt in [false, true] {
        let e1 = emit_wasm(src, opt, true);
        let e2 = emit_wasm(src, opt, true);
        assert_eq!(
            e1.image, e2.image,
            "wasm binary must be deterministic (opt={opt})"
        );
        assert_eq!(
            e1.listing, e2.listing,
            "WAT listing must be deterministic (opt={opt})"
        );
        assert!(
            e1.listing.starts_with("(module\n"),
            "WAT header missing:\n{}",
            e1.listing
        );
        // Extract `$add` function body from WAT and verify zero $__stack_pointer traffic.
        let add_start = e1
            .listing
            .find("(func $add ")
            .unwrap_or_else(|| panic!("missing $add in WAT:\n{}", e1.listing));
        let add_slice = &e1.listing[add_start..];
        let add_end = add_slice.find("\n  )\n").expect("end of $add");
        let add_body = &add_slice[..add_end];
        assert!(
            !add_body.contains("$__stack_pointer"),
            "leaf function $add must not touch $__stack_pointer (opt={opt}):\n{add_body}"
        );
        assert_eq!(
            match runner.run(&e1.image, "main", &["test"], None, "") {
                NodeRunResult::Ok(v) => v,
                NodeRunResult::Err { kind, msg } => panic!("{kind}: {msg}\n{}", e1.listing),
            },
            42
        );
        assert_eq!(
            match runner.run(&e1.image, "add", &[], Some(&[100, -58]), "") {
                NodeRunResult::Ok(v) => v,
                NodeRunResult::Err { kind, msg } => panic!("{kind}: {msg}"),
            },
            42
        );
    }

    // Also verify `-S` path (`OutputKind::Relocatable` + `listing: true`) succeeds with WAT.
    let copts = CompileOptions {
        freestanding: true,
        ..Default::default()
    };
    let prog = Compiler::with_options(src.to_string(), Target::Wasm32, copts)
        .compile()
        .expect("compile");
    let nopts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        listing: true,
        ..Default::default()
    };
    let s_out = emit_native_reporting(prog, Target::Wasm32, nopts, None).expect("-S listing");
    assert!(s_out.listing.contains("(func $add "));
}

#[test]
fn wasm32_control_flow_irreducible_and_computed_goto() {
    let src = r#"
        static int irreducible(int enter_mid, int n) {
            int sum = 0;
            if (enter_mid) goto mid;
            while (n > 0) {
                sum += 10;
            mid:
                sum += n;
                n -= 1;
            }
            return sum;
        }

        static int vm_dispatch(const int *ops, int len) {
            static void *const table[] = { &&op_add, &&op_sub, &&op_mul, &&op_done };
            int acc = 1;
            int i = 0;
            goto *table[ops[i]];
        op_add:
            acc += ops[i + 1];
            i += 2;
            goto *table[ops[i]];
        op_sub:
            acc -= ops[i + 1];
            i += 2;
            goto *table[ops[i]];
        op_mul:
            acc *= ops[i + 1];
            i += 2;
            goto *table[ops[i]];
        op_done:
            return acc;
        }

        static int switch_phi(int x) {
            int r = 0;
            switch (x) {
                case -2: r = 11; break;
                case 0: r = 22; break;
                case 1: r = 33; break;
                case 3: r = 44; break;
                case 100: r = 55; break;
                default: r = 99; break;
            }
            return r;
        }

        int main(void) {
            if (irreducible(0, 3) != (10 + 3 + 10 + 2 + 10 + 1)) return 1;
            if (irreducible(1, 3) != (3 + 10 + 2 + 10 + 1)) return 2;
            int prog[] = { 0, 5, 2, 7, 1, 2, 3 }; // ((1 + 5) * 7) - 2 = 40
            if (vm_dispatch(prog, 7) != 40) return 3;
            if (switch_phi(-2) != 11) return 4;
            if (switch_phi(0) != 22) return 5;
            if (switch_phi(2) != 99) return 6;
            if (switch_phi(3) != 44) return 7;
            if (switch_phi(100) != 55) return 8;
            return 0;
        }
    "#;
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    assert_eq!(run_wasm_src(&mut runner, src, false), 0);
    assert_eq!(run_wasm_src(&mut runner, src, true), 0);
}

#[test]
fn wasm32_function_pointers_null_trap_and_stack_overflow_trap() {
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };

    // Function pointer equality and indirect dispatch.
    let fp_src = r#"
        static int f1(int x) { return x + 1; }
        static int f2(int x) { return x + 2; }
        static int (*g_fn)(int) = f1;
        int main(void) {
            int (*p)(int) = g_fn;
            int (*q)(int) = &f1;
            int (*r)(int) = &f2;
            if (p != q) return 1;
            if (p == r) return 2;
            if (p(10) != 11) return 3;
            if (r(10) != 12) return 4;
            return 0;
        }
    "#;
    assert_eq!(run_wasm_src(&mut runner, fp_src, false), 0);
    assert_eq!(run_wasm_src(&mut runner, fp_src, true), 0);

    // Indirect call through NULL must trap at table slot 0.
    let null_src = r#"
        int (*volatile g_null)(int) = 0;
        int main(void) { return g_null(5); }
    "#;
    let null_wasm = emit_wasm(null_src, false, false).image;
    match runner.run(&null_wasm, "main", &["null"], None, "") {
        NodeRunResult::Err { kind, .. } => {
            assert_eq!(kind, "RuntimeError", "NULL call must raise RuntimeError");
        }
        NodeRunResult::Ok(v) => panic!("NULL indirect call must trap, got {v}"),
    }

    // Stack overflow must trap at address 0 instead of corrupting static data.
    let stack_src = r#"
        int sink(volatile int *p) { return *p; }
        int blow(int n) {
            volatile int buf[256];
            buf[0] = n;
            return sink(buf) + blow(n + 1);
        }
        int main(void) { return blow(1); }
    "#;
    let stack_wasm = emit_wasm(stack_src, false, false).image;
    match runner.run(&stack_wasm, "main", &["stack"], None, "") {
        NodeRunResult::Err { kind, .. } => {
            assert_eq!(
                kind, "RuntimeError",
                "stack overflow must raise RuntimeError"
            );
        }
        NodeRunResult::Ok(v) => panic!("stack overflow must trap, got {v}"),
    }
}

#[test]
fn wasm32_variadic_structs_and_wide_arity_calls() {
    let src = r#"
        #include <stdarg.h>

        struct One { int v; };
        struct Big { int a; long long b; int c; };

        static long long sum_mixed(int tag, ...) {
            va_list ap, cp;
            va_start(ap, tag);
            va_copy(cp, ap);
            int a = va_arg(ap, int);
            long b = va_arg(ap, long);
            long long c = va_arg(ap, long long);
            double d = va_arg(ap, double);
            int *p = va_arg(ap, int *);
            struct One o = va_arg(ap, struct One);
            struct Big big = va_arg(ap, struct Big);
            int a2 = va_arg(cp, int);
            va_end(cp);
            va_end(ap);
            return tag + a + a2 + b + c + (long long)d + *p + o.v + big.a + big.b + big.c;
        }

        static int sum_zero(int base, ...) {
            va_list ap;
            va_start(ap, base);
            va_end(ap);
            return base;
        }

        static struct Big make_big(int x) {
            struct Big r;
            r.a = x;
            r.b = (long long)x * 100LL;
            r.c = x + 1;
            return r;
        }

        static long long sum70(
            int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9,
            int b0, int b1, int b2, int b3, int b4, int b5, int b6, int b7, int b8, int b9,
            long long c0, long long c1, long long c2, long long c3, long long c4,
            long long c5, long long c6, long long c7, long long c8, long long c9,
            double d0, double d1, double d2, double d3, double d4,
            double d5, double d6, double d7, double d8, double d9,
            int e0, int e1, int e2, int e3, int e4, int e5, int e6, int e7, int e8, int e9,
            int f0, int f1, int f2, int f3, int f4, int f5, int f6, int f7, int f8, int f9,
            int g0, int g1, int g2, int g3, int g4, int g5, int g6, int g7, int g8, int g9
        ) {
            return (long long)(a0+a1+a2+a3+a4+a5+a6+a7+a8+a9)
                 + (long long)(b0+b1+b2+b3+b4+b5+b6+b7+b8+b9)
                 + c0+c1+c2+c3+c4+c5+c6+c7+c8+c9
                 + (long long)(d0+d1+d2+d3+d4+d5+d6+d7+d8+d9)
                 + (long long)(e0+e1+e2+e3+e4+e5+e6+e7+e8+e9)
                 + (long long)(f0+f1+f2+f3+f4+f5+f6+f7+f8+f9)
                 + (long long)(g0+g1+g2+g3+g4+g5+g6+g7+g8+g9);
        }

        int main(void) {
            int val = 7;
            struct One one = { 13 };
            struct Big big = make_big(5);
            long long s = sum_mixed(1, 2, 3L, 4000000000LL, 6.0, &val, one, big);
            // 1 + 2 + 2 + 3 + 4000000000 + 6 + 7 + 13 + 5 + 500 + 6 = 4000000545
            if (s != 4000000545LL) return 1;
            if (sum_zero(77) != 77) return 2;
            long long s70 = sum70(
                1,1,1,1,1,1,1,1,1,1,
                2,2,2,2,2,2,2,2,2,2,
                3,3,3,3,3,3,3,3,3,3,
                4.0,4.0,4.0,4.0,4.0,4.0,4.0,4.0,4.0,4.0,
                5,5,5,5,5,5,5,5,5,5,
                6,6,6,6,6,6,6,6,6,6,
                7,7,7,7,7,7,7,7,7,7
            );
            if (s70 != 280LL) return 3;
            return 0;
        }
    "#;
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    assert_eq!(run_wasm_src(&mut runner, src, false), 0);
    assert_eq!(run_wasm_src(&mut runner, src, true), 0);
}

/// `__builtin_wasm_memory_size` and `__builtin_wasm_memory_grow` lower to
/// `memory.size` and `memory.grow`: the size in 64 KiB pages, and the size
/// before a grow.
#[test]
fn wasm32_memory_size_and_grow_builtins() {
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    let src = r#"
        #include <stddef.h>
        int main(void) {
            size_t pages = __builtin_wasm_memory_size(0);
            if (pages == 0) return 1;
            size_t prev = __builtin_wasm_memory_grow(0, 1);
            if (prev != pages) return 2;
            if (__builtin_wasm_memory_size(0) != pages + 1) return 3;
            return 0;
        }
    "#;
    for optimize in [false, true] {
        assert_eq!(
            run_wasm_src(&mut runner, src, optimize),
            0,
            "optimize={optimize}"
        );
    }
}

#[cfg(feature = "linker")]
#[test]
fn wasm32_int128_and_long_double_runtime() {
    let src = r#"
        int main(void) {
            __int128 a = ((__int128)1 << 80) + 12345;
            __int128 b = ((__int128)1 << 40) + 7;
            __int128 q = a / b;
            __int128 r = a % b;
            if (q * b + r != a) return 1;
            if (r < 0 || r >= b) return 2;

            unsigned __int128 ua = ((unsigned __int128)1 << 100) + 99;
            unsigned __int128 ub = 1000000007ULL;
            if ((ua / ub) * ub + (ua % ub) != ua) return 3;

            long double x = 1.5L;
            long double y = 2.25L;
            long double z = (x + y) * 4.0L;
            if (z != 15.0L) return 4;
            if ((int)(z / 3.0L) != 5) return 5;
            return 0;
        }
    "#;
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    assert_eq!(run_wasm_src(&mut runner, src, false), 0);
    assert_eq!(run_wasm_src(&mut runner, src, true), 0);
}

#[test]
fn wasm32_imports_exports_and_constructors() {
    let src = r#"
        __attribute__((import_module("host"), import_name("add_pair")))
        extern int host_add(int a, int b);

        __attribute__((import_module("host"), import_name("mul_d")))
        extern double host_mul(double a, double b);

        static int g_order = 0;

        __attribute__((constructor(200)))
        static void init_second(void) {
            g_order = g_order * 10 + 2;
        }

        __attribute__((constructor(101)))
        static void init_first(void) {
            g_order = g_order * 10 + 1;
        }

        __attribute__((export_name("entry_run")))
        int run(int x) {
            int s = host_add(x, g_order);
            double d = host_mul(3.0, 4.0);
            return s + (int)d;
        }

        int main(void) { return run(10); }
    "#;
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    for opt in [false, true] {
        let emitted = emit_wasm(src, opt, false);
        match runner.run(&emitted.image, "entry_run", &[], Some(&[10]), "host_add") {
            NodeRunResult::Ok(v) => assert_eq!(v, 10 + 12 + 12, "opt={opt}"),
            NodeRunResult::Err { kind, msg } => panic!("opt={opt}: {kind}: {msg}"),
        }
    }
}

#[test]
#[cfg(feature = "linker")]
fn wasm32_relocatable_object_and_unsupported_return_address() {
    let copts = CompileOptions {
        freestanding: true,
        ..Default::default()
    };
    let prog = Compiler::with_options(
        "int main(void) { return 0; }".to_string(),
        Target::Wasm32,
        copts.clone(),
    )
    .compile()
    .expect("compile");
    let nopts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let emitted = emit_native_reporting(prog, Target::Wasm32, nopts, None)
        .expect("relocatable wasm .o emission");
    assert!(
        crate::c5::linker::is_wasm_object(&emitted.image),
        "relocatable wasm .o must carry linking v2 custom section"
    );
    let parsed = crate::c5::linker::parse_wasm_object(&emitted.image, "unit.o")
        .expect("parse relocatable wasm .o");
    assert_eq!(parsed.funcs.len(), 1);
    assert_eq!(parsed.funcs[0].name, "main");

    let ra_prog = Compiler::with_options(
        "int main(void) { return __builtin_return_address(0) != 0; }".to_string(),
        Target::Wasm32,
        copts,
    )
    .compile()
    .expect("compile");
    let exec_opts = NativeOptions {
        output_kind: OutputKind::Executable,
        ..Default::default()
    };
    let err = emit_native_reporting(ra_prog, Target::Wasm32, exec_opts, None)
        .err()
        .expect("__builtin_return_address must return UNSUPPORTED on wasm32");
    assert_eq!(
        err.diagnostics().first().map(|d| d.code),
        Some(Code::UNSUPPORTED)
    );
}

/// The `reloc.*` relocation types of the WebAssembly Tool Conventions linking
/// format, and those among them that carry an addend.
const TOOL_CONVENTIONS_RELOC_TYPES: core::ops::RangeInclusive<u8> = 0..=26;
const TOOL_CONVENTIONS_ADDEND_TYPES: &[u8] = &[3, 4, 5, 8, 9, 11, 14, 15, 16, 17, 21, 22, 23, 25];

pub(super) fn read_u32_leb(bytes: &[u8], pos: &mut usize) -> u32 {
    let mut res = 0u32;
    let mut shift = 0u32;
    while *pos < bytes.len() {
        let b = bytes[*pos];
        *pos += 1;
        res |= u32::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    res
}

/// The relocation types the `reloc.*` sections of object `bytes` use.
pub(super) fn object_reloc_types(bytes: &[u8], what: &str) -> std::collections::BTreeSet<u8> {
    object_relocs(bytes, what)
        .into_iter()
        .map(|(_, kind)| kind)
        .collect()
}

/// The offset and type of each entry of the `reloc.*` sections of object
/// `bytes`; panics on a type outside the Tool Conventions set or an entry
/// that does not end where its section does.
fn object_relocs(bytes: &[u8], what: &str) -> Vec<(usize, u8)> {
    let mut relocs = Vec::new();
    let mut pos = 8usize;
    while pos < bytes.len() {
        let id = bytes[pos];
        pos += 1;
        let len = read_u32_leb(bytes, &mut pos) as usize;
        let end = pos + len;
        if id == 0 {
            let mut p = pos;
            let name_len = read_u32_leb(bytes, &mut p) as usize;
            let name = &bytes[p..p + name_len];
            p += name_len;
            if name.starts_with(b"reloc.") {
                read_u32_leb(bytes, &mut p);
                for _ in 0..read_u32_leb(bytes, &mut p) {
                    let kind = bytes[p];
                    relocs.push((p, kind));
                    p += 1;
                    assert!(
                        TOOL_CONVENTIONS_RELOC_TYPES.contains(&kind),
                        "{what}: relocation type {kind} is not a Tool Conventions type"
                    );
                    read_u32_leb(bytes, &mut p);
                    read_u32_leb(bytes, &mut p);
                    if TOOL_CONVENTIONS_ADDEND_TYPES.contains(&kind) {
                        while bytes[p] & 0x80 != 0 {
                            p += 1;
                        }
                        p += 1;
                    }
                }
                assert_eq!(p, end, "{what}: `reloc.*` entries end inside their section");
            }
        }
        pos = end;
    }
    relocs
}

/// A static initializer holding a function's address plus an offset, in
/// `.data` and in `.tdata`, survives a relocatable object and a link: the
/// table index relocation carries no addend, so the object adds it at startup.
#[test]
#[cfg(feature = "linker")]
fn wasm32_function_address_plus_offset_survives_an_object_and_a_link() {
    const SRC: &str = r#"
        static int f(void) { return 7; }
        int g(void) { return 9; }
        __attribute__((weak)) int absent_fn(void);
        char *p = (char *)&f + 4;
        char *q = (char *)g + 12;
        char *absent_4 = (char *)absent_fn + 4;
        int (*fp)(void) = f;
        _Thread_local char *tp = (char *)&g + 8;
        int entry_run(void) {
            if (p - 4 != (char *)&f) return 1;
            if (q - 12 != (char *)g) return 2;
            if (fp() != 7) return 3;
            if (tp - 8 != (char *)&g) return 4;
            if (absent_4 != (char *)0 + 4) return 5;
            return 0;
        }
    "#;
    let mut runner = NodeRunner::spawn();
    for optimize in [false, true] {
        let copts = CompileOptions {
            freestanding: true,
            no_entry_point: true,
            ..Default::default()
        };
        let prog = Compiler::with_options(SRC.to_string(), Target::Wasm32, copts)
            .compile()
            .expect("compile");
        let nopts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize,
            ..Default::default()
        };
        let obj = emit_native_reporting(prog, Target::Wasm32, nopts, None)
            .unwrap_or_else(|e| panic!("optimize={optimize}: {e}"));
        let seen = object_reloc_types(&obj.image, &format!("optimize={optimize}"));
        for kind in [2, 4] {
            assert!(
                seen.contains(&kind),
                "optimize={optimize}: no type {kind} in {seen:?}"
            );
        }
        let mut unknown = obj.image.clone();
        unknown[object_relocs(&obj.image, "unit.o")[0].0] = 0x7E;
        assert!(
            crate::c5::linker::parse_wasm_object(&unknown, "unknown.o").is_err(),
            "a relocation type outside the Tool Conventions set was accepted"
        );
        let parsed = crate::c5::linker::parse_wasm_object(&obj.image, "unit.o")
            .expect("parse relocatable wasm .o");
        let options = crate::c5::linker::WasmLinkOptions {
            no_entry: true,
            exports: vec!["entry_run".to_string(), "__wasm_call_ctors".to_string()],
            ..Default::default()
        };
        let module = crate::c5::linker::link_wasm_objects(vec![parsed], &options)
            .unwrap_or_else(|e| panic!("optimize={optimize}: link: {e}"));
        let Some(runner) = runner.as_mut() else {
            continue;
        };
        match runner.run(&module, "entry_run", &[], Some(&[]), "") {
            NodeRunResult::Ok(v) => assert_eq!(v, 0, "optimize={optimize}"),
            NodeRunResult::Err { kind, msg } => panic!("optimize={optimize}: {kind}: {msg}"),
        }
    }
}

#[test]
fn wasm32_adversarial_edge_cases() {
    let src = r#"
        #include <stdint.h>
        #include <stddef.h>
        #include <stdalign.h>

        struct WideBf {
            unsigned long long u63 : 63;
            unsigned long long top : 1;
            long long s63 : 63;
            long long stop : 1;
        };

        __attribute__((noinline)) static unsigned long long read_u63(struct WideBf *p) {
            return p->u63;
        }
        __attribute__((noinline)) static long long read_s63(struct WideBf *p) {
            return p->s63;
        }

        __attribute__((noinline)) static int check_overaligned_and_alloca(int n) {
            alignas(64) int aligned_var = 99;
            int *dyn = __builtin_alloca((size_t)n * sizeof(int));
            for (int i = 0; i < n; i++) dyn[i] = i + 1;
            if (((uintptr_t)&aligned_var & 63U) != 0) return 1;
            if (aligned_var != 99) return 2;
            int sum = 0;
            for (int i = 0; i < n; i++) sum += dyn[i];
            if (sum != n * (n + 1) / 2) return 3;
            return 0;
        }

        __attribute__((noinline)) static int check_phi_cycle(int n) {
            int a = 1, b = 2, c = 3, tail = 0;
            for (int i = 0; i < n; i++) {
                int na = b;
                int nb = c;
                int nc = a;
                tail = a;
                a = na;
                b = nb;
                c = nc;
            }
            return a * 1000 + b * 100 + c * 10 + tail;
        }

        __attribute__((noinline)) static int check_clrsb_and_frame_addr(void) {
            volatile int z = 0, neg1 = -1, imin = (-2147483647 - 1), one = 1, neg2 = -2;
            if (__builtin_clrsb(z) != 31) return 1;
            if (__builtin_clrsb(neg1) != 31) return 2;
            if (__builtin_clrsb(imin) != 0) return 3;
            if (__builtin_clrsb(one) != 30) return 4;
            if (__builtin_clrsb(neg2) != 30) return 5;
            volatile long long lz = 0, lneg1 = -1, lmin = (-9223372036854775807LL - 1LL);
            if (__builtin_clrsbll(lz) != 63) return 6;
            if (__builtin_clrsbll(lneg1) != 63) return 7;
            if (__builtin_clrsbll(lmin) != 0) return 8;
            if (__builtin_frame_address(0) == 0) return 9;
            if (__builtin_frame_address(1) != 0) return 10;
            return 0;
        }

        int main(void) {
            struct WideBf bf = { 0, 1, 0, 0 };
            bf.u63 = (1ULL << 63) - 1ULL;
            bf.s63 = -12345LL;
            if (read_u63(&bf) != ((1ULL << 63) - 1ULL)) return 1;
            if (read_s63(&bf) != -12345LL) return 2;
            if (check_overaligned_and_alloca(16) != 0) return 3;
            // After 4 rotations: (a,b,c) = (2,3,1), tail = previous a = 1 -> 2311
            if (check_phi_cycle(4) != 2311) return 4;
            if (check_clrsb_and_frame_addr() != 0) return 5;
            return 0;
        }
    "#;
    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    assert_eq!(run_wasm_src(&mut runner, src, false), 0);
    assert_eq!(run_wasm_src(&mut runner, src, true), 0);
}

#[test]
fn wasm32_wat_golden_snapshots() {
    const CURATED: &[&str] = &[
        "fib.c",
        "duff_switch_into_loop.c",
        "inline_switch_jump_table.c",
        "computed_goto_const_static_table.c",
        "struct_by_value_return.c",
        "indirect_call_through_global_fn_ptr.c",
    ];
    let update = std::env::var("UPDATE_WAT_SNAPSHOTS").is_ok();
    let snap_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("snapshots")
        .join("wat");
    if update {
        std::fs::create_dir_all(&snap_dir).expect("create tests/snapshots/wat");
    }
    let mut runner = NodeRunner::spawn();
    for &name in CURATED {
        let src = load_fixture(name);
        let emitted = emit_wasm(&src, true, true);
        let stem = name.strip_suffix(".c").unwrap_or(name);
        let path = snap_dir.join(format!("{stem}.wasm32.wat"));
        if update {
            std::fs::write(&path, &emitted.listing).expect("write WAT snapshot");
        } else {
            let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                panic!(
                    "missing WAT snapshot {}: {e} (run with UPDATE_WAT_SNAPSHOTS=1)",
                    path.display()
                )
            });
            assert_eq!(
                emitted.listing, expected,
                "WAT snapshot mismatch for {name} (run with UPDATE_WAT_SNAPSHOTS=1 to refresh)"
            );
        }
        let Some(runner) = runner.as_mut() else {
            continue;
        };
        let fx = fixture_tables::FIXTURES
            .iter()
            .find(|f| f.name == name)
            .expect("curated fixture in manifest");
        match runner.run(&emitted.image, "main", &[name], None, "") {
            NodeRunResult::Ok(got) => assert_eq!(got, fx.exit, "snapshot fixture {name} exit code"),
            NodeRunResult::Err { kind, msg } => panic!("snapshot fixture {name}: {kind}: {msg}"),
        }
    }
}

#[test]
fn wasm32_freestanding_fixture_corpus_o0_and_o() {
    const SKIP_NON_ILP32_OR_NATIVE: &[&str] = &[
        // 64-bit pointer / long / size_t / address-space assertions:
        "alignof_operator.c",
        "builtin_object_size.c",
        "c99_qualifiers.c",
        "enum_wide_compatible_long.c",
        "offsetof_multi_runtime_subscript.c",
        "pointer_difference_wide.c",
        "pointer_relational_unsigned.c",
        "size_t_is_unsigned.c",
        "sizeof_basic.c",
        "sizeof_expr.c",
        "strict_flex_arrays.c",
        "struct_sizeof.c",
        "typedef_aligned_layout.c",
        "unnamed_field_tagged_type.c",
        // Native machine-code, inline asm, or ELF/Mach-O linker section bounds:
        "asm_template_names_renamed_static.c",
        "function_address_offset_outside_the_text.c",
        "function_alignment_attribute.c",
        "named_code_section_bounds.c",
        "named_data_section_bounds.c",
        // Native frame-pointer-chain walking (`__builtin_frame_address(N > 0)`):
        "builtin_frame_address_levels.c",
        "always_inline_frame_address.c",
        // C17 6.5.2.2p9 UB: indirect call through incompatible `u64` prototype
        // (native register-width test; Wasm `call_indirect` enforces signatures):
        "param_home_width.c",
        "param_entry_conversion.c",
        // VLA exceeds the default 1 MiB wasm32 shadow stack:
        "vla_large_runtime.c",
        "vla_loop_stack_restore.c",
    ];

    let Some(mut runner) = NodeRunner::spawn() else {
        return;
    };
    for optimize in [false, true] {
        let mut ran = 0usize;
        let mut mismatches = Vec::new();
        for fx in fixture_tables::FIXTURES {
            if fx.exit == fixture_tables::NO_STATUS || SKIP_NON_ILP32_OR_NATIVE.contains(&fx.name) {
                continue;
            }
            let skip_ilp32 = fx.skipped.iter().any(|&(_, why)| {
                why.contains("LLP64")
                    || why.contains("assembly")
                    || why.contains("SVE")
                    || why.contains("Windows")
                    || why.contains("Mach-O")
                    || why.contains("glibc")
                    || why.contains("Linux")
                    || (!optimize && why.contains("only once -O"))
            });
            if skip_ilp32 {
                continue;
            }
            let src = load_fixture(fx.name);
            let mut opts = CompileOptions {
                freestanding: true,
                ..Default::default()
            };
            if src.contains("-ftrivial-auto-var-init=zero") {
                opts.auto_var_init = AutoVarInit::Zero;
            }
            let Ok(prog) = Compiler::with_options(src, Target::Wasm32, opts).compile() else {
                continue;
            };
            let has_host_extern = prog.symbols.iter().any(|s| {
                s.binding.was_referenced
                    && !s.defined_here
                    && !s.name.ends_with(".libcall")
                    && !s.name.starts_with("__")
            });
            if has_host_extern {
                continue;
            }
            let native = NativeOptions {
                output_kind: OutputKind::Executable,
                optimize,
                ..Default::default()
            };
            let emitted = match emit_native_reporting(prog, Target::Wasm32, native, None) {
                Ok(e) => e,
                Err(e) => {
                    // Skip fixtures that legitimately use unsupported native-only ops
                    // (e.g. SIMD intrinsics, setjmp, __builtin_return_address).
                    if e.diagnostics()
                        .first()
                        .is_some_and(|d| d.code == Code::UNSUPPORTED)
                    {
                        continue;
                    }
                    mismatches.push(format!("{} (opt={optimize}): emit error: {e}", fx.name));
                    continue;
                }
            };
            ran += 1;
            match runner.run(&emitted.image, "main", &[fx.name], None, "") {
                NodeRunResult::Ok(got) => {
                    if got != fx.exit {
                        mismatches.push(format!(
                            "{} (opt={optimize}): expected {}, got {got}",
                            fx.name, fx.exit
                        ));
                    }
                }
                NodeRunResult::Err { kind, msg } => {
                    mismatches.push(format!("{} (opt={optimize}): V8 {kind}: {msg}", fx.name));
                }
            }
        }
        eprintln!(
            "wasm32 Node.js V8 corpus (opt={optimize}): ran {ran} fixtures, {} mismatches",
            mismatches.len()
        );
        assert!(
            ran >= 1000,
            "expected >=1000 freestanding fixtures to run under V8 (opt={optimize}), only ran {ran}"
        );
        assert!(
            mismatches.is_empty(),
            "wasm32 Node.js V8 mismatches (opt={optimize}, {} of {ran} ran):\n{}",
            mismatches.len(),
            mismatches
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
