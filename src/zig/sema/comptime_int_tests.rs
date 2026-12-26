//! Comptime integer operations on the edge values of 8-, 64- and 128-bit
//! types, checked against Rust's operations on the same types, which give
//! the values Zig defines for them.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

use super::tests::analyze_source;

/// A case: a Zig expression, and either its value with its type, which an
/// empty type leaves unchecked, or the start of the error it gives.
struct Case {
    expr: String,
    want: Result<(String, String), String>,
}

const DIV_BY_ZERO: &str = "division by zero here causes illegal behavior";

#[test]
fn signed_division_and_remainder_need_a_rule_at_run_time() {
    for (expr, msg) in [
        (
            "_ = a / 2;",
            "division with `i32` and `comptime_int`: signed integers must use @divTrunc, @divFloor, or @divExact",
        ),
        (
            "_ = a % 2;",
            "remainder division with `i32` and `comptime_int`: signed integers and floats must use @rem or @mod",
        ),
        ("a /= 2;", "division with `i32` and `i32`"),
        ("a %= 2;", "remainder division with `i32` and `i32`"),
        ("_ = 2 / a;", "division with `comptime_int` and `i32`"),
        ("_ = @TypeOf(a % 2);", "remainder division with"),
    ] {
        let src = format!("export fn f(x: i32) void {{ var a = x; _ = &a; {expr} }}");
        let errs = analyze_source(&src).expect_err(&src);
        assert!(errs[0].message.starts_with(msg), "{src}: {errs:?}");
    }
    analyze_source(
        "export fn f(x: i32) i32 { const a: i32 = -7; const b: i32 = -6; \
         return @divTrunc(x, 2) + @rem(x, 2) + a / 2 + b % 2; }",
    )
    .expect("explicit runtime rules and known operands");
}

#[test]
fn an_unsigned_operand_and_a_nonnegative_signed_constant_have_unambiguous_remainder() {
    analyze_source(
        "export fn f(x: u8) i32 { const d: i32 = 5; \
         if (@TypeOf(x % d) != i32) @compileError(\"type\"); \
         return x % d + d % x; }",
    )
    .expect("both orders, including a runtime operand under @TypeOf");
    for expr in ["x % @as(i32, -5)", "@as(i32, -5) % x", "x / @as(i32, 5)"] {
        let src = format!("export fn f(x: u8) void {{ _ = {expr}; }}");
        let errs = analyze_source(&src).expect_err(&src);
        assert!(errs[0].message.contains("must use @"), "{src}: {errs:?}");
    }
    let vector = |first| {
        format!(
            "fn f(x: @Vector(2, u8)) void {{ _ = x % @Vector(2, i32){{ {first}, 4 }}; }} \
             export fn g() void {{ f(.{{3, 4}}); }}"
        )
    };
    analyze_source(&vector(5)).expect("every lane is nonnegative");
    let errors = analyze_source(&vector(-5)).expect_err("one ambiguous lane");
    assert!(errors[0].message.contains("must use @rem or @mod"));
}

/// Analyzes every case as a container-level `comptime` block on its own
/// line and returns the cases whose outcome differs from the expected one.
/// Sema keeps the first 32 errors, so a source holds at most 16 cases that
/// expect one.
fn mismatches(cases: &[Case]) -> Vec<String> {
    let mut bad = Vec::new();
    let mut start = 0;
    while start < cases.len() {
        let mut end = start;
        let mut errs = 0;
        while end < cases.len() && errs + usize::from(cases[end].want.is_err()) <= 16 {
            errs += usize::from(cases[end].want.is_err());
            end += 1;
        }
        bad.extend(chunk_mismatches(&cases[start..end]));
        start = end;
    }
    bad
}

fn chunk_mismatches(cases: &[Case]) -> Vec<String> {
    let mut src = String::new();
    for c in cases {
        let line = match &c.want {
            Ok((ty, v)) => {
                let ty_check = if ty.is_empty() {
                    String::new()
                } else {
                    format!("@TypeOf(r) != {ty} or ")
                };
                format!(
                    "comptime {{ const r = {}; if ({ty_check}r != {v}) @compileError(\"value\"); }}\n",
                    c.expr
                )
            }
            Err(_) => format!("comptime {{ _ = {}; }}\n", c.expr),
        };
        src.push_str(&line);
    }
    let errs = analyze_source(&src).err().unwrap_or_default();
    let mut got: Vec<Vec<&str>> = cases.iter().map(|_| Vec::new()).collect();
    for e in &errs {
        let line = src[..e.span.start as usize].matches('\n').count();
        got.get_mut(line)
            .expect("an error outside the cases")
            .push(&e.message);
    }
    let mut bad = Vec::new();
    for (c, got) in cases.iter().zip(got) {
        let ok = match &c.want {
            Ok(_) => got.is_empty(),
            Err(msg) => got.len() == 1 && got[0].starts_with(msg.as_str()),
        };
        if !ok {
            bad.push(format!("{}: want {:?}, got {got:?}", c.expr, c.want));
        }
    }
    bad
}

fn assert_cases(cases: &[Case]) {
    let bad = mismatches(cases);
    assert!(
        bad.is_empty(),
        "{} of {} cases differ:\n{}",
        bad.len(),
        cases.len(),
        bad[..bad.len().min(20)].join("\n")
    );
}

/// An integer of one of the types under test, held exactly.
#[derive(Clone, Copy)]
enum Wide {
    S(i128),
    U(u128),
}

impl Wide {
    fn cmp(self, o: Wide) -> Ordering {
        match (self, o) {
            (Wide::S(a), Wide::S(b)) => a.cmp(&b),
            (Wide::U(a), Wide::U(b)) => a.cmp(&b),
            (Wide::S(a), Wide::U(b)) => u128::try_from(a).map_or(Ordering::Less, |a| a.cmp(&b)),
            (Wide::U(a), Wide::S(b)) => u128::try_from(b).map_or(Ordering::Greater, |b| a.cmp(&b)),
        }
    }

    fn text(self) -> String {
        match self {
            Wide::S(v) => format!("{v}"),
            Wide::U(v) => format!("{v}"),
        }
    }
}

/// The binary operators on the edge values of `$t`, and the shifts by
/// amounts up to its width less one.
macro_rules! binary_cases {
    ($t:ty, $name:literal, $out:ident) => {{
        type T = $t;
        let (lo, hi, zero) = (T::MIN, T::MAX, 0 as T);
        let mut vals: Vec<T> = Vec::from([
            0,
            1,
            2,
            3,
            hi,
            hi - 1,
            lo,
            lo.wrapping_add(1),
            hi / 2,
            hi / 2 + 1,
            hi / 3,
            zero.wrapping_sub(1),
            zero.wrapping_sub(2),
            lo / 2,
        ]);
        vals.sort();
        vals.dedup();
        let ty = $name;
        let bits = T::BITS;
        let overflow = format!("overflow of integer type `{ty}` with value `");
        let signed = lo != 0;
        for &x in &vals {
            for &y in &vals {
                let ops: [(&str, Result<T, &str>); 14] = [
                    ("+", x.checked_add(y).ok_or("ovf")),
                    ("-", x.checked_sub(y).ok_or("ovf")),
                    ("*", x.checked_mul(y).ok_or("ovf")),
                    (
                        "/",
                        if y == 0 {
                            Err("div0")
                        } else {
                            x.checked_div(y).ok_or("ovf")
                        },
                    ),
                    (
                        "%",
                        if y == 0 {
                            Err("div0")
                        } else {
                            Ok(x.wrapping_rem(y))
                        },
                    ),
                    ("+%", Ok(x.wrapping_add(y))),
                    ("-%", Ok(x.wrapping_sub(y))),
                    ("*%", Ok(x.wrapping_mul(y))),
                    ("+|", Ok(x.saturating_add(y))),
                    ("-|", Ok(x.saturating_sub(y))),
                    ("*|", Ok(x.saturating_mul(y))),
                    ("&", Ok(x & y)),
                    ("|", Ok(x | y)),
                    ("^", Ok(x ^ y)),
                ];
                for (op, r) in ops {
                    let want = match r {
                        Ok(v) if op == "%" && signed && v != zero && (x < zero || y < zero) => {
                            Err(String::from("remainder division with"))
                        }
                        Ok(v) => Ok((String::from(ty), format!("{v}"))),
                        Err("div0") => Err(String::from(DIV_BY_ZERO)),
                        Err(_) => Err(overflow.clone()),
                    };
                    let expr = format!("@as({ty}, {x}) {op} @as({ty}, {y})");
                    $out.push(Case { expr, want });
                }
            }
            for y in [0, 1, bits / 2, bits - 2, bits - 1] {
                let shl = x.wrapping_shl(y);
                let sat = match (shl >> y == x, x < zero) {
                    (true, _) => shl,
                    (false, true) => lo,
                    (false, false) => hi,
                };
                for (op, v) in [("<<", shl), (">>", x >> y), ("<<|", sat)] {
                    let expr = format!("@as({ty}, {x}) {op} {y}");
                    $out.push(Case {
                        expr,
                        want: Ok((String::from(ty), format!("{v}"))),
                    });
                }
            }
        }
    }};
}

/// Every binary integer operator on the edge values of `u8`, `i8`, `u64`,
/// `i64`, `u128` and `i128` gives the exact result wrapped, saturated, or
/// reported as an overflow of the operand type, as the operator requires.
#[test]
fn comptime_integer_operators_on_edge_values() {
    let mut cases = Vec::new();
    binary_cases!(u8, "u8", cases);
    binary_cases!(i8, "i8", cases);
    binary_cases!(u64, "u64", cases);
    binary_cases!(i64, "i64", cases);
    binary_cases!(u128, "u128", cases);
    binary_cases!(i128, "i128", cases);
    assert_cases(&cases);
}

/// An overflow reports the exact value the operation gives.
#[test]
fn a_comptime_integer_overflow_reports_the_exact_value() {
    let (max, min) = (u128::MAX, i128::MIN);
    let cases = [
        (String::from("@as(u8, 200) + @as(u8, 200)"), "u8", "400"),
        (String::from("@as(i8, -128) / @as(i8, -1)"), "i8", "128"),
        (String::from("-@as(i8, -128)"), "i8", "128"),
        (String::from("@divTrunc(@as(i8, -128), -1)"), "i8", "128"),
        (String::from("@as(u128, 0) - @as(u128, 1)"), "u128", "-1"),
        (
            format!("@as(u128, {max}) + @as(u128, 1)"),
            "u128",
            "340282366920938463463374607431768211456",
        ),
        (
            format!("@as(u128, {max}) * @as(u128, {max})"),
            "u128",
            "115792089237316195423570985008687907852589419931798687112530834793049593217025",
        ),
        (
            format!("-@as(i128, {min})"),
            "i128",
            "170141183460469231731687303715884105728",
        ),
    ];
    let cases: Vec<Case> = cases
        .into_iter()
        .map(|(expr, ty, v)| Case {
            expr,
            want: Err(format!("overflow of integer type `{ty}` with value `{v}`")),
        })
        .collect();
    assert_cases(&cases);
}

const WIDE: [(&str, bool, u32); 4] = [
    ("u64", false, 64),
    ("i64", true, 64),
    ("u128", false, 128),
    ("i128", true, 128),
];

fn wide_edges(signed: bool, bits: u32) -> Vec<Wide> {
    let mut out = Vec::new();
    if signed {
        let (lo, hi) = (i128::MIN >> (128 - bits), i128::MAX >> (128 - bits));
        for v in [
            lo,
            lo + 1,
            lo / 2,
            -2,
            -1,
            0,
            1,
            2,
            hi / 2,
            hi / 2 + 1,
            hi - 1,
            hi,
        ] {
            out.push(Wide::S(v));
        }
    } else {
        let hi = u128::MAX >> (128 - bits);
        for v in [0, 1, 2, hi / 2, hi / 2 + 1, hi - 1, hi] {
            out.push(Wide::U(v));
        }
    }
    out
}

/// `v` as a value of `(signed, bits)`, when it is one.
fn wide_fit(v: Wide, signed: bool, bits: u32) -> Option<Wide> {
    let lo = if signed {
        Wide::S(i128::MIN >> (128 - bits))
    } else {
        Wide::U(0)
    };
    let hi = if signed {
        Wide::S(i128::MAX >> (128 - bits))
    } else {
        Wide::U(u128::MAX >> (128 - bits))
    };
    let inside = v.cmp(lo) != Ordering::Less && v.cmp(hi) != Ordering::Greater;
    inside.then_some(v)
}

/// The low `bits` bits of `v` read as `(signed, bits)`.
fn wide_bits(v: Wide, signed: bool, bits: u32) -> Wide {
    let img = match v {
        Wide::S(s) => s as u128,
        Wide::U(u) => u,
    } << (128 - bits);
    if signed {
        Wide::S((img as i128) >> (128 - bits))
    } else {
        Wide::U(img >> (128 - bits))
    }
}

/// Comparisons, casts, the unary operators and `@min`/`@max` read the
/// values of 64- and 128-bit integers exactly, `u128` above `i128::MAX`
/// against `i128` included.
#[test]
fn comptime_integer_comparisons_casts_and_unary_operators_on_edge_values() {
    let mut cases = Vec::new();
    for (a, sa, ba) in WIDE {
        for (b, sb, bb) in WIDE {
            for x in wide_edges(sa, ba) {
                for y in wide_edges(sb, bb) {
                    let (xs, ys, ord) = (x.text(), y.text(), x.cmp(y));
                    let cmps = [
                        ("==", ord.is_eq()),
                        ("!=", ord.is_ne()),
                        ("<", ord.is_lt()),
                        ("<=", ord.is_le()),
                        (">", ord.is_gt()),
                        (">=", ord.is_ge()),
                    ];
                    for (op, r) in cmps {
                        let expr = format!("@as({a}, {xs}) {op} @as({b}, {ys})");
                        cases.push(Case {
                            expr,
                            want: Ok((String::from("bool"), format!("{r}"))),
                        });
                    }
                    for (f, r) in [("@min", ord.is_le()), ("@max", ord.is_ge())] {
                        let v = if r { &xs } else { &ys };
                        let expr = format!("{f}(@as({a}, {xs}), @as({b}, {ys}))");
                        cases.push(Case {
                            expr,
                            want: Ok((String::new(), v.clone())),
                        });
                    }
                }
            }
            for x in wide_edges(sa, ba) {
                let xs = x.text();
                let cast = format!("@as({b}, @intCast(@as({a}, {xs})))");
                let want = match wide_fit(x, sb, bb) {
                    Some(v) => Ok((String::from(b), v.text())),
                    None => Err(format!("type `{b}` cannot represent integer value `{xs}`")),
                };
                cases.push(Case { expr: cast, want });
                if bb <= ba {
                    let expr = format!("@as({b}, @truncate(@as({a}, {xs})))");
                    let want = if sa == sb {
                        Ok((String::from(b), wide_bits(x, sb, bb).text()))
                    } else {
                        let sign = if sb { "signed" } else { "unsigned" };
                        Err(format!("expected {sign} integer type, found `{a}`"))
                    };
                    cases.push(Case { expr, want });
                }
                if ba == bb {
                    let expr = format!("@as({b}, @bitCast(@as({a}, {xs})))");
                    cases.push(Case {
                        expr,
                        want: Ok((String::from(b), wide_bits(x, sb, bb).text())),
                    });
                }
            }
        }
    }
    for (t, signed, bits) in WIDE {
        for x in wide_edges(signed, bits) {
            let xs = x.text();
            let (neg, wrap, not) = match x {
                Wide::S(v) => (
                    v.checked_neg()
                        .filter(|&r| wide_fit(Wide::S(r), true, bits).is_some())
                        .map(Wide::S),
                    wide_bits(Wide::S(v.wrapping_neg()), true, bits),
                    Wide::S(!v),
                ),
                Wide::U(v) => (
                    None,
                    wide_bits(Wide::U(v.wrapping_neg()), false, bits),
                    wide_bits(Wide::U(!v), false, bits),
                ),
            };
            let want = if signed {
                neg.map(|v| (String::from(t), v.text()))
                    .ok_or_else(|| format!("overflow of integer type `{t}` with value `"))
            } else {
                Err(format!("negation of type `{t}`"))
            };
            cases.push(Case {
                expr: format!("-@as({t}, {xs})"),
                want,
            });
            cases.push(Case {
                expr: format!("-%@as({t}, {xs})"),
                want: Ok((String::from(t), wrap.text())),
            });
            cases.push(Case {
                expr: format!("~@as({t}, {xs})"),
                want: Ok((String::from(t), not.text())),
            });
        }
    }
    assert_cases(&cases);
}
