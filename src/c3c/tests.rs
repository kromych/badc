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
#[cfg(feature = "std")]
fn int128_full_ops_and_enum_struct_assoc() {
    let src = r#"
        struct Rgb { int r; int g; int b; }
        enum Palette : int (Rgb rgb) {
            RED = { { 10, 2, 1 } },
            CYAN = { { 0, 15, 20 } },
        }
        fn int main() {
            uint128 x = ((uint128)1 << 70) + (uint128)12345;
            uint128 q = x / ((uint128)1 << 66); // 16
            uint128 r = x % (uint128)1000;
            // 2^70 mod 1000 = (2^70 % 1000); 2^10 = 1024; 1024^7 mod 1000:
            // let's check simple exact div/mod + signed negative div/mod + shifts + float casts!
            uint128 big = ((uint128)1 << 80);
            uint128 shr_hi = big >> 76; // 16
            int128 neg = -((int128)1 << 70) - (int128)9;
            int128 neg_shr = neg >> 68; // -5 (arithmetic right shift rounds toward -inf)
            int128 sdiv = (-(int128)1000000000000000000 * (int128)100 - (int128)7) / (int128)1000000000000000000; // -100
            int128 smod = (-(int128)1000000000000000000 * (int128)100 - (int128)7) % (int128)1000000000000000000; // -7
            double d = (double)((int128)1 << 65);
            int128 back = (int128)d;
            int back_shift = (int)(back >> 64); // 2
            double nd = (double)(-((int128)42));
            int128 nback = (int128)nd; // -42
            Palette p = Palette.CYAN;
            Rgb col = p.rgb;
            int _unused = (int)r;
            // q(16) + shr_hi(16) + (neg_shr = -5) + (sdiv = -100) + (smod = -7) + back_shift(2) + (-nback = 42) + col.g(15) + col.b(20)
            // = 16 + 16 - 5 - 100 - 7 + 2 + 42 + 15 + 20 = -1 -> add 101 => 100
            return (int)q + (int)shr_hi + (int)neg_shr + (int)sdiv + (int)smod + back_shift - (int)nback + col.g + col.b + 101;
        }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
#[cfg(feature = "std")]
fn interfaces_and_dynamic_dispatch() {
    let src = r#"
        interface Shape {
            fn int area(&self);
            fn int scaled(&self, int k);
            fn int bonus(&self) @optional;
        }

        struct Rect (Shape) {
            int w;
            int h;
        }

        fn int Rect.area(&self) => self.w * self.h;
        fn int Rect.scaled(&self, int k) => self.w * self.h * k;
        fn int Rect.bonus(&self) => 7;

        struct Square (Shape) {
            int side;
        }

        fn int Square.area(&self) => self.side * self.side;
        fn int Square.scaled(&self, int k) => self.side * self.side * k;

        fn int sum_areas(Shape[] shapes) {
            int total = 0;
            foreach (s : shapes) {
                total += s.area() + s.bonus();
            }
            return total;
        }

        fn int main() {
            Rect r = { 3, 4 };
            Square sq = { 5 };
            Shape s1 = &r;
            Shape s2 = &sq;
            Shape[2] arr = { s1, s2 };
            any a = s1;
            int same_type = (a.type == Rect.typeid) ? 1 : 0;
            // sum_areas: (12 + 7) + (25 + 0) = 44
            // s1.scaled(2) = 24, s2.scaled(1) = 25
            return sum_areas(&arr) + s1.scaled(2) + s2.scaled(1) + same_type;
        }
    "#;
    assert_eq!(run_all(src), 94);

    // Missing required interface method on declared impl must error.
    let bad_decl = r#"
        interface Greeter { fn int hi(&self); }
        struct Empty (Greeter) { int x; }
        fn int main() => 0;
    "#;
    let errs = compile_source(bad_decl).expect_err("missing method should fail");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("does not implement interface")),
        "unexpected errs: {errs:?}"
    );

    // Coercing non-implementing pointer to interface must also error.
    let bad_coerce = r#"
        interface Greeter { fn int hi(&self); }
        struct Other { int x; }
        fn int main() {
            Other o = { 1 };
            Greeter g = &o;
            return g.hi();
        }
    "#;
    let errs2 = compile_source(bad_coerce).expect_err("non-impl coercion should fail");
    assert!(
        errs2
            .iter()
            .any(|e| e.message.contains("does not implement interface")),
        "unexpected errs: {errs2:?}"
    );
}

#[test]
#[cfg(feature = "std")]
fn operator_overloading() {
    let src = r#"
        struct Vec2 {
            int x;
            int y;
        }

        fn Vec2 Vec2.add(self, Vec2 o) @operator(+) => { self.x + o.x, self.y + o.y };
        fn Vec2 Vec2.sub(self, Vec2 o) @operator(-) => { self.x - o.x, self.y - o.y };
        fn Vec2 Vec2.neg(self) @operator(-) => { -self.x, -self.y };
        fn Vec2 Vec2.scale(self, int k) @operator_s(*) => { self.x * k, self.y * k };
        fn bool Vec2.eq(self, Vec2 o) @operator(==) => self.x == o.x && self.y == o.y;
        fn void Vec2.add_eq(&self, Vec2 o) @operator(+=) {
            self.x += o.x;
            self.y += o.y;
        }

        struct IntBuf {
            int[4] data;
            usz count;
        }

        fn int IntBuf.get(&self, usz i) @operator([]) => self.data[i];
        fn void IntBuf.set(&self, usz i, int v) @operator([]=) { self.data[i] = v; }
        fn usz IntBuf.len_op(&self) @operator(len) => self.count;

        struct RefBuf {
            int[4] data;
        }

        fn int* RefBuf.get_ref(&self, usz i) @operator(&[]) => &self.data[i];

        fn int main() {
            Vec2 a = { 2, 3 };
            Vec2 b = { 5, 7 };
            Vec2 c = a + b;      // (7, 10)
            Vec2 d = c - a;      // (5, 7)
            Vec2 e = 3 * a;      // (6, 9) via @operator_s(*)
            Vec2 f = a * 2;      // (4, 6)
            Vec2 n = -a;         // (-2, -3)
            c += a;              // (9, 13)
            int eq_ok = (d == b && a != b) ? 10 : 0;

            IntBuf buf = { { 1, 2, 3, 4 }, 4 };
            buf[1] = 20;
            int bsum = buf[0] + buf[1] + (int)buf.len + (int)lengthof(buf); // 1 + 20 + 4 + 4 = 29

            RefBuf rb = { { 5, 6, 7, 8 } };
            rb[2] = 15;
            int rsum = rb[2]; // 15

            // (9 + 13) + (6 + 9) + (4 + 6) + (-2 + -3) + 10 + 29 + 15
            // = 22 + 15 + 10 - 5 + 10 + 29 + 15 = 96
            return c.x + c.y + e.x + e.y + f.x + f.y + n.x + n.y + eq_ok + bsum + rsum;
        }
    "#;
    assert_eq!(run_all(src), 96);
}

#[test]
#[cfg(feature = "std")]
fn visibility_private_and_local() {
    let mk = |name: &str, src: &str| SourceUnit {
        default_module: String::from(name),
        file: parse(src).expect("parse"),
    };

    // Positive: @private visible across two files in the same module.
    let ok = compile_units(
        &[
            mk(
                "a",
                "module shared; fn int secret() @private => 40; fn int pub_fn() => secret() + 2;",
            ),
            mk("b", "module shared; fn int main() => secret() + 2;"),
        ],
        &CompileOptions::default(),
    )
    .expect("same-module @private should succeed");
    assert_eq!(crate::Vm::new(ok).run().expect("vm"), 42);

    // Negative: @private denied from another module.
    let err_priv = compile_units(
        &[
            mk("a", "module secret_mod; fn int hidden() @private => 1;"),
            mk(
                "b",
                "module caller; import secret_mod; fn int main() => secret_mod::hidden();",
            ),
        ],
        &CompileOptions::default(),
    )
    .expect_err("cross-module @private must fail");
    assert!(
        err_priv.iter().any(|e| e.message.contains("@private")),
        "unexpected errs: {err_priv:?}"
    );

    // Negative: @local denied across different source units even in the same module.
    let err_local = compile_units(
        &[
            mk("a", "module same; fn int file_only() @local => 1;"),
            mk("b", "module same; fn int main() => file_only();"),
        ],
        &CompileOptions::default(),
    )
    .expect_err("cross-unit @local must fail");
    assert!(
        err_local.iter().any(|e| e.message.contains("@local")),
        "unexpected errs: {err_local:?}"
    );
}

#[test]
#[cfg(feature = "std")]
fn macro_body_trailing_blocks_and_ct_params() {
    let src = r#"
        macro void @repeat(int n; @body(int idx)) {
            int factor = 999; // must not shadow caller's `factor`
            for (int i = 0; i < n; i++) {
                @body(i);
            }
            int _keep = factor;
        }

        macro void @twice(; @body) {
            @body();
            @body();
        }

        macro $Type @add_ct($Type, $k, #x) {
            return ($Type)(#x + $k);
        }

        struct Counter { int limit; }
        macro void Counter.@each(&self; @body(int v)) {
            for (int i = 1; i <= self.limit; i++) {
                @body(i);
            }
        }

        fn int main() {
            int factor = 2;
            int sum = 0;
            @repeat(5; int k) {
                sum += k * factor; // (0+1+2+3+4)*2 = 20
            }
            @twice() {
                sum += 7; // +14 -> 34
            }
            Counter c = { 4 };
            c.@each(; int v) {
                sum += v; // +1+2+3+4 = +10 -> 44
            }
            int base = 5;
            long lifted = @add_ct(long, 11, base); // 16
            return sum + (int)lifted; // 60
        }
    "#;
    assert_eq!(run_all(src), 60);
}

#[test]
#[cfg(feature = "std")]
fn typed_varargs_and_splat() {
    let src = r#"
        fn int sum_all(int base, int... nums) {
            int total = base;
            foreach (n : nums) {
                total += n;
            }
            return total;
        }

        fn int sum_any(any... items) {
            int total = 0;
            foreach (it : items) {
                if (it.type == int.typeid) {
                    total += *(int*)it.ptr;
                } else if (it.type == long.typeid) {
                    total += (int)(*(long*)it.ptr);
                }
            }
            return total;
        }

        fn int main() {
            int a = sum_all(5);              // 5
            int b = sum_all(5, 10, 20, 30);  // 65
            int[3] arr = { 2, 4, 6 };
            int[] sl = arr[0:2];             // length 2: { 2, 4 }
            int c = sum_all(1, ...sl);       // 1 + 2 + 4 = 7
            int d = sum_all(3, ...arr);      // 3 + 2 + 4 + 6 = 15
            int local_i = 11;
            long local_l = 9L;
            int e = sum_any(4, &local_i, local_l); // 4 + 11 + 9 = 24
            // 5 + 65 + 7 + 15 + 24 = 116
            return a + b + c + d + e;
        }
    "#;
    assert_eq!(run_all(src), 116);
}

#[test]
#[cfg(feature = "std")]
fn ct_for_foreach_switch_and_eval() {
    let src = r#"
        enum Mode : int {
            A = 2,
            B = 5,
            C = 8,
        }

        $switch ($sizeof(long)):
            $case 4:
                const int WORD_TAG = 100;
            $case 8:
                const int WORD_TAG = 10;
            $default:
                const int WORD_TAG = 0;
        $endswitch

        fn int exported_helper() @export("my_ext_helper") => 1;

        fn int main() {
            $evaltype("int") acc = 0;
            $for (var $i = 0; $i < 5; $i++):
                acc += $i * $i; // 0+1+4+9+16 = 30
            $endfor
            $foreach ($idx, $val : { 3, 5, 7 }):
                acc += $idx * $val; // 0 + 5 + 14 = 19 -> 49
            $endforeach
            $foreach ($m : Mode.values):
                acc += $m; // + 2 + 5 + 8 = +15 -> 64
            $endforeach
            $switch (int.typeid):
                $case double.typeid:
                    acc += 1000;
                $case int.typeid:
                    acc += WORD_TAG; // +10 -> 74
            $endswitch
            $switch:
                $case $sizeof(int) == 2:
                    acc += 500;
                $case $sizeof(int) == 4:
                    acc += 6; // +6 -> 80
            $endswitch
            int via_eval = $eval("acc"); // 80
            String ename = $extnameof(exported_helper);
            int ext_ok = (ename.len == 13) ? 2 : 0; // "my_ext_helper"
            return via_eval + ext_ok; // 82
        }
    "#;
    assert_eq!(run_all(src), 82);
}

#[test]
#[cfg(feature = "std")]
fn simd_vectors_broadcast_and_swizzles() {
    let src = r#"
        fn int main() {
            int[<4>] a = { 1, 2, 3, 4 };
            int[<4>] b = { 10, 20, 30, 40 };
            int[<4>] c = a + b;         // { 11, 22, 33, 44 }
            int[<4>] d = b - a * 2;     // { 8, 16, 24, 32 }
            int[<4>] s = 5;             // broadcast { 5, 5, 5, 5 }
            int[<4>] shifted = (s << 1) + 1; // { 11, 11, 11, 11 }
            int[<4>] neg = -a;          // { -1, -2, -3, -4 }

            int eq_ok = (c == { 11, 22, 33, 44 } && c != d) ? 10 : 0;

            // Swizzle reads & self-aliasing reversal
            int[<4>] rev = a.wzyx;      // { 4, 3, 2, 1 }
            rev = rev.yxwz;             // { 3, 4, 1, 2 }
            int[<2>] xy = rev.rg;       // { 3, 4 }

            // Swizzle writes & compound writes
            rev.x = 7;                  // { 7, 4, 1, 2 }
            rev.yz = { 8, 9 };          // { 7, 8, 9, 2 }
            rev.zw += { 1, 3 };         // { 7, 8, 10, 5 }

            // Float vector + broadcast + cast to int[<4>]
            float[<4>] fv = { 1.5f, 2.5f, 3.5f, 4.5f };
            fv = fv * 2.0f + 1.0f;      // { 4.0, 6.0, 8.0, 10.0 }
            int[<4>] fi = (int[<4>])fv; // { 4, 6, 8, 10 }

            // Sum selected lanes:
            // d.w(32) + shifted.x(11) + neg.x(-1) + eq_ok(10) + xy.x(3) + xy.y(4)
            // + rev.x(7) + rev.y(8) + rev.z(10) + rev.w(5) + fi.x(4) + fi.w(10)
            // = 32 + 11 - 1 + 10 + 3 + 4 + 7 + 8 + 10 + 5 + 4 + 10 = 103
            return d.w + shifted.x + neg.x + eq_ok + xy.x + xy.y
                + rev.x + rev.y + rev.z + rev.w + fi.x + fi.w;
        }
    "#;
    assert_eq!(run_all(src), 103);

    // Duplicate lane on LHS of swizzle assignment must fail.
    let bad = r#"
        fn int main() {
            int[<4>] v = { 1, 2, 3, 4 };
            v.xx = { 5, 6 };
            return v.x;
        }
    "#;
    let errs = compile_source(bad).expect_err("duplicate swizzle lane must error");
    assert!(
        errs.iter().any(|e| e.message.contains("duplicate lane")),
        "unexpected errs: {errs:?}"
    );
}

#[test]
#[cfg(all(feature = "std", feature = "inline-asm"))]
fn inline_asm_and_at_test_runner() {
    let asm_src = if cfg!(target_arch = "aarch64") {
        r#"
            fn int main() {
                int a = 19;
                int b = 23;
                int out = 0;
                asm("nop");
                asm { nop; }
                asm("add %w0, %w1, %w2" : "=r"(out) : "r"(a), "r"(b));
                return out;
            }
        "#
    } else {
        r#"
            fn int main() {
                int a = 19;
                int b = 23;
                int out = 0;
                asm("nop");
                asm { nop; }
                asm("addl %2, %0" : "=r"(out) : "0"(a), "r"(b));
                return out;
            }
        "#
    };
    let prog = compile_source(asm_src).expect("compile inline asm");
    let rc = crate::jit_run(&prog, &[String::from("asm_test")]).expect("jit run");
    assert_eq!(rc, 42);

    let pass_suite = r#"
        faultdef BOOM;
        fn void test_plain() @test {
            assert(2 + 2 == 4);
        }
        fn void? test_ok_opt() @test {
            assert(3 * 7 == 21);
        }
    "#;
    let opts = CompileOptions::default().with_test_mode(true);
    let pprog = compile_source_with_options(pass_suite, &opts).expect("compile pass suite");
    assert_eq!(crate::Vm::new(pprog.clone()).run().expect("vm"), 0);
    assert_eq!(
        crate::jit_run(&pprog, &[String::from("t")]).expect("jit"),
        0
    );

    let fail_suite = r#"
        faultdef BOOM;
        fn void? test_fail_opt() @test {
            return BOOM?;
        }
    "#;
    let fprog = compile_source_with_options(fail_suite, &opts).expect("compile fail suite");
    assert_eq!(crate::Vm::new(fprog.clone()).run().expect("vm"), 1);
    assert_eq!(
        crate::jit_run(&fprog, &[String::from("t")]).expect("jit"),
        1
    );
}

#[test]
#[cfg(feature = "std")]
fn stdlib_dstring_and_hashmap() {
    let src = r#"
        import std::core::dstring;
        import std::collections::map;

        fn int main() {
            DString ds;
            ds.init(16);
            defer ds.free();
            ds.append_str("hello");
            ds.append_char(' ');
            ds.append_cstr("world!");
            // "hello world!" len = 12, ds[0] = 'h' (104), ds[6] = 'w' (119)
            int ds_ok = (ds.len == 12 && ds[0] == 'h' && ds[6] == 'w') ? 10 : 0;

            HashMap{int, int} m;
            m.init(8);
            defer m.free();
            for (int i = 0; i < 30; i++) {
                m.set(i * 3, i * 10);
            }
            m.set(6, 999); // overwrite key 6
            bool had_9 = m.has_key(9);
            bool removed_9 = m.remove(9);
            bool still_9 = m.has_key(9);
            int v6 = m.get(6) ?? -1;      // 999
            int v9 = m.get(9) ?? 7;       // 7 (removed -> NOT_FOUND?)
            int v30 = m.get(30) ?? -1;    // 100
            int map_ok = (had_9 && removed_9 && !still_9 && m.len == 29 && v6 == 999 && v9 == 7 && v30 == 100) ? 32 : 0;
            return ds_ok + map_ok; // 42
        }
    "#;
    assert_eq!(run_all(src), 42);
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
