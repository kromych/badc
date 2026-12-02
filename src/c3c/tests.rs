//! Unit and end-to-end tests for the C3 frontend.

use super::*;
use crate::c3c::lexer::lex;
use crate::c3c::token::TokenKind;
use alloc::string::String;
use alloc::vec::Vec;

#[cfg(feature = "std")]
fn run_vm(src: &str) -> i64 {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.render_rich("<test>", src, &map))
            .collect();
        panic!("C3 compile failed:\n{}", msg.join("\n"));
    });
    crate::Vm::new(prog)
        .run()
        .unwrap_or_else(|e| panic!("VM execution failed: {e}"))
}

#[cfg(all(feature = "std", feature = "optimizer"))]
fn run_all(src: &str) -> i64 {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.render_rich("<test>", src, &map))
            .collect();
        panic!("C3 compile failed:\n{}", msg.join("\n"));
    });
    let vm_res = crate::Vm::new(prog.clone())
        .run()
        .unwrap_or_else(|e| panic!("VM execution failed: {e}"));
    let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
    let jit_o0 = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new().with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O0 failed: {e}"));
    let jit_opt = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O failed: {e}"));
    assert_eq!(vm_res as i32, jit_o0, "VM ({vm_res}) != JIT -O0 ({jit_o0})");
    assert_eq!(jit_o0, jit_opt, "JIT -O0 ({jit_o0}) != JIT -O ({jit_opt})");
    vm_res
}

#[cfg(all(feature = "std", not(feature = "optimizer")))]
fn run_all(src: &str) -> i64 {
    run_vm(src)
}

#[test]
fn lexer_comments_literals_and_ident_classes() {
    let src = r#"
        /* outer /* nested */ still outer */
        <* doc comment *>
        module demo::sub;
        const int MAX_VAL = 1_000u64;
        struct Point { double x; }
        fn int main() {
            String raw = `hello\nworld`;
            char[2] hx = x"dead";
            char[3] b64 = b64"YWJj";
            int v = 0x1a_2b + 0b1010 + 0o17;
            double f = 1.5e2 + 0x1.8p+1;
            $typeof(v) $ct = 1;
            @my_macro(#expr, $$sqrt(4.0));
            return 0;
        }
    "#;
    let toks = lex(src).expect("lex ok");
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::ConstIdent(s) if s == "MAX_VAL"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::TypeIdent(s) if s == "Point"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::Ident(s) if s == "main"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::CtIdent(s) if s == "ct"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::AtIdent(s) if s == "my_macro"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::HashIdent(s) if s == "expr"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::BuiltinIdent(s) if s == "sqrt"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::BytesLit(b) if b == &[0xde, 0xad]))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::BytesLit(b) if b == b"abc"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::StringLit(b) if b == br"hello\nworld"))
    );
}

#[test]
fn parser_and_ast_dump() {
    let src = r#"
        module sample;
        struct Vec2 { int x; int y; }
        fn int Vec2.dot(&self, Vec2 o) => self.x * o.x + self.y * o.y;
        fn int main() {
            Vec2 a = { 3, 4 };
            return a.dot({ 2, 5 });
        }
    "#;
    let ast = parse(src).expect("parse ok");
    let dumped = dump_file(&ast);
    assert!(dumped.contains("module sample"));
    assert!(dumped.contains("struct Vec2"));
    assert!(dumped.contains("fn"));
}

#[test]
#[cfg(feature = "std")]
fn arithmetic_control_flow_and_recursion() {
    let src = r#"
        fn int fib(int n) {
            if (n <= 1) return n;
            return fib(n - 1) + fib(n - 2);
        }
        fn int main() {
            int sum = 0;
            for (int i = 0; i < 10; i++) {
                if (i == 3) continue;
                sum += i;
            }
            int k = 0;
            int w = 0;
            while (k < 5) {
                w += k;
                k++;
            }
            int d = 0;
            do { d += 2; } while (d < 6);
            // sum = 45 - 3 = 42, w = 10, d = 6, fib(7) = 13 -> total = 71
            return sum + w + d + fib(7);
        }
    "#;
    assert_eq!(run_all(src), 71);
}

#[test]
#[cfg(feature = "std")]
fn labeled_loops_and_switch_ranges_nextcase() {
    let src = r#"
        fn int classify(int x) {
            int acc = 0;
            switch (x) {
                case 0..3:
                    acc += 10;
                    nextcase;
                case 4:
                    acc += 5;
                case 5:
                    acc += 20;
                    nextcase 99;
                case 99:
                    acc += 7;
                default:
                    acc += 1;
            }
            return acc;
        }
        fn int main() {
            int found = 0;
            OUTER: for (int i = 1; i <= 5; i++) {
                for (int j = 1; j <= 5; j++) {
                    if (i * j == 12) {
                        found = i * 10 + j;
                        break OUTER;
                    }
                }
            }
            // classify(2) = 10 + 5 = 15
            // classify(5) = 20 + 7 = 27
            // classify(42) = 1
            // found = 34 (i=3, j=4)
            return classify(2) + classify(5) + classify(42) + found;
        }
    "#;
    assert_eq!(run_all(src), 15 + 27 + 1 + 34);
}

#[test]
#[cfg(feature = "std")]
fn structs_unions_inline_and_methods() {
    let src = r#"
        struct Base {
            int id;
            int tag;
        }
        struct Derived {
            inline Base base;
            int extra;
        }
        union Word {
            uint u;
            char[4] bytes;
        }
        fn int Derived.total(&self) => self.id + self.tag + self.extra;
        fn void Derived.bump(&self, int d = 10) {
            self.extra += d;
        }
        fn int main() {
            Derived d = { .base = { 10, 20 }, .extra = 5 };
            d.bump();
            d.bump(d: 7);
            Word w = { .u = 0x01020304 };
            int low = (int)w.bytes[0];
            // d.total() = 10 + 20 + (5 + 10 + 7) = 52; low = 4
            return d.total() + low;
        }
    "#;
    assert_eq!(run_all(src), 56);
}

#[test]
#[cfg(feature = "std")]
fn slices_subscripting_and_foreach() {
    let src = r#"
        fn int sum_slice(int[] s) {
            int total = 0;
            foreach (i, v : s) {
                total += (int)i + v;
            }
            return total;
        }
        fn int main() {
            int[5] arr = { 10, 20, 30, 40, 50 };
            int[] mid = arr[1..3]; // {20, 30, 40}
            int[] tail = arr[2:2]; // {30, 40}
            foreach (&x : mid) {
                *x += 1;
            }
            int rev_first = 0;
            foreach_r (v : tail) {
                rev_first = rev_first * 10 + (v / 10);
            }
            // arr is now {10, 21, 31, 41, 50}
            // arr[^1] = 50, arr[^2] = 41
            // sum_slice(mid) = (0+21)+(1+31)+(2+41) = 96
            // tail sees mutated {31, 41}, rev_first = 4*10 + 3 = 43
            return sum_slice(mid) + arr[^1] - arr[^2] + rev_first;
        }
    "#;
    assert_eq!(run_all(src), 96 + 50 - 41 + 43);
}

#[test]
#[cfg(feature = "std")]
fn enums_associated_values_and_bitstructs() {
    let src = r#"
        enum Color : int (int weight) {
            RED = 3,
            GREEN = 7,
            BLUE = 11,
        }
        bitstruct Flags : uint {
            uint kind : 0..3;
            bool active : 4;
            uint level : 5..12;
        }
        fn int main() {
            Color c = Color.GREEN;
            Flags f;
            f.kind = 5;
            f.active = true;
            f.level = 42;
            int act = f.active ? 1 : 0;
            return c.weight + (int)c.ordinal + (int)f.kind + act + (int)f.level;
        }
    "#;
    // weight(7) + ordinal(1) + kind(5) + active(1) + level(42) = 56
    assert_eq!(run_all(src), 56);
}

#[test]
#[cfg(feature = "std")]
fn optionals_faults_and_defer_unwind() {
    let src = r#"
        faultdef DIV_ZERO, NEGATIVE;
        int log_val = 0;

        fn int? checked_div(int a, int b) {
            defer log_val += 1;
            defer try log_val += 10;
            defer catch log_val += 100;
            if (b == 0) return DIV_ZERO?;
            if (a < 0) return NEGATIVE?;
            return a / b;
        }

        fn int? compute(int a, int b) {
            int q = checked_div(a, b)!;
            return q * 2;
        }

        fn int main() {
            int r1 = compute(20, 4) ?? -1; // 10; log_val += 1 + 10 = 11
            int r2 = compute(20, 0) ?? 5;  // 5;  log_val += 1 + 100 = 112
            int r3 = 0;
            if (try v = checked_div(12, 3)) {
                r3 = v; // 4; log_val += 11 = 123
            }
            int caught = 0;
            if (catch err = checked_div(-1, 2)) {
                if (err == NEGATIVE) caught = 7; // log_val += 101 = 224
            }
            int r4 = checked_div(9, 3)!!; // 3; log_val += 11 = 235
            // Expected: 10 + 5 + 4 + 7 + 3 + 235 = 264 -> mod/return small
            return r1 + r2 + r3 + caught + r4 + (log_val - 200);
        }
    "#;
    // r1=10, r2=5, r3=4, caught=7, r4=3, log_val-200 = 35 -> sum = 64
    assert_eq!(run_all(src), 64);
}

#[test]
#[cfg(feature = "std")]
fn macros_lambdas_distinct_and_compile_time() {
    let src = r#"
        typedef Meters = int;
        alias IntOp = fn int(int, int);

        macro int @square(x) {
            return x * x;
        }

        macro @swap(#a, #b) {
            var $tmp = #a;
            #a = #b;
            #b = $tmp;
        }

        fn int apply(IntOp op, int x, int y) => op(x, y);

        fn int main() {
            $assert($sizeof(Meters) == 4);
            int a = 3;
            int b = 8;
            @swap(a, b);
            int sq = @square(a); // 64
            IntOp add_fn = fn int(int x, int y) => x + y;
            int s = apply(add_fn, a, b); // 11
            int ct = 0;
            $if ($sizeof(long) == 8):
                ct = 5;
            $else
                ct = 99;
            $endif
            return sq + s + ct;
        }
    "#;
    assert_eq!(run_all(src), 80);
}

#[test]
#[cfg(feature = "std")]
fn int128_and_builtins() {
    let src = r#"
        fn int main() {
            int128 a = (int128)1000000000;
            int128 b = a * a;
            int128 c = b + (int128)7 - a * a;
            int n = (int)c; // 7
            uint clz = $$clz((uint)0x00000010); // 27
            uint ctz = $$ctz((uint)0x00000010); // 4
            uint pop = $$popcount((uint)0b101101); // 4
            int mn = $$min(12, 5); // 5
            int mx = $$max(12, 5); // 12
            int ab = $$abs(-9); // 9
            double sq = $$sqrt(81.0); // 9.0
            double fm = $$fma(2.0, 3.0, 4.0); // 10.0
            int atom = 10;
            int prev = $$atomic_fetch_add(&atom, 5); // prev=10, atom=15
            int old_cas = $$compare_exchange(&atom, 15, 22); // old=15, atom=22
            return n + (int)clz + (int)ctz + (int)pop + mn + mx + ab + (int)sq + (int)fm + prev + old_cas + atom;
        }
    "#;
    // 7 + 27 + 4 + 4 + 5 + 12 + 9 + 9 + 10 + 10 + 15 + 22 = 134
    assert_eq!(run_all(src), 134);
}

#[test]
#[cfg(feature = "std")]
fn generic_module_and_stdlib_list() {
    let src = r#"
        module pair{First, Second};
        struct Pair {
            First first;
            Second second;
        }
        fn First Pair.get_first(&self) => self.first;

        module app;
        import pair;
        import std::collections::list;
        import std::sort;

        alias IntPair = Pair{int, int};
        alias IntList = List{int};

        fn int main() {
            IntPair p = { 13, 29 };
            IntList xs;
            xs.push(30);
            xs.push(10);
            xs.push(20);
            sort::quicksort_ints(xs.array_view());
            int total = p.get_first() + xs.get(0) + xs.get(1) * 2 + xs.pop();
            xs.free();
            // 13 + 10 + 40 + 30 = 93
            return total;
        }
    "#;
    assert_eq!(run_all(src), 93);
}

#[test]
#[cfg(feature = "std")]
fn any_typeid_and_tlocal() {
    let any_src = r#"
        fn int inspect(any v) {
            switch (v.type) {
                case int:
                    return *(int*)v.ptr;
                case long:
                    return (int)(*(long*)v.ptr);
                default:
                    return -1;
            }
        }
        fn int main() {
            int x = 19;
            long y = 23;
            return inspect(&x) + inspect(&y);
        }
    "#;
    assert_eq!(run_all(any_src), 42);

    let tls_src = r#"
        tlocal int tls_counter = 5;
        fn int main() {
            tls_counter += 4;
            return tls_counter;
        }
    "#;
    assert_eq!(run_vm(tls_src), 9);
}

#[test]
#[cfg(feature = "std")]
fn init_and_multi_unit_compilation() {
    let lib_src = r#"
        module mathutil;
        int seed = 0;
        fn void setup() @init {
            seed = 17;
        }
        fn int add_seed(int x) => x + seed;
    "#;
    let main_src = r#"
        module app;
        import mathutil;
        fn int main() => mathutil::add_seed(25);
    "#;
    let u1 = SourceUnit {
        default_module: String::from("mathutil"),
        file: parse(lib_src).expect("parse lib"),
    };
    let u2 = SourceUnit {
        default_module: String::from("app"),
        file: parse(main_src).expect("parse main"),
    };
    let prog = compile_units(&[u1, u2], &CompileOptions::default()).expect("compile multi-unit");
    let vm_res = crate::Vm::new(prog.clone()).run().expect("vm run");
    assert_eq!(vm_res, 42);
    let jit_res = crate::jit_run(&prog, &[String::from("app")]).expect("jit run");
    assert_eq!(jit_res, 42);
}

#[test]
fn diagnostics_report_line_and_column() {
    let bad = "fn int main() {\n    int x = ;\n}\n";
    let errs = compile_source(bad).expect_err("must fail");
    let map = LineMap::new(bad);
    let rendered = errs[0].render_rich("bad.c3", bad, &map);
    assert!(rendered.contains("bad.c3:2:"), "got:\n{rendered}");
    assert!(rendered.contains("error:"), "got:\n{rendered}");
}

#[test]
#[cfg(all(
    feature = "native-emit",
    feature = "optimizer",
    feature = "target-aarch64",
    feature = "target-x86_64"
))]
fn cross_target_relocatable_emit_all_five_targets() {
    let src = r#"
        struct Point { int x; int y; }
        fn int Point.norm2(&self) => self.x * self.x + self.y * self.y;
        fn int main() {
            Point p = { 3, 4 };
            return p.norm2();
        }
    "#;
    let targets = [
        crate::Target::MacOSAarch64,
        crate::Target::LinuxX64,
        crate::Target::LinuxAarch64,
        crate::Target::WindowsX64,
        crate::Target::WindowsAarch64,
    ];
    for target in targets {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile");
        let mut emit_opts = crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa();
        emit_opts.output_kind = crate::OutputKind::Relocatable;
        let bytes = crate::emit_native_with_options(&prog, target, emit_opts)
            .unwrap_or_else(|e| panic!("emit failed for {}: {e}", target.id_str()));
        assert!(
            bytes.starts_with(b"\x7fELF"),
            "expected ELF64 ET_REL for {}",
            target.id_str()
        );
    }
}
