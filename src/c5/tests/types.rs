//! Type-checking tests -- assignments and call sites should warn (not
//! error) on type mismatches, and a C-style cast should silence the
//! warning. Variadic functions skip type-check past the fixed prefix.

use super::{compile_fixture, compile_str};

fn warning_at(text: &str, line: usize, message: &str) -> bool {
    let Some(rest) = text.strip_prefix(&format!("<source>:{line}:")) else {
        return false;
    };
    rest.split_once(": warning: ")
        .is_some_and(|(column, body)| {
            column.parse::<usize>().is_ok_and(|c| c > 0) && body.starts_with(message)
        })
}

/// C99 6.4.4.4p11: a wide character constant (`L'x'`) has type `wchar_t`,
/// whose width the target fixes -- 2 bytes on Windows (UTF-16) and 4 on
/// the Unix targets, matching the `<stddef.h>` typedef. A narrow
/// character constant keeps type `int` (6.4.4.4p10) on every target. The
/// SSA interpreter is target-independent, so a program compiled for any
/// target folds its `sizeof` against that target's widths.
#[test]
fn wide_char_constant_has_target_wchar_width() {
    use super::Vm;
    use crate::Compiler;
    use crate::Target;
    let run = |src: &str, t: Target| -> i64 {
        Vm::new(Compiler::with_target(src.to_string(), t).compile().unwrap())
            .run()
            .unwrap()
    };
    let wide = "int main(void){ return (int)sizeof(L'A'); }";
    assert_eq!(
        run(wide, Target::WindowsX64),
        2,
        "sizeof(L'A') is 2 on Windows"
    );
    assert_eq!(run(wide, Target::LinuxX64), 4, "sizeof(L'A') is 4 on Unix");
    let narrow = "int main(void){ return (int)sizeof('A'); }";
    assert_eq!(run(narrow, Target::WindowsX64), 4, "sizeof('A') is 4 (int)");
    // The value is unaffected: `L'A'` is 65 and promotes for arithmetic.
    let val = "int main(void){ return L'A' == 65 ? 7 : 0; }";
    assert_eq!(run(val, Target::WindowsX64), 7, "L'A' keeps its value");
}

/// C11 6.4.4.4p2-p4: `u'c'` has type `char16_t` (`uint_least16_t`) and
/// `U'c'` has type `char32_t` (`uint_least32_t`). Both are unsigned and
/// keep their width on every target, so neither follows `wchar_t` --
/// which would make `u'c'` 4 bytes on the ELF and Mach-O targets and
/// `U'c'` 2 on Windows.
#[test]
fn prefixed_char_constant_takes_its_own_type() {
    use super::Vm;
    use crate::{Compiler, Target};
    let run = |src: &str, t: Target| -> i64 {
        Vm::new(Compiler::with_target(src.to_string(), t).compile().unwrap())
            .run()
            .unwrap()
    };
    // Width, then signedness: an unsigned type leaves `(T)-1` positive.
    let probe = "int main(void){ return (int)(sizeof(u'A') * 1000 + sizeof(U'A') * 100 \
                 + ((__typeof__(u'A'))-1 > 0) * 10 + ((__typeof__(U'A'))-1 > 0)); }";
    for t in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        assert_eq!(
            run(probe, t),
            2411,
            "{t:?}: u'A' is 2-byte, U'A' 4, unsigned"
        );
    }
    // The prefix picks the type, so `L` stays on `wchar_t` and the two
    // do not coincide where `wchar_t` is 2 bytes.
    let wide = "int main(void){ return (int)(sizeof(L'A') * 10 + sizeof(u'A')); }";
    assert_eq!(run(wide, Target::WindowsX64), 22, "Windows wchar_t is 2");
    assert_eq!(run(wide, Target::LinuxX64), 42, "ELF wchar_t is 4");
    // Values are unaffected by the retyping.
    let val = "int main(void){ return u'A' == 65 && U'A' == 65 \
               && u'\\uFFFD' == 65533 && U'\\U0001F600' == 128512 ? 7 : 0; }";
    assert_eq!(run(val, Target::LinuxX64), 7, "code points preserved");
}

/// `-fshort-wchar` gives `wchar_t` an unsigned 16-bit type on every
/// target: `sizeof(wchar_t)` and the element width of `L"..."` /
/// `L'...'` follow it, and a `wchar_t`-width array is then the 2-byte
/// one (C99 6.7.8p15). The Windows targets are already 2-byte, so the
/// flag is a no-op there and `-fno-short-wchar` does not widen them.
#[cfg(feature = "headers")]
#[test]
fn short_wchar_narrows_wchar_t_on_every_target() {
    use super::Vm;
    use crate::{CompileOptions, Compiler, Target};
    let run = |src: &str, t: Target, short: bool| -> i64 {
        let opts = CompileOptions::default().with_short_wchar(short);
        Vm::new(
            Compiler::with_options(src.to_string(), t, opts)
                .compile()
                .unwrap(),
        )
        .run()
        .unwrap()
    };
    // sizeof(wchar_t) through the bundled <stddef.h> typedef, the wide
    // literal's array size (3 elements including the terminator), and
    // the wide character constant's own width.
    let probe = "#include <stddef.h>\n\
                 int main(void){ return (int)(sizeof(wchar_t) * 100 \
                 + sizeof(L\"ab\") * 10 + sizeof(L'A')); }";
    for t in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let wide = if t.is_windows() { 262 } else { 524 };
        assert_eq!(run(probe, t, false), wide, "{t:?} default wchar_t");
        assert_eq!(run(probe, t, true), 262, "{t:?} under -fshort-wchar");
    }
    // The staged elements are the code points at the selected width, not
    // a reinterpretation of 4-byte ones.
    let elems = "#include <stddef.h>\n\
                 int main(void){ const wchar_t *s = L\"ab\"; \
                 return s[0] == 'a' && s[1] == 'b' && s[2] == 0 ? 7 : 0; }";
    assert_eq!(run(elems, Target::LinuxX64, true), 7, "narrowed elements");
    // C99 6.7.8p15: the destination element must be wchar_t-wide, so the
    // flag is what lets a wide literal stage into an unsigned short array
    // (a UTF-16 string buffer under a 2-byte `wchar_t`).
    let u16_array = "unsigned short d[] = L\"ab\";\n\
                     int main(void){ return (int)sizeof(d); }";
    assert_eq!(
        run(u16_array, Target::LinuxX64, true),
        6,
        "u16 array staged"
    );
    let opts = CompileOptions::default();
    let err = Compiler::with_options(u16_array.to_string(), Target::LinuxX64, opts)
        .compile()
        .expect_err("a 4-byte wchar_t must refuse a 2-byte destination element");
    assert!(
        format!("{err:?}").contains("wchar_t-width array element"),
        "diagnostic must name the element width; got: {err:?}"
    );
}

/// Plain `char`'s signedness is the target ABI's (C99 6.2.5p15 leaves it
/// to the implementation): unsigned under AAPCS64, signed under the
/// Linux/x86-64 psABI, Apple's arm64 ABI and MSVC. `-fsigned-char` /
/// `-funsigned-char` override it on any target. Every dependent fact
/// moves together -- the `char` type tag, `<limits.h>`'s CHAR_MIN /
/// CHAR_MAX, the `__CHAR_UNSIGNED__` predefine, a `#if` character
/// constant and the promotion of a byte above 0x7F -- which is what
/// gcc 16.1.1 and clang 22.1.8 report on both Linux targets.
#[cfg(feature = "headers")]
#[test]
fn plain_char_signedness_follows_the_target_abi_and_its_flags() {
    use super::Vm;
    use crate::{CompileOptions, Compiler, Target};
    let run = |t: Target, sel: Option<bool>| -> i64 {
        let opts = CompileOptions::default().with_char_signed(sel);
        Vm::new(
            Compiler::with_options(PROBE.to_string(), t, opts)
                .compile()
                .unwrap(),
        )
        .run()
        .unwrap()
    };
    const PROBE: &str = "#include <limits.h>\n\
         #ifdef __CHAR_UNSIGNED__\n#define PREDEF 1\n#else\n#define PREDEF 0\n#endif\n\
         #if '\\xFF' < 0\n#define IF_NEG 1\n#else\n#define IF_NEG 0\n#endif\n\
         int main(void){ return (int)(((char)-1 < 0) * 100000 \
         + (CHAR_MIN < 0) * 10000 + (CHAR_MAX == 127) * 1000 \
         + PREDEF * 100 + IF_NEG * 10 + ((int)(char)0x80 < 0)); }";
    // Signed leaves `__CHAR_UNSIGNED__` undefined and takes 0x80 to -128;
    // unsigned sets only the predefine and keeps 0x80 positive.
    const SIGNED: i64 = 111_011;
    const UNSIGNED: i64 = 100;
    for (t, dflt) in [
        (Target::LinuxX64, SIGNED),
        (Target::LinuxAarch64, UNSIGNED),
        (Target::MacOSAarch64, SIGNED),
        (Target::WindowsX64, SIGNED),
        (Target::WindowsAarch64, SIGNED),
    ] {
        assert_eq!(run(t, None), dflt, "{t:?} ABI default");
        assert_eq!(run(t, Some(true)), SIGNED, "{t:?} under -fsigned-char");
        assert_eq!(run(t, Some(false)), UNSIGNED, "{t:?} under -funsigned-char");
    }
}

/// `wchar_t`'s signedness comes from the target ABI, not from its width:
/// AAPCS64 makes the 4-byte type unsigned while the Linux/x86-64 psABI
/// and Apple's arm64 ABI make the same width signed, which is what
/// gcc 16.1.1 and clang 22.1.8 report on each. The `<stddef.h>` typedef,
/// the `__WCHAR_MAX__` / `__WCHAR_MIN__` bounds and the type C11
/// 6.4.4.4p2 gives `L'...'` all follow the one definition.
#[cfg(feature = "headers")]
#[test]
fn wchar_t_signedness_follows_the_target_abi() {
    use super::Vm;
    use crate::{CompileOptions, Compiler, Target};
    let run = |src: &str, t: Target| -> i64 {
        Vm::new(
            Compiler::with_options(src.to_string(), t, CompileOptions::default())
                .compile()
                .unwrap(),
        )
        .run()
        .unwrap()
    };
    // Width, whether the typedef is unsigned, and whether both bounds
    // agree with it: an unsigned type has `(wchar_t)-1` as its maximum
    // and zero as its minimum.
    let probe = "#include <stddef.h>\n\
                 int main(void){ return (int)(sizeof(wchar_t) * 1000 \
                 + ((wchar_t)-1 > 0) * 100 \
                 + (__WCHAR_MAX__ == (wchar_t)-1) * 10 \
                 + (__WCHAR_MIN__ == 0)); }";
    for (t, want) in [
        (Target::LinuxX64, 4000),
        (Target::LinuxAarch64, 4111),
        (Target::MacOSAarch64, 4000),
        (Target::WindowsX64, 2111),
        (Target::WindowsAarch64, 2111),
    ] {
        assert_eq!(run(probe, t), want, "{t:?} wchar_t definition");
    }
    // C11 6.4.4.4p2 types `L'...'` as `wchar_t`, so the comparison is
    // unsigned exactly where the type is and the 2-byte type promotes to
    // `int` first (C99 6.3.1.1p2), making the comparison signed there.
    let promo = "int main(void){ return L'a' > -1 ? 1 : 0; }";
    for (t, want) in [
        (Target::LinuxX64, 1),
        (Target::LinuxAarch64, 0),
        (Target::MacOSAarch64, 1),
        (Target::WindowsX64, 1),
        (Target::WindowsAarch64, 1),
    ] {
        assert_eq!(run(promo, t), want, "{t:?} L'a' > -1");
    }
    // The `#if` evaluator takes its signedness from the same definition,
    // but C99 6.10.1p4 gives every unsigned operand `uintmax_t` with no
    // integer promotion first, so an unsigned `wchar_t` compares unsigned
    // at every width -- including the 2-byte one whose expression form
    // promotes to `int` above. gcc 16.1.1 and clang 22.1.8 both report
    // this split on x86_64 and on AArch64.
    let cond = "#if L'a' > -1\nint main(void){ return 1; }\n\
                #else\nint main(void){ return 0; }\n#endif\n";
    for (t, want) in [
        (Target::LinuxX64, 1),
        (Target::LinuxAarch64, 0),
        (Target::MacOSAarch64, 1),
        (Target::WindowsX64, 0),
        (Target::WindowsAarch64, 0),
    ] {
        assert_eq!(run(cond, t), want, "{t:?} #if L'a' > -1");
    }
}

#[cfg(feature = "headers")]
#[test]
fn warn_int_to_pointer_assignment() {
    // `int *p; p = 5;` -- assigning a non-zero integer to a pointer.
    let p = compile_fixture("type_warning_int_to_ptr.c");
    assert!(
        p.warnings
            .iter()
            .any(|w| w.to_string().contains("integer assigned to pointer")),
        "expected int-to-ptr warning, got: {:?}",
        p.warnings
    );
}

/// A row whose level resolves to `ignore` is dropped at the sink, so
/// nothing reaches `Program.warnings` and no caller has to filter.
#[test]
fn an_ignored_row_leaves_no_diagnostic_behind() {
    use crate::{CompileOptions, Compiler, Target};
    let src = super::with_prelude("int *p;\nint main(void) { p = 5; return 0; }\n");
    let mut config = crate::diag::Config::new();
    config.set_level(
        crate::diag::Code::INT_CONVERSION,
        crate::diag::Level::Ignore,
    );
    let p = Compiler::with_options(
        src,
        Target::default_target(),
        CompileOptions::default().with_diag(config),
    )
    .compile()
    .unwrap();
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

/// `-Werror` raises the level but does not unwind: the unit still
/// parses whole, so every diagnostic past the first one is reported and
/// the caller decides at the phase boundary.
#[test]
fn warnings_as_errors_do_not_stop_the_parse() {
    use crate::{CompileOptions, Compiler, Target};
    let mut config = crate::diag::Config::new();
    config.warnings_as_errors(true);
    let src = "const int *c; int *p; int *q;\n\
               int main(void) { p = c; q = c; return 0; }\n";
    let p = Compiler::with_options(
        src.to_string(),
        Target::default_target(),
        CompileOptions::default().with_diag(config),
    )
    .compile()
    .expect("the unit parses whole under -Werror");
    let raised: alloc::vec::Vec<&crate::diag::Diagnostic> = p
        .warnings
        .iter()
        .filter(|d| d.level == crate::diag::Level::Error)
        .collect();
    assert_eq!(raised.len(), 2, "got: {:?}", p.warnings);
    // Both assignments are reported, so the second one was reached.
    assert!(
        raised[0].to_string().contains("error:") && raised[1].loc.as_ref().unwrap().line == 2,
        "got: {raised:?}"
    );
}

/// A diagnostic pragma governs the parser's diagnostics as well as the
/// preprocessor's: the events the preprocessor records are keyed on
/// byte offsets into the text the lexer then reads.
#[test]
fn a_pragma_silences_a_parser_diagnostic() {
    let src = "#pragma GCC diagnostic ignored \"-Wunused-variable\"\n\
               int main(void) { int n = 5; return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

/// The pragma raises as well as it silences. The unit still parses
/// whole; the caller fails it at the phase boundary.
#[test]
fn a_pragma_raises_a_parser_diagnostic_to_an_error() {
    let src = "#pragma GCC diagnostic error \"-Wunused-variable\"\n\
               int main(void) { int n = 5; return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let levels: alloc::vec::Vec<crate::diag::Level> = p.warnings.iter().map(|d| d.level).collect();
    assert_eq!(levels, [crate::diag::Level::Error], "got: {:?}", p.warnings);
}

/// `push` / `pop` scope the level over a region: the declarations
/// outside the pair report, the one inside does not.
#[test]
fn push_and_pop_scope_a_parser_diagnostic() {
    let src = "int a(void) { int x = 1; return 0; }\n\
               #pragma GCC diagnostic push\n\
               #pragma GCC diagnostic ignored \"-Wunused-variable\"\n\
               int b(void) { int y = 1; return 0; }\n\
               #pragma GCC diagnostic pop\n\
               int main(void) { int z = 1; return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let lines: alloc::vec::Vec<u32> = p
        .warnings
        .iter()
        .filter_map(|d| d.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [1, 6], "got: {:?}", p.warnings);
}

/// Precedence at a position: the pragma decides where one covers it,
/// the command line where none does. `-Werror` raises the first
/// declaration; the pragma leaves the second a warning.
#[test]
fn a_pragma_overrides_werror_where_it_covers_the_position() {
    use crate::{CompileOptions, Compiler, Target};
    let mut config = super::diag_config(&["all"]);
    config.warnings_as_errors(true);
    let src = "int a(void) { int x = 1; return 0; }\n\
               #pragma GCC diagnostic warning \"-Wunused-variable\"\n\
               int b(void) { int y = 1; return 0; }\n\
               int main(void) { return a() + b(); }\n";
    let p = Compiler::with_options(
        src.to_string(),
        Target::default_target(),
        CompileOptions::default().with_diag(config),
    )
    .compile()
    .expect("the unit parses whole under -Werror");
    let levels: alloc::vec::Vec<crate::diag::Level> = p.warnings.iter().map(|d| d.level).collect();
    assert_eq!(
        levels,
        [crate::diag::Level::Error, crate::diag::Level::Warning],
        "got: {:?}",
        p.warnings
    );
}

/// Diagnostic pragmas an expansion produces govern the declaration or
/// statement between them on their line: only the conversions outside
/// the macro report.
#[test]
fn pragma_operators_scope_a_parser_diagnostic_within_their_line() {
    let src = "#define QUIET(s) _Pragma(\"GCC diagnostic push\") \
               _Pragma(\"GCC diagnostic ignored \\\"-Wint-conversion\\\"\") s \
               _Pragma(\"GCC diagnostic pop\")\n\
               QUIET(int *d1 = 1;) long *d2 = 2;\n\
               int f(int *q) { return q != 0; }\n\
               int main(void) { int *l; QUIET(l = 3;) l = 4; QUIET(f(5);) return f(6); }\n";
    let p = super::compile_str_bare_with_diags(src, &["int-conversion"]);
    let got: alloc::vec::Vec<(u32, alloc::string::String)> = p
        .warnings
        .iter()
        .map(|d| (d.loc.as_ref().map_or(0, |l| l.line), d.to_string()))
        .collect();
    let want = [
        (2, "declared=long*"),
        (4, "in assignment"),
        (4, "argument 1"),
    ];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for ((line, text), (want_line, needle)) in got.iter().zip(want) {
        assert!(*line == want_line && text.contains(needle), "{got:?}");
    }
}

/// Diagnostic pragmas inside an expression govern the conversion of the
/// value between them, a call argument's or a return value's: a
/// conversion reports at its value's position, not at the token
/// after it. The same conversions outside the macro report.
#[test]
fn pragma_operators_scope_the_conversion_of_a_value_within_an_expression() {
    let src = "#define QUIET(s) _Pragma(\"GCC diagnostic push\") \
               _Pragma(\"GCC diagnostic ignored \\\"-Wint-conversion\\\"\") s \
               _Pragma(\"GCC diagnostic pop\")\n\
               void f(char *p);\n\
               char *g(long v) { f(QUIET(v)); char *p = QUIET(v); p = QUIET(v); return QUIET(v); }\n\
               char *h(long v) { f(v); return v; }\n\
               #define NARROW(s) _Pragma(\"GCC diagnostic push\") \
               _Pragma(\"GCC diagnostic ignored \\\"-Wconstant-conversion\\\"\") s \
               _Pragma(\"GCC diagnostic pop\")\n\
               void k(signed char c);\n\
               void m(void) { k(NARROW(300)); }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["int-conversion", "constant-conversion"]);
    let got: alloc::vec::Vec<(u32, alloc::string::String)> = p
        .warnings
        .iter()
        .map(|d| (d.loc.as_ref().map_or(0, |l| l.line), d.to_string()))
        .collect();
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(
        got.iter().all(|(line, _)| *line == 4)
            && got[0].1.contains("argument 1")
            && got[1].1.contains("return"),
        "{got:?}"
    );
}

/// Diagnostic pragmas around a construct inside a macro govern the reports
/// about it, which resolve at the construct rather than at its line's start
/// or the token after it: a cast, and an unused local, an unused function
/// and an unprototyped declaration reported when their scope ends. clang
/// reports the same four of the eight.
#[test]
fn pragma_operators_scope_the_construct_a_diagnostic_reports() {
    let src = "#define QUIET(w, s) _Pragma(\"GCC diagnostic push\") _Pragma(w) s \
               _Pragma(\"GCC diagnostic pop\")\n\
               #define NO_CFT \"GCC diagnostic ignored \\\"-Wcast-function-type\\\"\"\n\
               #define NO_UV \"GCC diagnostic ignored \\\"-Wunused-variable\\\"\"\n\
               #define NO_UF \"GCC diagnostic ignored \\\"-Wunused-function\\\"\"\n\
               #define NO_SP \"GCC diagnostic ignored \\\"-Wstrict-prototypes\\\"\"\n\
               typedef void (*one)(int);\n\
               long g(long a, long b);\n\
               one quiet_cast(void) { return QUIET(NO_CFT, (one)g); }\n\
               one loud_cast(void) { return (one)g; }\n\
               void quiet_local(void) { QUIET(NO_UV, int u;)\n}\n\
               void loud_local(void) { int v;\n}\n\
               QUIET(NO_UF, static void quiet_fn(void) {})\n\
               static void loud_fn(void) {}\n\
               QUIET(NO_SP, void quiet_old();)\n\
               void loud_old();\n\
               int main(void) { return 0; }\n";
    let rows = [
        "cast-function-type",
        "unused-variable",
        "unused-function",
        "strict-prototypes",
    ];
    let p = super::compile_str_bare_with_diags(src, &rows);
    let mut got: alloc::vec::Vec<u32> = (p.warnings.iter())
        .map(|d| d.loc.as_ref().map_or(0, |l| l.line))
        .collect();
    got.sort_unstable();
    assert_eq!(got, [9, 12, 15, 17], "{:?}", p.warnings);
}

/// The fall-through check walks the AST once the switch is parsed. A
/// statement's report resolves the pragmas at its first token, so pragma
/// lines and a `_Pragma` macro around the statement govern it, and
/// ignoring the option by its own name ignores badc's level 5 row.
#[test]
fn pragmas_around_a_statement_govern_its_fall_through() {
    let src = "#define QUIET(s) _Pragma(\"GCC diagnostic push\") \
               _Pragma(\"GCC diagnostic ignored \\\"-Wimplicit-fallthrough\\\"\") s \
               _Pragma(\"GCC diagnostic pop\")\n\
               int f(int c, int x) {\n\
                   switch (c) {\n\
                   case 1:\n\
                       x++;\n\
                   case 2:\n\
               #pragma GCC diagnostic push\n\
               #pragma GCC diagnostic ignored \"-Wimplicit-fallthrough\"\n\
                       x += 2;\n\
               #pragma GCC diagnostic pop\n\
                   case 3:\n\
                       QUIET(x += 3;)\n\
                   case 4:\n\
                       x += 4;\n\
                   }\n\
                   return x;\n\
               }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["implicit-fallthrough=5"]);
    let lines: alloc::vec::Vec<u32> = (p.warnings.iter())
        .map(|d| d.loc.as_ref().map_or(0, |l| l.line))
        .collect();
    assert_eq!(lines, [5], "{:?}", p.warnings);
}

/// The MSVC spelling reaches the same rows through the catalog's
/// number aliases: 4101 is `unused-variable`, 4505 `unused-function`.
#[test]
fn the_msvc_pragma_reaches_a_parser_diagnostic() {
    let src = "#pragma warning(disable : 4101 4505)\n\
               static int helper(void) { return 1; }\n\
               int main(void) { int n = 5; return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

#[test]
fn warn_return_type_mismatch() {
    // `return <expr>;` whose type doesn't match the function return
    // type warns like an assignment (C99 6.8.6.4p3).
    let p = compile_fixture("type_warning_return.c");
    let has = |needle: &str| p.warnings.iter().any(|w| w.to_string().contains(needle));
    assert!(
        has("pointer assigned to integer in return"),
        "expected ptr-returned-as-int warning, got: {:?}",
        p.warnings
    );
    assert!(
        has("integer assigned to pointer in return"),
        "expected int-returned-as-ptr warning, got: {:?}",
        p.warnings
    );
    // The NULL idiom and a matching return stay silent.
    assert!(
        !has("ret_null") && !has("ret_ok"),
        "unexpected warning on a well-typed return: {:?}",
        p.warnings
    );
}

/// A `#pragma binding` declares nothing (C99 6.5.1p2): a call to a name only
/// a binding names is a call to an undeclared function, refused rather than
/// lowered with an `int` result, and a block-scope prototype gives the call
/// its return type.
#[test]
fn a_binding_alone_declares_no_function() {
    use crate::{Compiler, Target};
    let bound = "#pragma dylib(libc, \"libc.so.6\")\n\
                 #pragma binding(libc::mystery, \"getenv\")\n";
    let undeclared = format!("{bound}int main(void) {{ return mystery(\"PATH\") ? 0 : 1; }}\n");
    let block = format!(
        "{bound}int main(void) {{\n\
             char *mystery(const char *name);\n\
             _Static_assert(sizeof mystery(\"PATH\") == sizeof(char *), \"type\");\n\
             return mystery(\"PATH\") ? 0 : 1;\n\
         }}\n"
    );
    for target in [Target::LinuxX64, Target::WindowsX64, Target::WindowsAarch64] {
        let err = Compiler::with_target(undeclared.clone(), target)
            .compile()
            .expect_err("an undeclared call");
        assert!(
            err.to_string().contains("unknown function `mystery`"),
            "{target:?}: {err}"
        );
        let p = Compiler::with_target(block.clone(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        assert!(p.warnings.is_empty(), "{target:?}: {:?}", p.warnings);
    }
}

#[test]
fn call_with_return_prototype_is_silent() {
    use crate::{Compiler, Target};
    // Declaring the return type clears the implicit-`int` default, so
    // the same call produces no warning.
    let src = "#pragma dylib(libc, \"libc.so.6\")\n\
               #pragma binding(libc::mystery, \"getenv\")\n\
               char *mystery(char *name);\n\
               int main(void) { return mystery(\"PATH\") ? 0 : 1; }\n";
    let p = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap();
    assert!(
        !p.warnings.iter().any(|w| w.to_string().contains("mystery")),
        "expected no warning for a prototyped binding, got: {:?}",
        p.warnings
    );
}

/// A `#pragma binding` is not a declaration (C99 6.7): a unit's typedef of
/// the bound name declares it, as an object or an enumerator of that name
/// does, while a name a prototype has claimed stays a function the typedef
/// clashes with.
#[test]
fn typedef_takes_a_name_only_a_binding_names() {
    use crate::{Compiler, Target};
    let unclaimed = "#pragma dylib(gdi32, \"gdi32.dll\")\n\
        #pragma binding(gdi32::Rectangle, \"Rectangle\")\n\
        typedef struct { int x; } Rectangle;\n\
        int main(void) { Rectangle r = {1}; return r.x - 1; }\n";
    let claimed = unclaimed.replace(
        "typedef",
        "int Rectangle(void *dc, int l, int t, int r, int b);\ntypedef",
    );
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        Compiler::with_target(unclaimed.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let err = Compiler::with_target(claimed.clone(), target)
            .compile()
            .expect_err("a prototyped name is a function");
        assert!(
            err.to_string()
                .contains("clashes with prior non-typedef declaration"),
            "{target:?}: {err}"
        );
    }
}

#[cfg(feature = "headers")]
#[test]
fn shadowing_fnptr_param_does_not_clobber_signature() {
    // A prototype whose fn-ptr parameter reuses a bound library
    // function's name must not replace that function's recorded
    // signature: a later 1-arg `exit(0)` would otherwise be checked
    // against the parameter's own prototype (C99 6.2.1p4).
    let p = compile_str(
        "struct Obj { int x; };\n\
         void takes(void (*exit)(struct Obj *o, int code));\n\
         int main(void) { exit(0); }\n",
    );
    assert!(
        !p.warnings.iter().any(|w| w.to_string().contains("exit")),
        "shadowed `exit` signature leaked, got: {:?}",
        p.warnings
    );
}

#[test]
fn cast_silences_int_to_pointer_warning() {
    // Same shape, but with `p = (int *)5;` -- the cast tells the compiler
    // the conversion is intentional, so no warning.
    let p = compile_fixture("type_warning_silenced_by_cast.c");
    assert!(
        p.warnings.is_empty(),
        "expected no warnings, got: {:?}",
        p.warnings
    );
}

#[test]
fn warn_call_arity_mismatch() {
    // An old-style definition of `add(a, b)` called with 1 argument and with 4.
    let p = compile_fixture("type_warning_arity.c");
    assert!(
        p.warnings
            .iter()
            .any(|w| w.to_string().contains("too few arguments")),
        "expected too-few warning, got: {:?}",
        p.warnings
    );
    assert!(
        p.warnings
            .iter()
            .any(|w| w.to_string().contains("too many arguments")),
        "expected too-many warning, got: {:?}",
        p.warnings
    );
}

/// C99 6.5.2.2p2: a call to a function whose type includes a prototype
/// passes as many arguments as it has parameters, at least as many when it
/// is variadic, whether the callee is named or reached through a pointer.
/// An old-style definition's count binds no constraint (6.9.1p7), so a call
/// past it warns; a declaration without a prototype is not checked.
#[test]
fn a_call_with_a_count_other_than_the_prototypes_is_rejected() {
    use crate::Compiler;
    let decls = "int i1(int x) { return x; }\n\
                 int iv(void) { return 0; }\n\
                 int ivar(int x, ...) { return x; }\n\
                 int kr(a) int a; { return a; }\n\
                 int ke() { return 0; }\n\
                 int iu();\n\
                 int (*get(void))(int) { return i1; }\n\
                 struct s { int (*m)(int); int (*v)(void); int (*u)(); } s = { i1, iv, i1 };\n\
                 int (*arr[2])(int) = { i1, i1 };\n\
                 int (*fp)(int) = i1, (*vp)(int, ...) = ivar;\n";
    let compile = |call: &str| {
        let src = format!("{decls}int main(void) {{ return {call}; }}\nint iu() {{ return 0; }}\n");
        (Compiler::new(src.clone()).compile(), src)
    };
    for (call, text) in [
        (
            "i1(1, 2)",
            "too many arguments to `i1` (expected 1, got at least 2)",
        ),
        ("i1()", "too few arguments to `i1` (expected 1, got 0)"),
        (
            "iv(1)",
            "too many arguments to `iv` (expected 0, got at least 1)",
        ),
        (
            "ivar()",
            "too few arguments to `ivar` (expected at least 1, got 0)",
        ),
        (
            "fp(1, 2)",
            "too many arguments to `fp` (expected 1, got at least 2)",
        ),
        (
            "(*fp)(1, 2)",
            "too many arguments to function call (expected 1, got 2)",
        ),
        (
            "(*vp)()",
            "too few arguments to function call (expected at least 1, got 0)",
        ),
        (
            "s.m()",
            "too few arguments to function call (expected 1, got 0)",
        ),
        (
            "s.v(1)",
            "too many arguments to function call (expected 0, got 1)",
        ),
        (
            "arr[1](1, 2)",
            "too many arguments to function call (expected 1, got 2)",
        ),
        (
            "get()(1, 2)",
            "too many arguments to function call (expected 1, got 2)",
        ),
    ] {
        let (r, src) = compile(call);
        let err = r.expect_err(&src).to_string();
        assert!(err.contains(&format!("{text} [B3023]")), "{src}{err}");
    }
    for (call, text) in [
        (
            "kr(1, 2)",
            Some("too many arguments to `kr` (expected 1, got at least 2) [B3005]"),
        ),
        (
            "kr()",
            Some("too few arguments to `kr` (expected 1, got 0) [B3004]"),
        ),
        (
            "ke(1)",
            Some("too many arguments to `ke` (expected 0, got at least 1) [B3005]"),
        ),
        ("iu(1, 2)", None),
        ("s.u(1, 2)", None),
        ("(*vp)(1, 2.0, 3)", None),
    ] {
        let (r, src) = compile(call);
        let program = r.unwrap_or_else(|e| panic!("{src}{e}"));
        let warnings: alloc::vec::Vec<_> = program.warnings.iter().map(|w| w.to_string()).collect();
        match text {
            Some(t) => assert!(warnings.iter().any(|w| w.contains(t)), "{src}{warnings:?}"),
            None => assert!(
                !warnings.iter().any(|w| w.contains("arguments")),
                "{src}{warnings:?}"
            ),
        }
    }
}

#[test]
fn redeclaration_without_parameters_keeps_the_prototype() {
    // C99 6.2.7p4: the composite type keeps the parameter type list a
    // prior declaration or definition established, so a call past it is
    // still checked (6.5.2.2p2) after a redeclaration through the
    // function's own type, the empty-list spelling, or a function-type
    // typedef with one.
    use crate::Compiler;
    for (decls, call) in [
        (
            "typedef struct { unsigned val; } wrap;\n\
             unsigned take_wrap(wrap w);\n\
             unsigned take_wrap(wrap w) { return w.val; }\n\
             extern typeof(take_wrap) take_wrap;\n",
            "wrap w = {1u}; return (int)take_wrap(w, 1u, 2u);",
        ),
        (
            "unsigned add2(unsigned a, unsigned b) { return a + b; }\nunsigned add2();\n",
            "return (int)add2(1u, 2u, 3u);",
        ),
        (
            "typedef unsigned noproto_fn();\n\
             unsigned add3(unsigned a, unsigned b, unsigned c) { return a + b + c; }\n\
             extern noproto_fn add3;\n",
            "return (int)add3(1u, 2u, 3u, 4u);",
        ),
    ] {
        let src = format!("{decls}int main(void) {{ {call} }}\n");
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        assert!(
            err.contains("too many arguments") && err.contains("[B3023]"),
            "{src}{err}"
        );
    }
}

#[test]
fn unprototyped_declaration_supplies_no_parameters() {
    // C99 6.7.5.3p14: an empty list in a non-defining declarator supplies
    // no parameter information, and a redeclaration through that type
    // does not invent any -- calls stay unchecked.
    let p = compile_str(
        "extern unsigned f();\n\
         extern typeof(f) f;\n\
         unsigned use(void) { return f(1u, 2u, 3u); }\n\
         int main(void) { return 0; }\n",
    );
    assert!(
        !p.warnings
            .iter()
            .any(|w| w.to_string().contains("arguments")),
        "unprototyped call must not be arity-checked, got: {:?}",
        p.warnings
    );
}

#[test]
fn typeof_redeclaration_merges_with_the_recorded_prototype() {
    // C99 6.2.7p4: the composite type of two compatible declarations keeps
    // the parameter type list, so a redeclaration through the function's
    // own type merges with the recorded prototype instead of replacing it.
    // The orderings differ in what the specifier reads: a definition alone,
    // a prototype the definition follows, and a block-scope redeclaration.
    let orderings = [
        "unsigned inner(kuid_t k) { return k.val; }\n\
         extern typeof(inner) inner;\n\
         unsigned use(kuid_t k) { return inner(k, 1, 2); }\n",
        "unsigned inner(kuid_t k);\n\
         extern typeof(inner) inner;\n\
         unsigned inner(kuid_t k) { return k.val; }\n\
         unsigned use(kuid_t k) { return inner(k, 1, 2); }\n",
        "unsigned inner(kuid_t k) { return k.val; }\n\
         unsigned use(kuid_t k) { extern typeof(inner) inner; return inner(k, 1, 2); }\n",
    ];
    for body in orderings {
        let src = alloc::format!(
            "typedef struct {{ int val; }} kuid_t;\n{body}int main(void) {{ return 0; }}\n"
        );
        let err = crate::Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        assert!(
            err.contains("too many arguments to `inner`"),
            "expected the prototype's count past the redeclaration: {src}{err}"
        );
    }
}

/// C99 6.7.5.2p4, p6: `T (*p)[]` points to an array of unspecified bound,
/// compatible with a pointer to an array of `T` of any bound, and `*p`
/// still designates that array.
#[test]
fn pointer_to_array_of_unspecified_bound_keeps_the_bound_open() {
    let src = "int a[3] = {1, 2, 3};\n\
               int (*gp)[] = &a;\n\
               static int third(int (*p)[]) { return (*p)[2]; }\n\
               int main(void) {\n\
                   int b[2][4] = {{1, 2, 3, 4}, {5, 6, 7, 8}};\n\
                   int (*p)[] = &a;\n\
                   int (*q)[4] = b;\n\
                   if ((*p)[1] != 2 || (*gp)[2] != 3 || third(&a) != 3) return 1;\n\
                   if (q[1][3] != 8) return 2;\n\
                   if (!__builtin_types_compatible_p(__typeof__(p), int (*)[5])) return 3;\n\
                   if (__builtin_types_compatible_p(__typeof__(q), int (*)[5])) return 4;\n\
                   return 0;\n\
               }\n";
    assert_eq!(super::run_str(src), 0);
}

/// C99 6.2.4 + 6.2.2: block-scope locals, function parameters,
/// and `static` file-scope functions that are never referenced
/// are dead. The compiler emits a `<file>:<line>: warning:
/// unused ...` line for each, in the same shape as the
/// type-mismatch warnings above.
#[test]
fn warn_unused_variable_parameter_function() {
    // The unused-* rows sit under -Wall / -Wextra.
    let p = super::compile_fixture_with_diags("warn_unused_symbols.c", &["all", "extra"]);
    let names_warned: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter_map(|w| {
            let backtick = w.text.find('`')?;
            let end = w.text[backtick + 1..].find('`')?;
            Some(&w.text[backtick + 1..backtick + 1 + end])
        })
        .collect();
    let expect = [
        "dead_static",
        "unused_arg",
        "unused_local",
        "main_unused",
        "main_unused_init",
        "inner_unused",
        "dead_assigned",
        "touched_then_overwritten",
        "_underscored_local",
        "_underscored",
    ];
    for name in expect {
        assert!(
            names_warned.contains(&name),
            "expected warning for `{name}`, got: {:?}",
            p.warnings
        );
    }
    let suppress = [
        "live_static",
        "x",
        "used_local",
        "used",
        "main",
        "inner_used",
    ];
    for name in suppress {
        assert!(
            !names_warned.contains(&name),
            "did not expect warning for `{name}`, got: {:?}",
            p.warnings
        );
    }
    let set_but_unused: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.contains("set but never used"))
        .map(|w| w.text.as_str())
        .collect();
    assert!(
        set_but_unused.iter().any(|w| w.contains("`dead_assigned`")),
        "expected `set but never used` for dead_assigned, got: {:?}",
        p.warnings
    );
    assert!(
        set_but_unused
            .iter()
            .any(|w| w.contains("`touched_then_overwritten`")),
        "expected `set but never used` for touched_then_overwritten, got: {:?}",
        p.warnings
    );
}

/// GNU `unused` silences the unused rows of its declaration whether it
/// leads it, sits among its specifiers or trails a declarator -- the last
/// for that declarator alone -- and for a function on any of its
/// declarations; a parameter's own stays with the parameter.
#[test]
fn the_unused_attribute_silences_its_declarator_wherever_written() {
    let src = "#define U __attribute__((unused))\n\
               struct s { int x; };\n\
               int f(struct s *in) {\n\
                 struct s U *p = in; int U q = 1; U int r = 2; int t U = 3, u = 4;\n\
                 int lone = 5;\n\
                 return 0;\n\
               }\n\
               static int U f1(int x) { int w = x; return x; }\n\
               static U int f2(int x) { return x; }\n\
               U static int f3(int x) { return x; }\n\
               static int f4(int x) U;\n\
               static int f4(int x) { return x; }\n\
               static int g1(int x U) { return 0; }\n\
               static int g2(void) { return 0; }\n\
               int main(void) { return f(0); }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let mut warned: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter_map(|w| {
            let backtick = w.text.find('`')?;
            let end = w.text[backtick + 1..].find('`')?;
            Some(&w.text[backtick + 1..backtick + 1 + end])
        })
        .collect();
    warned.sort_unstable();
    assert_eq!(warned, ["g1", "g2", "lone", "u", "w"], "{:?}", p.warnings);
}

/// An assignment whose value is used reads its left operand, as
/// -Wunused-but-set-variable counts it: a loop or `if` condition testing it
/// (`(entry = next(&id)) != 0`) and a chained assignment do; an expression
/// statement, a comma's operands in one and a `for` clause discard it. The
/// verdicts are gcc 16's.
#[test]
fn an_assignment_whose_value_is_used_reads_its_left_operand() {
    let src = "void *next(int *id);\n\
               int cond(void) { int id, n = 0; void *entry;\n\
                 for (id = 0; (entry = next(&id)) != 0; id += 1) n++; return n; }\n\
               int iff(void) { void *p; int id = 0; if ((p = next(&id))) return 1; return 0; }\n\
               int chain(int a) { int x, y; x = y = a; return x; }\n\
               int stmt(int a) { int z; z = a; return a; }\n\
               int comma(int a) { int u, v; u = a, v = a; return a; }\n\
               int clause(int a) { int w; for (w = a; a > 0; w = a - 1) a--; return a; }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let mut set: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.contains("set but never used"))
        .filter_map(|w| {
            let backtick = w.text.find('`')?;
            let end = w.text[backtick + 1..].find('`')?;
            Some(&w.text[backtick + 1..backtick + 1 + end])
        })
        .collect();
    set.sort_unstable();
    assert_eq!(set, ["u", "v", "w", "z"], "{:?}", p.warnings);
}

#[test]
fn pointer_integer_cast_warnings_follow_the_target_width_and_constant_addresses() {
    use crate::badc_codegen::diag::Code;
    use crate::{CompileOptions, Compiler, Target};
    let src = "int f(int *p) { return (int)p; }\n\
               int *g(int i) { return (int *)i; }\n\
               void *k(void) { return (void *)(1 + 2); }\n\
               int *nil(void) { return (int *)0; }\n\
               _Bool test(void *p) { return (_Bool)p; }\n\
               void *roundtrip(void *p) { return (void *)(__UINTPTR_TYPE__)p; }\n\
               int main(void) { return 0; }";
    for target in Target::ALL {
        let program = Compiler::with_options(src.into(), target, CompileOptions::default())
            .compile()
            .expect("compile explicit casts");
        let codes: alloc::vec::Vec<_> = program.warnings.iter().map(|w| w.code).collect();
        if target.ptr_width_bytes() == 4 {
            assert!(codes.is_empty(), "{target:?}: {codes:?}");
        } else {
            assert_eq!(
                codes,
                [Code::POINTER_TO_INT_CAST, Code::INT_TO_POINTER_CAST],
                "{target:?}"
            );
        }
    }
}

#[test]
fn discarded_updates_distinguish_set_parameters_from_unused_parameters() {
    use crate::badc_codegen::diag::Code;
    let src = "void f(int a, int b, int c, int d) { a = 0; b++; --c; }\n\
               int loop(int n) { int t = 0; for (int i = 0; i < n; i++) t += i; return n; }\n\
               int read(int x, int y, int z) { int n = x++; y += y; return n + (++z) + (x += 1); }\n\
               int main(void) { return 0; }";
    let diagnostics = |flags: &[&str]| {
        super::compile_str_bare_with_diags(src, flags)
            .warnings
            .into_iter()
            .filter(|d| {
                matches!(
                    d.code,
                    Code::UNUSED_PARAMETER
                        | Code::UNUSED_BUT_SET_PARAMETER
                        | Code::UNUSED_BUT_SET_VARIABLE
                )
            })
            .map(|d| (d.code, d.text.split('`').nth(1).unwrap().to_string()))
            .collect::<alloc::vec::Vec<_>>()
    };
    let set = Code::UNUSED_BUT_SET_PARAMETER;
    let params = [(set, "a".into()), (set, "b".into()), (set, "c".into())];
    assert_eq!(diagnostics(&["unused-but-set-parameter"]), params);
    assert_eq!(
        diagnostics(&["unused-parameter"]),
        [(Code::UNUSED_PARAMETER, "d".into())]
    );
    assert_eq!(
        diagnostics(&["unused-but-set-variable"]),
        [(Code::UNUSED_BUT_SET_VARIABLE, "t".into())]
    );
    assert_eq!(diagnostics(&["all", "extra"]).len(), 5);
}

/// A binding starts with no uses and the outer one keeps its own: `n` is
/// unused in `second` and ends no lifetime there, the outer `k` stays unread.
#[test]
fn a_binding_starts_with_no_uses() {
    use crate::badc_codegen::ir::Inst;
    let src = "void g(int *p);\n\
               int first(void) { int n = 1; g(&n); return n; }\n\
               void second(void) { { int n = 2; } }\n\
               int third(void) {\n\
                   int k = 1;\n\
                   { int k = 2; return k; }\n\
               }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let unused: alloc::vec::Vec<(u32, &str)> = p
        .warnings
        .iter()
        .filter(|w| w.text.starts_with("unused variable"))
        .map(|w| (w.loc.as_ref().map_or(0, |l| l.line), w.text.as_str()))
        .collect();
    assert_eq!(
        unused,
        [(3, "unused variable `n`"), (5, "unused variable `k`")],
        "{:?}",
        p.warnings
    );
    let mut k_lines: alloc::vec::Vec<u32> = p
        .variables
        .iter()
        .filter(|v| v.name == "k")
        .map(|v| v.decl_line)
        .collect();
    k_lines.sort_unstable();
    assert_eq!(k_lines, [5, 6]);
    let funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&p, crate::Target::host(), false, true)
            .expect("ssa");
    let second = funcs.iter().find(|f| f.name == "second").expect("second");
    assert!(
        !second
            .insts
            .iter()
            .any(|i| matches!(i, Inst::LifetimeEnd(_))),
        "no address of `n` is taken in `second`: {:?}",
        second.insts
    );
}

/// A name referenced only where nothing is evaluated is used and read (C99
/// 6.5.3.4p2, 6.6p3); a name mentioned nowhere stays unused.
#[test]
fn a_name_in_an_unevaluated_operand_is_used() {
    let src = "struct s { long a; char ctx[]; };\n\
               static int setup(void) { return 0; }\n\
               struct board { int (*setup)(void); };\n\
               const struct board brd = { .setup = 0 ? setup : (void *)0 };\n\
               unsigned align_of_ctx(void) { struct s *t; return __alignof__(t->ctx); }\n\
               unsigned long size_of(void) { struct s f; return sizeof(f); }\n\
               unsigned long set_a(void) { int x; x = 1; return sizeof(x); }\n\
               unsigned long set_b(void) { int x; x = 1; return __alignof__(x); }\n\
               static int pick(int v) { return v; }\n\
               int choose(int v) { int m = 3; switch (v) { case 0 ? pick(m) : 1: return 1; }\n\
                   return 0; }\n\
               typedef struct { int acquired; } tl_t;\n\
               typedef struct { int held; } lk_t;\n\
               void take(lk_t *lock) { tl_t *tl; tl = (tl_t *)(void *)lock;\n\
                   _Generic((lock), tl_t *: ({ tl->acquired = 1; }), lk_t *: (void)0); }\n\
               static int lonely(void) { return 1; }\n\
               int nowhere(void) { int n; int m; m = 2; return 0; }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all", "extra"]);
    let mut unused: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.contains("unused") || w.text.contains("never used"))
        .map(|w| w.text.as_str())
        .collect();
    unused.sort_unstable();
    assert_eq!(
        unused,
        [
            "unused function `lonely`",
            "unused variable `n`",
            "variable `m` set but never used"
        ],
        "{:?}",
        p.warnings
    );
}

/// A scope's unused variables are reported in declaration order, whatever
/// order their names first appeared in the unit.
#[test]
fn unused_variables_are_reported_in_declaration_order() {
    let src = "int cba(void) { int c = 0, b = 1, a = 2; return a + b + c; }\n\
               int xyz(void) { int x = 0, y = 1, z = 2; return x + y + z; }\n\
               void f(void) { int a; int b; int c; { int z; int y; int x; } }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let unused: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.starts_with("unused variable"))
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(
        unused,
        [
            "unused variable `z`",
            "unused variable `y`",
            "unused variable `x`",
            "unused variable `a`",
            "unused variable `b`",
            "unused variable `c`"
        ],
        "{:?}",
        p.warnings
    );
}

/// A leading `_` exempts no name from the unused or dead-store diagnostics.
#[test]
fn a_leading_underscore_exempts_no_unused_name() {
    let src = "static void _f(void) {}\n\
               void g(void) { int _x; int __y; { int _inner; } }\n\
               static void __attribute__((unused)) _kept(void) {}\n\
               void h(void) { int _a __attribute__((unused)); }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let mut unused: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.starts_with("unused"))
        .map(|w| w.text.as_str())
        .collect();
    unused.sort_unstable();
    assert_eq!(
        unused,
        [
            "unused function `_f`",
            "unused variable `__y`",
            "unused variable `_inner`",
            "unused variable `_x`"
        ],
        "{:?}",
        p.warnings
    );
    let src = "int main(void) { int _u = 1; _u = 2; return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["dead-store"]);
    let dead = (p.warnings.iter())
        .filter(|w| w.text == "dead store: value assigned to `_u` is never read")
        .count();
    assert_eq!(dead, 2, "{:?}", p.warnings);
}

/// A local named like a static function keeps its uses apart from the
/// function's; a call through a block-scope declaration uses the function.
#[test]
fn a_local_named_like_a_static_function_keeps_its_uses_apart() {
    let src = "static int helper(void) { return 1; }\n\
               int a(void) { return helper(); }\n\
               int b(void) { int helper = 0; return 0; }\n\
               static int lonely(void) { return 2; }\n\
               int c(void) { int lonely = 3; return lonely; }\n\
               static int hidden(void) { return 4; }\n\
               int d(void) { { int hidden(void); return hidden(); } }\n\
               int main(void) { return 0; }\n";
    let p = super::compile_str_bare_with_diags(src, &["all"]);
    let unused: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.starts_with("unused"))
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(
        unused,
        ["unused variable `helper`", "unused function `lonely`"],
        "{:?}",
        p.warnings
    );
}

/// Per-store dead-store analysis: when `-Wdead-store` is on, each
/// store whose value never reaches a read fires a `dead store:
/// value assigned to X is never read` diagnostic at the store's
/// source line. Off by default; the per-symbol `set but never
/// used` warning still fires unconditionally.
#[test]
fn warn_dead_store_per_store_when_enabled() {
    use crate::CompileOptions;
    use crate::Compiler;
    use crate::Target;
    let src = super::with_prelude(&super::load_fixture("warn_dead_store.c"));
    let opts = CompileOptions::default().with_diag(super::diag_config(&["dead-store"]));
    let p = Compiler::with_options(src, Target::host(), opts)
        .compile()
        .unwrap();
    let dead: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.contains("dead store:"))
        .map(|w| w.text.as_str())
        .collect();
    // `int a = 1; a = 2; return 1;` -> both stores dead.
    let a_warns: alloc::vec::Vec<&&str> = dead.iter().filter(|w| w.contains("`a`")).collect();
    assert_eq!(
        a_warns.len(),
        2,
        "expected two dead-store warnings on `a` (initializer + a = 2;), got: {:?}",
        dead
    );
    let e_warns = dead.iter().filter(|w| w.contains("`e`")).count();
    assert_eq!(
        e_warns, 2,
        "expected two dead-store warnings on `e`, got: {dead:?}"
    );
    // No false positives: branch-straddling, self-referencing RHS,
    // address-escape and shadowed-binding cases must not fire.
    for w in &dead {
        assert!(
            !["`b`", "`c`", "`d`", "`f`"].iter().any(|n| w.contains(n)),
            "unexpected dead-store warning: {w}"
        );
    }
}

#[test]
fn warn_dead_store_off_by_default() {
    let p = compile_fixture("warn_dead_store.c");
    let dead: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.contains("dead store:"))
        .map(|w| w.text.as_str())
        .collect();
    assert!(
        dead.is_empty(),
        "dead-store warnings should not fire without -Wdead-store: {:?}",
        dead
    );
}

/// The bookkeeping behind the row is gated on the row reporting, so
/// the gate reads the pragmas as well as the command line: a pragma
/// turns the analysis on where no option did.
#[test]
fn a_pragma_enables_the_dead_store_analysis() {
    let src = "#pragma GCC diagnostic warning \"-Wdead-store\"\n\
               int main(void) { int n = 1; n = 2; return n; }\n";
    let p = super::compile_str_bare_with_diags(src, &[]);
    let dead: alloc::vec::Vec<&str> = p
        .warnings
        .iter()
        .filter(|w| w.text.contains("dead store:"))
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(dead.len(), 1, "got: {:?}", p.warnings);
}

/// `typedef HANDLE *PHANDLE;` with no prior `HANDLE` typedef
/// must error at the declaration site, not silently default
/// to `int *`.
#[test]
fn unknown_type_name_is_a_compile_error() {
    use crate::Compiler;
    let result = Compiler::new("typedef HANDLE *PHANDLE; int main(void) { return 0; }".to_string())
        .compile();
    let err = result.expect_err("expected an error for unknown `HANDLE`");
    let msg = format!("{err:?}");
    assert!(
        msg.contains("unknown type name `HANDLE`"),
        "expected `unknown type name`, got: {msg}"
    );
}

/// `HANDLE x;` at file scope must error rather than declare
/// `x` as `int`.
#[test]
fn unknown_base_type_in_global_decl_is_an_error() {
    use crate::Compiler;
    let result = Compiler::new("HANDLE x;".to_string()).compile();
    let err = result.expect_err("expected an error for unknown `HANDLE`");
    let msg = format!("{err:?}");
    assert!(
        msg.contains("unknown type name `HANDLE`"),
        "expected `unknown type name`, got: {msg}"
    );
}

#[cfg(feature = "headers")]
#[test]
fn cast_to_struct_pointer_compiles_and_runs() {
    // `(struct Node *)malloc(...)` -- the cast operator must accept a
    // struct type expression, not only `int`/`char [*]`.
    assert_eq!(super::run_fixture("cast_to_struct_pointer.c"), 42);
    let p = compile_fixture("cast_to_struct_pointer.c");
    assert!(
        p.warnings.is_empty(),
        "cast should silence the malloc-returns-char* warning, got: {:?}",
        p.warnings
    );
}

/// Compile `src` with the standard prelude and return the diagnostic
/// text, asserting the compile failed. C99 5.1.1.3 requires a
/// constraint violation to be diagnosed; badc rejects outright rather
/// than recording on `Program::warnings`.
fn constraint_error(src: &str) -> String {
    use crate::Compiler;
    let err = Compiler::new(super::with_prelude(src))
        .compile()
        .expect_err("expected a constraint violation to be rejected");
    let msg = err.to_string();
    assert!(
        msg.contains("error:"),
        "diagnostic must be an error, got: {msg}"
    );
    msg
}

#[test]
fn return_with_value_in_void_function_is_an_error() {
    // C99 6.8.6.4p1: a return statement with an expression shall not
    // appear in a function whose return type is void.
    let msg = constraint_error("void f(void) { return 1; }\nint main(void){return 0;}");
    assert!(
        msg.contains("`return` with a value of type `int` in a function returning `void`"),
        "got: {msg}"
    );
    // The operand's type is named so the reader sees what was returned.
    let msg =
        constraint_error("static int *g;\nvoid f(void) { return g; }\nint main(void){return 0;}");
    assert!(msg.contains("in a function returning `void`"), "got: {msg}");
}

#[test]
fn return_of_a_void_expression_stays_accepted() {
    // The void-typed operand is the established exception: `return f();`
    // and `return (void)x;` in a void function are accepted outside
    // -pedantic-errors, and real code relies on it.
    let p = compile_str(
        "void g(void) {}\n\
         void f(void) { return g(); }\n\
         void h(int x) { return (void)x; }\n\
         int main(void) { f(); h(1); return 0; }",
    );
    assert!(
        !p.warnings
            .iter()
            .any(|w| w.to_string().contains("`return` with a value")),
        "a void-typed return operand must stay silent, got: {:?}",
        p.warnings
    );
    // A bare `return;` is unaffected.
    compile_str("void f(void) { return; }\nint main(void){return 0;}");
}

#[cfg(feature = "headers")]
#[test]
fn void_returning_callees_are_typed_void() {
    // The 6.8.6.4p1 check keys off the operand's type, so anything the
    // standard declares `void` must carry the void tag: otherwise
    // `return free(p);` -- the exception above -- would be rejected. Covers
    // the intrinsics and the bundled declarations.
    let p = compile_str(
        "void a(void *p) { return free(p); }\n\
         void b(void) { return abort(); }\n\
         void c(void) { return exit(0); }\n\
         void d(int n) { return srand(n); }\n\
         void e(char *b) { return qsort(b, 0, 0, 0); }\n\
         void f(void) { return perror(\"x\"); }\n\
         void g(void) { return __builtin_unreachable(); }\n\
         void h(void) { return __builtin_trap(); }\n\
         int main(void) { return 0; }",
    );
    assert!(
        !p.warnings.iter().any(|w| w.to_string().contains("error:")),
        "got: {:?}",
        p.warnings
    );
    // Indirect calls, statement expressions and the comma operator keep
    // the void tag through to the return.
    compile_str(
        "typedef void (*vfn)(void);\nvoid g(void);\n\
         void a(vfn p) { return p(); }\n\
         void b(void) { return ({ g(); }); }\n\
         void c(void) { return (g(), g()); }\n\
         void d(int x) { return x ? g() : g(); }\n\
         int main(void) { return 0; }",
    );
}

#[test]
fn struct_object_type_mismatch_is_an_error_in_every_assignment_context() {
    // C99 6.5.16.1p1 lists no conversion involving a structure or union
    // object, so a mismatch is a constraint violation wherever the
    // as-if-by-assignment rule applies: argument passing (6.5.2.2p2),
    // simple assignment, initialization (6.7.8p11) and return
    // (6.8.6.4p3).
    const DECLS: &str = "struct S { int a; };\nstruct T { int b; };\n";
    const MAIN: &str = "\nint main(void){return 0;}";

    // 6.5.2.2p2 -- a pointer where the parameter has struct type.
    let msg = constraint_error(&format!(
        "{DECLS}void f(struct S s);\nvoid c(void) {{ struct S s; f(&s); }}{MAIN}"
    ));
    assert!(
        msg.contains("incompatible struct types in argument 1 of `f`")
            && msg.contains("param=struct S")
            && msg.contains("arg=struct S*"),
        "got: {msg}"
    );

    // 6.5.2.2p2 -- an unrelated struct, and a struct for a scalar param.
    for (src, needle) in [
        (
            format!("{DECLS}void f(struct S s);\nvoid c(void) {{ struct T t; f(t); }}{MAIN}"),
            "arg=struct T",
        ),
        (
            format!("{DECLS}void f(int x);\nvoid c(void) {{ struct S s; f(s); }}{MAIN}"),
            "param=int",
        ),
    ] {
        let msg = constraint_error(&src);
        assert!(
            msg.contains("incompatible struct types in argument 1") && msg.contains(needle),
            "got: {msg}"
        );
    }

    // 6.5.16.1p1 -- simple assignment.
    let msg = constraint_error(&format!(
        "{DECLS}void c(void) {{ struct S s; int i; i = s; }}{MAIN}"
    ));
    assert!(
        msg.contains("incompatible struct types in assignment")
            && msg.contains("lhs=int")
            && msg.contains("rhs=struct S"),
        "got: {msg}"
    );

    // 6.7.8p11 -- initialization, in both directions.
    let msg = constraint_error(&format!(
        "{DECLS}void c(void) {{ int i = 0; struct S s = i; (void)s; }}{MAIN}"
    ));
    assert!(
        msg.contains("incompatible struct types in initializer")
            && msg.contains("declared=struct S")
            && msg.contains("init=int"),
        "got: {msg}"
    );
    let msg = constraint_error(&format!(
        "{DECLS}void c(void) {{ struct S s; int i = s; (void)i; }}{MAIN}"
    ));
    assert!(
        msg.contains("declared=int") && msg.contains("init=struct S"),
        "got: {msg}"
    );

    // 6.8.6.4p3 -- return, converted as if by assignment.
    let msg = constraint_error(&format!(
        "{DECLS}struct S f(struct T t) {{ return t; }}{MAIN}"
    ));
    assert!(
        msg.contains("incompatible struct types in return")
            && msg.contains("declared=struct S")
            && msg.contains("returned=struct T"),
        "got: {msg}"
    );
}

#[test]
fn well_typed_aggregates_are_untouched_by_the_constraint_check() {
    // Only mismatches with no conversion are rejected. Matching
    // aggregates, by-value round trips through calls, unions, vectors
    // and decayed arrays must keep compiling silently.
    let p = compile_str(
        "struct S { int a; };\nunion U { int i; float f; };\n\
         struct S id(struct S s) { return s; }\n\
         union U idu(union U u) { return u; }\n\
         void arr(int *p) { (void)p; }\n\
         int main(void) { struct S a; struct S b = id(a); union U u; u = idu(u); \
         int v[4]; int m[2][3]; arr(v); arr(m[0]); (void)b; return 0; }",
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

#[test]
fn transparent_union_parameter_accepts_member_typed_arguments() {
    // GNU C `transparent_union` (verified against gcc 16): a union
    // parameter honoring the attribute takes an argument compatible
    // with any member -- a null pointer constant and the union itself
    // included -- with no diagnostic.
    let p = compile_str(
        "struct page;\nstruct folio;\n\
         typedef union { struct page **pages; struct folio **folios; } \
         arg_t __attribute__((__transparent_union__));\n\
         void release(arg_t a, int nr);\n\
         void f(struct page **p, struct folio **q, void *v) { release(p, 1); \
         release(q, 1); release(0, 1); release(v, 1); arg_t a; a.pages = p; release(a, 1); }\n\
         int main(void) { return 0; }",
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

#[test]
fn transparent_union_attribute_binds_in_every_position() {
    // The attribute binds in each position: trailing the typedef declarator,
    // between the keyword and the body, trailing a tagged body, and
    // before the tag of a definition.
    let p = compile_str(
        "struct page;\n\
         typedef union { struct page **p; } A __attribute__((transparent_union));\n\
         typedef union __attribute__((transparent_union)) { struct page **p; } B;\n\
         union C { struct page **p; } __attribute__((transparent_union));\n\
         union __attribute__((__transparent_union__)) D { struct page **p; };\n\
         void fa(A a);\nvoid fb(B b);\nvoid fc(union C c);\nvoid fd(union D d);\n\
         void use_(struct page **p) { fa(p); fb(p); fc(p); fd(p); }\n\
         int main(void) { return 0; }",
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

#[test]
fn transparent_union_parameter_still_warns_on_incompatible_arguments() {
    // Acceptance covers member-compatible arguments only, and only
    // through a union type honoring the attribute.
    let p = compile_str(
        "struct page;\n\
         typedef union { struct page **pages; } t_arg \
         __attribute__((transparent_union));\n\
         typedef union { struct page **pages; } plain_arg;\n\
         struct other { int x; };\n\
         void t(t_arg a);\nvoid pl(plain_arg a);\n\
         void f(int i, struct other o, struct page **p) { t(i); t(o); pl(p); }\n\
         int main(void) { return 0; }",
    );
    let has = |needle: &str| p.warnings.iter().any(|w| w.to_string().contains(needle));
    assert!(
        has("incompatible struct types in argument 1 of `t`")
            && has("incompatible struct types in argument 1 of `pl`")
            && p.warnings.len() == 3,
        "got: {:?}",
        p.warnings
    );
}

#[test]
fn transparent_union_attribute_is_ignored_without_a_covering_first_member() {
    // The attribute takes effect only when the union's machine mode is
    // the first member's ({int, long long} and a floating-first union get
    // "attribute ignored"); an ignored union then warns like any other.
    // `long long` is 64 bits on every target, so the three unions keep the
    // same mode relation whatever the host's `long` width is.
    let p = compile_str(
        "typedef union { int i; long long l; } m_arg __attribute__((transparent_union));\n\
         typedef union { double d; long long l; } f_arg __attribute__((transparent_union));\n\
         typedef union { long long l; double d; } ok_arg __attribute__((transparent_union));\n\
         void t(m_arg a);\nvoid u(ok_arg a);\n\
         void f(long long l) { t(l); u(l); }\n\
         int main(void) { return 0; }",
    );
    let ignored = p
        .warnings
        .iter()
        .filter(|w| {
            w.to_string()
                .contains("`transparent_union` attribute ignored")
        })
        .count();
    assert!(
        ignored == 2
            && p.warnings
                .iter()
                .any(|w| w.to_string().contains("in argument 1 of `t`"))
            && !p
                .warnings
                .iter()
                .any(|w| w.to_string().contains("in argument 1 of `u`")),
        "got: {:?}",
        p.warnings
    );
}

#[test]
fn transparent_union_honor_rule_follows_the_target_long_width() {
    use crate::Target;
    // The mode comparison reads the target's widths, so a union holding a
    // `long` changes verdict with the data model: {int, long} is 4/8 on
    // LP64 (ignored) and 4/4 on LLP64 (honored), while {long, double} is
    // 8/8 on LP64 (honored) and 4/8 on LLP64 (ignored). Either way two of
    // the three are ignored; which call keeps its argument warning is what
    // moves.
    let src = "typedef union { int i; long l; } m_arg __attribute__((transparent_union));\n\
               typedef union { double d; long l; } f_arg __attribute__((transparent_union));\n\
               typedef union { long l; double d; } ok_arg __attribute__((transparent_union));\n\
               void t(m_arg a);\nvoid u(ok_arg a);\n\
               void f(long l) { t(l); u(l); }\n\
               int main(void) { return 0; }";
    for (target, warns, honored) in [
        (
            Target::LinuxX64,
            "in argument 1 of `t`",
            "in argument 1 of `u`",
        ),
        (
            Target::WindowsX64,
            "in argument 1 of `u`",
            "in argument 1 of `t`",
        ),
    ] {
        let p = super::compile_str_bare_for(src, target);
        let ignored = p
            .warnings
            .iter()
            .filter(|w| {
                w.to_string()
                    .contains("`transparent_union` attribute ignored")
            })
            .count();
        assert!(
            ignored == 2
                && p.warnings.iter().any(|w| w.to_string().contains(warns))
                && !p.warnings.iter().any(|w| w.to_string().contains(honored)),
            "{target:?}: got: {:?}",
            p.warnings
        );
    }
}

#[test]
fn transparent_union_acceptance_is_argument_only() {
    // The extension covers call arguments only: a member-typed
    // initializer, assignment or return of a transparent union stays
    // rejected.
    let msg = constraint_error(
        "struct page;\n\
         typedef union { struct page **p; } T __attribute__((transparent_union));\n\
         T g(struct page **p) { T t = p; t = p; return t; }\n\
         int main(void) { return 0; }",
    );
    assert!(
        msg.contains("cannot assign non-struct value to a struct"),
        "got: {msg}"
    );
}

#[test]
fn bool_target_accepts_a_pointer_in_every_assignment_context() {
    // C99 6.5.16.1p1 lists "the left operand has type _Bool and the right
    // is a pointer" among the simple-assignment cases, and 6.3.1.2 makes
    // the conversion yield 0 or 1. The rule reaches every context the
    // as-if-by-assignment wording covers.
    let p = compile_str(
        "struct R { struct R *parent; };\n\
         _Bool assigned(struct R *r) { return r->parent; }\n\
         _Bool ints(unsigned int *p) { return p; }\n\
         void take(_Bool b);\n\
         void ctx(struct R *r) { _Bool a; a = r; _Bool i = r; take(r); (void)a; (void)i; }\n\
         int main(void) { return 0; }",
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);

    // The reverse direction is still a mismatch: only `_Bool` on the left
    // is exempt, and `_Bool *` is a pointer, not the exempt scalar.
    let p = super::compile_str_int_conversion_warnings(
        "void f(_Bool b) { int *q; q = b; (void)q; }\n\
         int main(void) { return 0; }",
    );
    assert!(
        p.warnings.iter().any(|w| w
            .to_string()
            .contains("integer assigned to pointer in assignment")),
        "got: {:?}",
        p.warnings
    );
    let msg = crate::Compiler::new(super::with_prelude(
        "void f(_Bool *bp) { struct S { int a; } *s; s = bp; (void)s; }\n\
         int main(void) { return 0; }",
    ))
    .compile()
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(
        msg.contains("incompatible pointer types in assignment"),
        "got: {msg}"
    );
}

#[test]
fn pointer_converted_to_bool_yields_zero_or_one() {
    use super::Vm;
    use crate::Compiler;
    // The exemption above must not hide a conversion that keeps the
    // pointer's bits: 6.3.1.2 compares against 0.
    let src = "struct R { struct R *parent; };\n\
               static _Bool assigned(struct R *r) { return r->parent; }\n\
               static int take(_Bool b) { return (int)b; }\n\
               int main(void) { struct R a, b; a.parent = &b; b.parent = 0;\n\
               int acc = assigned(&a); acc = acc * 10 + assigned(&b);\n\
               acc = acc * 10 + take(&a); return acc * 10 + take(0); }";
    let got = Vm::new(Compiler::new(src.to_string()).compile().unwrap())
        .run()
        .unwrap();
    assert_eq!(got, 1010);
}

#[test]
fn a_named_address_space_on_the_object_does_not_change_compatibility() {
    use crate::{Compiler, Target};
    // C99 6.3.2.1p2 gives an lvalue's value the unqualified type, so a
    // named address space qualifying the object itself takes no part in
    // assignment compatibility -- the same rule `volatile` already gets.
    // Both spellings of a `__seg_gs` access are covered: a qualified
    // pointer object, and a dereference of a pointer to one.
    let src = "struct mm_struct;\n\
               extern struct mm_struct *__seg_gs cur_mm;\n\
               extern struct mm_struct *pcpu_mm;\n\
               struct mm_struct *direct(void) { return cur_mm; }\n\
               struct mm_struct *through_cast(void) {\n\
                 return *(struct mm_struct *__seg_gs *)(__UINTPTR_TYPE__)&pcpu_mm; }\n\
               void assign(void) { struct mm_struct *m; m = cur_mm; (void)m; }\n\
               int main(void) { return 0; }";
    let p = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .expect("a qualified object is compatible with its unqualified type");
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

#[test]
fn a_named_address_space_on_the_pointee_is_named_in_the_diagnostic() {
    use crate::{Compiler, Target};
    // The qualifier below the outermost derivation is a real difference,
    // and no diagnostic may print two type texts that read alike.
    let src = "struct task_struct;\n\
               extern __seg_gs struct task_struct *cur;\n\
               struct task_struct *f(void) { return cur; }\n\
               int main(void) { return 0; }";
    let msg = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        msg.contains("incompatible pointer types in return")
            && msg.contains("declared=struct task_struct*")
            && msg.contains("returned=struct task_struct __seg_gs *"),
        "got: {msg}"
    );
}

/// `long double`'s layout follows the target ABI: System V x86-64
/// gives it the x87 80-bit format in a 16-byte object at 16-byte
/// alignment and AAPCS64 ELF gives it IEEE binary128, also 16/16;
/// macOS/arm64 and both Windows targets define it as binary64.
#[test]
fn long_double_layout_follows_the_target_abi() {
    use super::Vm;
    use crate::Compiler;
    use crate::Target;
    let run = |src: &str, t: Target| -> i64 {
        Vm::new(Compiler::with_target(src.to_string(), t).compile().unwrap())
            .run()
            .unwrap()
    };
    // sizeof, _Alignof, the offset a preceding `char` pads to, the
    // whole-struct size, an array's stride, and the pointer stride.
    let probe = "struct S { char c; long double l; };\n\
                 int main(void){ long double a[3]; long double *p = &a[0];\n\
                 return sizeof(long double) + 100 * _Alignof(long double)\n\
                 + 10000 * __builtin_offsetof(struct S, l)\n\
                 + 1000000 * (sizeof(a) / 3) + 100000000 * (int)(&a[1] - &a[0])\n\
                 + 1000000000 * (int)(sizeof(struct S) / 16); }";
    for (t, width) in [
        (Target::LinuxX64, 16),
        (Target::LinuxAarch64, 16),
        (Target::MacOSAarch64, 8),
        (Target::WindowsX64, 8),
        (Target::WindowsAarch64, 8),
    ] {
        let want = width
            + 100 * width
            + 10000 * width
            + 1000000 * width
            + 100000000
            + 1000000000 * (if width == 16 { 2 } else { 1 });
        assert_eq!(run(probe, t), want, "{t:?}: long double layout");
    }
    // `long double *` is a pointer: 8 bytes on every target.
    let ptr = "int main(void){ return sizeof(long double *); }";
    for t in [Target::LinuxX64, Target::MacOSAarch64] {
        assert_eq!(run(ptr, t), 8, "{t:?}: pointer width");
    }
}

/// `__builtin_shufflevector` yields a vector of its operands' element type
/// with one lane per index, and refuses operands of two vector types, an
/// index past the two operands' lanes, and a count of indices that is not
/// a power of two.
#[test]
fn shufflevector_types_its_result_and_checks_its_indices() {
    use crate::{Compiler, Target};
    const DECLS: &str = "typedef int v4 __attribute__((vector_size(16)));\n\
        typedef int v8 __attribute__((vector_size(32)));\n\
        typedef short h8 __attribute__((vector_size(16)));\n";
    let ok = format!(
        "{DECLS}#if !__has_builtin(__builtin_shufflevector)\n#error\n#endif\n\
         _Static_assert(sizeof(__builtin_shufflevector((v4){{0}}, (v4){{0}}, 0, 1, 2, 3, 4, 5, 6, 7)) == 32, \"\");\n\
         v8 f(v4 a, v4 b) {{ return __builtin_shufflevector(a, b, 7, -1, 2, 3, 4, 5, 6, 0); }}\n\
         int main(void) {{ return 0; }}\n"
    );
    let compiled = Compiler::with_target(ok, Target::LinuxX64).compile();
    assert!(compiled.is_ok(), "{:?}", compiled.err());
    for (body, want) in [
        (
            "v4 f(v4 a, h8 b) { return __builtin_shufflevector(a, b, 0, 1, 2, 3); }",
            "same vector type",
        ),
        (
            "v4 f(v4 a, v4 b) { return __builtin_shufflevector(a, b, 0, 1, 2, 8); }",
            "outside -1 to 7",
        ),
        (
            "v4 f(v4 a, v4 b) { return __builtin_shufflevector(a, b, 0, 1, 2); }",
            "power-of-two",
        ),
        (
            "v4 f(v4 a, int b) { return __builtin_shufflevector(a, b, 0, 1, 2, 3); }",
            "must be vectors",
        ),
    ] {
        let msg = Compiler::with_target(format!("{DECLS}{body}"), Target::LinuxX64)
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(msg.contains(want), "{body}: {msg}");
    }
}

/// The ACLE SVE types are sizeless (ACLE, SVE types): `<arm_sve.h>` names
/// them over the builtin `__SV*_t` types, which pointers, prototypes and
/// function pointers take. `sizeof`, `_Alignof`, an array, a member, an
/// object of static storage duration, `_Atomic` and pointer arithmetic are
/// errors; an SVE value is passed, returned or computed nowhere yet. Off
/// AArch64 the names are ordinary identifiers.
#[cfg(feature = "headers")]
#[test]
fn the_sve_types_are_sizeless() {
    use crate::{Compiler, Target};
    let compile = |src: &str, target| {
        Compiler::with_target(alloc::format!("#include <arm_sve.h>\n{src}"), target)
            .compile()
            .err()
            .map(|e| e.to_string())
    };
    let ok = "typedef svint32_t T; T *p; svuint8_t (*fp)(svbool_t, svfloat16_t);\n\
        svint8_t a(svint16_t, svint64_t, svuint16_t, svuint32_t, svuint64_t);\n\
        svfloat32_t b(svfloat64_t, svbfloat16_t, svint32_t *);\n\
        void c(svint32_t *q) { (void)*q; }\n\
        svint32_t d(svint32_t x, svbool_t p) { return x; }\n\
        void g(svint32_t x) { svadd_x(svptrue_b32(), x, x); (void)svcntw(); }\n\
        void e(svint32_t *q, svbool_t *p) { *q = d(*q, *p); d(*q, *p); }\n\
        int main(void) { return 0; }\n";
    assert_eq!(compile(ok, Target::LinuxAarch64), None);
    for (src, want) in [
        (
            "svint32_t g;",
            "object `g` has sizeless type `__SVInt32_t` and static storage duration",
        ),
        (
            "extern svbool_t e;",
            "object `e` has sizeless type `__SVBool_t` and static",
        ),
        (
            "void f(void) { static svint32_t s; }",
            "object `s` has sizeless type",
        ),
        (
            "struct S { svint32_t m; };",
            "field `m` has sizeless type `__SVInt32_t`",
        ),
        (
            "svint32_t arr[2];",
            "array has sizeless element type `__SVInt32_t`",
        ),
        (
            "unsigned long n = sizeof(svint32_t);",
            "`sizeof` applied to sizeless type",
        ),
        (
            "unsigned long n = _Alignof(svfloat64_t);",
            "`_Alignof` applied to sizeless type",
        ),
        (
            "void f(svint32_t *q) { svint32_t *r = q + 1; }",
            "on a pointer to sizeless type",
        ),
        (
            "void f(svint32_t *q) { (void)q[1]; }",
            "a pointer to a sizeless type",
        ),
        (
            "void f(void) { _Atomic svint32_t *p; }",
            "`_Atomic` qualifies a sizeless type",
        ),
        (
            "void f(svint32_t x, ...) {}",
            "parameter `x` of a variadic definition has SVE type `__SVInt32_t`",
        ),
        (
            "void h(int, ...); void f(svint32_t *p) { h(1, *p); }",
            "a value of SVE type `__SVInt32_t`",
        ),
        (
            "svint32_t g(void); void h(int, ...); void f(void) { h(1, g()); }",
            "an SVE argument of type `__SVInt32_t` past the prototype",
        ),
        (
            "svbool_t g(void); void h(); void f(void) { h(g()); }",
            "past the prototype",
        ),
        (
            "void f(int c, svint32_t *p, svuint32_t *q) { svint32_t x = c ? *p : *q; }",
            "types differ in the conditional expression",
        ),
        (
            "void f(int c, svbool_t p, svint32_t q) { (void)(c ? p : q); }",
            "types differ in the conditional expression",
        ),
        (
            "void f(svint32_t *p, svuint32_t *q) { *p = *q; }",
            "types differ in the assignment",
        ),
        (
            "void f(svint32_t *q) { goto l; svint32_t x = *q; l: *q = *q; }",
            "declared with an SVE type",
        ),
    ] {
        let msg = compile(src, Target::LinuxAarch64).unwrap_or_default();
        assert!(msg.contains(want), "{src}: {msg}");
    }
    // The header is served on AArch64 alone, as `<arm_neon.h>` is.
    let msg = compile("", Target::LinuxX64).unwrap_or_default();
    assert!(msg.contains("`arm_sve.h` not found"), "{msg}");
    let plain = Compiler::with_target(
        String::from("int __SVInt32_t = 3; int main(void) { return __SVInt32_t - 3; }\n"),
        Target::LinuxX64,
    );
    assert!(plain.compile().is_ok());
}

/// A diagnostic spells the 128-bit integer types as their keywords.
#[test]
fn diagnostics_spell_the_128_bit_integers_as_keywords() {
    use crate::{Compiler, Target};
    for (src, want) in [
        (
            "unsigned __int128 x; void f(void) { x[1] = 0; }",
            "type `unsigned __int128`, not",
        ),
        (
            "void f(void) { __int128 y = 0; int *q = &y; }",
            "init=__int128*",
        ),
    ] {
        let msg = Compiler::with_target(src.to_string(), Target::LinuxAarch64)
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(msg.contains(want), "{src}: {msg}");
    }
}

/// A `vector_size` type is aligned to its width up to the target's
/// ceiling: the x86-64 psABI gives a 32-byte vector 32, AAPCS64 keeps a
/// wider vector on the 16-byte boundary. The member offset, the struct
/// size and alignment, the array stride and the padded width of a
/// non-power-of-two vector follow.
#[test]
fn vector_type_alignment_follows_the_target_abi() {
    use super::Vm;
    use crate::Compiler;
    use crate::Target;
    let run = |src: &str, t: Target| -> i64 {
        Vm::new(Compiler::with_target(src.to_string(), t).compile().unwrap())
            .run()
            .unwrap()
    };
    let decls = "typedef int v4si __attribute__((vector_size(16)));\n\
                 typedef int v8si __attribute__((vector_size(32)));\n\
                 typedef int v3si __attribute__((vector_size(12)));\n\
                 struct S16 { char c; v4si v; };\n\
                 struct S32 { char c; v8si v; };\n\
                 struct N { char c; struct S32 s; };\n";
    // (expression, x86-64 value, AArch64 value)
    let cases: &[(&str, i64, i64)] = &[
        ("_Alignof(v4si)", 16, 16),
        ("sizeof(struct S16)", 32, 32),
        ("__builtin_offsetof(struct S16, v)", 16, 16),
        ("_Alignof(struct S16)", 16, 16),
        ("_Alignof(v8si)", 32, 16),
        ("sizeof(v8si)", 32, 32),
        ("__builtin_offsetof(struct S32, v)", 32, 16),
        ("sizeof(struct S32)", 64, 48),
        ("_Alignof(struct N)", 32, 16),
        ("__builtin_offsetof(struct N, s)", 32, 16),
        ("sizeof(v8si[3]) / 3", 32, 32),
        ("_Alignof(v3si)", 16, 16),
        ("sizeof(v3si)", 16, 16),
    ];
    for t in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        for &(expr, x64, aarch64) in cases {
            let src = alloc::format!("{decls}int main(void) {{ return (int)({expr}); }}");
            let want = if t.is_x86_64() { x64 } else { aarch64 };
            assert_eq!(run(&src, t), want, "{t:?}: {expr}");
        }
    }
}

/// `vector_size` among a member's declaration specifiers makes the member a
/// vector, through a pointer declarator too; after the declarator it types
/// the member itself. Neither reaches the typedef or object the aggregate
/// declares. The values are clang 21's on x86-64 and AArch64.
#[test]
fn member_vector_size_attribute_types_the_member() {
    use super::Vm;
    use crate::{Compiler, Target};
    let decls = "struct M { float __attribute__((vector_size(16))) *p;\n\
                   float __attribute__((vector_size(16))) a[2]; };\n\
                 struct N { float v __attribute__((vector_size(8))); char c; };\n\
                 typedef struct { float __attribute__((vector_size(4))) v; } T;\n\
                 struct { int i; float __attribute__((vector_size(8))) v; } o;\n";
    let cases: &[(&str, i64)] = &[
        ("sizeof(struct M)", 48),
        ("sizeof(*((struct M *)0)->p)", 16),
        ("sizeof(((struct M *)0)->a)", 32),
        ("sizeof(struct N)", 16),
        ("_Alignof(struct N)", 8),
        ("sizeof(T) * 10 + sizeof(((T *)0)->v)", 44),
        ("sizeof(o) * 10 + sizeof(o.v)", 168),
        ("((T){ { 7.0f } }).v[0]", 7),
    ];
    for t in [Target::LinuxX64, Target::LinuxAarch64] {
        for &(expr, want) in cases {
            let src = alloc::format!("{decls}int main(void) {{ return (int)({expr}); }}");
            let program = Compiler::with_target(src, t)
                .compile()
                .unwrap_or_else(|e| panic!("{t:?} `{expr}`: {e}"));
            assert_eq!(Vm::new(program).run().unwrap(), want, "{t:?}: {expr}");
        }
    }
}

/// Whether an unnamed bit-field's declared type raises the aggregate's
/// alignment is the ABI's (C99 6.7.2.1p11): AAPCS64 counts it, the x86_64
/// psABI and Apple's arm64 ABI do not, a zero-width one included, which
/// still moves the next member to its type's boundary. The values are gcc
/// 16's on Linux x86_64 and AArch64, clang 22's there too, and Apple clang
/// 21's on macOS arm64.
#[test]
fn unnamed_bitfield_alignment_follows_the_target_abi() {
    use super::Vm;
    use crate::{Compiler, Target};
    const SHAPES: [&str; 17] = [
        "struct { char c; unsigned : 1; }",
        "struct { char c; int : 4; char d; }",
        "struct { char c; long long : 3; }",
        "struct { char c; int : 0; char d; }",
        "struct { short s; long long : 20; char d; }",
        "struct { unsigned char a; unsigned int : 0; unsigned char b; } __attribute__((packed))",
        "union { char c; unsigned : 3; }",
        "struct { char c; unsigned x : 3; unsigned : 3; }",
        "struct { char c; int : 0; }",
        "struct { int : 0; char c; }",
        "struct { char c; long long : 0; char d; }",
        "struct { char c; short : 0; char d; }",
        "struct { char c; int : 0; int : 3; char d; }",
        "struct { char c; int b : 3; int : 0; char d; }",
        "struct { short s; int : 0; char d; }",
        "union { char c; int : 0; }",
        "struct { char c; int : 0 __attribute__((aligned(8))); char d; }",
    ];
    // `sizeof * 100 + _Alignof` per shape.
    const SYSV: [i64; 17] = [
        201, 301, 201, 501, 602, 501, 101, 404, 401, 101, 901, 301, 601, 804, 602, 101, 901,
    ];
    const AAPCS64: [i64; 17] = [
        404, 404, 808, 804, 808, 804, 404, 404, 404, 404, 1608, 402, 804, 804, 804, 404, 1608,
    ];
    for (t, want) in [
        (Target::LinuxX64, SYSV),
        (Target::MacOSAarch64, SYSV),
        (Target::LinuxAarch64, AAPCS64),
    ] {
        for (shape, want) in SHAPES.iter().zip(want) {
            let src = alloc::format!(
                "typedef {shape} T;\n\
                 int main(void) {{ return (int)(sizeof(T) * 100 + _Alignof(T)); }}"
            );
            let got = Vm::new(Compiler::with_target(src, t).compile().unwrap())
                .run()
                .unwrap();
            assert_eq!(got, want, "{t:?}: {shape}");
        }
    }
}

/// The PE targets lay bit-fields out by the MS rules: a storage unit of the
/// declared type, shared only by adjacent bit-fields whose type has the same
/// size, with `#pragma pack` and `packed` lowering where a unit may start.
/// A row is `pack|declaration|size/alignment|member@bit ...`, the bit being
/// the member's lowest one. The rows are clang 21's for both
/// `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`; MSVC 14.44 agrees
/// on every row without a GNU attribute.
#[test]
fn bitfields_take_the_ms_layout_on_pe_targets() {
    use crate::Target;
    const SHAPES: &[&str] = &[
        "|struct { char c; unsigned :1; }|8/4|c@0",
        "|struct { char c; int :4; char d; }|12/4|c@0 d@64",
        "|struct { char c; long long :3; }|16/8|c@0",
        "|struct { char c; int :0; char d; }|2/1|c@0 d@8",
        "|struct { unsigned :1; char c; }|8/4|c@32",
        "|struct { short s; long long :20; char d; }|24/8|s@0 d@128",
        "|struct { char c; unsigned b:1; }|8/4|c@0 b@32",
        "|struct { char c; int b:4; char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; long :1; }|8/4|c@0",
        "|struct { char c; unsigned x:3; unsigned :3; char d; }|12/4|c@0 x@32 d@64",
        "|struct { char a:4; int b:4; }|8/4|a@0 b@32",
        "|struct { int a:4; char b:4; }|8/4|a@0 b@32",
        "|struct { short a:4; unsigned short b:4; }|2/2|a@0 b@4",
        "|struct { int a:4; long b:4; }|4/4|a@0 b@4",
        "|struct { int a:30; int b:30; }|8/4|a@0 b@32",
        "|struct { int a:32; int b:1; }|8/4|a@0 b@32",
        "|struct { char c; int x:3; int :0; char d; }|12/4|c@0 x@32 d@64",
        "|struct { int x:3; long long :0; char d; }|16/8|x@0 d@64",
        "|struct { int x:3; char :0; char d; }|8/4|x@0 d@32",
        "|struct { int x:3; int :0; int y:3; }|8/4|x@0 y@32",
        "|struct { int x:3; int :0; int :0; int y:3; }|8/4|x@0 y@32",
        "|struct { char c; int :0; int x:3; }|8/4|c@0 x@32",
        "|struct { _Bool a:1; char b:3; }|1/1|a@0 b@1",
        "|struct { enum E { E0, E1 } e:2; int x:3; }|4/4|e@0 x@2",
        "|struct { unsigned char a:3; unsigned char b:6; }|2/1|a@0 b@8",
        "|struct { long long a:40; long long b:30; }|16/8|a@0 b@64",
        "|struct { char c; long long a:1; char d; }|24/8|c@0 a@64 d@128",
        "|struct { char c; struct { int x:3; }; char d; }|12/4|c@0 x@32 d@64",
        "|struct { int x:3; struct { char y; }; int z:3; }|12/4|x@0 y@32 z@64",
        "|struct { int x:3; struct { char y; } n; int z:3; }|12/4|x@0 n.y@32 z@64",
        "|struct { char c; __attribute__((aligned(8))) int b:4; }|16/8|c@0 b@64",
        "|union { char c; unsigned :3; }|4/1|c@0",
        "|union { char c; unsigned :0; }|1/1|c@0",
        "|union { char c; int x:3; }|4/1|c@0 x@0",
        "|union { int x:3; long long y:40; }|8/1|x@0 y@0",
        "|union { short s; long long y:40; }|8/2|s@0 y@0",
        "|union { int x:3; unsigned :0; }|4/1|x@0",
        "1|struct { char c; unsigned :1; }|5/1|c@0",
        "1|struct { char c; int :12; char d; }|6/1|c@0 d@40",
        "1|struct { int a:30; int b:30; }|8/1|a@0 b@32",
        "1|struct { char c; int a:15; short s; }|7/1|c@0 a@8 s@40",
        "1|struct { char c; long long a:60; char d; }|10/1|c@0 a@8 d@72",
        "1|struct { char c; int x:3; int :0; char d; }|6/1|c@0 x@8 d@40",
        "2|struct { char c; int a:30; int b:30; }|10/2|c@0 a@16 b@48",
        "2|struct { char c; long long a:1; char d; }|12/2|c@0 a@16 d@80",
        "4|struct { char c; long long a:1; char d; }|16/4|c@0 a@32 d@96",
        "|struct __attribute__((packed)) { char c; int b:4; char d; }|6/1|c@0 b@8 d@40",
        "|struct { unsigned char a; unsigned int :0; unsigned char b; } __attribute__((packed))|2/1|a@0 b@8",
        "|struct { char c; int a:15; short s; } __attribute__((packed))|7/1|c@0 a@8 s@40",
        "|struct { char c; int x:3; int :0; char d; } __attribute__((packed))|6/1|c@0 x@8 d@40",
        "|struct { char c; int b:4; int m __attribute__((aligned(8))); } __attribute__((packed))|16/8|c@0 b@8 m@64",
        "|union { char c; int x:3; } __attribute__((packed))|4/1|c@0 x@0",
        "1|struct { int x:3; long long :0; char d; }|5/1|x@0 d@32",
        "|struct { char c; int :0; }|1/1|c@0",
        "|struct { int :3; }|4/4|",
        "1|struct { char c; struct { int x:3; }; char d; }|6/1|c@0 x@8 d@40",
        "|struct { char a:4; char :0; char b:4; }|2/1|a@0 b@8",
        "|struct { long long a:3; int b:3; char c:3; }|16/8|a@0 b@64 c@96",
    ];
    layout_rows_hold("", SHAPES, &[Target::WindowsX64, Target::WindowsAarch64]);
}

/// A packed bit-field starts at the next bit even where its bits span more
/// than 8 bytes, up to the 17 a 128-bit field reaches from bit 1, under the
/// attribute on the aggregate or the member and under `#pragma pack`. The
/// GNU rows are gcc 16's and clang 21's for x86_64- and aarch64-linux-gnu
/// and Apple clang 21's; the MS rows, clang 21's for both windows-msvc
/// triples, place each field in a whole unit of its type.
#[test]
fn packed_bitfields_start_at_the_next_bit() {
    use crate::Target;
    const P1: &str = "struct __attribute__((packed)) { unsigned char c:1; unsigned long long f:64; unsigned char d:7; }";
    const P2: &str =
        "struct __attribute__((packed)) { unsigned char c:4; unsigned long long f:61; }";
    const P3: &str = "struct __attribute__((packed)) { unsigned a:31; unsigned long long f:63; unsigned long long g:64; unsigned char d:2; }";
    const P4: &str =
        "struct __attribute__((packed)) { char x; unsigned char c:3; long long f:62; short s:9; }";
    const F1: &str = "struct { unsigned char c:1; unsigned long long f:64 __attribute__((packed)); unsigned char d:7; }";
    const Q: &str = "struct { unsigned char c:1; unsigned long long f:64; unsigned char d:7; }";
    const QB: &str = "struct { unsigned char c:4; unsigned long long f:61; }";
    const W: &str = "struct { unsigned char c:1; unsigned __int128 f:128; unsigned char d:7; }";
    const W1: &str = "struct __attribute__((packed)) { unsigned char c:1; unsigned __int128 f:128; unsigned char d:7; }";
    const W2: &str = "struct __attribute__((packed)) { unsigned char c:7; __int128 f:122; }";
    const W3: &str = "struct __attribute__((packed)) { unsigned char c:3; unsigned __int128 f:125; unsigned g:20; }";
    let rows = |layouts: [&str; 13]| {
        let decls = [
            ("", P1),
            ("", P2),
            ("", P3),
            ("", P4),
            ("", F1),
            ("1", Q),
            ("1", QB),
            ("1", W),
            ("2", Q),
            ("4", Q),
            ("", W1),
            ("", W2),
            ("", W3),
        ];
        decls
            .iter()
            .zip(layouts)
            .map(|((pack, decl), layout)| alloc::format!("{pack}|{decl}|{layout}"))
            .collect::<alloc::vec::Vec<_>>()
    };
    let gnu = rows([
        "9/1|c@0 f@1 d@65",
        "9/1|c@0 f@4",
        "20/1|a@0 f@31 g@94 d@158",
        "11/1|x@0 c@8 f@11 s@73",
        "9/1|c@0 f@1 d@65",
        "9/1|c@0 f@1 d@65",
        "9/1|c@0 f@4",
        "17/1|c@0 f@1 d@129",
        "10/2|c@0 f@1 d@65",
        "12/4|c@0 f@1 d@65",
        "17/1|c@0 f@1 d@129",
        "17/1|c@0 f@7",
        "19/1|c@0 f@3 g@128",
    ]);
    let ms = rows([
        "10/1|c@0 f@8 d@72",
        "9/1|c@0 f@8",
        "21/1|a@0 f@32 g@96 d@160",
        "12/1|x@0 c@8 f@16 s@80",
        "10/1|c@0 f@8 d@72",
        "10/1|c@0 f@8 d@72",
        "9/1|c@0 f@8",
        "18/1|c@0 f@8 d@136",
        "12/2|c@0 f@16 d@80",
        "16/4|c@0 f@32 d@96",
        "18/1|c@0 f@8 d@136",
        "17/1|c@0 f@8",
        "21/1|c@0 f@8 g@136",
    ]);
    let gnu: alloc::vec::Vec<&str> = gnu.iter().map(|r| r.as_str()).collect();
    let ms: alloc::vec::Vec<&str> = ms.iter().map(|r| r.as_str()).collect();
    layout_rows_hold(
        "",
        &gnu,
        &[Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64],
    );
    layout_rows_hold("", &ms, &[Target::WindowsX64, Target::WindowsAarch64]);
}

/// An aggregate with no storage has MSVC's size on the PE targets: 4, or its
/// alignment where an explicit one of at least 4 applies, never its natural
/// alignment; a member of such a type takes that storage. The SysV targets
/// keep the GNU C size 0 and give the member none. The rows are clang 18's
/// layouts for both windows-msvc triples and for x86_64-linux-gnu and
/// aarch64-linux-gnu, which agree on every SysV row.
#[test]
fn aggregates_without_storage_take_msvc_sizes_on_pe_targets() {
    use crate::Target;
    const MS: &[&str] = &[
        "|struct {}|4/1|",
        "|union {}|4/1|",
        "|struct { int :0; }|4/1|",
        "|struct { char a[0]; }|4/1|",
        "|struct { long long a[0]; }|4/8|",
        "|struct __attribute__((aligned(2))) {}|4/2|",
        "|struct __attribute__((aligned(16))) {}|16/16|",
        "|struct {} __attribute__((aligned(16)))|16/16|",
        "|struct { char c; struct {} e; char d; }|6/1|c@0 d@40",
        "|struct { struct { long long a[0]; } x; char c; }|8/8|c@32",
    ];
    layout_rows_hold("", MS, &[Target::WindowsX64, Target::WindowsAarch64]);
    const SYSV: &[&str] = &[
        "|struct {}|0/1|",
        "|union {}|0/1|",
        "|struct { char a[0]; }|0/1|",
        "|struct { long long a[0]; }|0/8|",
        "|struct __attribute__((aligned(16))) {}|0/16|",
        "|struct { char c; struct {} e; char d; }|2/1|c@0 d@8",
    ];
    layout_rows_hold("", SYSV, &[Target::LinuxX64, Target::LinuxAarch64]);
}

/// The MS layout lowers only a member's natural alignment for `#pragma pack`
/// and `packed`: an alignment the member or its type asks for, by
/// `__declspec(align)` or `aligned`, stands, and it raises the aggregate. A
/// typedef's own alignment neither lowers the member below its type's nor
/// yields to the pack value. The GNU C rule, which the other targets keep,
/// packs the requested alignment too. The rows are clang 21's record layouts
/// for both windows-msvc triples and for x86_64-linux-gnu, the latter only
/// where the two rules part.
#[test]
fn explicit_alignment_survives_packing_in_the_ms_layout() {
    use crate::Target;
    const PRELUDE: &str = "typedef __declspec(align(8)) int i8;\n\
        typedef int __attribute__((aligned(1))) i1;\n\
        typedef struct __declspec(align(8)) al8 { char a; } ali8;\n";
    const MS: &[&str] = &[
        "1|struct { char c; int m __attribute__((aligned(8))); }|16/8|c@0 m@64",
        "1|struct { char c; __declspec(align(8)) int m; }|16/8|c@0 m@64",
        "2|struct { char c; int m __attribute__((aligned(4))); }|8/4|c@0 m@32",
        "1|struct { char c; int m __attribute__((aligned(2))); }|6/2|c@0 m@16",
        "1|struct { char c; long long d; }|9/1|c@0 d@8",
        "4|struct { char c; long long x; }|12/4|c@0 x@32",
        "4|struct { char c; __declspec(align(16)) long long m; }|32/16|c@0 m@128",
        "|struct { char c; int m __attribute__((aligned(8))); } __attribute__((packed))|16/8|c@0 m@64",
        "|struct { char c; int m __attribute__((aligned(2))); } __attribute__((packed))|6/2|c@0 m@16",
        "|struct __attribute__((packed)) { char c; int m __attribute__((aligned(8))); char d; }|16/8|c@0 m@64 d@96",
        "1|struct { char c; struct { int x; } __attribute__((aligned(8))) m; }|16/8|c@0 m.x@64",
        "1|struct { char c; struct { char a; __declspec(align(16)) int b; } m; char t; }|64/16|c@0 m.a@128 m.b@256 t@384",
        "|struct { char h; struct { char a; int b; } __attribute__((aligned(8))) m; char t; } __attribute__((packed))|24/8|h@0 m.a@64 m.b@96 t@128",
        "|struct { char h; struct { char a; int b __attribute__((aligned(16))); } m; char t; } __attribute__((packed))|64/16|h@0 m.a@128 m.b@256 t@384",
        "2|struct { char c; __declspec(align(8)) int a; short s; }|16/8|c@0 a@64 s@96",
        "1|union { char c; __declspec(align(8)) int m; }|8/8|c@0 m@0",
        "|union { char c; int m __attribute__((aligned(8))); } __attribute__((packed))|8/8|c@0 m@0",
        "8|struct { __declspec(align(2)) char c; char d; }|2/2|c@0 d@8",
        "1|struct { char c; i8 x; }|16/8|c@0 x@64",
        "|struct { char c; i8 x; } __attribute__((packed))|16/8|c@0 x@64",
        "|struct { char c; i1 x; }|8/4|c@0 x@32",
        "1|struct { char c; i1 x; }|5/1|c@0 x@8",
        "1|struct { char c; ali8 x; }|16/8|c@0 x.a@64",
        "|struct { char c; ali8 x; } __attribute__((packed))|16/8|c@0 x.a@64",
        "1|struct { char c; ali8 x[2]; char d; }|32/8|c@0 x[1].a@128 d@192",
        "1|struct __declspec(align(4)) { char c; __declspec(align(8)) int m; }|16/8|c@0 m@64",
        "2|union { char c; __declspec(align(4)) short m; char d[5]; }|8/4|c@0 m@0 d[4]@32",
    ];
    const SYSV: &[&str] = &[
        "1|struct { char c; int m __attribute__((aligned(8))); }|5/1|c@0 m@8",
        "1|struct { char c; __declspec(align(8)) int m; }|5/1|c@0 m@8",
        "2|struct { char c; int m __attribute__((aligned(4))); }|6/2|c@0 m@16",
        "1|struct { char c; int m __attribute__((aligned(2))); }|5/1|c@0 m@8",
        "4|struct { char c; __declspec(align(16)) long long m; }|12/4|c@0 m@32",
        "1|struct { char c; struct { int x; } __attribute__((aligned(8))) m; }|9/1|c@0 m.x@8",
        "1|struct { char c; struct { char a; __declspec(align(16)) int b; } m; char t; }|7/1|c@0 m.a@8 m.b@16 t@48",
        "|struct { char h; struct { char a; int b; } __attribute__((aligned(8))) m; char t; } __attribute__((packed))|10/1|h@0 m.a@8 m.b@40 t@72",
        "|struct { char h; struct { char a; int b __attribute__((aligned(16))); } m; char t; } __attribute__((packed))|34/1|h@0 m.a@8 m.b@136 t@264",
        "2|struct { char c; __declspec(align(8)) int a; short s; }|8/2|c@0 a@16 s@48",
        "1|union { char c; __declspec(align(8)) int m; }|4/1|c@0 m@0",
        "1|struct { char c; i8 x; }|5/1|c@0 x@8",
        "|struct { char c; i8 x; } __attribute__((packed))|5/1|c@0 x@8",
        "|struct { char c; i1 x; }|5/1|c@0 x@8",
        "1|struct { char c; ali8 x; }|9/1|c@0 x.a@8",
        "|struct { char c; ali8 x; } __attribute__((packed))|9/1|c@0 x.a@8",
        "1|struct { char c; ali8 x[2]; char d; }|18/1|c@0 x[1].a@72 d@136",
        "1|struct __declspec(align(4)) { char c; __declspec(align(8)) int m; }|8/4|c@0 m@8",
        "2|union { char c; __declspec(align(4)) short m; char d[5]; }|6/2|c@0 m@0 d[4]@32",
    ];
    layout_rows_hold(PRELUDE, MS, &[Target::WindowsX64, Target::WindowsAarch64]);
    layout_rows_hold(PRELUDE, SYSV, &[Target::LinuxX64, Target::LinuxAarch64]);
}

/// Check layout rows `pack|declaration|size/alignment|member@bit ...` for
/// each target through the interpreter, the bit being the lowest one a
/// member set to 1 occupies. `prelude` declares the types the rows name.
fn layout_rows_hold(prelude: &str, rows: &[&str], targets: &[crate::Target]) {
    use super::Vm;
    use crate::Compiler;
    use alloc::{format, string::String};
    let mut src = String::from(prelude);
    src += "static int pos(const unsigned char *b, int n) {\n\
         for (int i = 0; i < n; i++) if (b[i]) { int k = 0; while (!((b[i] >> k) & 1)) k++;\n\
         return i * 8 + k; }\n\
         return -1; }\n";
    let mut body = String::new();
    for (n, row) in rows.iter().enumerate() {
        let mut parts = row.split('|');
        let (pack, decl, layout, members) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        let (size, align) = layout.split_once('/').unwrap();
        let typedef = format!("typedef {decl} T{n};\n");
        src += &if pack.is_empty() {
            typedef
        } else {
            format!("#pragma pack(push, {pack})\n{typedef}#pragma pack(pop)\n")
        };
        // A failing check returns `(row + 1) * 16 + check`.
        let id = (n + 1) * 16;
        body += &format!(
            "{{ union {{ T{n} t; unsigned char b[sizeof(T{n})]; }} u;\n\
             if (sizeof(T{n}) != {size}) return {};\n\
             if (_Alignof(T{n}) != {align}) return {};\n",
            id + 1,
            id + 2
        );
        for (k, member) in members.split_whitespace().enumerate() {
            let (name, bit) = member.split_once('@').unwrap();
            body += &format!(
                "for (int i = 0; i < (int)sizeof u; i++) u.b[i] = 0;\n\
                 u.t.{name} = 1; if (pos(u.b, sizeof u) != {bit}) return {};\n",
                id + 3 + k
            );
        }
        body += "}\n";
    }
    src += &format!("int main(void) {{\n{body}return 0; }}\n");
    for &t in targets {
        let got = Vm::new(Compiler::with_target(src.clone(), t).compile().unwrap())
            .run()
            .unwrap();
        let row = (got as usize / 16).checked_sub(1).and_then(|r| rows.get(r));
        assert_eq!(got, 0, "{t:?}: check {} of {row:?}", got % 16);
    }
}

/// The enumeration types gcc gives on every target, mingw-w64's included
/// (C99 6.7.2.2p4 leaves them to the implementation): a non-negative enum is
/// `unsigned int`, a wider one takes its range, `packed` narrows it, and a
/// bit-field of an enum reads with the enum's own type, signed only when an
/// enumerator is negative. The values are clang 21's for the two windows-gnu
/// triples and x86_64-linux-gnu. A set bit names the failing check.
#[test]
fn enums_take_the_types_gcc_gives_on_every_target() {
    use super::Vm;
    use crate::{Compiler, Target};
    const SRC: &str = "enum id { ID0, ID1, ID2, ID3 };\n\
        enum sig { NEG = -1, POS };\n\
        enum wide { TOP = 0x80000000u };\n\
        enum big { BIG = 0x100000000LL };\n\
        enum pk { PK0, PK1 } __attribute__((packed));\n\
        struct bf { enum id e : 2; enum sig s : 2; };\n\
        #define IS_INT(x) _Generic((x), int: 1, default: 0)\n\
        int main(void) {\n\
          struct bf b; int r = 0;\n\
          b.e = ID3; b.s = NEG;\n\
          if (b.s != NEG || !(b.s < 0)) r |= 1;\n\
          if (IS_INT((enum id)0) || IS_INT(TOP) || sizeof(enum big) != 8) r |= 2;\n\
          if (TOP != 0x80000000u || BIG != 0x100000000LL) r |= 4;\n\
          if (sizeof(enum pk) != 1 || (enum id)-1 < (enum id)1) r |= 8;\n\
          if (b.e != ID3) r |= 16;\n\
          return r; }\n";
    for t in [
        Target::WindowsX64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::LinuxAarch64,
    ] {
        let program = Compiler::with_target(super::with_prelude(SRC), t)
            .compile()
            .unwrap();
        assert_eq!(Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
}

/// C23 6.7.2.3 (tag compatibility): from `-std=c23` a structure, union or
/// enumeration redefined in its scope with compatible content declares the
/// same type, and before C23 any redefinition is an error. The gating, the
/// default gnu23 included, and the accepted and rejected cases are gcc
/// 16's: a member of an untagged type each definition spells anew, other
/// member types, bit-field widths, alignment, `packed`, union member order
/// and enumerator values make the definitions differ.
#[test]
fn a_compatible_tag_redefinition_is_taken_from_c23() {
    use crate::{CStd, CompileOptions, Compiler, Target};
    const SAME: &str = "struct S { int a; struct S *next; union { int u; float f; }; int b[3]; };\n\
        struct S { int a; struct S *next; union { int u; float f; }; int b[3]; };\n\
        union U { int i; float f; }; union U { int i; float f; };\n\
        enum E { E0, E1 = 5 }; enum E { E0, E1 = 5 };\n\
        struct timeval { long tv_sec; long tv_usec; };\n\
        void f(void) { struct timeval { long s; }; struct timeval { long s; }; }\n\
        int main(void) { struct S s; s.a = 1; s.next = &s; s.u = E1;\n\
          return s.next->a + s.u - 6; }\n";
    let differ = [
        "struct S { struct { int x; } m; }; struct S { struct { int x; } m; };",
        "struct T { long a; }; struct T { int a; };",
        "struct V { int a : 3; }; struct V { int a : 4; };",
        "struct X { char c; int i; }; struct X { char c; _Alignas(8) int i; };",
        "struct W { char c; int i; }; struct W { char c; int i; } __attribute__((packed));",
        "union U { int a; float b; }; union U { float b; int a; };",
        "enum F { F0, F1 }; enum F { F0, F1 = 3 };",
        "enum G { G0, G1 }; enum G { G0 };",
    ];
    let compile = |src: &str, std: &str| {
        let opts = CompileOptions::default().with_std(CStd::from_dialect(std).unwrap());
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile()
    };
    for std in ["c23", "gnu2x"] {
        let program = compile(SAME, std).unwrap_or_else(|e| panic!("{std}: {e}"));
        assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{std}");
        for src in differ {
            let err = compile(src, std).map(|_| ()).expect_err(src).to_string();
            assert!(err.contains("redefined with different"), "{src}: {err}");
        }
    }
    for std in ["c17", "gnu11"] {
        let err = compile(SAME, std).map(|_| ()).expect_err(std).to_string();
        assert!(err.contains("struct `S` already defined"), "{std}: {err}");
    }
}

/// On the PE targets an enum named before its definition is complete with
/// `int`'s layout, as MSVC completes it, so it may type a member; the
/// definition then completes it as on the other targets. clang 22 accepts
/// the unit for both windows-msvc triples, where it returns 0, and rejects
/// it elsewhere, as badc does. A definition needing another size after
/// such a use is an error, one never defined stays `int`-sized, and one
/// reached through a pointer only takes the type badc's PE targets give
/// any enum (the windows-gnu one).
#[test]
fn a_function_parameter_of_a_parameter_names_the_completed_enum() {
    // C99 6.7.2.3: the definition completes every earlier use of the tag,
    // including a parameter type of a function a parameter points to; a
    // function declared after the definition then converts to it.
    let src = "enum E;\n\
               typedef int cb_t(enum E t, void *data);\n\
               int setup(void *p, cb_t *cb);\n\
               int nested(int (*(*pp)(cb_t *))(enum E, void *));\n\
               enum E { E_A, E_B };\n\
               static inline int cb(enum E t, void *data) { return t + (data != 0); }\n\
               static cb_t *pass(cb_t *c) { return c; }\n\
               int use(void *p) { return setup(p, cb) + nested(pass); }\n";
    for target in [crate::Target::LinuxAarch64, crate::Target::LinuxX64] {
        let options = crate::c5::compiler::CompileOptions::default().with_no_entry_point(true);
        crate::Compiler::with_options(src.to_string(), target, options)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
    }
}

#[test]
fn an_enum_named_before_its_definition_is_int_sized_on_the_pe_targets() {
    use crate::{Compiler, Target};
    const SRC: &str = "typedef enum _INTERFACE_TYPE INTERFACE_TYPE;\n\
        typedef struct _IO_SPACE {\n\
          unsigned long Request; INTERFACE_TYPE InterfaceType; unsigned long BusNumber;\n\
        } IO_SPACE;\n\
        _Static_assert(sizeof(INTERFACE_TYPE) == 4 && _Alignof(INTERFACE_TYPE) == 4, \"\");\n\
        typedef enum _INTERFACE_TYPE { Internal, Isa, Eisa } INTERFACE_TYPE;\n\
        int main(void) {\n\
          IO_SPACE s; s.InterfaceType = Eisa;\n\
          return (int)s.InterfaceType - 2 + (int)(sizeof(IO_SPACE) != 12); }\n";
    const WIDE: &str = "enum E; struct S { enum E e; };\nenum E { E_HI = 0x100000000LL };\n";
    const POINTER: &str = "enum W *pw;\nenum W { W_HI = 0x100000000LL };\n\
        int main(void) { return sizeof *pw != 8; }\n";
    const NEVER: &str = "enum U u;\nstruct S { enum U m; int k; };\n\
        int main(void) { enum U l; return (int)(sizeof u + sizeof l + sizeof(struct S)) - 16; }\n";
    // A member of an enum never defined in the unit reads and writes as
    // `int`; a use before the definition does too, and the definition
    // then gives the declarations its own type.
    const UNDEFINED_USE: &str = "typedef enum _E E;\nstruct S { E v; };\n\
        int main(void) { struct S s; unsigned long u; s.v = 0; u = s.v;\n\
          return (int)u + (int)sizeof(s) - 4; }\n";
    const USE_BEFORE: &str = "typedef enum _F F;\nstruct T { F v; };\nF get(struct T *t);\n\
        int early(struct T *t) { t->v = 2; return t->v + 1; }\n\
        enum _F { F_A, F_B, F_C };\nF get(struct T *t) { return t->v; }\n\
        int main(void) { struct T t; return early(&t) - 3 + get(&t) - F_C; }\n";
    for t in [Target::WindowsX64, Target::WindowsAarch64] {
        for src in [SRC, POINTER, NEVER, UNDEFINED_USE, USE_BEFORE] {
            let program = Compiler::with_target(src.to_string(), t)
                .compile()
                .unwrap_or_else(|e| panic!("{t:?}: {e}"));
            assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{t:?}");
        }
        let err = Compiler::with_target(WIDE.to_string(), t)
            .compile()
            .expect_err("wide")
            .to_string();
        assert!(err.contains("must have the size of `int`"), "{t:?}: {err}");
    }
    let err = Compiler::with_target(SRC.to_string(), Target::LinuxX64)
        .compile()
        .expect_err("linux-x64")
        .to_string();
    assert!(
        err.contains("field `InterfaceType` has incomplete type"),
        "{err}"
    );
}

/// The Microsoft declarator modifiers on the PE targets (clang 22 accepts
/// the unit for both windows-msvc triples): `__ptr64`, `__w64`, `__sptr` and
/// `__uptr` leave the type as it is, an `__unaligned` access reads and
/// writes misaligned data, and `__builtin_alignof` is `_Alignof`. The other
/// targets do not take them.
#[test]
fn microsoft_declarator_modifiers_on_the_pe_targets() {
    use crate::{Compiler, Target};
    const SRC: &str = "typedef void *__ptr64 HANDLE64;\n\
        typedef int __w64 INT_W64;\n\
        typedef void * __sptr __ptr64 SP64;\n\
        typedef void * __uptr __ptr64 UP64;\n\
        typedef struct { unsigned int s_addr; } IN_ADDR;\n\
        int read_unaligned(const char *p) { return *(const int __unaligned *)(p + 1); }\n\
        _Static_assert(sizeof(HANDLE64) == 8 && sizeof(INT_W64) == 4 && sizeof(UP64) == 8, \"\");\n\
        _Static_assert(__builtin_alignof(IN_ADDR) == 4 && __builtin_alignof(char) == 1, \"\");\n\
        _Static_assert(_Generic((int *__ptr64)0, int *: 1, default: 0), \"\");\n\
        _Static_assert(_Generic((INT_W64)0, int: 1, default: 0), \"\");\n\
        int main(void) {\n\
          char b[12] = {0, 8, 7, 6, 5, 4, 3, 2, 1};\n\
          __unaligned long long *pw = (__unaligned long long *)(b + 1);\n\
          long long w = *pw;\n\
          *pw = 0x1112131415161718LL;\n\
          return !(w == 0x0102030405060708LL && read_unaligned(b) == 0x15161718); }\n";
    for t in [Target::WindowsX64, Target::WindowsAarch64] {
        let program = Compiler::with_target(SRC.to_string(), t)
            .compile()
            .unwrap_or_else(|e| panic!("{t:?}: {e}"));
        assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
    let err = Compiler::with_target(SRC.to_string(), Target::LinuxX64)
        .compile()
        .expect_err("`__ptr64` on linux-x64")
        .to_string();
    assert!(
        err.contains("expected `,` or `;` after declarator"),
        "{err}"
    );
}

/// MSVC's `__ptr32` on x86_64- and aarch64-pc-windows-msvc: a 4-byte
/// pointer, sign-extended when it widens.
/// The fixture runs under the interpreter for both PE targets; a
/// `__ptr32` that follows no `*`, a zero-extended one and a static address
/// in one are refused.
#[test]
fn a_ptr32_pointer_is_four_bytes_on_the_pe_targets() {
    use crate::{Compiler, Target};
    for t in [Target::WindowsX64, Target::WindowsAarch64] {
        assert_eq!(super::run_fixture_for("msvc_ptr32.c", t), 0, "{t:?}");
    }
    for (src, text) in [
        (
            "int __ptr32 x;",
            "`__ptr32` qualifies a pointer, after its `*`",
        ),
        (
            "__ptr32 int *q;",
            "`__ptr32` qualifies a pointer, after its `*`",
        ),
        (
            "int __seg_gs * __ptr32 p;",
            "`__ptr32` with a named address space is not supported",
        ),
        (
            "int * __uptr __ptr32 u;",
            "a zero-extended (`__uptr`) `__ptr32` pointer is not supported",
        ),
        (
            "int x;\nint * __ptr32 p = &x;",
            "a `__ptr32` pointer's static initializer is not an integer constant",
        ),
        ("int * __ptr32 p;\nint **q = &p;", "init=int* __ptr32 *"),
    ] {
        let src = alloc::format!("{src}\nint main(void) {{ return 0; }}\n");
        let err = Compiler::with_target(src.clone(), Target::WindowsX64)
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(err.contains(text), "{src}: {err}");
    }
}

/// C23 6.4.1: under `-std=c23` / `gnu23` `bool` names `_Bool`, and `true`
/// and `false` are its constants 1 and 0 (6.4.4.6), with or without
/// `<stdbool.h>`, which then defines none of them as a macro. Before C23
/// they are identifiers a program may declare. gcc 16.2.1 (`-std=c23`) and
/// clang 22 accept the C23 unit and its run returns 0.
#[cfg(feature = "headers")]
#[test]
fn c23_bool_true_and_false_are_keywords() {
    use crate::{CStd, CompileOptions, Compiler, Target};
    const SRC: &str = "static bool flip(bool b) { return !b; }\n\
        _Static_assert(_Generic(true, bool: 1, default: 0) && sizeof(false) == 1, \"bool\");\n\
        #include <stdbool.h>\n\
        #ifdef bool\n#error bool is a macro\n#endif\n\
        int main(void) {\n\
          bool t = true;\n\
          return (flip(false) == t && sizeof(bool) == 1 && (bool)2 == 1 && true + true == 2) ? 0 : 1; }\n";
    for t in [Target::LinuxX64, Target::MacOSAarch64, Target::WindowsX64] {
        for name in ["c23", "gnu2x"] {
            let opts = CompileOptions::default().with_std(CStd::from_dialect(name).unwrap());
            let program = Compiler::with_options(SRC.to_string(), t, opts)
                .compile()
                .unwrap_or_else(|e| panic!("{t:?} {name}: {e}"));
            assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{t:?} {name}");
        }
    }
    let c17 = "int bool = 2, true = 1;
int main(void) { return bool - 2 * true; }
";
    let opts = CompileOptions::default().with_std(CStd::from_dialect("c17").unwrap());
    let program = Compiler::with_options(c17.to_string(), Target::LinuxX64, opts)
        .compile()
        .unwrap();
    assert_eq!(super::Vm::new(program).run().unwrap(), 0);
}

/// `__builtin_va_list` is `char *` where the ABI makes `va_list` a single
/// cursor (Microsoft x64 and ARM64, Apple arm64), so a header's own
/// `typedef char *va_list;` (MSVC's `vadefs.h`) redeclares `<stdarg.h>`'s
/// with the same type. clang 22 accepts the unit for both windows-msvc
/// triples and Apple clang 21 on macOS.
#[cfg(feature = "headers")]
#[test]
fn va_list_is_a_char_pointer_where_the_abi_makes_it_a_cursor() {
    use crate::{Compiler, Target};
    const SRC: &str = "typedef char *va_list;\n\
        #include <stdarg.h>\n\
        _Static_assert(__builtin_types_compatible_p(__builtin_va_list, char *), \"char *\");\n\
        _Static_assert(_Generic((va_list)0, char *: 1, default: 0), \"generic\");\n\
        int sum(int n, ...) {\n\
          va_list ap, aq; int s = 0;\n\
          va_start(ap, n); va_copy(aq, ap);\n\
          while (n--) s += va_arg(ap, int);\n\
          s += va_arg(aq, int);\n\
          va_end(aq); va_end(ap); return s; }\n\
        int main(void) { return sum(3, 1, 2, 3) != 7; }\n";
    for t in [
        Target::WindowsX64,
        Target::WindowsAarch64,
        Target::MacOSAarch64,
    ] {
        let program = Compiler::with_target(SRC.to_string(), t)
            .compile()
            .unwrap_or_else(|e| panic!("{t:?}: {e}"));
        assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
}

/// gcc's names of the lists of both x86-64 conventions, which other targets
/// do not have: the record of System V AMD64 3.5.7 and a pointer to the next
/// argument.
#[test]
fn x86_64_has_the_va_list_of_both_conventions() {
    use crate::{CompileOptions, Compiler, Target};
    const SRC: &str = "typedef __builtin_ms_va_list ms;\n\
        typedef __builtin_sysv_va_list sysv;\n\
        struct held { char c; __builtin_ms_va_list m; __builtin_sysv_va_list s; };\n\
        _Static_assert(__builtin_types_compatible_p(ms, char *), \"ms\");\n\
        _Static_assert(sizeof(sysv) == 24 && _Alignof(sysv) == 8, \"sysv\");\n\
        _Static_assert(sizeof(struct held) == 40, \"members\");\n\
        _Static_assert(__builtin_types_compatible_p(__builtin_va_list, OWN), \"own\");\n\
        void take(ms m, sysv s) {\n\
          _Static_assert(sizeof m == 8 && sizeof s == 8 && sizeof *s == 24, \"adjusted\"); }\n";
    let compile = |src: String, target| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_prototypes(true);
        Compiler::with_options(src, target, opts).compile()
    };
    for (target, own, record) in [
        (Target::LinuxX64, "sysv", "va_list"),
        (Target::WindowsX64, "ms", "__builtin_sysv_va_list"),
        (Target::UefiX64, "ms", "__builtin_sysv_va_list"),
    ] {
        let program = compile(SRC.replace("OWN", own), target);
        let program = program.unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let take = program.prototypes.iter().find(|(n, _)| n == "take");
        let want = format!("void (*)(char*, {record})");
        assert_eq!(
            take.map(|(_, t)| t.as_str()),
            Some(want.as_str()),
            "{target:?}"
        );
    }
    for target in [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        for name in ["__builtin_ms_va_list", "__builtin_sysv_va_list"] {
            assert!(
                compile(format!("{name} x;\n"), target).is_err(),
                "{target:?}: {name}"
            );
            let object = compile(format!("int {name};\n"), target);
            object.unwrap_or_else(|e| panic!("{target:?}: {name}: {e}"));
        }
    }
}

/// Once its list ends, every constant of an enumeration with a value outside
/// `int` has the enumerated type (C23 6.7.2.2, applied in every mode), so
/// `U0 - 1` is unsigned and `_Generic` selects `enum U`; inside the list a
/// constant has its value's type. The other constants stay `int`. gcc 16.2.1
/// (`-std=gnu99`) and clang 22 accept the unit, and both report the
/// `-Wenum-conversion` of lines 6 and 7 alone.
#[test]
fn constants_of_an_enum_wider_than_int_have_the_enumerated_type() {
    use crate::{Compiler, Target};
    const SRC: &str = "enum U { U0, U1 = 0x80000000 };\n\
        enum B { B0, B1 = 0x100000000LL };\n\
        enum S { S0 = -1, S1 = 0x80000000 };\n\
        enum D { D0 = 0x80000000, D1 = -D0, D2 = sizeof(D0) };\n\
        enum N { N0 = -1, N1 };\n\
        enum N n = U0;\n\
        void f(void) { enum N a = U1; enum N b = N1; (void)a; (void)b; }\n\
        _Static_assert(U0 - 1 > 0, \"U0 - 1\");\n\
        _Static_assert(_Generic(U0, enum U: 1, default: 0), \"U0\");\n\
        _Static_assert(_Generic(B0, enum B: 1, default: 0) && sizeof(B0) == 8, \"B0\");\n\
        _Static_assert(_Generic(S0, enum S: 1, default: 0) && sizeof(S0) == 8, \"S0\");\n\
        _Static_assert(D1 == 0x80000000u && D2 == 4, \"D1 and D2\");\n\
        _Static_assert(_Generic(N0, int: 1, default: 0), \"N0\");\n\
        int main(void) { return U0 - 1 > 0 && -U1 == 0x80000000u ? 0 : 1; }\n";
    for t in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts =
            crate::CompileOptions::default().with_diag(super::diag_config(&["enum-conversion"]));
        let program = Compiler::with_options(SRC.to_string(), t, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{t:?}: {e}"));
        let lines: Vec<u32> = program
            .warnings
            .iter()
            .filter(|w| w.code == crate::badc_codegen::diag::Code::ENUM_CONVERSION)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect();
        assert_eq!(lines, [6, 7], "{t:?}");
        assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
}

/// A bit-field of an enum with no negative enumerator reads unsigned on the PE
/// targets (measured with mingw-w64's gcc and clang for the windows-gnu
/// triples): the field is masked and nothing sign-extends it. `_Generic`
/// selects `unsigned int` for the enum and its value 4 survives the 3-bit
/// field.
#[cfg(feature = "linker")]
#[test]
fn an_unsigned_enums_bit_field_reads_unsigned_on_the_pe_targets() {
    use crate::{Compiler, Target};
    const SRC: &str = "enum kind { K0, K1, K2, K3, K4, K5, K6 };\n\
        struct s { enum kind k : 3; unsigned char flag : 1; };\n\
        int read_k(struct s *p) { return p->k; }\n\
        int main(void) {\n\
          struct s v; v.k = K4; v.flag = 1;\n\
          return _Generic((enum kind)0, unsigned int: 0, default: 1)\n\
            + (read_k(&v) == K4 ? 0 : 2); }\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        if super::native_target_enabled(target) {
            for &optimize in super::optimization_levels() {
                let dump = super::perf_codegen::ssa_dump_for(SRC, "read_k", target, optimize);
                assert!(
                    dump.contains("op=and") && dump.contains("rhs_imm=7"),
                    "{target:?}:\n{dump}"
                );
                assert!(
                    !["op=shl", "op=shr", "op=sar"]
                        .iter()
                        .any(|op| dump.contains(op)),
                    "{target:?}: the read extends the field's sign:\n{dump}"
                );
            }
        }
        let program = Compiler::with_target(SRC.to_string(), target)
            .compile()
            .unwrap();
        assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{target:?}");
    }
}

/// An attribute among a member declaration's specifiers, before or after the
/// type, applies to every declarator. The rows are gcc 16's and clang 21's for
/// x86_64 and aarch64 Linux, which agree, and clang 21's for both
/// windows-msvc triples.
#[test]
fn member_declaration_attributes_apply_to_every_declarator() {
    use crate::Target;
    const SYSV: &[&str] = &[
        "|struct { char c; __attribute__((packed)) int b; }|5/1|c@0 b@8",
        "|struct { char c; int __attribute__((packed)) b; }|5/1|c@0 b@8",
        "|struct { char c; __attribute__((packed)) int a, b; char d; }|10/1|c@0 a@8 b@40 d@72",
        "|struct { char c; int __attribute__((packed)) a, b; char d; }|10/1|c@0 a@8 b@40 d@72",
        "|struct { char c; __attribute__((packed)) struct { char x; int y; } m; char d; }|10/1|c@0 m.y@40 d@72",
        "|struct { char c; __attribute__((packed)) long long b; }|9/1|c@0 b@8",
        "|struct { char c; __attribute__((packed)) int arr[2]; }|9/1|c@0 arr[1]@40",
        "|struct { char c; __attribute__((packed, aligned(2))) int b; }|6/2|c@0 b@16",
        "|struct { char c; __attribute__((aligned(2), packed)) int b; char d; }|8/2|c@0 b@16 d@48",
        "|union { char c; __attribute__((packed)) int b; }|4/1|c@0 b@0",
        "|struct { char c; int __attribute__((aligned(8))) a, b; }|24/8|c@0 a@64 b@128",
        "|struct { char c; __attribute__((packed)) int b : 4; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; __attribute__((packed)) int b : 4; int e : 4; char d; }|4/4|c@0 b@8 e@12 d@16",
        "|struct { char c; __attribute__((packed)) int b : 30; char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; int a : 20; __attribute__((packed)) int b : 20; char d; }|8/4|c@0 a@8 b@28 d@48",
        "|struct { char c; __attribute__((packed)) int b : 4; int e : 30; }|8/4|c@0 b@8 e@32",
        "|struct { char c; __attribute__((packed)) long long b : 40; char d; }|7/1|c@0 b@8 d@48",
        "|struct { char c; struct { char x; __attribute__((packed)) int y; } m; char d; }|7/1|c@0 m.y@16 d@48",
        "|struct { char c; struct __attribute__((packed, aligned(4))) { char x; int y; } m, n; char d; }|24/4|c@0 m.y@40 n.y@104 d@160",
        "|struct { char c; struct { char x; int y; } __attribute__((packed, aligned(4))) m, n; char d; }|24/4|c@0 m.y@40 n.y@104 d@160",
        "|struct { char c; __attribute__((packed)) struct __attribute__((aligned(4))) { char x; int y; } m, n; char d; }|18/1|c@0 m.y@40 n.y@104 d@136",
    ];
    const MS: &[&str] = &[
        "|struct { char c; __attribute__((packed)) int b; }|5/1|c@0 b@8",
        "|struct { char c; int __attribute__((packed)) b; }|5/1|c@0 b@8",
        "|struct { char c; __attribute__((packed)) int a, b; char d; }|10/1|c@0 a@8 b@40 d@72",
        "|struct { char c; int __attribute__((packed)) a, b; char d; }|10/1|c@0 a@8 b@40 d@72",
        "|struct { char c; __attribute__((packed)) struct { char x; int y; } m; char d; }|10/1|c@0 m.y@40 d@72",
        "|struct { char c; __attribute__((packed)) long long b; }|9/1|c@0 b@8",
        "|struct { char c; __attribute__((packed)) int arr[2]; }|9/1|c@0 arr[1]@40",
        "|struct { char c; __attribute__((packed, aligned(2))) int b; }|6/2|c@0 b@16",
        "|struct { char c; __attribute__((aligned(2), packed)) int b; char d; }|8/2|c@0 b@16 d@48",
        "|union { char c; __attribute__((packed)) int b; }|4/1|c@0 b@0",
        "|struct { char c; int __attribute__((aligned(8))) a, b; }|24/8|c@0 a@64 b@128",
        "|struct { char c; __attribute__((packed)) int b : 4; char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; __attribute__((packed)) int b : 4; int e : 4; char d; }|6/1|c@0 b@8 e@12 d@40",
        "|struct { char c; __attribute__((packed)) int b : 30; char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; int a : 20; __attribute__((packed)) int b : 20; char d; }|16/4|c@0 a@32 b@64 d@96",
        "|struct { char c; __attribute__((packed)) int b : 4; int e : 30; }|12/4|c@0 b@8 e@64",
        "|struct { char c; __attribute__((packed)) long long b : 40; char d; }|10/1|c@0 b@8 d@72",
        "|struct { char c; struct { char x; __attribute__((packed)) int y; } m; char d; }|7/1|c@0 m.y@16 d@48",
        "|struct { char c; struct __attribute__((packed, aligned(4))) { char x; int y; } m, n; char d; }|24/4|c@0 m.y@40 n.y@104 d@160",
        "|struct { char c; struct { char x; int y; } __attribute__((packed, aligned(4))) m, n; char d; }|24/4|c@0 m.y@40 n.y@104 d@160",
        "|struct { char c; __attribute__((packed)) struct __attribute__((aligned(4))) { char x; int y; } m, n; char d; }|24/4|c@0 m.y@64 n.y@128 d@160",
    ];
    layout_rows_hold("", SYSV, &[Target::LinuxX64, Target::LinuxAarch64]);
    layout_rows_hold("", MS, &[Target::WindowsX64, Target::WindowsAarch64]);
}

/// An attribute list may follow a bit-field's width, and the alignment a
/// bit-field's attributes ask for places it, named or unnamed, packed or
/// under `#pragma pack`. The rows are gcc 16's for the Linux targets, Apple
/// clang 21's for macOS and clang 21's for both windows-msvc triples. Under
/// the pragma gcc caps a request above the pack value and clang drops it.
#[test]
fn bitfield_attributes_follow_the_width_and_place_the_field() {
    use crate::Target;
    const LINUX_X64: &[&str] = &[
        "|struct { int b : 4 __attribute__((aligned(8))); }|8/8|b@0",
        "|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int b : 4 __attribute__((deprecated)); char d; }|4/4|c@0 b@8 d@16",
        "|struct { char c; int b : 4 __attribute__((aligned(8))), e : 4; char d; }|16/8|c@0 b@64 e@68 d@72",
        "|struct { char c; int b : 4 __attribute__((aligned(16))), e : 4 __attribute__((aligned(2))); char d; }|32/16|c@0 b@128 e@144 d@152",
        "|struct { char c; int b : 30 __attribute__((packed)); char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; long long b : 40 __attribute__((packed)), e : 30; char d; }|16/8|c@0 b@8 e@64 d@96",
        "|struct { char c; int b : 4 __attribute__((aligned(2), packed)); char d; }|4/2|c@0 b@16 d@24",
        "|struct { char c; int b : 4 __attribute__((aligned(8))) __attribute__((packed)); char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int b : 4 __attribute__((mode(DI))); char d; }|8/8|c@0 b@8 d@16",
        "|struct { char c; int b : 30 __attribute__((aligned(2))); char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; int a : 4; int b : 4 __attribute__((aligned(1))); }|4/4|c@0 a@8 b@16",
        "|struct { char c; long long b : 40 __attribute__((aligned(16))); char d; }|32/16|c@0 b@128 d@168",
        "|union { char c; int b : 4 __attribute__((aligned(8))); }|8/8|c@0 b@0",
        "|union { char c; int b : 12 __attribute__((packed)); }|2/1|c@0 b@0",
        "|struct { char c; __attribute__((aligned(8))) int b : 4, e : 4; char d; }|24/8|c@0 b@64 e@128 d@136",
        "|struct { char c; int __attribute__((aligned(8))) b : 4; char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int a : 4; __attribute__((aligned(4))) int b : 4; char d; }|8/4|c@0 a@8 b@32 d@40",
        "|struct { char c; int : 4 __attribute__((aligned(8))); char d; }|10/1|c@0 d@72",
        "|struct { char c; __attribute__((aligned(8))) int : 4, : 4; char d; }|18/1|c@0 d@136",
        "|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|9/1|c@0 d@64",
        "|struct { char c; int a : 4; int : 0 __attribute__((aligned(8))); char d; }|12/4|c@0 a@8 d@64",
        "|struct { char c; int a : 4; int : 30 __attribute__((aligned(8))); char d; }|16/4|c@0 a@8 d@96",
        "|struct { char c; int : 30 __attribute__((packed)); char d; }|6/1|c@0 d@40",
        "|struct { char c; short a : 4; int : 4 __attribute__((aligned(4))); char d; }|6/2|c@0 a@8 d@40",
        "|union { char c; int : 4 __attribute__((aligned(8))); }|1/1|c@0",
        "|struct __attribute__((packed)) { char c; int b : 30 __attribute__((aligned(2))); char d; }|8/2|c@0 b@16 d@48",
        "|struct __attribute__((packed)) { char c; int : 4 __attribute__((aligned(4))); char d; }|6/1|c@0 d@40",
        "1|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|3/1|c@0 b@8 d@16",
        "2|struct { char c; int a : 4; int b : 4 __attribute__((aligned(8))); char d; }|4/2|c@0 a@8 b@16 d@24",
        "4|struct { char c; char b : 4 __attribute__((aligned(8))); char d; }|8/4|c@0 b@32 d@40",
        "4|struct { char c; char b : 4 __attribute__((aligned(2))); char d; }|4/2|c@0 b@16 d@24",
        "4|struct { char c; char : 4 __attribute__((aligned(8))); char d; }|6/1|c@0 d@40",
        "2|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|9/1|c@0 d@64",
        "|union __attribute__((packed)) { char c; int : 4 __attribute__((aligned(8))); }|1/1|c@0",
        "|union __attribute__((packed)) { char c; int b : 4 __attribute__((aligned(8))); }|8/8|c@0 b@0",
    ];
    const LINUX_AARCH64: &[&str] = &[
        "|struct { int b : 4 __attribute__((aligned(8))); }|8/8|b@0",
        "|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int b : 4 __attribute__((deprecated)); char d; }|4/4|c@0 b@8 d@16",
        "|struct { char c; int b : 4 __attribute__((aligned(8))), e : 4; char d; }|16/8|c@0 b@64 e@68 d@72",
        "|struct { char c; int b : 4 __attribute__((aligned(16))), e : 4 __attribute__((aligned(2))); char d; }|32/16|c@0 b@128 e@144 d@152",
        "|struct { char c; int b : 30 __attribute__((packed)); char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; long long b : 40 __attribute__((packed)), e : 30; char d; }|16/8|c@0 b@8 e@64 d@96",
        "|struct { char c; int b : 4 __attribute__((aligned(2), packed)); char d; }|4/2|c@0 b@16 d@24",
        "|struct { char c; int b : 4 __attribute__((aligned(8))) __attribute__((packed)); char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int b : 4 __attribute__((mode(DI))); char d; }|8/8|c@0 b@8 d@16",
        "|struct { char c; int b : 30 __attribute__((aligned(2))); char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; int a : 4; int b : 4 __attribute__((aligned(1))); }|4/4|c@0 a@8 b@16",
        "|struct { char c; long long b : 40 __attribute__((aligned(16))); char d; }|32/16|c@0 b@128 d@168",
        "|union { char c; int b : 4 __attribute__((aligned(8))); }|8/8|c@0 b@0",
        "|union { char c; int b : 12 __attribute__((packed)); }|2/1|c@0 b@0",
        "|struct { char c; __attribute__((aligned(8))) int b : 4, e : 4; char d; }|24/8|c@0 b@64 e@128 d@136",
        "|struct { char c; int __attribute__((aligned(8))) b : 4; char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int a : 4; __attribute__((aligned(4))) int b : 4; char d; }|8/4|c@0 a@8 b@32 d@40",
        "|struct { char c; int : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 d@72",
        "|struct { char c; __attribute__((aligned(8))) int : 4, : 4; char d; }|24/8|c@0 d@136",
        "|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|16/8|c@0 d@64",
        "|struct { char c; int a : 4; int : 0 __attribute__((aligned(8))); char d; }|16/8|c@0 a@8 d@64",
        "|struct { char c; int a : 4; int : 30 __attribute__((aligned(8))); char d; }|16/8|c@0 a@8 d@96",
        "|struct { char c; int : 30 __attribute__((packed)); char d; }|6/1|c@0 d@40",
        "|struct { char c; short a : 4; int : 4 __attribute__((aligned(4))); char d; }|8/4|c@0 a@8 d@40",
        "|union { char c; int : 4 __attribute__((aligned(8))); }|8/8|c@0",
        "|struct __attribute__((packed)) { char c; int b : 30 __attribute__((aligned(2))); char d; }|8/2|c@0 b@16 d@48",
        "|struct __attribute__((packed)) { char c; int : 4 __attribute__((aligned(4))); char d; }|8/4|c@0 d@40",
        "1|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|3/1|c@0 b@8 d@16",
        "2|struct { char c; int a : 4; int b : 4 __attribute__((aligned(8))); char d; }|4/2|c@0 a@8 b@16 d@24",
        "4|struct { char c; char b : 4 __attribute__((aligned(8))); char d; }|8/4|c@0 b@32 d@40",
        "4|struct { char c; char b : 4 __attribute__((aligned(2))); char d; }|4/2|c@0 b@16 d@24",
        "4|struct { char c; char : 4 __attribute__((aligned(8))); char d; }|8/4|c@0 d@40",
        "2|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|16/8|c@0 d@64",
        "|union __attribute__((packed)) { char c; int : 4 __attribute__((aligned(8))); }|8/8|c@0",
        "|union __attribute__((packed)) { char c; int b : 4 __attribute__((aligned(8))); }|8/8|c@0 b@0",
    ];
    const MACOS: &[&str] = &[
        "|struct { int b : 4 __attribute__((aligned(8))); }|8/8|b@0",
        "|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int b : 4 __attribute__((deprecated)); char d; }|4/4|c@0 b@8 d@16",
        "|struct { char c; int b : 4 __attribute__((aligned(8))), e : 4; char d; }|16/8|c@0 b@64 e@68 d@72",
        "|struct { char c; int b : 4 __attribute__((aligned(16))), e : 4 __attribute__((aligned(2))); char d; }|32/16|c@0 b@128 e@144 d@152",
        "|struct { char c; int b : 30 __attribute__((packed)); char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; long long b : 40 __attribute__((packed)), e : 30; char d; }|16/8|c@0 b@8 e@64 d@96",
        "|struct { char c; int b : 4 __attribute__((aligned(2), packed)); char d; }|4/2|c@0 b@16 d@24",
        "|struct { char c; int b : 4 __attribute__((aligned(8))) __attribute__((packed)); char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int b : 4 __attribute__((mode(DI))); char d; }|8/8|c@0 b@8 d@16",
        "|struct { char c; int b : 30 __attribute__((aligned(2))); char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; int a : 4; int b : 4 __attribute__((aligned(1))); }|4/4|c@0 a@8 b@16",
        "|struct { char c; long long b : 40 __attribute__((aligned(16))); char d; }|32/16|c@0 b@128 d@168",
        "|union { char c; int b : 4 __attribute__((aligned(8))); }|8/8|c@0 b@0",
        "|union { char c; int b : 12 __attribute__((packed)); }|2/1|c@0 b@0",
        "|struct { char c; __attribute__((aligned(8))) int b : 4, e : 4; char d; }|24/8|c@0 b@64 e@128 d@136",
        "|struct { char c; int __attribute__((aligned(8))) b : 4; char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; int a : 4; __attribute__((aligned(4))) int b : 4; char d; }|8/4|c@0 a@8 b@32 d@40",
        "|struct { char c; int : 4 __attribute__((aligned(8))); char d; }|10/1|c@0 d@72",
        "|struct { char c; __attribute__((aligned(8))) int : 4, : 4; char d; }|18/1|c@0 d@136",
        "|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|9/1|c@0 d@64",
        "|struct { char c; int a : 4; int : 0 __attribute__((aligned(8))); char d; }|12/4|c@0 a@8 d@64",
        "|struct { char c; int a : 4; int : 30 __attribute__((aligned(8))); char d; }|16/4|c@0 a@8 d@96",
        "|struct { char c; int : 30 __attribute__((packed)); char d; }|6/1|c@0 d@40",
        "|struct { char c; short a : 4; int : 4 __attribute__((aligned(4))); char d; }|6/2|c@0 a@8 d@40",
        "|union { char c; int : 4 __attribute__((aligned(8))); }|1/1|c@0",
        "|struct __attribute__((packed)) { char c; int b : 30 __attribute__((aligned(2))); char d; }|8/2|c@0 b@16 d@48",
        "|struct __attribute__((packed)) { char c; int : 4 __attribute__((aligned(4))); char d; }|6/1|c@0 d@40",
        "1|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|3/1|c@0 b@8 d@16",
        "2|struct { char c; int a : 4; int b : 4 __attribute__((aligned(8))); char d; }|4/2|c@0 a@8 b@12 d@16",
        "4|struct { char c; char b : 4 __attribute__((aligned(8))); char d; }|4/4|c@0 b@8 d@16",
        "4|struct { char c; char b : 4 __attribute__((aligned(2))); char d; }|4/2|c@0 b@16 d@24",
        "4|struct { char c; char : 4 __attribute__((aligned(8))); char d; }|3/1|c@0 d@16",
        "2|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|9/1|c@0 d@64",
        "|union __attribute__((packed)) { char c; int : 4 __attribute__((aligned(8))); }|1/1|c@0",
        "|union __attribute__((packed)) { char c; int b : 4 __attribute__((aligned(8))); }|8/8|c@0 b@0",
    ];
    const MS: &[&str] = &[
        "|struct { int b : 4 __attribute__((aligned(8))); }|8/8|b@0",
        "|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 b@64 d@96",
        "|struct { char c; int b : 4 __attribute__((deprecated)); char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; int b : 4 __attribute__((aligned(8))), e : 4; char d; }|16/8|c@0 b@64 e@68 d@96",
        "|struct { char c; int b : 4 __attribute__((aligned(16))), e : 4 __attribute__((aligned(2))); char d; }|32/16|c@0 b@128 e@132 d@160",
        "|struct { char c; int b : 30 __attribute__((packed)); char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; long long b : 40 __attribute__((packed)), e : 30; char d; }|32/8|c@0 b@8 e@128 d@192",
        "|struct { char c; int b : 4 __attribute__((aligned(2), packed)); char d; }|8/2|c@0 b@16 d@48",
        "|struct { char c; int b : 4 __attribute__((aligned(8))) __attribute__((packed)); char d; }|16/8|c@0 b@64 d@96",
        "|struct { char c; int b : 4 __attribute__((mode(DI))); char d; }|24/8|c@0 b@64 d@128",
        "|struct { char c; int b : 30 __attribute__((aligned(2))); char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; int a : 4; int b : 4 __attribute__((aligned(1))); }|8/4|c@0 a@32 b@36",
        "|struct { char c; long long b : 40 __attribute__((aligned(16))); char d; }|32/16|c@0 b@128 d@192",
        "|union { char c; int b : 4 __attribute__((aligned(8))); }|4/1|c@0 b@0",
        "|union { char c; int b : 12 __attribute__((packed)); }|4/1|c@0 b@0",
        "|struct { char c; __attribute__((aligned(8))) int b : 4, e : 4; char d; }|16/8|c@0 b@64 e@68 d@96",
        "|struct { char c; int __attribute__((aligned(8))) b : 4; char d; }|16/8|c@0 b@64 d@96",
        "|struct { char c; int a : 4; __attribute__((aligned(4))) int b : 4; char d; }|12/4|c@0 a@32 b@36 d@64",
        "|struct { char c; int : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 d@96",
        "|struct { char c; __attribute__((aligned(8))) int : 4, : 4; char d; }|16/8|c@0 d@96",
        "|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|2/1|c@0 d@8",
        "|struct { char c; int a : 4; int : 0 __attribute__((aligned(8))); char d; }|16/8|c@0 a@32 d@64",
        "|struct { char c; int a : 4; int : 30 __attribute__((aligned(8))); char d; }|16/8|c@0 a@32 d@96",
        "|struct { char c; int : 30 __attribute__((packed)); char d; }|6/1|c@0 d@40",
        "|struct { char c; short a : 4; int : 4 __attribute__((aligned(4))); char d; }|12/4|c@0 a@16 d@64",
        "|union { char c; int : 4 __attribute__((aligned(8))); }|4/1|c@0",
        "|struct __attribute__((packed)) { char c; int b : 30 __attribute__((aligned(2))); char d; }|8/2|c@0 b@16 d@48",
        "|struct __attribute__((packed)) { char c; int : 4 __attribute__((aligned(4))); char d; }|12/4|c@0 d@64",
        "1|struct { char c; int b : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 b@64 d@96",
        "2|struct { char c; int a : 4; int b : 4 __attribute__((aligned(8))); char d; }|8/2|c@0 a@16 b@20 d@48",
        "4|struct { char c; char b : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 b@64 d@72",
        "4|struct { char c; char b : 4 __attribute__((aligned(2))); char d; }|4/2|c@0 b@16 d@24",
        "4|struct { char c; char : 4 __attribute__((aligned(8))); char d; }|16/8|c@0 d@72",
        "2|struct { char c; int : 0 __attribute__((aligned(8))); char d; }|2/1|c@0 d@8",
        "|union __attribute__((packed)) { char c; int : 4 __attribute__((aligned(8))); }|4/1|c@0",
        "|union __attribute__((packed)) { char c; int b : 4 __attribute__((aligned(8))); }|4/1|c@0 b@0",
    ];
    layout_rows_hold("", LINUX_X64, &[Target::LinuxX64]);
    layout_rows_hold("", LINUX_AARCH64, &[Target::LinuxAarch64]);
    layout_rows_hold("", MACOS, &[Target::MacOSAarch64]);
    layout_rows_hold("", MS, &[Target::WindowsX64, Target::WindowsAarch64]);
}

/// Under `#pragma pack(N)` a bit-field raises its aggregate to the smaller of
/// N and its type's alignment, `packed` or not, while `packed` still places it
/// at the next bit; an unnamed one does so where the target aligns to unnamed
/// bit-fields. The rows are clang 21's for x86_64-linux-gnu, which Apple
/// clang 21 and clang 21 give for arm64-apple-macos and wasm32-wasi too, for
/// aarch64-linux-gnu, and for both windows-msvc triples.
#[test]
fn packed_bitfields_under_pragma_pack_align_their_aggregate_to_the_pack_value() {
    use crate::Target;
    const SYSV: &[&str] = &[
        "2|struct { long long m : 42 __attribute__((packed)); char c[3]; }|10/2|m@0 c[0]@48 c[2]@64",
        "2|struct __attribute__((packed)) { long long m : 42; char c; }|8/2|m@0 c@48",
        "2|struct { long long m : 42; char c[3]; } __attribute__((packed))|10/2|m@0 c[0]@48 c[2]@64",
        "2|struct { char x; long long m : 42 __attribute__((packed)); }|8/2|x@0 m@8",
        "4|struct { long long m : 42 __attribute__((packed)); char c; }|8/4|m@0 c@48",
        "4|struct { char x; int m : 20 __attribute__((packed)); char c; }|8/4|x@0 m@8 c@32",
        "2|struct { short a : 12 __attribute__((packed)); long long b : 8 __attribute__((packed)); char c; }|4/2|a@0 b@12 c@24",
        "1|struct { long long m : 42 __attribute__((packed)); char c; }|7/1|m@0 c@48",
        "8|struct { char c; short m : 12 __attribute__((packed)); }|4/2|c@0 m@8",
        "16|struct { char c; long long m : 42 __attribute__((packed)); }|8/8|c@0 m@8",
        "2|union { long long m : 42 __attribute__((packed)); char c; }|6/2|m@0 c@0",
        "2|union __attribute__((packed)) { long long m : 42; char c; }|6/2|m@0 c@0",
        "2|struct { _Alignas(4) char x; long long m : 42 __attribute__((packed)); }|8/2|x@0 m@8",
        "2|struct __attribute__((aligned(8))) { long long m : 42 __attribute__((packed)); char c; }|8/8|m@0 c@48",
        "2|struct { long long m : 42 __attribute__((packed, aligned(4))); char c; }|8/2|m@0 c@48",
        "2|struct { char c; struct { long long m : 42 __attribute__((packed)); char d; } n; }|10/2|c@0 n.m@16 n.d@64",
        "|struct { char c; struct { long long m : 42 __attribute__((packed)); char d; } n; }|8/1|c@0 n.m@8 n.d@56",
        "2|struct { long long m : 42 __attribute__((packed)); char c; } __attribute__((aligned(4)))|8/4|m@0 c@48",
        "2|struct { char c; long long m : 42 __attribute__((packed)); long long e : 20; char d; }|10/2|c@0 m@8 e@50 d@72",
    ];
    const X64: &[&str] = &[
        "2|struct { char c; long long m : 4 __attribute__((packed)); int : 0; char d; }|6/2|c@0 m@8 d@32",
        "2|struct { char c; long long : 12 __attribute__((packed)); char d; }|4/1|c@0 d@24",
        "2|struct __attribute__((packed)) { char c; long long : 12; char d; }|4/1|c@0 d@24",
        "2|struct { char c; long long : 0; long long m : 4 __attribute__((packed)); char d; }|10/2|c@0 m@64 d@72",
    ];
    const AARCH64: &[&str] = &[
        "2|struct { char c; long long m : 4 __attribute__((packed)); int : 0; char d; }|8/4|c@0 m@8 d@32",
        "2|struct { char c; long long : 12 __attribute__((packed)); char d; }|4/2|c@0 d@24",
        "2|struct __attribute__((packed)) { char c; long long : 12; char d; }|4/2|c@0 d@24",
        "2|struct { char c; long long : 0; long long m : 4 __attribute__((packed)); char d; }|16/8|c@0 m@64 d@72",
    ];
    const MS: &[&str] = &[
        "2|struct { long long m : 42 __attribute__((packed)); char c[3]; }|11/1|m@0 c[0]@64 c[2]@80",
        "2|struct __attribute__((packed)) { long long m : 42; char c; }|9/1|m@0 c@64",
        "2|struct { long long m : 42; char c[3]; } __attribute__((packed))|11/1|m@0 c[0]@64 c[2]@80",
        "2|struct { char x; long long m : 42 __attribute__((packed)); }|9/1|x@0 m@8",
        "4|struct { long long m : 42 __attribute__((packed)); char c; }|9/1|m@0 c@64",
        "4|struct { char x; int m : 20 __attribute__((packed)); char c; }|6/1|x@0 m@8 c@40",
        "2|struct { short a : 12 __attribute__((packed)); long long b : 8 __attribute__((packed)); char c; }|11/1|a@0 b@16 c@80",
        "1|struct { long long m : 42 __attribute__((packed)); char c; }|9/1|m@0 c@64",
        "8|struct { char c; short m : 12 __attribute__((packed)); }|3/1|c@0 m@8",
        "16|struct { char c; long long m : 42 __attribute__((packed)); }|9/1|c@0 m@8",
        "2|union { long long m : 42 __attribute__((packed)); char c; }|8/1|m@0 c@0",
        "2|union __attribute__((packed)) { long long m : 42; char c; }|8/1|m@0 c@0",
        "2|struct { char c; long long m : 4 __attribute__((packed)); int : 0; char d; }|12/2|c@0 m@8 d@80",
        "2|struct { char c; long long : 12 __attribute__((packed)); char d; }|10/1|c@0 d@72",
        "2|struct __attribute__((packed)) { char c; long long : 12; char d; }|10/1|c@0 d@72",
        "2|struct { char c; long long : 0; long long m : 4 __attribute__((packed)); char d; }|10/1|c@0 m@8 d@72",
        "2|struct { _Alignas(4) char x; long long m : 42 __attribute__((packed)); }|12/4|x@0 m@8",
        "2|struct __attribute__((aligned(8))) { long long m : 42 __attribute__((packed)); char c; }|16/8|m@0 c@64",
        "2|struct { long long m : 42 __attribute__((packed, aligned(4))); char c; }|12/4|m@0 c@64",
        "2|struct { char c; struct { long long m : 42 __attribute__((packed)); char d; } n; }|10/1|c@0 n.m@8 n.d@72",
        "|struct { char c; struct { long long m : 42 __attribute__((packed)); char d; } n; }|10/1|c@0 n.m@8 n.d@72",
        "2|struct { long long m : 42 __attribute__((packed)); char c; } __attribute__((aligned(4)))|12/4|m@0 c@64",
        "2|struct { char c; long long m : 42 __attribute__((packed)); long long e : 20; char d; }|10/1|c@0 m@8 e@50 d@72",
    ];
    let x64 = [Target::LinuxX64, Target::MacOSAarch64, Target::Wasm32Wasi];
    layout_rows_hold(
        "",
        SYSV,
        &[x64.as_slice(), &[Target::LinuxAarch64]].concat(),
    );
    layout_rows_hold("", X64, &x64);
    layout_rows_hold("", AARCH64, &[Target::LinuxAarch64]);
    layout_rows_hold("", MS, &[Target::WindowsX64, Target::WindowsAarch64]);
}

/// A bit-field takes its declared type's alignment, a typedef's included,
/// raised or lowered in the GNU C layout and raised in the MS one. The rows
/// are gcc 16's for Linux, Apple clang 21's for macOS, and on the PE targets
/// cl.exe's on both boxes where it takes the spelling, else clang 21's.
#[test]
fn a_bitfield_takes_its_declared_types_alignment() {
    use crate::Target;
    const DECLS: &str = "\
         typedef int a8 __attribute__((aligned(8)));\n\
         typedef int a2 __attribute__((aligned(2)));\n\
         typedef int a1 __attribute__((aligned(1)));\n\
         typedef long long l4 __attribute__((aligned(4)));\n\
         typedef short s8 __attribute__((aligned(8)));\n\
         typedef char c4 __attribute__((aligned(4)));\n\
         typedef unsigned a16u __attribute__((aligned(16)));\n\
         struct Q { char c; a8 b : 3; };\n\
         #pragma pack(push, 1)\n\
         struct P1 { char c; a8 b : 3; char d; };\n\
         #pragma pack(pop)\n";
    const LINUX_X64: &[&str] = &[
        "|struct { char c; a8 b : 3; }|16/8|c@0 b@64",
        "|struct { char c; a8 b : 3; char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; a1 b : 3; }|2/1|c@0 b@8",
        "|struct { char c; a1 b : 30; char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; a2 b : 20; char d; }|6/2|c@0 b@8 d@32",
        "|struct { char c; l4 b : 40; char d; }|8/4|c@0 b@8 d@48",
        "|struct { char c; s8 b : 4; char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; c4 b : 4; char d; }|8/4|c@0 b@32 d@40",
        "|struct { char c; a8 b : 3, e : 30; char d; }|24/8|c@0 b@64 e@128 d@160",
        "|struct { int a : 20; a8 b : 20; }|16/8|a@0 b@64",
        "|struct { char c; a8 : 3; char d; }|10/1|c@0 d@72",
        "|struct { char c; a8 : 0; char d; }|9/1|c@0 d@64",
        "|union { char c; a8 b : 3; }|8/8|c@0 b@0",
        "|struct __attribute__((packed)) { char c; a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "1|struct { char c; a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; a1 b : 3; int e : 4; }|4/4|c@0 b@8 e@11",
        "|struct { char c; a16u b : 4; char d; }|32/16|c@0 b@128 d@136",
        "|struct { char c; a8 b : 3; a8 e : 3; }|24/8|c@0 b@64 e@128",
        "|struct { char c; a1 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; __attribute__((packed)) a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; a8 b : 3 __attribute__((packed)); char d; }|3/1|c@0 b@8 d@16",
        "2|struct { char c; a8 b : 3; char d; }|4/2|c@0 b@8 d@16",
        "|struct { char c; a1 : 0; char d; }|2/1|c@0 d@8",
        "|struct { char c; l4 : 0; char d; }|5/1|c@0 d@32",
        "|struct { char c; a1 : 3; char d; }|3/1|c@0 d@16",
        "|struct { char c; l4 : 3; char d; }|3/1|c@0 d@16",
        "|union { char c; a1 b : 3; }|1/1|c@0 b@0",
        "|union { char c; l4 b : 40; }|8/4|c@0 b@0",
        "|struct { char c; a1 b : 3; a1 e : 30; }|6/1|c@0 b@8 e@16",
        "|struct { short s; a2 b : 20; a2 e : 20; }|8/2|s@0 b@16 e@36",
        "|struct { char c; c4 : 4; char d; }|6/1|c@0 d@40",
        "|struct { char c; s8 : 0; char d; }|9/1|c@0 d@64",
    ];
    const LINUX_AARCH64: &[&str] = &[
        "|struct { char c; a8 b : 3; }|16/8|c@0 b@64",
        "|struct { char c; a8 b : 3; char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; a1 b : 3; }|2/1|c@0 b@8",
        "|struct { char c; a1 b : 30; char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; a2 b : 20; char d; }|6/2|c@0 b@8 d@32",
        "|struct { char c; l4 b : 40; char d; }|8/4|c@0 b@8 d@48",
        "|struct { char c; s8 b : 4; char d; }|16/8|c@0 b@64 d@72",
        "|struct { char c; c4 b : 4; char d; }|8/4|c@0 b@32 d@40",
        "|struct { char c; a8 b : 3, e : 30; char d; }|24/8|c@0 b@64 e@128 d@160",
        "|struct { int a : 20; a8 b : 20; }|16/8|a@0 b@64",
        "|struct { char c; a8 : 3; char d; }|16/8|c@0 d@72",
        "|struct { char c; a8 : 0; char d; }|16/8|c@0 d@64",
        "|union { char c; a8 b : 3; }|8/8|c@0 b@0",
        "|struct __attribute__((packed)) { char c; a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "1|struct { char c; a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; a1 b : 3; int e : 4; }|4/4|c@0 b@8 e@11",
        "|struct { char c; a16u b : 4; char d; }|32/16|c@0 b@128 d@136",
        "|struct { char c; a8 b : 3; a8 e : 3; }|24/8|c@0 b@64 e@128",
        "|struct { char c; a1 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; __attribute__((packed)) a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; a8 b : 3 __attribute__((packed)); char d; }|3/1|c@0 b@8 d@16",
        "2|struct { char c; a8 b : 3; char d; }|4/2|c@0 b@8 d@16",
        "|struct { char c; a1 : 0; char d; }|2/1|c@0 d@8",
        "|struct { char c; l4 : 0; char d; }|8/4|c@0 d@32",
        "|struct { char c; a1 : 3; char d; }|3/1|c@0 d@16",
        "|struct { char c; l4 : 3; char d; }|4/4|c@0 d@16",
        "|union { char c; a1 b : 3; }|1/1|c@0 b@0",
        "|union { char c; l4 b : 40; }|8/4|c@0 b@0",
        "|struct { char c; a1 b : 3; a1 e : 30; }|6/1|c@0 b@8 e@16",
        "|struct { short s; a2 b : 20; a2 e : 20; }|8/2|s@0 b@16 e@36",
        "|struct { char c; c4 : 4; char d; }|8/4|c@0 d@40",
        "|struct { char c; s8 : 0; char d; }|16/8|c@0 d@64",
    ];
    const MACOS: &[&str] = &[
        "|struct { char c; a8 b : 3; }|8/8|c@0 b@8",
        "|struct { char c; a8 b : 3; char d; }|8/8|c@0 b@8 d@16",
        "|struct { char c; a1 b : 3; }|2/1|c@0 b@8",
        "|struct { char c; a1 b : 30; char d; }|6/1|c@0 b@8 d@40",
        "|struct { char c; a2 b : 20; char d; }|6/2|c@0 b@8 d@32",
        "|struct { char c; l4 b : 40; char d; }|8/4|c@0 b@8 d@48",
        "|struct { char c; s8 b : 4; char d; }|8/8|c@0 b@8 d@16",
        "|struct { char c; c4 b : 4; char d; }|8/4|c@0 b@32 d@40",
        "|struct { char c; a8 b : 3, e : 30; char d; }|16/8|c@0 b@8 e@64 d@96",
        "|struct { int a : 20; a8 b : 20; }|16/8|a@0 b@64",
        "|struct { char c; a8 : 3; char d; }|3/1|c@0 d@16",
        "|struct { char c; a8 : 0; char d; }|9/1|c@0 d@64",
        "|union { char c; a8 b : 3; }|8/8|c@0 b@0",
        "|struct __attribute__((packed)) { char c; a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "1|struct { char c; a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; a1 b : 3; int e : 4; }|4/4|c@0 b@8 e@11",
        "|struct { char c; a16u b : 4; char d; }|16/16|c@0 b@8 d@16",
        "|struct { char c; a8 b : 3; a8 e : 3; }|8/8|c@0 b@8 e@11",
        "|struct { char c; a1 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; __attribute__((packed)) a8 b : 3; char d; }|3/1|c@0 b@8 d@16",
        "|struct { char c; a8 b : 3 __attribute__((packed)); char d; }|3/1|c@0 b@8 d@16",
        "2|struct { char c; a8 b : 3; char d; }|4/2|c@0 b@8 d@16",
        "|struct { char c; a1 : 0; char d; }|2/1|c@0 d@8",
        "|struct { char c; l4 : 0; char d; }|5/1|c@0 d@32",
        "|struct { char c; a1 : 3; char d; }|3/1|c@0 d@16",
        "|struct { char c; l4 : 3; char d; }|3/1|c@0 d@16",
        "|union { char c; a1 b : 3; }|1/1|c@0 b@0",
        "|union { char c; l4 b : 40; }|8/4|c@0 b@0",
        "|struct { char c; a1 b : 3; a1 e : 30; }|6/1|c@0 b@8 e@16",
        "|struct { short s; a2 b : 20; a2 e : 20; }|8/2|s@0 b@16 e@36",
        "|struct { char c; c4 : 4; char d; }|6/1|c@0 d@40",
        "|struct { char c; s8 : 0; char d; }|9/1|c@0 d@64",
    ];
    const MS: &[&str] = &[
        "|struct { char c; a8 b : 3; }|16/8|c@0 b@64",
        "|struct { char c; a8 b : 3; char d; }|16/8|c@0 b@64 d@96",
        "|struct { char c; a1 b : 3; }|8/4|c@0 b@32",
        "|struct { char c; a1 b : 30; char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; a2 b : 20; char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; l4 b : 40; char d; }|24/8|c@0 b@64 d@128",
        "|struct { char c; s8 b : 4; char d; }|16/8|c@0 b@64 d@80",
        "|struct { char c; c4 b : 4; char d; }|8/4|c@0 b@32 d@40",
        "|struct { char c; a8 b : 3, e : 30; char d; }|24/8|c@0 b@64 e@128 d@160",
        "|struct { int a : 20; a8 b : 20; }|16/8|a@0 b@64",
        "|struct { char c; a8 : 3; char d; }|16/8|c@0 d@96",
        "|struct { char c; a8 : 0; char d; }|2/1|c@0 d@8",
        "|union { char c; a8 b : 3; }|4/1|c@0 b@0",
        "|struct __attribute__((packed)) { char c; a8 b : 3; char d; }|16/8|c@0 b@64 d@96",
        "1|struct { char c; a8 b : 3; char d; }|13/8|c@0 b@64 d@96",
        "|struct { char c; a1 b : 3; int e : 4; }|8/4|c@0 b@32 e@35",
        "|struct { char c; a16u b : 4; char d; }|32/16|c@0 b@128 d@160",
        "|struct { char c; a8 b : 3; a8 e : 3; }|16/8|c@0 b@64 e@67",
        "|struct { char c; a1 b : 3; char d; }|12/4|c@0 b@32 d@64",
        "|struct { char c; __attribute__((packed)) a8 b : 3; char d; }|16/8|c@0 b@64 d@96",
        "|struct { char c; a8 b : 3 __attribute__((packed)); char d; }|16/8|c@0 b@64 d@96",
        "2|struct { char c; a8 b : 3; char d; }|14/8|c@0 b@64 d@96",
        "|struct { char c; a1 : 0; char d; }|2/1|c@0 d@8",
        "|struct { char c; l4 : 0; char d; }|2/1|c@0 d@8",
        "|struct { char c; a1 : 3; char d; }|12/4|c@0 d@64",
        "|struct { char c; l4 : 3; char d; }|24/8|c@0 d@128",
        "|union { char c; a1 b : 3; }|4/1|c@0 b@0",
        "|union { char c; l4 b : 40; }|8/1|c@0 b@0",
        "|struct { char c; a1 b : 3; a1 e : 30; }|12/4|c@0 b@32 e@64",
        "|struct { short s; a2 b : 20; a2 e : 20; }|12/4|s@0 b@32 e@64",
        "|struct { char c; c4 : 4; char d; }|8/4|c@0 d@40",
        "|struct { char c; s8 : 0; char d; }|2/1|c@0 d@8",
        "2|struct { char c; struct Q q; }|18/2|c@0 q.c@16",
        "1|struct { char c; struct Q q; }|17/1|c@0 q.c@8",
        "2|struct { char c; struct P1 p; }|16/2|c@0 p.c@16",
        "|struct { struct P1 p[2]; }|32/8|p[1].c@104 p[1].d@200",
    ];
    // clang for the windows-msvc triples pads these to the alignment, where
    // cl.exe pads to the pack value; the rows above are cl.exe's.
    const CLANG_MSVC_DIFFERS: &[&str] = &[
        "1|struct { char c; a8 b : 3; char d; }|16/8|c@0 b@64 d@96",
        "2|struct { char c; a8 b : 3; char d; }|16/8|c@0 b@64 d@96",
        "2|struct { char c; struct P1 p; }|18/2|c@0 p.c@16",
        "|struct { struct P1 p[2]; }|32/8|p[1].c@128 p[1].d@224",
    ];
    layout_rows_hold(DECLS, LINUX_X64, &[Target::LinuxX64]);
    layout_rows_hold(DECLS, LINUX_AARCH64, &[Target::LinuxAarch64]);
    layout_rows_hold(DECLS, MACOS, &[Target::MacOSAarch64]);
    layout_rows_hold(DECLS, MS, &[Target::WindowsX64, Target::WindowsAarch64]);
    for row in CLANG_MSVC_DIFFERS {
        let decl = row.rsplitn(3, '|').nth(2);
        assert!(
            MS.iter()
                .any(|m| m.rsplitn(3, '|').nth(2) == decl && m != row),
            "{row}"
        );
    }
}

/// The wide storage format round-trips through memory: a value stored
/// into a `long double` object and read back is unchanged, and the
/// object's bytes carry the platform's encoding rather than a binary64
/// in the low half (which every foreign reader would misdecode).
#[cfg(feature = "linker")]
#[test]
fn long_double_storage_round_trips_through_its_abi_format() {
    use super::Vm;
    use crate::Compiler;
    use crate::Target;
    let run = |src: &str, t: Target| -> i64 {
        Vm::new(Compiler::with_target(src.to_string(), t).compile().unwrap())
            .run()
            .unwrap()
    };
    let round_trip = "int main(void){ long double x = 2.5L; double d = (double)x;\n\
                      long double y = (long double)(d + 1.0);\n\
                      return (d == 2.5 && (double)y == 3.5) ? 7 : 0; }";
    for t in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        assert_eq!(run(round_trip, t), 7, "{t:?}: round trip");
    }
    // x87 stores 1.0 as an explicit integer bit (0x8000...) with
    // exponent 0x3FFF; a binary64 in the low half would read 0 there.
    let image = "int main(void){ long double x = 1.0L;\n\
                 unsigned char *b = (unsigned char *)&x;\n\
                 return b[7] + b[8] + b[9]; }";
    assert_eq!(
        run(image, Target::LinuxX64),
        0x80 + 0xff + 0x3f,
        "linux-x64 stores the x87 encoding"
    );
    // A file-scope initializer lands in the same format.
    let global = "long double g = 1.0L;\n\
                  int main(void){ unsigned char *b = (unsigned char *)&g;\n\
                  return b[7] + b[8] + b[9]; }";
    assert_eq!(
        run(global, Target::LinuxX64),
        0x80 + 0xff + 0x3f,
        "a static initializer stores the x87 encoding"
    );
    // binary128 keeps the leading bit implicit, so 1.0 is exponent
    // 0x3fff over a zero significand: only the top two bytes are set.
    let image128 = "int main(void){ long double x = 1.0L;\n\
                    unsigned char *b = (unsigned char *)&x; int i, s = 0;\n\
                    for (i = 0; i < 14; i++) s += b[i];\n\
                    return s * 1000 + b[15] + b[14]; }";
    let global128 = "long double g = 1.0L;\n\
                     int main(void){ unsigned char *b = (unsigned char *)&g;\n\
                     int i, s = 0; for (i = 0; i < 14; i++) s += b[i];\n\
                     return s * 1000 + b[15] + b[14]; }";
    for (src, what) in [(image128, "an automatic"), (global128, "a static")] {
        assert_eq!(
            run(src, Target::LinuxAarch64),
            0x3f + 0xff,
            "linux-aarch64: {what} object stores the binary128 encoding"
        );
    }
    // 2^-1074 is subnormal in binary64 and normal in binary128, so the
    // widening normalizes it: exponent 16383 - 1074 = 0x3bcd.
    let sub = "int main(void){ double d = 5e-324; long double x = d;\n\
               unsigned char *b = (unsigned char *)&x; int i, s = 0;\n\
               for (i = 0; i < 14; i++) s += b[i];\n\
               return s * 100000 + b[15] * 256 + b[14]; }";
    assert_eq!(
        run(sub, Target::LinuxAarch64),
        0x3b * 256 + 0xcd,
        "linux-aarch64: a binary64 subnormal widens to a normal binary128"
    );
}

/// A `long double` parameter reads back what its caller passed on every
/// target, through a register, the stack or `va_arg`.
#[cfg(feature = "linker")]
#[test]
fn long_double_parameters_read_back_what_the_caller_passed() {
    use super::Vm;
    use crate::{Compiler, Target};
    let src = super::load_fixture("long_double_parameter_shapes.c");
    for t in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let program = Compiler::with_target(src.clone(), t).compile().unwrap();
        assert_eq!(Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
}

/// An `L` constant, an arithmetic operation and a conditional with a
/// `long double` operand have type `long double` (C99 6.4.4.2p4,
/// 6.3.1.8p1, 6.5.15p5) on every target, as `_Generic` and `sizeof` see.
#[cfg(feature = "linker")]
#[test]
fn long_double_operands_give_long_double_results() {
    use super::Vm;
    use crate::{Compiler, Target};
    let src = super::load_fixture("long_double_usual_conversions.c");
    for t in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let program = Compiler::with_target(src.clone(), t).compile().unwrap();
        assert_eq!(Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
}

/// A `long double` argument, result, variadic argument and aggregate member
/// crosses a call unchanged on every target, System V's x87 image in memory
/// and `st(0)` included.
#[cfg(feature = "linker")]
#[test]
fn long_double_call_shapes_keep_their_values() {
    use super::Vm;
    use crate::{Compiler, Target};
    let src = super::load_fixture("long_double_call_shapes.c");
    for t in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let program = Compiler::with_target(src.clone(), t).compile().unwrap();
        assert_eq!(Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
}

/// `long double` arithmetic carries the significand of its format: 64 bits
/// for the x87 format, 113 for binary128, 53 where the type is binary64. An
/// integer of up to 64 bits that fits round-trips; next to 1/3, a quarter
/// of its unit in the last place rounds away and two units do not.
#[cfg(feature = "linker")]
#[test]
fn long_double_carries_the_significand_of_its_format() {
    use crate::Target;
    for (target, bits) in [
        (Target::LinuxX64, 64),
        (Target::LinuxAarch64, 113),
        (Target::MacOSAarch64, 53),
        (Target::WindowsX64, 53),
    ] {
        let n = core::cmp::min(bits, 64) - 1;
        let src = format!(
            "int main(void) {{ unsigned long long u = (1ULL << {n}) + 1;\n\
             long double l = (long double)u * 2;\n\
             return ((unsigned long long)(l / 2) == u) + 2 * (l - u - u == 0); }}"
        );
        assert_eq!(super::run_str_for(&src, target), 3, "{target:?} 2^{n}+1");
        let src = format!(
            "int main(void) {{ long double l = 1.0L / 3;\n\
             return (l + 0x1p-{}L == l) + 2 * (l + 0x1p-{bits}L != l); }}",
            bits + 3
        );
        assert_eq!(super::run_str_for(&src, target), 3, "{target:?} 1/3");
    }
}

/// A failed unit's error carries the diagnostics reported before the
/// one that ended it, so a warning ahead of a syntax error is not lost
/// with the sink.
#[test]
fn a_warning_reported_before_a_hard_error_rides_with_it() {
    use crate::badc_codegen::diag::{Code, Level};
    let src = "#pragma frobnicate\nint main(void) { int x = ; return 0; }\n";
    let err = crate::c5::Compiler::new(src.to_string())
        .compile()
        .expect_err("`int x = ;` is a syntax error");
    let reported: Vec<(Code, Level)> = err
        .diagnostics()
        .iter()
        .map(|d| (d.code, d.level))
        .collect();
    let unknown_pragma = Code::from_selector("unknown-pragmas").expect("cataloged");
    assert_eq!(
        reported,
        [
            (unknown_pragma, Level::Warning),
            (Code::SYNTAX, Level::Error)
        ],
        "{err}"
    );
    let text = err.to_string();
    let warning = text
        .find("[-Wunknown-pragmas]")
        .expect("the warning prints");
    let error = text.find("[B2020] [syntax]").expect("the error prints");
    assert!(warning < error, "in the order reported: {text}");
}

/// A `return` that does not fit the function's return type is rejected
/// by C23 6.8.6.4 and every current toolchain; the row is an error the
/// user can lower (`-Wreturn-mismatch`). Lowered, a value
/// returned from a `void` function is evaluated and discarded, and a
/// bare `return` leaves the value indeterminate, as C99 6.9.1p12 does
/// for a closing brace.
#[test]
fn a_return_mismatch_is_an_error_the_user_can_lower() {
    use super::Vm;
    use crate::badc_codegen::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let with_level = |src: &str, level: Level| {
        let mut config = Config::new();
        config.set_level(Code::RETURN_MISMATCH, level);
        Compiler::with_options(
            src.to_string(),
            Target::default_target(),
            CompileOptions::default().with_diag(config),
        )
        .compile()
    };
    for src in [
        "void f(void) { return 1; }\nint main(void) { f(); return 0; }\n",
        "int g(int a) { if (a) return; return 2; }\nint main(void) { return g(0) - 2; }\n",
    ] {
        let err = Compiler::new(src.to_string())
            .compile()
            .expect_err("an error by default");
        assert!(
            err.to_string().contains("error:")
                && err.to_string().contains("[B3026] [-Wreturn-mismatch]"),
            "{err}"
        );
        let lowered = with_level(src, Level::Warning).expect("lowered to a warning");
        let reported: Vec<(Code, Level)> =
            lowered.warnings.iter().map(|d| (d.code, d.level)).collect();
        assert_eq!(reported, [(Code::RETURN_MISMATCH, Level::Warning)]);
        assert_eq!(Vm::new(lowered).run().unwrap(), 0, "the lowered unit runs");
        let silenced = with_level(src, Level::Ignore).expect("silenced");
        assert!(silenced.warnings.is_empty(), "{:?}", silenced.warnings);
    }
}

/// C99 6.5.16.1p1 admits an integer for a pointer, or a pointer for an
/// integer, only as a null pointer constant or a `_Bool` target. Each other
/// exchange -- an argument, an assignment, a static and an automatic
/// initializer, a return, in both directions -- is an error by default under
/// `-Wint-conversion`; `-Wno-error=` and `-fpermissive` lower it and the
/// unit runs, an ignored row reports none.
#[test]
fn int_conversion_is_an_error_the_user_can_lower() {
    use super::Vm;
    use crate::badc_codegen::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let compile = |src: &str, config: Config| {
        let opts = CompileOptions::default().with_diag(config);
        let src = super::with_prelude(src);
        Compiler::with_options(src, Target::default_target(), opts).compile()
    };
    let main = "int main(void) { return 0; }\n";
    for body in [
        "void f(char *s) { (void)s; } void g(void) { f(42); }",
        "void f(int n) { (void)n; } void g(int *p) { f(p); }",
        "void g(int n) { int *q; q = n; (void)q; }",
        "void g(int *p) { int x; x = p; (void)x; }",
        "int *q = 1;",
        "int g; long long q = &g;",
        "void g(int *p) { long x = p; (void)x; }",
        "void g(void) { char *c = 'a'; void (*fp)(void) = 2; (void)c; (void)fp; }",
        "int *g(void) { return 1; }",
        "int g(int *p) { return p; }",
    ] {
        let src = alloc::format!("{body}\n{main}");
        let err = compile(&src, Config::new()).expect_err("an error by default");
        assert!(
            err.to_string().contains("error:") && err.to_string().contains("[B3001]"),
            "{body}: {err}"
        );
        let mut lowered = Config::new();
        lowered.error_for(Code::INT_CONVERSION, false);
        let mut permissive = Config::new();
        permissive.permissive(true);
        for config in [lowered, permissive] {
            let p = compile(&src, config).unwrap_or_else(|e| panic!("{body}: {e}"));
            assert!(
                p.warnings
                    .iter()
                    .any(|w| w.code == Code::INT_CONVERSION && w.level == Level::Warning),
                "{body}: {:?}",
                p.warnings
            );
            assert_eq!(Vm::new(p).run().unwrap(), 0, "{body}: runs");
        }
        let mut ignored = Config::new();
        ignored.set_level(Code::INT_CONVERSION, Level::Ignore);
        let p = compile(&src, ignored).unwrap_or_else(|e| panic!("{body}: {e}"));
        assert!(p.warnings.is_empty(), "{body}: {:?}", p.warnings);
    }
    // Null pointer constants in every spelling, and a `_Bool` target.
    let quiet = "int *a = 0, *b = 0L, *c = '\\0', *d = (1 - 1), *e = (void *)0;\n\
                 int *g(void) { return 0; }\nvoid f(int *p) { (void)p; }\n\
                 _Bool t(int *p) { _Bool b = p; f(0); a = 0; return b; }\n";
    let p = compile(&alloc::format!("{quiet}{main}"), Config::new()).expect("compiles");
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
}

/// C99 6.5.16.1p1, 6.7.5.3p15: a pointer to a function converts as if by
/// assignment -- assigned, initialized at any storage duration or returned
/// -- only to a pointer to a compatible function type; any other is an error
/// the user can lower. A null pointer constant, `void *`, a cast, a type
/// without a prototype beside one whose parameters survive promotion, and a
/// libc binding's approximated type pass.
#[cfg(feature = "headers")]
#[test]
fn an_incompatible_function_pointer_conversion_is_rejected() {
    use crate::badc_codegen::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let decls = "static double d(double x) { return x; }\n\
                 static int i1(int x) { return x; }\n\
                 static int ic(char c) { return c; }\n\
                 static int iv(int x, ...) { return x; }\n\
                 static int kr(a, b) int a, b; { return a + b; }\n\
                 static int (*ret_i(void))(int) { return i1; }\n\
                 typedef int (*fn_t)(int);\n\
                 struct s { int (*m)(int); };\n";
    let with_level = |src: &str, level: Option<Level>| {
        let mut config = Config::new();
        if let Some(level) = level {
            config.set_level(Code::INCOMPATIBLE_POINTER_TYPES, level);
        }
        Compiler::with_options(
            src.to_string(),
            Target::default_target(),
            CompileOptions::default().with_diag(config),
        )
        .compile()
    };
    for (outer, body, text) in [
        (
            "",
            "int (*fp)(int); fp = d;",
            "assignment (lhs=`int (*)(int)`, rhs=`double (*)(double)`)",
        ),
        (
            "",
            "struct s x; x.m = &d;",
            "assignment (lhs=`int (*)(int)`, rhs=`double (*)(double)`)",
        ),
        (
            "",
            "int (*fp)(int), (**pp)(int) = &fp; *pp = ic;",
            "rhs=`int (*)(char)`",
        ),
        (
            "",
            "int (*fp)(int) = d;",
            "initializer (declared=`int (*)(int)`, init=`double (*)(double)`)",
        ),
        (
            "",
            "fn_t fp = iv;",
            "initializer (declared=`int (*)(int)`, init=`int (*)(int, ...)`)",
        ),
        (
            "",
            "int (*fp)() = ic;",
            "initializer (declared=`int (*)()`, init=`int (*)(char)`)",
        ),
        (
            "",
            "int (*(*fp)(void))(double) = ret_i;",
            "init=`int (*(*)(void))(int)`",
        ),
        (
            "",
            "static int (*fp)(int) = d;",
            "initializer (declared=`int (*)(int)`",
        ),
        (
            "int (*gp)(int) = d;\n",
            "",
            "initializer (declared=`int (*)(int)`",
        ),
        ("int (*gp)(int) = &d;\n", "", "init=`double (*)(double)`"),
        (
            "int (*gp)(int) = { (d) };\n",
            "",
            "init=`double (*)(double)`",
        ),
        (
            "static int (*get(void))(int) { return d; }\n",
            "",
            "return (declared=`int (*)(int)`, returned=`double (*)(double)`)",
        ),
    ] {
        let src = format!("{decls}{outer}int main(void) {{ {body} return 0; }}\n");
        let err = with_level(&src, None).expect_err(&src).to_string();
        let prefix = "incompatible function pointer types in ";
        assert!(
            err.contains(prefix) && err.contains(text) && err.contains("[B3029]"),
            "{src}{err}"
        );
        let lowered = with_level(&src, Some(Level::Warning)).expect("lowered to a warning");
        let codes: alloc::vec::Vec<Code> = lowered.warnings.iter().map(|d| d.code).collect();
        assert_eq!(codes, [Code::INCOMPATIBLE_POINTER_TYPES], "{src}");
        let silenced = with_level(&src, Some(Level::Ignore)).expect("silenced");
        assert!(silenced.warnings.is_empty(), "{src}{:?}", silenced.warnings);
    }
    for (outer, body) in [
        ("", "int (*fp)(int) = i1; fp = &i1; fp = *i1; fp = ret_i();"),
        (
            "",
            "int (*fp)() = i1; int (*gp)(int, int) = kr; int (*hp)(double) = kr;",
        ),
        (
            "",
            "int (*fp)(int) = 0; fp = (void *)d; fp = (int (*)(int))d; fp = (fn_t)0;",
        ),
        ("", "struct s x = { i1 }; x.m = (1 ? i1 : 0);"),
        (
            "",
            "static int (*fp)(int) = i1; static int (*gp)(int) = (int (*)(int))d;",
        ),
        ("int f(const int x) { return x; }\n", "int (*fp)(int) = f;"),
        (
            "#include <unistd.h>\n",
            "\n#ifndef _WIN32\nunsigned (*fp)(void) = geteuid; fp = geteuid;\n#endif\n",
        ),
        (
            "static fn_t tab[3] = { i1 };\n",
            "fn_t (*pt)[3] = &tab; fn_t *pe = tab;",
        ),
    ] {
        let src = format!("{decls}{outer}int main(void) {{ {body} return 0; }}\n");
        let program = Compiler::new(src.clone())
            .compile()
            .unwrap_or_else(|e| panic!("{src}{e}"));
        let codes: alloc::vec::Vec<Code> = program.warnings.iter().map(|d| d.code).collect();
        assert!(
            !codes.contains(&Code::INCOMPATIBLE_POINTER_TYPES),
            "{src}{codes:?}"
        );
    }
}

/// The calling convention is part of a function type:
/// a pointer to a function on one converts to a pointer to one on another
/// only by a cast, and `__builtin_types_compatible_p` and `_Generic` tell
/// the two apart. Naming the target's own convention changes no type.
#[test]
fn function_types_on_different_conventions_are_incompatible() {
    use crate::{Compiler, Target};
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let (f, n) = match target {
            Target::WindowsX64 => ("sysv_abi", "ms_abi"),
            _ => ("ms_abi", "sysv_abi"),
        };
        let src = |body: &str| {
            format!(
                "#define F __attribute__(({f}))\n#define N __attribute__(({n}))\n\
                 F int ff(int);\nint pf(int);\nint main(void) {{ {body} return 0; }}\n"
            )
        };
        let foreign = format!("int (__attribute__(({f})) *)(int)");
        for (body, text) in [
            (
                "int (*p)(int) = ff;",
                format!("declared=`int (*)(int)`, init=`{foreign}`"),
            ),
            (
                "int (F *p)(int) = pf;",
                format!("declared=`{foreign}`, init=`int (*)(int)`"),
            ),
            (
                "int (*p)(int); p = &ff;",
                format!("lhs=`int (*)(int)`, rhs=`{foreign}`"),
            ),
            (
                "static int (*q)(int) = (int (F *)(int))0;",
                format!("declared=`int (*)(int)`, init=`{foreign}`"),
            ),
            (
                "static int (*q)(int) = (int (F *)(int))pf;",
                format!("declared=`int (*)(int)`, init=`{foreign}`"),
            ),
            (
                "static int (*hp)(int); static F int (**pp)(int) = &hp;",
                format!("declared=`int (__attribute__(({f})) **)(int)`, init=`int (**)(int)`"),
            ),
        ] {
            let err = Compiler::with_target(src(body), target)
                .compile()
                .map(|_| ());
            let err = err.expect_err(body).to_string();
            assert!(err.contains(&text), "{target:?} {body}: {err}");
        }
        for body in [
            "int (F *p)(int) = ff; int (N *q)(int) = pf; int (*r)(int) = (int (*)(int))ff;",
            "void *v = (void *)ff; int (*q)(int) = v;",
            "static int (F *q)(int) = (int (F *)(int))0; static int (*r)(int) = (int (N *)(int))pf;",
            "_Static_assert(!__builtin_types_compatible_p(int (F *)(int), int (*)(int)), \"\");",
            "_Static_assert(__builtin_types_compatible_p(int (N *)(int), int (*)(int)), \"\");",
            "_Static_assert(_Generic(ff, int (*)(int): 0, default: 1), \"\");",
        ] {
            let compiled = Compiler::with_target(src(body), target).compile();
            assert!(compiled.is_ok(), "{target:?} {body}: {:?}", compiled.err());
        }
    }
}

/// C99 6.3.2.2p1: a `void` expression has no value. Every context that
/// reads one rejects it with the same diagnostic: an argument with or
/// without a parameter type, an initializer, an assignment, a returned
/// value, an operand, a subscript, a cast to a non-`void` type, a
/// controlling expression and a constant expression.
#[test]
fn a_void_value_is_rejected_where_it_is_read() {
    use crate::Compiler;
    let decls = "void f(void);\nint g(int);\nint h();\nint v(int, ...);\n\
                 int (*fp)(int);\nint arr[2];\nstruct S { int a; int b : 3; };\n";
    for body in [
        "int t(void) { return g((void)0); }",
        "int t(void) { return h(f()); }",
        "int t(void) { return v(1, f()); }",
        "int t(void) { return fp(f()); }",
        "int t(void) { int x = f(); return x; }",
        "int t(void) { struct S s = { f() }; return s.a; }",
        "int t(void) { return (int){ f() }; }",
        "int x = (void)0;",
        "int t(void) { int x; x = f(); return x; }",
        "int t(void) { int x = 1; x += f(); return x; }",
        "int t(void) { struct S s; s.b = f(); return s.b; }",
        "int t(void) { return f(); }",
        "int t(int c) { return c ? f() : f(); }",
        "int t(int c) { return c ? f() : 1; }",
        "int t(void) { return (0, f()); }",
        "int t(void) { return ({ f(); }); }",
        "int t(void) { return f() + 1; }",
        "int t(void) { return 1 + f(); }",
        "int t(int c) { return c && f(); }",
        "int t(void) { return -f(); }",
        "int t(void) { return !f(); }",
        "int t(void) { return (long)f(); }",
        "int t(void) { return arr[f()]; }",
        "int t(void) { if (f()) return 1; return 0; }",
        "int t(void) { while (f()) return 1; return 0; }",
        "int t(void) { do {} while (f()); return 0; }",
        "int t(void) { for (; f();) return 1; return 0; }",
        "int t(void) { switch (f()) { default: return 1; } }",
        "int t(void) { return f() ? 1 : 2; }",
        "int t(void) { int a[f()]; return sizeof a; }",
        "int t(void) { return __builtin_expect(f(), 0); }",
        "enum { A = (void)0 };",
    ] {
        let src = format!("{decls}{body}\n");
        let err = Compiler::new(src.clone()).compile().expect_err(&src);
        let text = err.to_string();
        assert!(
            text.contains("error: `void` expression used as a value [B3027] [void-value]"),
            "{src}{text}"
        );
    }
}

/// A context that discards a `void` expression or passes it on unread
/// accepts one: an expression statement, the `?:` arms (one `void` arm
/// makes the result `void`, as in GNU C), both operands of `,`, a cast to
/// `void`, the first and third clauses of `for`, a `return` in a function
/// returning `void`, the operand of `&`, and the unevaluated operands of
/// `sizeof`, `__alignof__`, `typeof`, `_Generic` and the GNU builtins.
#[test]
fn a_void_expression_whose_value_is_not_read_is_accepted() {
    use super::Vm;
    use crate::Compiler;
    let src = "int n;\n\
               void f(void) { n++; }\n\
               void w(void) { return f(); }\n\
               int main(void) {\n\
               \tint c = 1;\n\
               \tf();\n\
               \tc ? f() : (void)0;\n\
               \tc ? f() : 5;\n\
               \t0 ? 5 : f();\n\
               \tf(), f();\n\
               \tint k = (f(), n);\n\
               \tw();\n\
               \t__typeof__(f()) *p = &*(void *)&n;\n\
               \tfor (f(); n < 20; f())\n\
               \t\t;\n\
               \treturn n * 3 + k + (p != 0);\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 20 * 3 + 7 + 1, "{src}");
    for body in [
        "unsigned long t(void) { return sizeof(f()) + __alignof__(f()); }",
        "int t(void) { return _Generic((void)0, default: 1); }",
        "int t(void) { return __builtin_constant_p(f()); }",
        "void t(int x) { __builtin_choose_expr(1, (void)0, x); }",
        "void t(int c) { c && (f(), 1); }",
        "void t(int c) { (void)(c ? f() : 0); }",
    ] {
        let src = format!("void f(void);\n{body}\nint main(void) {{ return 0; }}\n");
        Compiler::new(src.clone()).compile().expect(&src);
    }
}

/// C99 names the operand categories statements and operators take: a scalar
/// controlling expression for `if`, `while`, `do`, `for` and the first
/// operand of `?:`, an integer one for `switch`, scalar operands for a cast
/// to a non-`void` type, an integer subscript, arithmetic operands for unary
/// `+` and `-`, integer ones for `~`, `%`, the shifts and the bitwise
/// operators, and the pointer forms of `+`, `-` and the comparisons.
#[test]
fn an_operand_outside_its_c99_category_is_rejected() {
    use crate::Compiler;
    let decls = "struct S { int a; };\nstruct S s;\ndouble d;\nint *p;\nint arr[2];\n\
                 typedef int v4 __attribute__((vector_size(16)));\nv4 vec;\n";
    let controlling = "[B3028] [controlling-expression]";
    let operands = "[B3020] [invalid-operands]";
    for (body, code, text) in [
        (
            "int t(void) { if (s) return 1; return 0; }",
            controlling,
            "controlling expression of `if` has type `struct S`, not a scalar type",
        ),
        (
            "int t(void) { while (s) return 1; return 0; }",
            controlling,
            "`while`",
        ),
        (
            "int t(void) { do {} while (s); return 0; }",
            controlling,
            "`do`",
        ),
        (
            "int t(void) { for (; s;) return 1; return 0; }",
            controlling,
            "`for`",
        ),
        (
            "int t(void) { if (vec) return 1; return 0; }",
            controlling,
            "not a scalar type",
        ),
        (
            "int t(void) { switch (d) { case 1: return 1; } return 0; }",
            controlling,
            "controlling expression of `switch` has type `double`, not an integer type",
        ),
        (
            "int t(void) { switch (p) { default: return 1; } }",
            controlling,
            "not an integer type",
        ),
        (
            "int t(void) { return s ? 1 : 0; }",
            operands,
            "first operand of `?:` has type `struct S`",
        ),
        (
            "int t(void) { return (int)s; }",
            operands,
            "invalid cast from `struct S` to `int`",
        ),
        (
            "int t(void) { return ((struct S)1).a; }",
            operands,
            "invalid cast from `int` to `struct S`",
        ),
        (
            "int t(void) { return (int *)d != 0; }",
            operands,
            "invalid cast from `double`",
        ),
        (
            "int t(void) { return arr[s]; }",
            operands,
            "array subscript has type `struct S`, not an integer type",
        ),
        (
            "int t(void) { return arr[d]; }",
            operands,
            "array subscript has type `double`",
        ),
        (
            "int t(void) { return -s; }",
            operands,
            "operand of unary `-` has type `struct S`, not an arithmetic type",
        ),
        (
            "long t(void) { return (long)+p; }",
            operands,
            "operand of unary `+`",
        ),
        (
            "int t(void) { return ~d; }",
            operands,
            "operand of unary `~` has type `double`, not an integer type",
        ),
        (
            "int t(void) { return !s; }",
            operands,
            "operand of unary `!`",
        ),
        (
            "int t(void) { return d << 1; }",
            operands,
            "invalid operands to binary `<<` (`double` and `int`)",
        ),
        (
            "long t(void) { return (long)(p * 2); }",
            operands,
            "invalid operands to binary `*`",
        ),
        (
            "long t(void) { return (long)(p + p); }",
            operands,
            "invalid operands to binary `+`",
        ),
        (
            "int t(void) { return p < d; }",
            operands,
            "invalid operands to binary `<`",
        ),
        (
            "int t(void) { return s && 1; }",
            operands,
            "invalid operands to binary `&&`",
        ),
        (
            "int t(void) { int i = 0; i += s; return i; }",
            operands,
            "invalid operands to `+=`",
        ),
        (
            "int t(void) { p *= 2; return 0; }",
            operands,
            "invalid operands to `*=`",
        ),
    ] {
        let src = format!("{decls}{body}\n");
        let err = Compiler::new(src.clone()).compile().expect_err(&src);
        let msg = err.to_string();
        assert!(msg.contains(code) && msg.contains(text), "{src}{msg}");
    }
}

/// The categories admit what C and the GNU extensions allow: pointers,
/// decayed arrays and function designators as conditions and `?:` operands,
/// enumerations, `_Bool`, character constants and `__int128` in `switch`,
/// pointer arithmetic and differences, a statement expression as a
/// condition, a cast to `void`, to the operand's own type or to a union from
/// a member's type, and the GNU vector operators.
#[test]
fn an_operand_inside_its_c99_category_is_accepted() {
    use super::Vm;
    use crate::Compiler;
    let src = "enum E { E0, E1 };\n\
               int f(void) { return 3; }\n\
               int main(void) {\n\
               \tint arr[4] = { 1, 2, 3, 4 }, m[2][3] = { { 0 } };\n\
               \tint *p = arr + 1;\n\
               \tenum E e = E1;\n\
               \t_Bool b = 1;\n\
               \tint n = 0;\n\
               \tif (p && arr && f && m) n += 1;\n\
               \tn += p ? 1 : 0;\n\
               \tswitch (e) { case E1: n += 1; }\n\
               \tswitch (b) { case 1: n += 1; }\n\
               \tswitch ('a') { case 'a': n += 1; }\n\
               \tn += (int)(p - arr) + (int)(&arr[3] - p) % 3;\n\
               \tif (({ int k = n; k; })) n += 1;\n\
               \treturn n;\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 9, "{src}");
    for body in [
        "__int128 big; int t(void) { switch (big) { case 1: return 1; } return 0; }",
        "struct S { int a; }; struct S s; int t(void) { (void)s; return ((struct S)s).a; }",
        "union U { int a; double d; }; double t(double d) { return ((union U)d).d; }",
        "typedef int v4 __attribute__((vector_size(16))); v4 t(v4 v) { return -v + +v + ~v; }",
        "void *t(void *vp) { return vp + 1; }",
        "long t(int *x, int *y) { return (y - x) % 2 + ((y - x) >> 1); }",
        "int t(double d, int *p, int (*fp)(void)) { return d ? !p : fp != 0 && p > 0; }",
    ] {
        let src = format!("{body}\nint main(void) {{ return 0; }}\n");
        Compiler::new(src.clone()).compile().expect(&src);
    }
}

/// C99 6.5.4p2: a cast names `void` or a scalar type, at block and file scope.
#[test]
fn a_cast_to_an_array_or_function_type_is_rejected() {
    use crate::Compiler;
    let array = "cast specifies array type [B3020]";
    let function = "cast specifies function type [B3020]";
    let decls = "typedef int (*FP)(void);\ntypedef int A[2];\nint f(void);\n";
    for (body, text) in [
        ("int t(void) { void *v = (FP[2])0; return v != 0; }", array),
        ("int t(void) { void *v = (A)0; return v != 0; }", array),
        ("unsigned long t(void) { return sizeof((int[2])0); }", array),
        (
            "int t(int n) { void *v = (int[n])0; return v != 0; }",
            array,
        ),
        ("long t(void) { return (long)(int (void))f; }", function),
        ("void *v = (FP[2])0;", array),
        ("void *v = (A)0;", array),
        ("long x = (long)(int[2])0;", array),
        ("int n = sizeof((FP[2])0);", array),
        ("long y = (long)(int (void))f;", function),
        ("void *w = (int (void))f;", function),
    ] {
        let src = format!("{decls}{body}\nint main(void) {{ return 0; }}\n");
        let err = Compiler::new(src.clone()).compile().expect_err(&src);
        assert!(err.to_string().contains(text), "{src}{err}");
    }
    for body in [
        "int t(void) { FP *p = (FP[2]){f, 0}; int *q = (A){1, 2}; return q[1] + (p[1] == 0); }",
        "FP *p = (FP[2]){f, 0};\nint *q = (A){1, 2};",
    ] {
        let src = format!("{decls}{body}\nint main(void) {{ return 0; }}\n");
        Compiler::new(src.clone()).compile().expect(&src);
    }
}

/// C99 6.3.2.3p3, 6.5.15p6: a null pointer constant is valued in its operands' types.
#[test]
fn a_null_pointer_constant_is_valued_in_its_operands_types() {
    use crate::Compiler;
    let src = "extern int *ip;\n\
               #define TYPE_OF(e) __typeof__(1 ? ip : (void *)(e))\n\
               #define IS(t, e, n) _Static_assert(__builtin_types_compatible_p(TYPE_OF(e), t), n);\n\
               IS(void *, -2 < 0xffffffffu, \"1\")\n\
               IS(int *, -4 / 2u - 2147483646u, \"2\")\n\
               IS(int *, -2 < 1u, \"3\")\n\
               IS(int *, (unsigned char)256, \"4\")\n\
               IS(void *, (long long)(unsigned)-1 + 1, \"5\")\n\
               IS(void *, (char *)0, \"6\")\n\
               IS(int *, 0, \"7\")\n\
               _Static_assert(__builtin_types_compatible_p(__typeof__(1 ? (int *)0 : (void *)0), int *), \"8\");\n\
               int main(void) { return 0; }\n";
    Compiler::new(src.to_string())
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn the_address_of_a_function_designator_is_the_function_pointer() {
    // C99 6.5.3.2p3: `&` on an operand of function type yields a pointer
    // to that function -- the same type 6.3.2.1p4 gives the designator
    // itself, which c5's tag encoding already carries. Every
    // as-if-by-assignment context must take it silently.
    let p = compile_str(
        "struct T { int a; };\n\
         typedef struct T *sel_t(int, int);\n\
         struct T *impl(int a, int b) { (void)a; (void)b; return 0; }\n\
         struct C { sel_t *xlate; };\n\
         void take(sel_t *f);\n\
         void member(struct C *c) { c->xlate = &impl; }\n\
         void local(void) { sel_t *p; p = &impl; (void)p; }\n\
         void arg(void) { take(&impl); }\n\
         sel_t *ret(void) { return &impl; }\n\
         void deref(void) { sel_t *p; p = &*impl; (void)p; }\n\
         int main(void) { return 0; }",
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);

    // The address of an OBJECT of function-pointer type still adds a
    // level, and assigning it where the pointer itself belongs violates
    // the constraints of C17 6.5.16.1p1.
    let src = "struct T { int a; };\n\
               typedef struct T *sel_t(int, int);\n\
               void bad(sel_t *v) { sel_t *p; p = &v; (void)p; }\n\
               int main(void) { return 0; }";
    let err = crate::Compiler::new(src.to_string())
        .compile()
        .expect_err(src)
        .to_string();
    assert!(
        err.contains(
            "incompatible function pointer types in assignment \
             (lhs=`struct T* (*)(int, int)`, rhs=`struct T* (**)(int, int)`) [B3029]"
        ),
        "{err}"
    );
}

#[test]
fn the_address_of_a_function_designator_calls_and_compares_as_the_function() {
    use super::Vm;
    use crate::Compiler;
    // The type rule above must not cost the value: `&f`, `f` and `*&f`
    // are the same pointer, and a call through any of them reaches `f`.
    let src = "struct T { int a; };\n\
               typedef struct T *sel_t(int, int);\n\
               static struct T v = { 7 };\n\
               static struct T *impl(int a, int b) { return a > b ? &v : 0; }\n\
               int main(void) {\n\
                 sel_t *p = &impl;\n\
                 int acc = (p == impl) ? 1 : 0;\n\
                 acc = acc * 10 + (((&impl)(2, 1) == &v) ? 1 : 0);\n\
                 acc = acc * 10 + (((*&impl)(2, 1) == &v) ? 1 : 0);\n\
                 sel_t **q = &p;\n\
                 return acc * 10 + ((*q == impl) ? 1 : 0); }";
    let got = Vm::new(Compiler::new(src.to_string()).compile().unwrap())
        .run()
        .unwrap();
    assert_eq!(got, 1111);
}

#[test]
fn typeof_a_dereferenced_function_pointer_names_the_function_type() {
    // C99 6.5.3.2p4: `*` on a pointer to a function designates the
    // function, so `typeof(*p)` is a function type and a `*` in a
    // declarator through the specifier forms the pointer to it rather
    // than adding a level -- the shape a `typeof(*p) *` cast takes over a
    // function-pointer field.
    let p = compile_str(
        "struct T { int a; };\n\
         typedef struct T *sel_t(int, int);\n\
         void one(sel_t *v, sel_t **slot) { *slot = (typeof(*(v)) *)(v); }\n\
         void two(sel_t **slot) { sel_t *l = (typeof(**slot) *)(*slot); (void)l; }\n\
         void decl(sel_t *v) { typeof(*v) *q = v; (void)q; }\n\
         int main(void) { return 0; }",
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);

    // `typeof` of the pointer OBJECT keeps its own level, so the cast
    // below really is a pointer to a function pointer and the assignment
    // violates the constraints of C17 6.5.16.1p1.
    let src = "struct T { int a; };\n\
               typedef struct T *sel_t(int, int);\n\
               void bad(sel_t *v, sel_t **slot) { *slot = (typeof(v) *)(v); }\n\
               int main(void) { return 0; }";
    let err = crate::Compiler::new(src.to_string())
        .compile()
        .expect_err(src)
        .to_string();
    assert!(
        err.contains("incompatible function pointer types in assignment")
            && err.contains("rhs=`struct T* (**)(int, int)`) [B3029]"),
        "{err}"
    );
}

#[test]
fn a_pointer_initializer_folded_from_a_cast_is_not_read_as_an_integer() {
    // C99 6.3.2.3p5 leaves the integer-to-pointer conversion
    // implementation-defined and 6.6p10 lets an implementation accept other
    // forms of constant expression; a cast integer is taken as a static
    // pointer initializer. The check must see the initializer's own type,
    // not one synthesized from the folded value.
    let p = compile_str(
        "struct epitems_head { int x; };\n\
         static struct epitems_head *unactive = (void *) -1L;\n\
         static struct epitems_head *typed = (struct epitems_head *) -1L;\n\
         static char *bytes = (char *) -1L;\n\
         static void *nul = 0;\n\
         static struct epitems_head *nul2 = 0;\n\
         int main(void) { return unactive && typed && bytes && !nul && !nul2 ? 0 : 1; }",
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);

    // A bare non-zero integer is still the 6.5.16.1p1 mismatch, in both
    // the struct-pointer and the scalar-pointer spelling.
    let p = super::compile_str_int_conversion_warnings(
        "struct S { int x; };\n\
         static struct S *bad1 = 5;\n\
         static int *bad2 = 7;\n\
         int main(void) { return 0; }",
    );
    let msgs: alloc::vec::Vec<alloc::string::String> =
        p.warnings.iter().map(|w| w.to_string()).collect();
    let struct_row = msgs.iter().any(|s| {
        s.contains("integer assigned to pointer in initializer") && s.contains("declared=struct S*")
    });
    let scalar_row = msgs.iter().any(|s| {
        s.contains("integer assigned to pointer in initializer") && s.contains("declared=int*")
    });
    assert!(struct_row && scalar_row, "got: {msgs:?}");
}

#[test]
fn a_pointer_against_a_scalar_reports_the_same_row_whatever_the_pointee() {
    // C99 6.5.16.1p1 lists one constraint for a pointer against an
    // integer, so the row does not depend on the pointee: the same code
    // and text in every context and direction, and the quiet cases -- a
    // null pointer constant, a `_Bool` target, the 128-bit integer --
    // quiet on both sides alike.
    use crate::diag::Code;
    let p = super::compile_str_int_conversion_warnings(
        "struct S { int x; };\n\
         static struct S *g1 = 5;\n\
         static int *g2 = 7;\n\
         void f(struct S *sp, int *ip, __int128 w) {\n\
           char c; signed char sc; unsigned char uc; int i; _Bool b;\n\
           struct S *a1; int *a2;\n\
           c = sp; c = ip; sc = sp; sc = ip; uc = sp; uc = ip;\n\
           i = sp; i = ip; b = sp; b = ip;\n\
           a1 = 0; a2 = 0; a1 = 9; a2 = 9; a1 = w; a2 = w;\n\
           (void)c; (void)sc; (void)uc; (void)i; (void)b; (void)a1; (void)a2;\n\
         }\n\
         int main(void) { return 0; }",
    );
    let rows: alloc::vec::Vec<(Code, alloc::string::String)> =
        p.warnings.iter().map(|w| (w.code, w.to_string())).collect();
    assert!(
        rows.iter().all(|(c, _)| *c == Code::INT_CONVERSION),
        "got: {rows:?}"
    );
    let count = |needle: &str| rows.iter().filter(|(_, s)| s.contains(needle)).count();
    assert_eq!(
        (
            count("integer assigned to pointer in initializer"),
            count("integer assigned to pointer in assignment"),
            count("pointer assigned to integer in assignment"),
            rows.len(),
        ),
        (2, 2, 8, 12),
        "got: {rows:?}"
    );
}

#[test]
fn a_pointer_against_a_floating_value_is_an_error() {
    // C99 6.5.4p4: no conversion relates a pointer and a floating type, so
    // C99 6.5.16.1p1 admits neither as the other's operand.
    for (what, src) in [
        ("initializer", "static int *g = 2.5;"),
        ("assignment", "void f(double d) { int *p; p = d; (void)p; }"),
        ("assignment", "void f(int *p) { double d; d = p; (void)d; }"),
        ("argument", "double g(double); void f(int *p) { g(p); }"),
        ("argument", "void g(int *); void f(float x) { g(x); }"),
    ] {
        let err = crate::Compiler::new(alloc::format!("{src}\nint main(void) {{ return 0; }}"))
            .compile()
            .err()
            .unwrap_or_else(|| panic!("{what}: `{src}` compiled"));
        let text = alloc::format!("{err}");
        assert!(text.contains("incompatible types in"), "{what}: {text}");
    }
}

#[test]
fn the_signedness_marker_is_not_part_of_an_aggregate_identity() {
    // `__int128` is modeled as an aggregate, so the signed and unsigned
    // spellings of a pointer to it differ only in the marker: pointers to
    // integer types that differ in signedness, which convert with a
    // pointer-sign warning, not as two aggregates.
    let p = compile_str(
        "typedef unsigned __int128 u128;\n\
         static u128 swap128(volatile u128 *p, u128 v) { u128 o = *p; *p = v; return o; }\n\
         static void set(__int128 *p, __int128 v) { swap128(p, v); }\n\
         struct dte { u128 data[2]; };\n\
         void w(struct dte *p) { set(&p->data[1], 0); }\n\
         int main(void) { return 0; }",
    );
    let codes: alloc::vec::Vec<crate::diag::Code> = p.warnings.iter().map(|w| w.code).collect();
    assert_eq!(
        codes,
        [crate::diag::Code::POINTER_SIGN; 2],
        "got: {:?}",
        p.warnings
    );

    // Two different aggregates are incompatible at pointer depth.
    let msg = crate::Compiler::new(super::with_prelude(
        "struct A { int a; };\n\
         struct B { int b; };\n\
         void bad(struct A *a) { struct B *b; b = a; (void)b; }\n\
         int main(void) { return 0; }",
    ))
    .compile()
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(
        msg.contains("incompatible pointer types in assignment"),
        "got: {msg}"
    );
}

/// C99 6.5.2.1p1-2: either operand of `[]` may be the pointer, so `i[p]` is
/// `p[i]`. The integer-first order reads, stores and takes the address of
/// the same element, with an array decaying on either side, through the
/// rows of a multi-dimensional array and a pointer to an array, through an
/// array of function pointers, and in an address constant.
#[test]
fn a_subscript_takes_the_integer_on_either_side() {
    use super::Vm;
    use crate::Compiler;
    let src = "int m[2][3] = { { 1, 2, 3 }, { 4, 5, 6 } };\n\
               int *first = &0[m][0];\n\
               int *last = &1[m][2];\n\
               int one(int x) { return x + 1; }\n\
               int (*tab[1])(int) = { one };\n\
               int main(void) {\n\
               \tint a[3] = { 7, 8, 9 }, *p = a, i = 2, j = 1;\n\
               \tint (*pa)[3] = m;\n\
               \t2[a] += 1;\n\
               \tif (i[p] != p[i] || i[p] != 10 || 1[a] != 8 || &2[a] != &a[2]) return 1;\n\
               \tif (1[m][2] != 6 || j[m][i] != 6 || 1[pa][2] != 6) return 2;\n\
               \tif (sizeof 1[m] != sizeof m[1] || 1[\"xy\"] != 'y') return 3;\n\
               \tif (first != &m[0][0] || last != &m[1][2]) return 4;\n\
               \treturn 0[tab](41);\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 42, "{src}");
    for (body, text) in [
        (
            "int t(int *p, int *q) { return q[p]; }",
            "array subscript has type",
        ),
        (
            "int t(int *p, double d) { return d[p]; }",
            "array subscript has type `double`",
        ),
        (
            "int t(int i, int j) { return i[j]; }",
            "subscripted value has type `int`, not a pointer or an array",
        ),
    ] {
        let src = format!("{body}\nint main(void) {{ return 0; }}\n");
        let err = Compiler::new(src.clone()).compile().expect_err(&src);
        let msg = err.to_string();
        assert!(
            msg.contains("[B3020] [invalid-operands]") && msg.contains(text),
            "{src}{msg}"
        );
    }
}

/// C99 6.5.2.1p1: the pointer operand of `[]` points to an object type. A
/// pointer to a function does not, however it is spelled, and a function
/// designator decays to one; the diagnostic names its type. An element of
/// an array of function pointers, of a pointer to one, or of an array
/// parameter, which C99 6.7.5.3p7 makes such a pointer, is an object.
#[test]
fn a_subscript_rejects_a_pointer_to_a_function() {
    use super::Vm;
    use crate::Compiler;
    let decls = "static double twice(double x) { return x * 2; }\n\
                 static double (*getfp(void))(double) { return twice; }\n\
                 struct s { double (*m)(double); double (*a[2])(double); };\n\
                 double (*(*lp)(void))(double) = getfp;\n\
                 static double elem(double (*const t[])(double)) { return t[1](3); }\n\
                 int main(void) {\n\
                 \tdouble (*fp)(double) = twice, (**pp)(double) = &fp;\n\
                 \tdouble (*arr[2])(double) = { twice, twice };\n\
                 \tstruct s s = { twice, { twice, twice } };\n";
    let fp = "`double (*)(double)`, a pointer to a function";
    for (expr, text) in [
        ("(&twice)[0](3)", fp),
        ("fp[0](3)", fp),
        ("0[fp](3)", fp),
        ("twice[0](3)", fp),
        ("(*fp)[0](3)", fp),
        ("(*pp)[0](3)", fp),
        ("s.m[0](3)", fp),
        ("getfp()[0](3)", fp),
        ("(fp + 1)[0](3)", fp),
        ("(0, fp)[0](3)", fp),
        ("(1 ? fp : twice)[0](3)", fp),
        ("((double (*)(double))0)[0](3)", fp),
        (
            "lp[0]()(3)",
            "`double (*(*)(void))(double)`, a pointer to a function",
        ),
    ] {
        let src = format!("{decls}\treturn {expr} == 6.0;\n}}\n");
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        assert!(
            err.contains(&format!("subscripted value has type {text} [B3020]")),
            "{src}{err}"
        );
    }
    let src =
        format!("{decls}\treturn pp[0](3) + arr[1](3) + s.a[1](3) + elem(arr) == 24.0;\n}}\n");
    let program = Compiler::new(src.clone()).compile().expect(&src);
    assert_eq!(Vm::new(program).run().unwrap(), 1, "{src}");
}

/// C99 6.7.5.3p14: an empty list outside a definition, and an old-style
/// definition, give a function type no prototype, which is not the type
/// `(void)` gives (6.7.5.3p10). A diagnostic names each as spelled, through
/// a declaration, a typedef, `typeof`, a cast, a member, a parameter and a
/// returned pointer; a later prototype makes the composite type one
/// (6.2.7p3), and so does a prototyped arm of a conditional (6.5.15p6).
#[test]
fn a_function_type_without_a_prototype_prints_an_empty_list() {
    use crate::Compiler;
    for (decls, expr, want) in [
        ("int (*fp)();", "fp", "int (*)()"),
        ("int (*fp)(void);", "fp", "int (*)(void)"),
        ("int f();", "f", "int (*)()"),
        ("int f(void);", "f", "int (*)(void)"),
        ("int g(a) int a; { return a; }", "g", "int (*)()"),
        ("int h() { return 0; }", "h", "int (*)()"),
        (
            "int g(a) int a; { return a; }\nint g(int);",
            "g",
            "int (*)(int)",
        ),
        ("int m(int);\nint m();", "m", "int (*)(int)"),
        ("int m(void);\nint m();", "m", "int (*)(void)"),
        ("typedef int F();\nF *p;", "p", "int (*)()"),
        ("typedef int F(void);\nF *p;", "p", "int (*)(void)"),
        ("typedef int (*PF)();\nPF p;", "p", "int (*)()"),
        ("typedef int F();\nF fd;", "fd", "int (*)()"),
        ("", "(int (*)())0", "int (*)()"),
        ("typedef int (*PF)();", "(PF)0", "int (*)()"),
        ("int (*fp)();\n__typeof__(fp) q;", "q", "int (*)()"),
        ("int f();\n__typeof__(f) *q;", "q", "int (*)()"),
        ("struct s { int (*m)(); } s;", "s.m", "int (*)()"),
        (
            "int use(int (*pp)()) { return pp[0]() == 0; }",
            "use",
            "int (*)()",
        ),
        ("int (*arr[2])();", "arr[0]", "int (*)()"),
        ("int (*(*lp)())(double);", "lp", "int (*(*)())(double)"),
        ("int (*(*lp)(int))();", "lp", "int (*(*)(int))()"),
        ("int (*(*lp)(int))();", "lp(1)", "int (*)()"),
        ("int (*a)(void), (*b)();", "1 ? b : a", "int (*)(void)"),
        ("int (*a)(), (*b)(int);", "1 ? a : b", "int (*)(int)"),
        ("", "({ int bf(); bf; })", "int (*)()"),
    ] {
        let src = format!("{decls}\nint main(void) {{ return ({expr})[0]() == 0; }}\n");
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        let text = format!("subscripted value has type `{want}`, a pointer to a function");
        assert!(err.contains(&text), "{src}{err}");
    }
}

/// C99 6.7.7p3: a member declared through a typedef has the typedef's type,
/// so a call through the member yields the pointer its function returns,
/// whose function type the diagnostic names -- as for a variable.
#[test]
fn a_member_declared_through_a_typedef_has_its_function_type() {
    use crate::Compiler;
    let decls = "static double twice(double x) { return x * 2; }\n\
                 typedef double (*dfp)(double);\n\
                 static dfp get(void) { return twice; }\n\
                 typedef dfp (*gf_t)(void);\n\
                 typedef dfp gfn_t(void);\n\
                 struct s { gf_t g; gfn_t *h; gf_t arr[2]; } s = { get, get, { get, get } };\n\
                 union u { gf_t g; long pad; } u = { get };\n\
                 gf_t v = get;\n";
    for callee in ["v()", "s.g()", "s.h()", "s.arr[1]()", "u.g()", "(&s)->g()"] {
        let src = format!("{decls}int main(void) {{ return {callee}[0](3) == 6.0; }}\n");
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        let text = "subscripted value has type `double (*)(double)`, a pointer to a function";
        assert!(err.contains(text), "{src}{err}");
    }
}

/// C99 6.7.5.1, 6.7.5.2: an element of the array a declared pointer to an
/// array of function pointers points to is a function pointer, whatever
/// the declaration context; the diagnostic names its function type.
#[test]
fn an_element_through_a_pointer_to_an_array_of_function_pointers_has_its_type() {
    use crate::Compiler;
    let decls = "static double twice(double x) { return x * 2; }\n\
                 static double (*table[3])(double) = {twice, twice, twice};\n\
                 static double (*grid[2][3])(double) = {{twice}, {twice}};\n\
                 typedef double (*(*G)[3])(double);\n\
                 double (*(*g)[3])(double) = &table;\n\
                 double (*(*gg)[2][3])(double) = &grid;\n\
                 struct h { double (*(*m)[3])(double); } h = { &table };\n\
                 G tg = &table;\n";
    for elem in [
        "g[0][1]",
        "(*g)[1]",
        "gg[0][1][2]",
        "(*gg)[1][2]",
        "h.m[0][1]",
        "tg[0][2]",
    ] {
        let src = format!("{decls}int main(void) {{ return {elem}[0](3) == 6.0; }}\n");
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        let text = "subscripted value has type `double (*)(double)`, a pointer to a function";
        assert!(err.contains(text), "{src}{err}");
    }
}

/// C99 6.5.4: a cast's value has the cast type, so `*` on a function
/// pointer cast to an object pointer designates the object (6.5.3.2p4):
/// `sizeof` and `_Generic` read the pointee's type and the value is loaded.
#[test]
fn a_function_pointer_cast_to_an_object_pointer_designates_the_object() {
    use super::Vm;
    use crate::Compiler;
    let src = "static int answer(void) { return 42; }\n\
               int main(void) {\n\
               \tint x = 5;\n\
               \tint (*fp)(void) = (int (*)(void))(void *)&x;\n\
               \treturn (sizeof *(int *)fp == sizeof(int))\n\
               \t\t+ 2 * (sizeof *(char *)fp == 1)\n\
               \t\t+ 4 * _Generic(*(int *)fp, int: 1, default: 0)\n\
               \t\t+ 8 * (*(int *)fp == 5)\n\
               \t\t+ 16 * (*(int *)(void *)fp == 5)\n\
               \t\t+ 32 * ((*(int (*)(void))(void *)answer)() == 42);\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 63, "{src}");
}

/// C99 6.5.2.1p1, 6.5.6p2: a subscript and the additive operators step by
/// the pointee's size, so a pointer to a struct or union without its body,
/// or to an array of unknown bound, is rejected with its type named. A
/// pointer to `void` steps by one byte as GNU C defines it, the element of
/// a pointer to an incomplete array is an object, and the comparisons take
/// any object pointer.
#[test]
fn pointer_arithmetic_rejects_an_incomplete_pointee() {
    use super::Vm;
    use crate::Compiler;
    let decls = "struct S; union U;\n\
                 long f(struct S *p, struct S *q, union U *u, int (*pa)[], void *vp) {\n";
    let s = "`struct S*`, a pointer to an incomplete type";
    for (body, text) in [
        (
            "return (long)&p[1];",
            format!("subscripted value has type {s}"),
        ),
        ("return (long)(p + 1);", format!("`+` operand has type {s}")),
        ("return (long)(1 + p);", format!("`+` operand has type {s}")),
        ("return p - q;", format!("`-` operand has type {s}")),
        ("p++; return 0;", format!("`++` operand has type {s}")),
        ("--p; return 0;", format!("`--` operand has type {s}")),
        ("p += 2; return 0;", format!("`+=` operand has type {s}")),
        ("p -= 2; return 0;", format!("`-=` operand has type {s}")),
        (
            "return (long)(u - 1);",
            "`-` operand has type `union U*`, a pointer to an incomplete type".into(),
        ),
        (
            "return (long)&pa[1];",
            "subscripted value has type `int (*)[]`, a pointer to an incomplete type".into(),
        ),
    ] {
        let src = format!("{decls}\t{body}\n}}\nint main(void) {{ return 0; }}\n");
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        assert!(err.contains(&format!("{text} [B3020]")), "{src}{err}");
    }
    let src = "struct S;\n\
               int f(struct S *p, struct S *q, int (*pa)[], void *vp) {\n\
               \treturn (p == q) + (*pa)[1] + (int)((char *)(vp + 3) - (char *)vp);\n\
               }\n\
               int main(void) { int a[2] = { 0, 4 }; return f(0, 0, &a, a); }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 8, "{src}");
}

/// C99 6.5.3.2p3: the address of an array-typed lvalue is a pointer to
/// that array type. A row of a multi-dimensional array, an array member
/// and a row of one, a row of a pointer to an array and the array `*p`
/// reaches, a string literal and a compound literal each address as their
/// array type, so a further subscript steps by the row, `sizeof` and
/// `typeof` of the pointee see the array, and the address compares equal
/// to the arithmetic that reaches it. A row selected by `*` leaves no
/// shape of the whole array behind, so `typeof(*m)` is the row, and an
/// operator other than a subscript or a member access leaves none at all:
/// `typeof(a - b)` is the difference's type, `sizeof(p = arr)` a pointer's.
/// An array parameter is a pointer (6.7.5.3p7), so its address is a pointer
/// to a pointer.
#[test]
fn the_address_of_an_array_lvalue_is_a_pointer_to_the_array() {
    use super::Vm;
    use crate::Compiler;
    let src = "static int m[5][2] = {{1, 2}, {3, 4}};\n\
               static int t[2][3][4];\n\
               struct S { int a[3]; int mm[2][3]; int (*pa)[3]; };\n\
               int (*pa)[2] = m;\n\
               int (*p3)[3][4] = t;\n\
               static int f(int p[3], int r[2][3][4]) {\n\
               \treturn (sizeof(*&p) == sizeof(int *) && (&p)[0] == p)\n\
               \t\t+ 2 * ((&r[1])[0][2][3] == 42 && sizeof(*&r[1][2]) == sizeof(int[4]));\n\
               }\n\
               int main(void) {\n\
               \tstruct S s = {{1, 2, 3}, {{1, 2, 3}, {4, 5, 6}}, 0};\n\
               \tint bits = 0;\n\
               \ts.pa = s.mm;\n\
               \tt[1][2][3] = 42;\n\
               \tbits |= ((&m[1])[0][1] == 4 && (*&m[1])[1] == 4) << 0;\n\
               \tbits |= (sizeof(*&m[1]) == sizeof(int[2]) && sizeof(*&t[1]) == sizeof(int[3][4])\n\
               \t\t&& sizeof(*&t[1][2]) == sizeof(int[4])) << 1;\n\
               \tbits |= ((&t[1])[0][2][3] == 42 && (&t[1][2])[0][3] == 42) << 2;\n\
               \tbits |= (sizeof(*&*m) == sizeof(int[2]) && sizeof(__typeof__(*m)) == sizeof(int[2])) << 3;\n\
               \tbits |= ((&s.mm[1])[0][2] == 6 && sizeof(*&s.mm[1]) == sizeof(int[3])\n\
               \t\t&& (&s.pa[1])[0][1] == 5 && (&s.a)[0][2] == 3) << 4;\n\
               \tbits |= ((&*pa)[1][0] == 3 && (&pa[1])[0][1] == 4 && sizeof(*&p3[1][1]) == sizeof(int[4])) << 5;\n\
               \tbits |= (&m[1] == &m[0] + 1 && &m[1] - &m[0] == 1\n\
               \t\t&& (char *)(&m[0] + 1) - (char *)m == sizeof(int[2])) << 6;\n\
               \tbits |= (sizeof(*&\"abc\") == 4 && (&\"abc\")[0][2] == 'c'\n\
               \t\t&& sizeof(*&(int[]){1, 2, 3}) == sizeof(int[3])) << 7;\n\
               \tbits |= (__builtin_types_compatible_p(__typeof__(&m[1]), int (*)[2])\n\
               \t\t&& sizeof(!m) == sizeof(int)) << 8;\n\
               \tbits |= f(m[0], t) << 9;\n\
               \tbits |= (sizeof(__typeof__(m[0] - m[1])) == sizeof(m[0] - m[1]) && sizeof(pa = m) == sizeof(int (*)[2])\n\
               \t\t&& sizeof(__typeof__(m[0] + 1)) == sizeof(int *) && sizeof(!m) == sizeof(int)) << 11;\n\
               \treturn bits;\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 0xfff, "{src}");
}

/// C99 6.5.3.2p3 with 6.7.5.2p4: the address of an array of unknown bound
/// -- an `extern` array or a flexible array member -- is a pointer to an
/// incomplete array type, so a subscript or arithmetic on it is rejected
/// as on any pointer to an incomplete type (6.5.2.1p1, 6.5.6p2). The array
/// reached through `*` still subscripts.
#[test]
fn the_address_of_an_array_of_unknown_bound_is_a_pointer_to_an_incomplete_array() {
    use super::Vm;
    use crate::Compiler;
    let decls = "extern int ua[];\nstruct F { int n; int fa[]; };\n";
    let ty = "`int (*)[]`, a pointer to an incomplete type";
    for (body, text) in [
        (
            "return (&ua)[1][0];",
            format!("subscripted value has type {ty}"),
        ),
        (
            "return (long)(&ua + 1);",
            format!("`+` operand has type {ty}"),
        ),
        (
            "return (long)(&ua - 1);",
            format!("`-` operand has type {ty}"),
        ),
        (
            "return (&f->fa)[1][0];",
            format!("subscripted value has type {ty}"),
        ),
        (
            "return (long)(&f->fa + 1);",
            format!("`+` operand has type {ty}"),
        ),
    ] {
        let src = format!(
            "{decls}long g(struct F *f) {{\n\t{body}\n}}\nint ua[3];\nint main(void) {{ return 0; }}\n"
        );
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        assert!(err.contains(&format!("{text} [B3020]")), "{src}{err}");
    }
    let src = "extern int ua[];\n\
               struct F { int n; int fa[]; };\n\
               int g(struct F *f) {\n\
               \treturn (*&ua)[1] * 10 + (*&f->fa)[1] + (int)(sizeof(&ua) == sizeof(int *));\n\
               }\n\
               int ua[3] = {5, 6, 7};\n\
               int main(void) { return g((struct F *)ua); }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 68, "{src}");
}

/// C99 6.6p6: a context that requires an integer constant expression -- a
/// `case` label or range, an enumerator, an array size, a bit-field width,
/// a designator, `_Alignas` and the C11 `_Static_assert` -- rejects one
/// whose result has floating type. A floating constant cast to an integer
/// type, `sizeof` and `_Alignof`, enumeration and character constants and
/// the GNU constant builtins stay accepted, as does a floating constant
/// initializing an integer object.
#[test]
fn an_integer_constant_expression_rejects_a_floating_result() {
    use super::Vm;
    use crate::Compiler;
    for body in [
        "int t(int x) { switch (x) { case 1.5: return 1; } return 0; }",
        "int t(int x) { switch (x) { case 1 ... 2.5: return 1; } return 0; }",
        "enum { A = 1.5 };",
        "enum { A = 2.0 * 3 };",
        "int a[2.0];",
        "int t(void) { int a[2.5]; return sizeof a; }",
        "struct S { int b : 1.5; };",
        "_Static_assert(1.5, \"x\");",
        "int a[4] = { [1.5] = 1 };",
        "_Alignas(8.0) int al;",
    ] {
        let src = format!("{body}\nint main(void) {{ return 0; }}\n");
        let err = Compiler::new(src.clone()).compile().expect_err(&src);
        let msg = err.to_string();
        let want = "integer constant expression has floating type [B3021] [constant-expression]";
        assert!(msg.contains(want), "{src}{msg}");
    }
    let src = "#define ICE(x) (sizeof(int) == sizeof(*(8 ? ((void *)((long)(x) * 0l)) : (int *)8)))\n\
               enum { B = (int)2.5, C = 'a', D = __builtin_constant_p(1.5), E = __builtin_choose_expr(1, 3, 4.5) };\n\
               struct S { int b : (int)3.0; };\n\
               _Static_assert(ICE(3) && sizeof(double) == 8, \"x\");\n\
               int sizes[_Alignof(double) + sizeof(char)];\n\
               int x = 1.5, y = 1 + 1.5;\n\
               int main(void) {\n\
               \tswitch (C) { case (int)97.5: break; default: return 1; }\n\
               \treturn B + D + E + x + y + (int)(sizeof sizes / sizeof *sizes);\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 18, "{src}");
}

/// C99 6.7.5.2p1: the size of an array declarator has integer type, a
/// variable-length array's, a type name's and a parameter's as well as a
/// constant one's. A floating, pointer or structure size is an error in
/// the front end; a character, enumeration, `_Bool` or `__int128` size and
/// a converted floating value size their arrays, and `[*]` has no size.
#[test]
fn an_array_size_has_integer_type() {
    use super::Vm;
    use crate::Compiler;
    let compile = |src: &str| {
        Compiler::new(format!(
            "struct P {{ int x; }};\n{src}\nint main(void) {{ return 0; }}\n"
        ))
        .compile()
    };
    for (src, ty) in [
        (
            "int f(double d) { int a[d]; return (int)sizeof a; }",
            "double",
        ),
        (
            "int f(long double d) { int a[d]; return (int)sizeof a; }",
            "long double",
        ),
        ("int f(int *p) { int a[p]; return (int)sizeof a; }", "int*"),
        (
            "int f(struct P s) { int a[s]; return (int)sizeof a; }",
            "struct P",
        ),
        (
            "int f(double d) { int a[2][d]; return (int)sizeof a; }",
            "double",
        ),
        ("int f(float d) { return (int)sizeof(int[d]); }", "float"),
        ("int f(int *p) { return (int)sizeof(int[p]); }", "int*"),
        ("void g(double d, int a[d]);", "double"),
        ("void g(int *p, int a[p]);", "int*"),
        ("void g(double d, int [d]);", "double"),
        ("void g(double d, int a[static d]);", "double"),
        ("void g(double d, int a[2][d]);", "double"),
        ("void g(double d, int a[d]) { (void)a; }", "double"),
        ("int a[(int *)0 + 1];", "int*"),
    ] {
        let msg = compile(src)
            .err()
            .unwrap_or_else(|| panic!("`{src}` compiled"))
            .to_string();
        let want = format!("array size has type `{ty}`, not an integer type");
        assert!(
            msg.contains(&want) && msg.contains("[invalid-declaration]"),
            "`{src}`: {msg}"
        );
    }
    let src = "enum K { K1 = 3 };\n\
               void g(int n, int a[n]);\n\
               void h(int a[*]);\n\
               int f(int n, char c, enum K k, _Bool b, __int128 w, double d) {\n\
               \tint a[n], e[c], g[k], h[b + 1], i[w], j[(int)d];\n\
               \treturn (int)((sizeof a + sizeof e + sizeof g + sizeof h + sizeof i + sizeof j\n\
               \t\t+ sizeof(int[n])) / sizeof(int));\n\
               }\n\
               int main(void) { return f(1, 2, K1, 1, 4, 5.5); }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 18, "{src}");
}

/// C99 6.2.5p15: plain `char` is a type distinct from `signed char` and
/// `unsigned char`, with the representation of one of them. Generic
/// selection (C11 6.5.1.1) and `__builtin_types_compatible_p` see three
/// types on every target and under `-fsigned-char` / `-funsigned-char`,
/// a string literal's element is plain `char`, and its value follows the
/// target's signedness: what gcc 16.2.1 and clang 22.1.8 give on x86_64
/// and aarch64.
#[test]
fn plain_char_is_a_third_character_type() {
    use super::Vm;
    use crate::{CompileOptions, Compiler, Target};
    const SRC: &str = "#define WHICH(x) _Generic((x), signed char: 1, char: 2, unsigned char: 3, default: 0)\n\
         char pc; signed char sc; unsigned char uc;\n\
         int main(void) {\n\
         \tint literal = \"\\xff\"[0];\n\
         \treturn WHICH(sc) + WHICH(pc) * 10 + WHICH(uc) * 100 + WHICH(\"a\"[0]) * 1000\n\
         \t    + WHICH((__typeof__(pc))0) * 10000 + WHICH(pc + 0) * 100000\n\
         \t    + (__builtin_types_compatible_p(char, signed char)\n\
         \t       + __builtin_types_compatible_p(char, unsigned char)\n\
         \t       + __builtin_types_compatible_p(char *, unsigned char *)) * 1000000\n\
         \t    + (literal == 255) * 10000000 + (literal == -1) * 20000000;\n\
         }\n";
    let run = |t: Target, sel: Option<bool>| -> i64 {
        let opts = CompileOptions::default().with_char_signed(sel);
        Vm::new(
            Compiler::with_options(SRC.to_string(), t, opts)
                .compile()
                .unwrap(),
        )
        .run()
        .unwrap()
    };
    // 1, 2, 3, the literal's element 2, `typeof` 2, the promoted value
    // `int`, no compatible pair, then the element's value.
    const SIGNED: i64 = 20_022_321;
    const UNSIGNED: i64 = 10_022_321;
    for (t, dflt) in [
        (Target::LinuxX64, SIGNED),
        (Target::LinuxAarch64, UNSIGNED),
        (Target::MacOSAarch64, SIGNED),
        (Target::WindowsX64, SIGNED),
        (Target::WindowsAarch64, SIGNED),
    ] {
        assert_eq!(run(t, None), dflt, "{t:?} ABI default");
        assert_eq!(run(t, Some(true)), SIGNED, "{t:?} under -fsigned-char");
        assert_eq!(run(t, Some(false)), UNSIGNED, "{t:?} under -funsigned-char");
    }
}

/// GNU C types `__builtin_alloca`, `__builtin_frame_address`,
/// `__builtin_return_address` and the return-address conversions, the
/// memory-transfer builtins, `__builtin_assume_aligned` and `&&label` as
/// `void *`: generic selection picks the `void *` association, a
/// diagnostic spells `void*`, and arithmetic on the value steps one byte
/// as on any `void *`.
#[test]
fn gnu_void_pointer_builtins_are_void_pointers() {
    use super::Vm;
    use crate::Compiler;
    let src = "#define K(e) _Generic((e), void *: 1, char *: 2, signed char *: 3, \
               unsigned char *: 4, default: 0)\n\
               int main(void) {\n\
               \tchar buf[8];\n\
               \tint n = 0;\n\
               lab:\n\
               \tn += K(__builtin_alloca(4)) + K(__builtin_alloca(4) + 1)\n\
               \t\t+ K(__builtin_frame_address(0)) + K(__builtin_frame_address(1))\n\
               \t\t+ K(__builtin_return_address(0))\n\
               \t\t+ K(__builtin_extract_return_addr(__builtin_return_address(0)))\n\
               \t\t+ K(__builtin_frob_return_addr(__builtin_return_address(0)))\n\
               \t\t+ K(__builtin_memcpy(buf, \"ab\", 2)) + K(__builtin_memmove(buf, \"ab\", 2))\n\
               \t\t+ K(__builtin_memset(buf, 0, 2)) + K(__builtin_assume_aligned(buf, 1))\n\
               \t\t+ K(&&lab);\n\
               \treturn n * 10 + (int)((char *)(__builtin_memcpy(buf, \"ab\", 2) + 3) - buf);\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 12 * 10 + 3, "{src}");
    let src = "struct S { int x; };\n\
               void take(struct S s);\n\
               void f(void) { take(__builtin_alloca(4)); }\n\
               int main(void) { return 0; }\n";
    let msg = Compiler::new(src.to_string())
        .compile()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(msg.contains("(param=struct S, arg=void*)"), "{msg}");
}

/// C99 6.5.16.1p1: the type a converted pointer points to keeps every
/// qualifier of the type the original points to. An initializer, an
/// assignment, an argument or a return that drops a `const` or a
/// `volatile` of the pointed-to type warns under B3031
/// discarded-qualifiers, at whatever level the pointee sits (`int *const
/// *` to `int **`), a pointer to a function pointer included; one that
/// adds a qualifier is silent. The diagnostic is controllable.
#[test]
fn a_pointer_conversion_that_drops_a_pointee_qualifier_warns() {
    use crate::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let src = "struct T { int x; };\n\
               void take(int *p);\n\
               int *ret(const int *c) { return c; }\n\
               void f(void) {\n\
               \tconst int *c = 0; int *d = c;\n\
               \tint **p = (int *const *)0;\n\
               \tvoid (**q)(void) = (void (*const *)(void))0;\n\
               \tvolatile int *vp = 0; int *e = vp;\n\
               \tvoid *v = c;\n\
               \tconst void *cv = 0; char *s = cv;\n\
               \ttake(c);\n\
               \td = c;\n\
               \tconst struct T *ct = 0; struct T *t = ct;\n\
               \tint *const *a1 = (int **)0; const int *a2 = d; const volatile void *a3 = d;\n\
               \t(void)p; (void)q; (void)e; (void)v; (void)s; (void)t; (void)a1; (void)a2; (void)a3;\n\
               }\n\
               int main(void) { return 0; }\n";
    let compile = |config: Config| {
        let opts = CompileOptions::default().with_diag(config);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile()
    };
    let program = compile(Config::new()).unwrap_or_else(|e| panic!("{e}"));
    let warnings: alloc::vec::Vec<String> =
        program.warnings.iter().map(|w| w.to_string()).collect();
    for (line, text) in [
        (
            3,
            "`const` qualifier from pointer target type in return (declared=int*",
        ),
        (
            5,
            "`const` qualifier from pointer target type in initializer (declared=int*",
        ),
        (6, "(declared=int**, init=int* const *)"),
        (
            7,
            "(declared=`void (**)(void)`, init=`void (* const *)(void)`)",
        ),
        (
            8,
            "`volatile` qualifier from pointer target type in initializer",
        ),
        (9, "(declared=void*, init=const int*)"),
        (10, "(declared=char*, init=const void*)"),
        (11, "in argument 1 of `take` (param=int*, arg=const int*)"),
        (12, "in assignment (lhs=int*, rhs=const int*)"),
        (13, "(declared=struct T*, init=const struct T*)"),
    ] {
        let at = |w: &str| warning_at(w, line, "discards ");
        assert!(
            warnings
                .iter()
                .any(|w| at(w) && w.contains(text) && w.contains("[B3031]")),
            "line {line}: {warnings:?}"
        );
    }
    assert_eq!(warnings.len(), 10, "{warnings:?}");
    let mut config = Config::new();
    config.set_level(Code::DISCARDED_QUALIFIERS, Level::Ignore);
    let quiet = compile(config).unwrap_or_else(|e| panic!("{e}"));
    assert!(quiet.warnings.is_empty(), "{:?}", quiet.warnings);
    let mut config = Config::new();
    config.set_level(Code::DISCARDED_QUALIFIERS, Level::Error);
    let raised = compile(config).unwrap_or_else(|e| panic!("{e}"));
    let levels: alloc::vec::Vec<Level> = raised.warnings.iter().map(|d| d.level).collect();
    assert_eq!(levels, [Level::Error; 10], "{:?}", raised.warnings);
    // The qualifiers of an array are its elements' (C99 6.7.3p8).
    let src = "void g(const int (*cq)[3], int (*q)[3]) {\n\
               \tint (*p)[3] = cq;\n\
               \tconst int (*ok)[3] = q;\n\
               \t(void)p; (void)ok;\n\
               }\n\
               const char (*row)[4] = (const char (*)[4])\"abcdefgh\" + 1;\n\
               int main(void) { return 0; }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let warnings: alloc::vec::Vec<String> =
        program.warnings.iter().map(|w| w.to_string()).collect();
    assert!(
        warnings.len() == 1
            && warning_at(&warnings[0], 2, "discards `const`")
            && warnings[0].contains("(declared=int (*)[3], init=const int (*)[3])"),
        "{warnings:?}"
    );
}

/// The three character types are incompatible (C99 6.2.7p1), so a
/// redeclaration that swaps one for another conflicts, on the target whose
/// plain `char` shares the other's representation too, and a diagnostic
/// spells each as declared; gcc 16.2.1 and clang 22.1.8 report the same on
/// x86_64 and aarch64.
#[test]
fn character_types_are_told_apart_by_compatibility_and_diagnostics() {
    use crate::{Compiler, Target};
    let err = |t: Target, src: &str| -> String {
        Compiler::with_target(src.to_string(), t)
            .compile()
            .expect_err(src)
            .to_string()
    };
    for t in [Target::LinuxX64, Target::LinuxAarch64] {
        for other in ["signed char", "unsigned char"] {
            let src =
                format!("void f(char *p);\nvoid f({other} *p);\nint main(void) {{ return 0; }}\n");
            let e = err(t, &src);
            assert!(
                e.contains("conflicting types for `f`")
                    && e.contains("previous: void (char*)")
                    && e.contains(&format!("now:      void ({other}*)")),
                "{t:?}: {e}"
            );
        }
        for spelled in ["char", "signed char", "unsigned char"] {
            let src = format!(
                "struct S {{ int a; }} s; {spelled} c;\nint f(void) {{ return s + c; }}\n\
                 int main(void) {{ return 0; }}\n"
            );
            let e = err(t, &src);
            assert!(
                e.contains(&format!(
                    "invalid operands to binary `+` (`struct S` and `{spelled}`)"
                )),
                "{t:?}: {e}"
            );
            let src = format!(
                "{spelled} c = ({spelled})(long)\"abc\";\nint main(void) {{ return 0; }}\n"
            );
            let e = err(t, &src);
            assert!(
                e.contains(&format!(
                    "an address constant does not fit an object of type `{spelled}`"
                )),
                "{t:?}: {e}"
            );
        }
    }
}

/// C99 6.7.5.1: the pointer levels a declarator applies to a
/// function-pointer typedef base lie between the declared function's
/// result, or the result of the function a declared pointer points to,
/// and the typedef's function type.
#[test]
fn a_result_keeps_the_pointer_levels_over_a_function_pointer_base() {
    compile_str(
        "typedef _Bool (*handler)(int);\n\
         typedef int F(int);\n\
         static handler table[2];\n\
         static handler *get(void) { return table; }\n\
         static handler *(*get2(void)) { static handler *slot; return &slot; }\n\
         static F *getf(void) { return 0; }\n\
         handler *(*fp)(char);\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(get), _Bool (**(void))(int)), \"get\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(get2),\n\
             _Bool (***(void))(int)), \"get2\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(getf), int (*(void))(int)), \"getf\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(fp), _Bool (**(*)(char))(int)), \"fp\");\n\
         int main(void) {\n\
             handler *lget(void);\n\
             _Static_assert(__builtin_types_compatible_p(__typeof__(lget),\n\
                 _Bool (**(void))(int)), \"lget\");\n\
             return 0;\n\
         }\n",
    );
}

/// C23 6.7.2.5: `typeof` of a function designator (`*fp`) names the
/// function's type, its parameters included, so an entity declared through
/// the specifier has the prototype.
#[test]
fn typeof_a_function_designator_keeps_its_parameters() {
    compile_str(
        "struct ops { void (*run)(void *ctx, _Bool now); int (*get)(char); };\n\
         struct ops ops;\n\
         extern __typeof__(*ops.run) tramp;\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(*ops.run), void (void *, _Bool)), \"run\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(&tramp), void (*)(void *, _Bool)), \"tramp\");\n\
         _Static_assert(!__builtin_types_compatible_p(__typeof__(&tramp), void (*)()), \"tramp\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(*ops.get), int (char)), \"get\");\n\
         int main(void) {\n\
             __typeof__(*ops.get) *g = ops.get;\n\
             _Static_assert(__builtin_types_compatible_p(__typeof__(g), int (*)(char)), \"g\");\n\
             return g == ops.get ? 0 : 1;\n\
         }\n",
    );
}

/// C99 6.7.2.2p4: a member typed through an enum tag used before its
/// definition -- directly or through a typedef -- has the enum's type once
/// the definition fixes it, as a declaration after the definition does.
#[test]
fn a_member_typed_before_its_enums_definition_takes_the_enums_type() {
    compile_str(
        "struct ev;\n\
         typedef enum line (*print_fn)(struct ev *e, int flags);\n\
         struct funcs { print_fn trace; enum line (*raw)(int); enum line *last; };\n\
         enum line { PARTIAL, HANDLED };\n\
         enum line nop(struct ev *e, int flags);\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(((struct funcs *)0)->trace),\n\
             __typeof__(&nop)), \"trace\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(((struct funcs *)0)->raw),\n\
             enum line (*)(int)), \"raw\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(((struct funcs *)0)->last),\n\
             enum line *), \"last\");\n\
         _Static_assert(__builtin_types_compatible_p(print_fn, __typeof__(&nop)), \"typedef\");\n\
         int main(void) { return 0; }\n",
    );
}

/// C99 6.7.2.2p4: the definition of an enum used before it completes the
/// type of every earlier use -- objects, results, parameters, function
/// pointers and the function types typedefs name, members promoted from
/// an anonymous struct. An object given storage through the use keeps it
/// only at the size the definition chooses.
#[test]
fn uses_before_an_enums_definition_take_the_enums_type() {
    use crate::{Compiler, Target};
    let src = "enum E;\nenum E g(void);\nextern enum E v;\nenum E *pv;\n\
               void (*setter)(enum E);\ntypedef void sink_t(enum E);\n\
               enum E (*(*maker)(void))(enum E);\nenum E tentative;\n\
               struct ops { void (*set)(enum E); struct { enum E *inner; }; };\n\
               enum E { A, B = 0x80000000u };\n\
               #define SAME(a, b) _Static_assert(__builtin_types_compatible_p(a, b), #a)\n\
               SAME(__typeof__(g()), unsigned int);\n\
               SAME(__typeof__(v), unsigned int);\n\
               SAME(__typeof__(pv), unsigned int *);\n\
               SAME(__typeof__(setter), void (*)(unsigned int));\n\
               SAME(sink_t *, void (*)(unsigned int));\n\
               SAME(__typeof__(maker), unsigned int (*(*)(void))(unsigned int));\n\
               SAME(__typeof__(tentative), unsigned int);\n\
               SAME(__typeof__(((struct ops *)0)->set), void (*)(unsigned int));\n\
               SAME(__typeof__(((struct ops *)0)->inner), unsigned int *);\n\
               int main(void) { return 0; }\n";
    Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .expect("uses before the definition name the completed type");
    // C99 6.9.2p2: a tentative definition declared through the placeholder
    // is sized by the definition, whatever its width.
    let sized = "enum E;\nenum E w;\nenum P;\nenum P p;\n\
                 enum E { A = 1, B = 0x100000000 };\n\
                 enum P { C = 1 } __attribute__((packed));\n\
                 _Static_assert(sizeof w == 8 && sizeof p == 1, \"size\");\n\
                 _Static_assert(__builtin_types_compatible_p(__typeof__(w), enum E), \"w\");\n\
                 int main(void) { return 0; }\n";
    Compiler::with_target(sized.to_string(), Target::LinuxX64)
        .compile()
        .expect("a tentative definition takes the definition's size");
}

/// A typeof of an array of arrays leaves no bounds to the next declaration
/// through typeof: `extern typeof(a) a;` over an array of an array
/// typedef, then over another array.
#[test]
fn a_typeof_of_an_array_of_arrays_leaves_no_bounds_behind() {
    use crate::{Compiler, Target};
    let src = "typedef struct bitmask { unsigned long bits[1]; } bitmask_var_t[1];\n\
               extern unsigned long off[256];\n\
               bitmask_var_t map[16];\n\
               extern typeof(map) map;\n\
               unsigned long off[256] __attribute__((__section__(\".data..read_mostly\")));\n\
               extern typeof(off) off;\n\
               static void *__attribute__((__used__)) addr = (void *)&off;\n\
               typeof(off) copy;\n\
               #define SAME(a, b) _Static_assert(__builtin_types_compatible_p(a, b), #a)\n\
               SAME(__typeof__(off), unsigned long [256]);\n\
               SAME(__typeof__(copy), unsigned long [256]);\n\
               SAME(__typeof__(map), struct bitmask [16][1]);\n\
               int main(void) { return 0; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("each declaration through typeof names its own array type");
    }
}

/// Function-pointer conversions between compatible types: a trampoline
/// declared through `typeof(*fp)`, a member typed before the definition of
/// the enum its result names, and a result pointing to const function
/// pointers returned from an array of them.
#[test]
fn function_pointer_conversions_through_typeof_and_late_enums_are_compatible() {
    compile_str(
        "struct ops { void (*run)(void *ctx, _Bool now); };\n\
         struct ops ops;\n\
         extern __typeof__(*ops.run) tramp;\n\
         static void update(void) { __typeof__(&tramp) f = (ops.run); (void)f; }\n\
         struct ev;\n\
         typedef enum line (*print_fn)(struct ev *e, int flags);\n\
         struct funcs { print_fn trace; };\n\
         enum line { PARTIAL, HANDLED };\n\
         static enum line nop(struct ev *e, int flags) { (void)e; (void)flags; return PARTIAL; }\n\
         static void reg(struct funcs *f) { f->trace = nop; }\n\
         typedef _Bool (*handler)(int);\n\
         static const handler table[2];\n\
         static const handler *handlers(void) { return table; }\n\
         int main(void) {\n\
             const handler *h = handlers();\n\
             struct funcs fs;\n\
             update();\n\
             reg(&fs);\n\
             return h == table && fs.trace == nop ? 0 : 1;\n\
         }\n",
    );
}

/// C99 6.7.5.3p1: a group holding a declarator's own parameter list makes
/// its entity a function, at file and block scope, and the suffixes after
/// the group derive the type the function's result points to; a result is
/// never an array and an array element never a function.
#[test]
fn a_group_holding_the_parameter_list_derives_the_function_result() {
    use crate::Compiler;
    compile_str(
        "static int arr[3];\n\
         static double (*fns[3])(double);\n\
         int (*mki(void))[3] { return &arr; }\n\
         double (*(*mkf(void))[3])(double) { return &fns; }\n\
         static int *(*h(void));\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(mki), int (*(void))[3]), \"mki\");\n\
         _Static_assert(!__builtin_types_compatible_p(__typeof__(mki), int *(void)), \"mki\");\n\
         _Static_assert(sizeof(*mki()) == 3 * sizeof(int), \"mki\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(mkf),\n\
             double (*(*(void))[3])(double)), \"mkf\");\n\
         _Static_assert(!__builtin_types_compatible_p(__typeof__(mkf),\n\
             double (*(*(void))[3])(int)), \"mkf\");\n\
         _Static_assert(sizeof(*mkf()) == 3 * sizeof(void *), \"mkf\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(h), int **(void)), \"h\");\n\
         int main(void) {\n\
             int (*mkl(void))[3];\n\
             int (*sig(int))(int);\n\
             _Static_assert(__builtin_types_compatible_p(__typeof__(mkl), int (*(void))[3]), \"mkl\");\n\
             _Static_assert(__builtin_types_compatible_p(__typeof__(sig), int (*(int))(int)), \"sig\");\n\
             return 0;\n\
         }\n",
    );
    for (decl, text) in [
        ("int (f(void))[3];", "function returning an array"),
        ("int (*p)(void)[3];", "function returning an array"),
        ("int (*a[2])[3](void);", "array of functions"),
    ] {
        let src = format!("{decl}\nint main(void) {{ return 0; }}\n");
        let err = Compiler::new(src.clone())
            .compile()
            .expect_err(&src)
            .to_string();
        assert!(err.contains(text), "{src}{err}");
    }
}

/// C99 6.7.7p3: an array typedef names the whole array type, so the first
/// derivation of a declarator applies to it -- a pointer to the array, an
/// array of such pointers, a function returning one -- in every context.
#[test]
fn a_derivation_applies_to_the_whole_array_an_array_typedef_names() {
    compile_str(
        "typedef int A[3];\n\
         A *v[2];\n\
         A (*pa)[2];\n\
         A *(*pf)(void);\n\
         typedef A *PA2[2];\n\
         struct M { A *m[2]; A *(*f)(void); };\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(v), int (*[2])[3]), \"v\");\n\
         _Static_assert(sizeof(v) == 2 * sizeof(void *), \"v\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(pa), int (*)[2][3]), \"pa\");\n\
         _Static_assert(sizeof(*pa) == 6 * sizeof(int), \"pa\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(pf), int (*(*)(void))[3]), \"pf\");\n\
         _Static_assert(__builtin_types_compatible_p(PA2, int (*[2])[3]), \"PA2\");\n\
         _Static_assert(sizeof(((struct M *)0)->m) == 2 * sizeof(void *), \"m\");\n\
         static int use(A *p[2]) {\n\
             _Static_assert(sizeof(p) == sizeof(void *), \"p\");\n\
             return (*p[1])[0];\n\
         }\n\
         int main(void) {\n\
             typedef A *PA;\n\
             A *(pp);\n\
             _Static_assert(__builtin_types_compatible_p(PA, int (*)[3]), \"PA\");\n\
             _Static_assert(__builtin_types_compatible_p(__typeof__(pp), int (*)[3]), \"pp\");\n\
             return use(v) * 0;\n\
         }\n",
    );
}

/// C99 6.7.8p11: an initializer converts as if by simple assignment, so it
/// reports what the assignment reports -- a pointer to an integer, a
/// non-zero integer to a pointer, a pointer to an incompatible struct --
/// in a static or automatic scalar, member and element and in a compound
/// literal. The folded value of a static one carries the expression's
/// type, so a cast and a null pointer constant stay silent.
#[test]
fn an_initializer_reports_the_conversions_an_assignment_reports() {
    use crate::diag::Code;
    let pre = "int g, arr[2];\nint f(void) { return 0; }\n\
               struct A { int x; }; struct B { int y; } b;\n";
    let int_conv = Some(Code::INT_CONVERSION);
    for (body, want) in [
        ("long long s = &g;", int_conv),
        ("long long s = f;", int_conv),
        ("long long s = \"x\";", int_conv),
        ("long long s = arr;", int_conv),
        ("long long s = &g + 1;", int_conv),
        ("int *p = 5;", int_conv),
        ("struct { long long v; } t = { &g };", int_conv),
        ("struct { int *p; } t = { 5 };", int_conv),
        ("long long a[2] = { 0, &g };", int_conv),
        ("long long s = (long long){ &g };", int_conv),
        (
            "int main(void) { static long long z = &g; return (int)z; }",
            int_conv,
        ),
        (
            "int main(void) { long long z = &g; return (int)z; }",
            int_conv,
        ),
        ("int main(void) { int *w = 5; return w != 0; }", int_conv),
        (
            "int main(void) { struct { long long v; } t = { &g }; return (int)t.v; }",
            int_conv,
        ),
        (
            "int main(void) { long long a[2] = { 0, &g }; return (int)a[1]; }",
            int_conv,
        ),
        (
            "int main(void) { long long z = (long long){ &g }; return (int)z; }",
            int_conv,
        ),
        ("long long s = (long long)&g;", None),
        ("unsigned long long s = (unsigned long long)f;", None),
        ("struct { long long v; } t = { (long long)&g };", None),
        (
            "long long a[2] = { (long long)arr, (long long)\"x\" };",
            None,
        ),
        (
            "int *p = 0; void *q = &g; char *c = \"x\"; long n = sizeof(int);",
            None,
        ),
        (
            "int main(void) { long long z = (long long)&g; int *p = 0; return (int)z + (p != 0); }",
            None,
        ),
        (
            "void *v = (void *)0x300 + 0x10UL; struct { void *n; } t = { (void *)0x300 + 1 };",
            None,
        ),
    ] {
        let main = if body.contains("main(") {
            ""
        } else {
            "int main(void) { return 0; }\n"
        };
        let src = alloc::format!("{pre}{body}\n{main}");
        let p = super::compile_str_int_conversion_warnings(&src);
        let got: alloc::vec::Vec<Code> = p.warnings.iter().map(|w| w.code).collect();
        assert_eq!(
            got,
            want.into_iter().collect::<alloc::vec::Vec<_>>(),
            "{src}"
        );
    }
    let p = super::compile_str_int_conversion_warnings(
        "int g;\nlong long s = &g;\nint main(void) { return 0; }\n",
    );
    let text = p.warnings[0].to_string();
    let row = "pointer assigned to integer in initializer (declared=long long, init=int*)";
    assert!(text.contains(row), "{text}");
    // An incompatible pointer is an error in either initializer.
    for body in [
        "struct A *p = &b;\nint main(void) { return 0; }",
        "int main(void) { struct A *p = &b; return p != 0; }",
    ] {
        let src = alloc::format!("{pre}{body}\n");
        let msg = crate::Compiler::new(super::with_prelude(&src))
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        let row = "incompatible pointer types in initializer (declared=struct A*, init=struct B*)";
        assert!(msg.contains(row), "{src}{msg}");
    }
}

/// C23 6.7.2.5: `typeof` of a type name takes every derivation of its
/// abstract declarator (C99 6.7.6), and `typeof` of an expression carries
/// the function type the value leads to whatever its form -- an array, a
/// call, `&`, a member, an element, a conditional -- so each compares by
/// its parameters.
#[test]
fn typeof_carries_the_whole_type_of_its_operand() {
    compile_str(
        "static int twice(int x) { return 2 * x; }\n\
         static double half(double x) { return x / 2; }\n\
         static double (*getfp(void))(double) { return half; }\n\
         static int (*arr[3])(int) = {twice, twice, twice};\n\
         static int (*fp)(int) = twice;\n\
         struct S { int (*m)(int); double (*t[2])(double); } s;\n\
         typedef int (*IF)(int);\n\
         #define SAME(a, b) _Static_assert(__builtin_types_compatible_p(a, b), #a)\n\
         #define DIFF(a, b) _Static_assert(!__builtin_types_compatible_p(a, b), #a)\n\
         int main(void) {\n\
             SAME(__typeof__(int (*)(int)), int (*)(int));\n\
             DIFF(__typeof__(int (*)(int)), int (*)(double));\n\
             SAME(__typeof__(int (*[3])(int)), int (*[3])(int));\n\
             SAME(__typeof__(int (int)), int (int));\n\
             SAME(__typeof__(IF[2]), int (*[2])(int));\n\
             SAME(__typeof__(int (*(*)(void))(int)), int (*(*)(void))(int));\n\
             SAME(__typeof__(arr), int (*[3])(int));\n\
             DIFF(__typeof__(arr), int (*[3])(double));\n\
             SAME(__typeof__(getfp()), double (*)(double));\n\
             DIFF(__typeof__(getfp()), double (*)(int));\n\
             SAME(__typeof__(&fp), int (**)(int));\n\
             DIFF(__typeof__(&fp), int (**)(double));\n\
             SAME(__typeof__(s.t), double (*[2])(double));\n\
             SAME(__typeof__(&arr[1]), int (**)(int));\n\
             SAME(__typeof__(1 ? fp : 0), int (*)(int));\n\
             return 0;\n\
         }\n",
    );
}

/// C99 6.5.17p2: the comma operator's result is its right operand's value
/// after lvalue conversion, an array operand decayed, in `sizeof` and in
/// `typeof` alike; parentheses alone keep the array.
#[test]
fn a_comma_result_is_the_decayed_right_operand() {
    compile_str(
        "int arr[3];\n\
         struct { int m[4]; } s;\n\
         int main(void) {\n\
             _Static_assert(sizeof((0, arr)) == sizeof(int *), \"sizeof\");\n\
             _Static_assert(sizeof((0, s.m)) == sizeof(int *), \"member\");\n\
             _Static_assert(sizeof(({ arr; })) == sizeof(int *), \"statement expression\");\n\
             _Static_assert(__builtin_types_compatible_p(__typeof__((0, arr)), int *), \"paren\");\n\
             _Static_assert(__builtin_types_compatible_p(__typeof__(0, arr), int *), \"operand\");\n\
             _Static_assert(sizeof((arr)) == sizeof(arr), \"grouping\");\n\
             return 0;\n\
         }\n",
    );
}

/// C23 6.7.2.5: `typeof` of a row of a multi-dimensional array, of a
/// member array's row and of a row reached through a pointer to an array
/// names the row's array type with its inner bounds.
#[test]
fn typeof_a_row_keeps_its_inner_bounds() {
    compile_str(
        "int t[2][3][4];\n\
         struct { int m[2][2][5]; } s;\n\
         int (*p)[3][4] = t;\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(t[1]), int[3][4]), \"row\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(t[1][2]), int[4]), \"inner\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(s.m[1]), int[2][5]), \"member\");\n\
         _Static_assert(__builtin_types_compatible_p(__typeof__(p[1]), int[3][4]), \"pointer\");\n\
         int main(void) { return 0; }\n",
    );
}

#[test]
fn an_array_of_arrays_converts_to_a_pointer_to_its_row() {
    // C99 6.3.2.1p3: the value of `int two[2][3]` points to its first
    // element, the row `int[3]`, and 6.7.5.3p7 adjusts a parameter declared
    // as the array to the same type.
    compile_str(
        "int two[2][3];\n\
         int three[2][3][4];\n\
         struct { int m[2][3]; } s;\n\
         int (*pm)[2][3];\n\
         int f(int a[2][3], int b[][3][4]) {\n\
           _Static_assert(_Generic(a, int (*)[3]: 1, default: 0), \"parameter\");\n\
           _Static_assert(_Generic(b, int (*)[3][4]: 1, default: 0), \"parameter of three bounds\");\n\
           return a[1][2] + b[1][2][3];\n\
         }\n\
         int main(int c, char **v) {\n\
           (void)v;\n\
           _Static_assert(_Generic(two, int (*)[3]: 1, int *: 2, default: 0) == 1, \"array\");\n\
           _Static_assert(_Generic(two + 0, int (*)[3]: 1, default: 0), \"sum\");\n\
           _Static_assert(_Generic((0, two), int (*)[3]: 1, default: 0), \"comma\");\n\
           _Static_assert(_Generic(c ? two : two, int (*)[3]: 1, default: 0), \"conditional\");\n\
           _Static_assert(_Generic(three, int (*)[3][4]: 1, default: 0), \"three bounds\");\n\
           _Static_assert(_Generic(three[1], int (*)[4]: 1, default: 0), \"row\");\n\
           _Static_assert(_Generic(s.m, int (*)[3]: 1, default: 0), \"member\");\n\
           _Static_assert(_Generic(*pm, int (*)[3]: 1, default: 0), \"pointee\");\n\
           _Static_assert(__builtin_types_compatible_p(__typeof__(two + 0), int (*)[3]), \"typeof\");\n\
           _Static_assert(sizeof *(two + 0) == 3 * sizeof(int), \"row size\");\n\
           return f(two, three);\n\
         }\n",
    );
}

/// C99 6.7.3: `volatile`, as `const`, qualifies the derivation it follows,
/// so the pointer level it sits at is part of the type: `T *volatile *`,
/// `volatile T **` and `T **` are three types, however the declarator
/// spells them -- grouped, through a typedef, as a cast's abstract
/// declarator -- and a type's own `volatile` goes with lvalue conversion.
#[test]
fn volatile_at_a_pointer_level_is_part_of_the_type() {
    compile_str(
        "typedef int *IP;\ntypedef volatile int VI;\n\
         #define IS(t, e) _Generic((e), t: 1, default: 0)\n\
         int *volatile *p; volatile IP *a; int *volatile (*b); int *volatile (*(c));\n\
         VI **d; volatile int *volatile *f; int **volatile g; volatile int v;\n\
         volatile int rows[2][3]; int *volatile prows[2][3];\n\
         int main(void) {\n\
           _Static_assert(IS(volatile int (*)[3], rows) && !IS(int (*)[3], rows), \"rows\");\n\
           _Static_assert(IS(int *volatile (*)[3], prows) && !IS(int *(*)[3], prows), \"rows of pointers\");\n\
           _Static_assert(IS(int *volatile *, (int *volatile *)0), \"cast\");\n\
           _Static_assert(!IS(int **, (int *volatile *)0), \"cast vs plain\");\n\
           _Static_assert(IS(int *volatile *, p) && !IS(int **, p) && !IS(volatile int **, p), \"p\");\n\
           _Static_assert(IS(int *volatile *, a) && IS(int *volatile *, b), \"typedef, group\");\n\
           _Static_assert(IS(int *volatile *, c), \"nested group\");\n\
           _Static_assert(IS(volatile int **, d) && !IS(int *volatile *, d), \"base level\");\n\
           _Static_assert(IS(volatile int *volatile *, f), \"two levels\");\n\
           _Static_assert(IS(int **, g) && IS(int, v), \"own level\");\n\
           _Static_assert(IS(int *, *p) && IS(int *volatile *, &*p), \"dereference\");\n\
           _Static_assert(IS(volatile int *, 1 ? &v : (int *)0), \"conditional\");\n\
           _Static_assert(!__builtin_types_compatible_p(int *volatile *, int **), \"compatible\");\n\
           _Static_assert(__builtin_types_compatible_p(volatile int, int), \"top level\");\n\
           _Static_assert(__builtin_types_compatible_p(__typeof__(*p), int *volatile), \"typeof\");\n\
           return 0;\n\
         }\n",
    );
}

#[test]
fn an_enumerated_type_is_a_type_of_its_own() {
    // C99 6.7.2.2p4: each enumerated type is compatible with the integer
    // type its definition chose -- `unsigned int` for non-negative values,
    // on every target -- and with no other enumerated type,
    // an untagged one and one a block-scope tag declares included;
    // arithmetic takes the integer type.
    use crate::{Compiler, Target};
    const SRC: &str = "typedef unsigned int a_int;\n\
         enum A { A1, A2 };\nenum B { B1 };\n\
         typedef enum A OuterA;\ntypedef enum { U1 } U;\ntypedef enum { V1 } V;\n\
         struct S { enum A m; };\nenum A fa(void);\n\
         #define IS(t, e) _Generic((e), t: 1, default: 0)\n\
         int main(int c, char **v) {\n\
           enum A a = A1; a_int u = 0; struct S s = {A1};\n\
           (void)v;\n\
           _Static_assert(IS(enum A, a) && IS(a_int, a) && !IS(enum B, a), \"enum\");\n\
           _Static_assert(IS(enum A, u) && IS(enum B, u), \"integer type\");\n\
           _Static_assert(IS(enum A, s.m) && !IS(enum B, s.m), \"member\");\n\
           _Static_assert(IS(enum A, fa()) && !IS(enum B, fa()), \"call\");\n\
           _Static_assert(IS(enum A, (enum A)u) && !IS(enum B, (enum A)u), \"cast\");\n\
           _Static_assert(IS(enum B, a + 0) && IS(enum B, -a) && IS(enum B, c ? a : a), \"arithmetic\");\n\
           _Static_assert(IS(int, A1) && IS(int, A1 + 0), \"constant\");\n\
           _Static_assert(IS(enum A *, &a) && IS(a_int *, &a) && !IS(enum B *, &a), \"pointer\");\n\
           _Static_assert(!__builtin_types_compatible_p(enum A, enum B), \"A B\");\n\
           _Static_assert(__builtin_types_compatible_p(enum A, a_int), \"A integer\");\n\
           _Static_assert(!__builtin_types_compatible_p(enum A *, enum B *), \"A* B*\");\n\
           _Static_assert(!__builtin_types_compatible_p(U, V), \"untagged\");\n\
           __typeof__(a) t = a;\n\
           _Static_assert(IS(OuterA, t) && !IS(enum B, t), \"typeof\");\n\
           {\n\
             enum A { Y1 = 5 } inner = Y1;\n\
             _Static_assert(IS(enum A, inner) && !IS(OuterA, inner), \"block scope\");\n\
             return inner + t;\n\
           }\n\
         }\n\
         enum A fa(void) { return A2; }\n";
    for t in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        Compiler::with_target(SRC.to_string(), t)
            .compile()
            .unwrap_or_else(|e| panic!("{t:?}: {e}"));
    }
    // A packed enum takes the smallest integer type.
    for t in [Target::LinuxX64, Target::WindowsX64, Target::WindowsAarch64] {
        super::compile_str_bare_for(
            "enum __attribute__((packed)) P { P1 };\nenum P p;\n\
             _Static_assert(_Generic(p, enum P: 1, default: 0) && _Generic(p, unsigned char: 1, default: 0)\n\
                            && sizeof p == 1, \"packed\");\n\
             int main(void) { return p; }\n",
            t,
        );
    }
    // A pointer conversion between two enumerated types is incompatible
    // (C99 6.5.16.1p1); one to the integer type is not.
    let msg = Compiler::with_target(
        "enum A { A1 };\nenum B { B1 };\nenum A a;\nenum B *pb = &a;\n\
         int main(void) { return pb != 0; }\n"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(
        msg.contains(":4:14: error: incompatible pointer types in initializer")
            && msg.contains("(declared=enum B*, init=enum A*)"),
        "got: {msg}"
    );
    let p = super::compile_str_bare_for(
        "enum A { A1 };\nenum A a;\nunsigned *pu = &a;\n\
         int main(void) { enum A *pa = pu; return pa != &a; }\n",
        Target::LinuxX64,
    );
    assert!(p.warnings.is_empty(), "got: {:?}", p.warnings);
}

#[test]
fn equal_arithmetic_arms_of_a_conditional_take_the_usual_conversions() {
    // C99 6.5.15p5: two arithmetic operands take the usual arithmetic
    // conversions, which promote a narrow type the arms share.
    compile_str(
        "int main(int c, char **v) {\n\
           short s = 1; unsigned char uc = 2; char ch = 3; _Bool b = 1;\n\
           long l = 4; float f = 5;\n\
           (void)v;\n\
           _Static_assert(_Generic(c ? s : s, int: 1, default: 0), \"short\");\n\
           _Static_assert(_Generic(c ? uc : uc, int: 1, default: 0), \"unsigned char\");\n\
           _Static_assert(_Generic(c ? ch : ch, int: 1, default: 0), \"char\");\n\
           _Static_assert(_Generic(c ? b : b, int: 1, default: 0), \"_Bool\");\n\
           _Static_assert(_Generic(c ? l : l, long: 1, default: 0), \"long\");\n\
           _Static_assert(_Generic(c ? f : f, float: 1, default: 0), \"float\");\n\
           _Static_assert(sizeof(c ? s : s) == sizeof(int), \"size\");\n\
           return c ? s : s;\n\
         }\n",
    );
}

/// GNU C: a cast between a vector and an integer of the same size, `__int128`
/// included, or between two vectors of the same size, keeps the bits; one
/// to or from a pointer, a floating type, `_Bool` or another size is
/// rejected. The bits themselves are the `vector_casts_keep_the_bits.c`
/// fixture's.
#[test]
fn a_vector_casts_only_to_an_integer_or_a_vector_of_its_size() {
    use crate::{CompileOptions, Compiler, Target};
    const DECLS: &str = "typedef int v2si __attribute__((vector_size(8)));\n\
        typedef int v4si __attribute__((vector_size(16)));\n";
    let accepted = [
        "long long f(v2si v) { return (long long)v; }",
        "v2si f(long long q) { return (v2si)q; }",
        "unsigned long long f(v2si v) { return (unsigned long long)v; }",
        "v4si f(__int128 q) { return (v4si)q; }",
        "__int128 f(v4si v) { return (__int128)v; }",
        "v4si f(v2si v) { return (v4si)(__int128)(long long)v; }",
    ];
    let rejected = [
        "void *f(v2si v) { return (void *)v; }",
        "v2si f(void *p) { return (v2si)p; }",
        "double f(v2si v) { return (double)v; }",
        "v2si f(double x) { return (v2si)x; }",
        "int f(v2si v) { return (int)v; }",
        "v4si f(long long q) { return (v4si)q; }",
        "_Bool f(v2si v) { return (_Bool)v; }",
        "v2si f(v4si v) { return (v2si)v; }",
    ];
    for target in [Target::LinuxX64, Target::MacOSAarch64, Target::WindowsX64] {
        let compile = |body: &str| {
            let opts = CompileOptions::default().with_no_entry_point(true);
            Compiler::with_options(alloc::format!("{DECLS}{body}\n"), target, opts).compile()
        };
        for body in accepted {
            if let Err(e) = compile(body) {
                panic!("{target:?}: {body}: {e}");
            }
        }
        for body in rejected {
            match compile(body) {
                Ok(_) => panic!("{target:?}: accepted {body}"),
                Err(e) => assert!(
                    alloc::format!("{e}").contains("invalid cast"),
                    "{target:?}: {body}: {e}"
                ),
            }
        }
    }
}

/// A diagnostic presents a GNU vector type as a vector: it spells the type
/// as its lane type with the `vector_size` attribute that declares it,
/// rather than as the aggregate badc models it with, and calls a mismatch
/// with it a mismatch of types rather than of struct types, in an error, a
/// warning and behind a pointer.
#[test]
fn a_vector_type_spells_as_its_lane_type_and_size() {
    use crate::{Compiler, Target};
    let head = "typedef char v16 __attribute__((vector_size(16)));\n\
                typedef unsigned u16 __attribute__((vector_size(16)));\n\
                struct S { int x; };\n\
                void g(struct S s);\n";
    let diags = |body: &str| -> String {
        let src = format!("{head}{body}\nint main(void) {{ return 0; }}\n");
        match Compiler::with_target(src, Target::LinuxX64).compile() {
            Ok(p) => p.warnings.iter().map(|w| w.to_string()).collect(),
            Err(e) => e.to_string(),
        }
    };
    for (body, text) in [
        (
            "void f(void) { struct S s; v16 v; s = v; }",
            "types differ on either side of `=` \
             (lhs=struct S, rhs=char __attribute__((vector_size(16))))",
        ),
        (
            "void f(void) { u16 u; g(u); }",
            "incompatible types in argument 1 of `g` \
             (param=struct S, arg=unsigned int __attribute__((vector_size(16))))",
        ),
        (
            "void f(void) { v16 *pv = 0; struct S *ps = pv; (void)ps; }",
            "incompatible pointer types in initializer \
             (declared=struct S*, init=char __attribute__((vector_size(16)))*)",
        ),
    ] {
        let msg = diags(body);
        assert!(
            msg.contains(text) && !msg.contains("struct types") && !msg.contains("__vector_"),
            "`{body}`: {msg}"
        );
    }
}

/// C99 6.7.7p3: a typedef names its array type, bound included, so a
/// block-scope object of an array typedef of unknown size takes its size
/// from its initializer and one of a GNU zero-length alias is empty, as at
/// file scope; a zero-length alias declared at block scope is complete.
#[test]
fn a_block_scope_object_of_an_unsized_array_typedef_is_an_array() {
    use super::Vm;
    use crate::Compiler;
    let src = "typedef int T[];\n\
               typedef int ZF[0];\n\
               typedef int R[][2];\n\
               int main(void) {\n\
               \tT t = { 1, 2, 3 };\n\
               \tZF a;\n\
               \ttypedef int ZB[0];\n\
               \tZB b;\n\
               \ttypedef int TB[];\n\
               \tTB c = { 4, 5 };\n\
               \tstatic T s = { 6, 7, 8, 9 };\n\
               \tR r = { { 1, 2 }, { 3, 4 }, { 5, 6 } };\n\
               \treturn sizeof t == 12 && t[2] == 3 && sizeof a == 0 && sizeof(ZB) == 0\n\
               \t\t&& sizeof b == 0 && sizeof c == 8 && c[1] == 5 && sizeof s == 16 && s[3] == 9\n\
               \t\t&& sizeof r == 24 && r[2][1] == 6;\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 1, "{src}");
}

/// C17 6.7p7: an object with no linkage has a complete type by the end of
/// its declarator, so a block-scope array of unknown size, automatic or
/// `static`, spelled or through a typedef, needs an initializer.
#[test]
fn a_block_scope_array_of_unknown_size_needs_an_initializer() {
    use crate::Compiler;
    for body in [
        "int a[];",
        "static int a[];",
        "static _Thread_local int a[];",
        "int a[][2];",
        "typedef int T[]; T a;",
    ] {
        let src = format!("int f(void) {{ {body} return (int)sizeof a; }}\n");
        let msg = match Compiler::new(src.clone()).compile() {
            Err(e) => e.to_string(),
            Ok(_) => panic!("`{body}` compiled"),
        };
        assert!(
            msg.contains("array `a` has no size and no initializer to complete it")
                && msg.contains("invalid-declaration"),
            "`{body}`: {msg}"
        );
    }
}

/// A GNU zero-length array with static storage duration at block scope is
/// an object of its own: `sizeof` is 0, and its address is none of another
/// object's.
#[test]
fn a_static_zero_length_local_array_has_storage_of_its_own() {
    use super::Vm;
    use crate::Compiler;
    let src = "static int before = 1;\n\
               int main(void) {\n\
               \tstatic int z[0];\n\
               \tstatic int w[0];\n\
               \tstatic _Thread_local int t[0];\n\
               \tstatic int after = 2;\n\
               \tchar *zp = (char *)z, *wp = (char *)w, *tp = (char *)t;\n\
               \treturn sizeof z == 0 && sizeof t == 0 && zp != wp && zp != (char *)&before\n\
               \t\t&& zp != (char *)&after && wp != (char *)&after && tp != zp\n\
               \t\t&& before == 1 && after == 2;\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 1, "{src}");
}

/// A declaration of a name an outer zero-length array declares has the
/// type it declares (C99 6.2.1p4): a parameter, an automatic and a static
/// `int` hiding `int x[0]` are each an `int` of four bytes, with storage
/// no neighbor shares.
#[test]
fn a_name_hiding_a_zero_length_array_has_its_own_type() {
    use super::Vm;
    use crate::Compiler;
    let src = "int x[0];\n\
               static int param(int x) { return (int)sizeof(x) + x; }\n\
               static int automatic(void) {\n\
               \tint before = 3;\n\
               \tint x = 7;\n\
               \tint after = 9;\n\
               \tx += 1;\n\
               \treturn sizeof(x) == 4 && x == 8 && before == 3 && after == 9\n\
               \t\t&& &x != &before && &x != &after;\n\
               }\n\
               static int block(void) {\n\
               \t{ static int x = 42; if (sizeof(x) != 4 || x != 42) return 0; }\n\
               \treturn sizeof(x) == 0;\n\
               }\n\
               int main(void) {\n\
               \treturn param(5) == 9 && automatic() && block();\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 1, "{src}");
}

/// A GNU zero-length array typedef keeps its zero bound under every
/// derivation: a pointer to it, a pointer to an array of it, an array of it
/// and a variable-length array of it all have zero-size elements. A pointer
/// to a zero-size element, an empty structure's included, steps by zero
/// bytes, and an array of arrays has one type however it was spelled (`&zs`
/// is a `Z (*)[4]`).
#[test]
fn a_zero_length_array_typedef_keeps_its_bound_under_derivations() {
    use super::Vm;
    use crate::{Compiler, Target};
    let src = "typedef int Z[0];\n\
               struct E {};\n\
               Z (*zp)[2];\n\
               Z *zq;\n\
               static Z zs[4];\n\
               static struct E es[4];\n\
               static Z (*zr)[4] = &zs;\n\
               static Z *zt = &zs[3];\n\
               _Static_assert(sizeof(*zp) == 0 && sizeof((*zp)[0]) == 0, \"group\");\n\
               _Static_assert(sizeof(*zq) == 0, \"pointer\");\n\
               _Static_assert(sizeof(zs) == 0 && sizeof(zs[0]) == 0 && sizeof(*&zs) == 0, \"array\");\n\
               _Static_assert(sizeof(*&es) == 0 && sizeof(struct E[4]) == 0, \"empty\");\n\
               _Static_assert(__builtin_types_compatible_p(__typeof__(&zs), Z (*)[4]), \"one type\");\n\
               static int vla(int n) { Z v[n]; return (int)sizeof(v); }\n\
               int main(void) {\n\
               \tstatic int buf[16];\n\
               \tchar *b = (char *)buf;\n\
               \tzp = (Z (*)[2])buf;\n\
               \tzq = (Z *)buf;\n\
               \tZ *zu = zq;\n\
               \tzu += 3;\n\
               \tstruct E *e = (struct E *)buf;\n\
               \tint bad = 0;\n\
               \tbad |= ((char *)(zp + 1) != b) << 0;\n\
               \tbad |= ((char *)&zp[2] != b) << 1;\n\
               \tbad |= ((char *)(zq + 3) != b) << 2;\n\
               \tbad |= ((char *)zu != b) << 3;\n\
               \tbad |= ((char *)&zs[3] != (char *)zs) << 4;\n\
               \tbad |= ((char *)zt != (char *)zs || (char *)zr != (char *)zs) << 5;\n\
               \tbad |= ((char *)(e + 2) != b || (char *)&es[3] != (char *)es) << 6;\n\
               \tbad |= (vla(5) != 0) << 7;\n\
               \treturn bad;\n\
               }\n";
    // An empty structure has GNU C's zero size; the MSVC ABI gives it four
    // bytes, so the program is compiled for an ELF target.
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 0, "{src}");
}

/// C99 6.5.2.5, 6.7.7p3: a compound literal of an array typedef of unknown
/// size in a static initializer takes its size from its list, as one at
/// block scope does; an array of such a typedef has an incomplete element
/// (6.7.5.2p1).
#[test]
fn a_static_compound_literal_of_an_unsized_array_typedef_is_sized_by_its_list() {
    use super::Vm;
    use crate::Compiler;
    let src = "typedef int T[];\n\
               typedef int T2[][3];\n\
               static int *p = (T){ 1, 2, 3 };\n\
               static int (*q)[3] = (T2){ { 1, 2, 3 }, { 4, 5, 6 } };\n\
               int main(void) { return p[2] == 3 && q[1][2] == 6; }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 1, "{src}");
    let src = "typedef int T[];\n\
               static int (*r)[2] = (T[2]){ { 1, 2 } };\n\
               int main(void) { return 0; }\n";
    let msg = Compiler::new(src.to_string())
        .compile()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        msg.contains("array has incomplete element type: an array of unknown size"),
        "{msg}"
    );
}

/// C99 6.9.1p6: the declarations of an old-style definition declare its
/// parameters, so a parameter declared there with a function type or a
/// variable-length array type is adjusted to a pointer as in a prototype
/// (6.7.5.3p7-8), and its size has integer type (6.7.5.2p1).
#[test]
fn an_old_style_parameter_declaration_adjusts_as_a_prototype_does() {
    use super::Vm;
    use crate::Compiler;
    let src = "static int seven(void) { return 7; }\n\
               int callit(g) int g(void); { return g(); }\n\
               int sum(a, n) int n; int a[n]; {\n\
               \tint s = 0;\n\
               \tfor (int i = 0; i < n; i++) s += a[i];\n\
               \treturn s;\n\
               }\n\
               int main(void) { int v[3] = { 1, 2, 3 }; return callit(seven) * 10 + sum(v, 3); }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(Vm::new(program).run().unwrap(), 76, "{src}");
    let src = "int f(a, d) double d; int a[d]; { return a[0]; }\n\
               int main(void) { return 0; }\n";
    let msg = Compiler::new(src.to_string())
        .compile()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        msg.contains("array size has type `double`, not an integer type"),
        "{msg}"
    );
}

/// A type attribute trailing a function declarator applies to the return
/// type: `float *f(void) __attribute__((vector_size(16)))`
/// returns a pointer to a 16-byte vector, at file scope and in a
/// block-scope prototype alike, and the attribute does not carry over to the
/// declarations that follow it. A trailing `mode` is an error there: a
/// function type has no machine mode to take.
#[test]
fn a_type_attribute_trailing_a_function_declarator_types_its_return() {
    use super::Vm;
    use crate::{Compiler, Target};
    for src in [
        "int f(void) __attribute__((mode(DI)));\nint after;\n",
        "void g(void) {\n\tint f(void) __attribute__((mode(QI)));\n\tint after;\n}\n",
    ] {
        let err = Compiler::with_target(src.to_string(), Target::LinuxX64)
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(
            err.contains("`mode` applied to an inappropriate type"),
            "{src}: {err}"
        );
    }
    let src = "typedef float *P __attribute__((vector_size(16)));\n\
               P get_vector(void);\n\
               float *vector_return(void) __attribute__((vector_size(16)));\n\
               int after_file_scope;\n\
               _Static_assert(sizeof(*get_vector()) == 16, \"typedef return\");\n\
               _Static_assert(sizeof(*vector_return()) == 16, \"file-scope return\");\n\
               _Static_assert(sizeof(after_file_scope) == 4, \"no leak at file scope\");\n\
               int main(void) {\n\
               \tfloat *local_vector_return(void) __attribute__((vector_size(16)));\n\
               \tif (sizeof(int) != 4) return 2;\n\
               \tif (sizeof(*local_vector_return()) != 16) return 3;\n\
               \tif (sizeof(*vector_return()) != 16) return 4;\n\
               \treturn 0;\n\
               }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(Vm::new(program).run().unwrap(), 0, "{src}");
}

/// C99 6.7.2p2 requires a type specifier in every declaration and type name.
/// Specifiers that give none take `int`, as under C89, and B2011
/// implicit-int reports each declarator: an error by default, a warning
/// under `-Wno-error=implicit-int` or the matching pragma, and nothing under
/// `-Wno-implicit-int`.
#[test]
fn a_declaration_without_a_type_specifier_takes_int_and_reports_it() {
    use super::Vm;
    use crate::diag::{Code, Config, Level, Selector};
    use crate::{CompileOptions, Compiler, Target};
    let src = "static x;\n\
               const y = 1;\n\
               typedef const ct;\n\
               g(void) { return 0; }\n\
               k(void);\n\
               void p(const a, register);\n\
               struct S { const c; const : 3; };\n\
               int r(e) { return e; }\n\
               int main(void) {\n\
               \tstatic i; register j = 1; typedef volatile vt;\n\
               \tfor (register n = 0; n < 1; n++) j += n;\n\
               \treturn i + j - 1 + (sizeof(const) != 4) + (const)0;\n\
               }\n";
    let compile = |config: Config| {
        let opts = CompileOptions::default().with_diag(config);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile()
    };
    let err = compile(Config::new()).err().map(|e| e.to_string());
    let err = err.unwrap_or_default();
    assert!(
        err.contains(":1:8: error: type defaults to `int` in declaration of `x` [B2011]"),
        "{err}"
    );
    assert_eq!(
        Selector::parse("implicit-int"),
        Some(Selector::Diagnostic(Code::IMPLICIT_INT))
    );
    let mut lowered = Config::new();
    lowered.error_for(Code::IMPLICIT_INT, false);
    let program = compile(lowered).unwrap_or_else(|e| panic!("{e}"));
    let got: alloc::vec::Vec<(u32, String)> = program
        .warnings
        .iter()
        .filter(|w| w.code == Code::IMPLICIT_INT && w.level == Level::Warning)
        .filter_map(|w| w.loc.as_ref().map(|l| (l.line, w.text.clone())))
        .collect();
    let decl = |name: &str| alloc::format!("type defaults to `int` in declaration of `{name}`");
    let type_name = "type defaults to `int` in type name".to_string();
    let want = [
        (1, decl("x")),
        (2, decl("y")),
        (3, decl("ct")),
        (4, "return type defaults to `int`".to_string()),
        (5, decl("k")),
        (6, decl("a")),
        (6, type_name.clone()),
        (7, decl("c")),
        (7, type_name.clone()),
        (8, "type of `e` defaults to `int`".to_string()),
        (10, decl("i")),
        (10, decl("j")),
        (10, decl("vt")),
        (11, decl("n")),
        (12, type_name.clone()),
        (12, type_name),
    ];
    assert_eq!(got, want);
    assert_eq!(Vm::new(program).run().unwrap(), 0);
    let mut silenced = Config::new();
    silenced.set_level(Code::IMPLICIT_INT, Level::Ignore);
    let program = compile(silenced).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        program
            .warnings
            .iter()
            .all(|w| w.code != Code::IMPLICIT_INT),
        "{:?}",
        program.warnings
    );
    let pragma = alloc::format!("#pragma GCC diagnostic warning \"-Wimplicit-int\"\n{src}");
    let program = Compiler::with_target(pragma, Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let lowered = program.warnings.iter();
    assert_eq!(lowered.filter(|w| w.code == Code::IMPLICIT_INT).count(), 16);
}

/// GNU C's `vector_size` makes a vector of the innermost element type,
/// through pointer, array and function derivations; the element is an integer
/// type other than `_Bool`, or a floating type, so a structure, `void` or
/// `_Bool` element is an error on a typedef, a member, an object or a
/// pointer.
#[test]
fn vector_size_applies_to_the_innermost_element_type() {
    use crate::{Compiler, Target};
    let compile = |src: &str| {
        let src = format!("struct S {{ int x; }};\n{src}\nint main(void) {{ return 0; }}\n");
        Compiler::with_target(src, Target::LinuxX64).compile()
    };
    for (src, ty) in [
        (
            "typedef struct S SV __attribute__((vector_size(16)));",
            "struct S",
        ),
        ("typedef void VV __attribute__((vector_size(16)));", "void"),
        (
            "typedef _Bool BV __attribute__((vector_size(16)));",
            "_Bool",
        ),
        (
            "struct M { struct S m __attribute__((vector_size(16))); };",
            "struct S",
        ),
        ("struct S obj __attribute__((vector_size(16)));", "struct S"),
        (
            "struct S *ptr __attribute__((vector_size(16)));",
            "struct S",
        ),
    ] {
        let msg = compile(src)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        let want = format!("invalid vector element type `{ty}`");
        assert!(
            msg.contains(&want) && msg.contains("[invalid-declaration]"),
            "`{src}`: {msg}"
        );
    }
    for src in [
        "typedef int IV __attribute__((vector_size(16)));",
        "typedef double DV __attribute__((vector_size(16)));",
        "typedef long double LV __attribute__((vector_size(32)));",
        "typedef __int128 WV __attribute__((vector_size(16)));",
        "struct M { short m __attribute__((vector_size(8))); };",
        "float obj __attribute__((vector_size(16)));",
        "enum E { E0 }; typedef enum E EV __attribute__((vector_size(16)));
         _Static_assert(sizeof(EV) == 16, \"enum lanes\");",
        "typedef float *P __attribute__((vector_size(16)));
         _Static_assert(sizeof(P) == 8 && sizeof(*(P)0) == 16, \"pointer typedef\");",
        "int *obj __attribute__((vector_size(16)));
         _Static_assert(sizeof obj == 8 && sizeof *obj == 16, \"pointer object\");",
        "struct M { char *m __attribute__((vector_size(16))); };
         _Static_assert(sizeof(struct M) == 8 && sizeof(*((struct M *)0)->m) == 16, \"member\");",
        "int (*pa)[2] __attribute__((vector_size(16)));
         _Static_assert(sizeof *pa == 32, \"pointer to array\");",
        "int a[2] __attribute__((vector_size(16)));
         _Static_assert(sizeof a == 32, \"array\");",
        "float (*fn(void)) __attribute__((vector_size(16)));
         _Static_assert(sizeof *fn() == 16, \"function\");",
        "__attribute__((vector_size(16))) int *lead;
         _Static_assert(sizeof *lead == 16, \"leading\");",
    ] {
        compile(src).unwrap_or_else(|e| panic!("`{src}`: {e}"));
    }
}

/// A `vector_size` or `mode` attribute after a declarator types that
/// declarator's entity at every declarator site, and no later declaration.
#[test]
fn a_trailing_type_attribute_types_its_own_declarator() {
    use crate::{Compiler, Target};
    let src = r#"
int proto(int v __attribute__((vector_size(16))), int m __attribute__((mode(QI))), int y) {
    _Static_assert(sizeof v == 16 && sizeof m == 1 && sizeof y == 4, "prototype");
    return 0;
}
int knr(v, y)
int v __attribute__((vector_size(16)));
int y;
{
    _Static_assert(sizeof v == 16 && sizeof y == 4, "old-style");
    return 0;
}
int main(void) {
    int a __attribute__((vector_size(16)));
    int b;
    int c __attribute__((mode(QI))), d;
    static int s __attribute__((vector_size(16)));
    extern int e __attribute__((vector_size(16)));
    int t;
    _Static_assert(sizeof a == 16 && sizeof b == 4, "automatic");
    _Static_assert(sizeof c == 1 && sizeof d == 4, "comma list");
    _Static_assert(sizeof s == 16 && sizeof e == 16 && sizeof t == 4, "static, extern");
    for (int i __attribute__((mode(QI))) = 0, j = 0; i < 1; i++) {
        _Static_assert(sizeof i == 1 && sizeof j == 4, "for");
    }
    return 0;
}
"#;
    Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
}

/// GNU C: an attribute list may trail a grouped declarator (a pointer to a
/// function or to an array) at block scope as at file scope, and applies to
/// that declarator.
#[test]
fn an_attribute_may_trail_a_grouped_declarator_at_block_scope() {
    use crate::{Compiler, Target};
    let src = r#"
int main(void) {
    int (*ap)[4] __attribute__((aligned(16))) = 0;
    int (*fp)(int) __attribute__((aligned(32))) = 0;
    typedef int (*fp_t)(int) __attribute__((aligned(16)));
    _Static_assert(__alignof__(ap) == 16 && __alignof__(fp) == 32, "objects");
    _Static_assert(__alignof__(fp_t) == 16, "typedef");
    for (int (*q)[2] __attribute__((aligned(64))) = 0; q;) {
        _Static_assert(__alignof__(q) == 64, "for");
    }
    return ap != 0 || fp != 0;
}
"#;
    Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
}

/// C99 6.5.4 and 6.3.2.1p3 in a constant initializer: a cast to a pointer
/// to an array, and an array-of-arrays compound literal, give a pointer to
/// an array, which stays the expression's type through arithmetic. The
/// initializer conversion compares that type, so a dropped `const` names
/// it, and a matching object draws nothing.
#[test]
fn a_constant_pointer_to_an_array_keeps_its_type() {
    use crate::{Compiler, Target};
    let src = "typedef const int CT2[][3];\n\
               static int (*a)[4] = (const int (*)[4])0x100 + 1;\n\
               static int (*b)[3] = (const int[2][3]){ { 1, 2, 3 }, { 4, 5, 6 } };\n\
               static int (*c)[3] = (CT2){ { 1, 2, 3 } };\n\
               static const char (*d)[4] = (const char (*)[4])\"abcdefgh\" + 1;\n\
               int main(void) { return (a != 0) + (b != 0) + (c != 0) + (d != 0); }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let warnings: alloc::vec::Vec<String> =
        program.warnings.iter().map(|w| w.to_string()).collect();
    for (line, text) in [
        (2, "(declared=int (*)[4], init=const int (*)[4])"),
        (3, "(declared=int (*)[3], init=const int (*)[3])"),
        (4, "(declared=int (*)[3], init=const int (*)[3])"),
    ] {
        let at = |w: &str| warning_at(w, line, "discards `const`");
        assert!(
            warnings.iter().any(|w| at(w) && w.contains(text)),
            "line {line}: {warnings:?}"
        );
    }
    assert_eq!(warnings.len(), 3, "{warnings:?}");
}

/// C99 6.7.5.1 and 6.7.7: in `F *const p` over a function-type typedef
/// `F`, the `*` forms the pointer to the function and the `const`
/// qualifies that pointer -- in a declarator, a parameter and a constant
/// expression's type name alike -- so a conversion of `&p` that drops it
/// warns as it does for the spelled-out `double (*const q)(double)`.
#[test]
fn a_qualifier_on_a_pointer_to_a_function_type_qualifies_the_pointer() {
    use crate::{Compiler, Target};
    let src = "typedef double F(double);\n\
               typedef int BinOp(int, int);\n\
               static double twice(double x) { return 2 * x; }\n\
               static int add(int a, int b) { return a + b; }\n\
               F *const p = twice;\n\
               double (*const q)(double) = twice;\n\
               F **pp = &p;\n\
               double (**qq)(double) = &q;\n\
               static BinOp *const op = add;\n\
               static BinOp **x = (BinOp *const *)&op;\n\
               void g(F *const r) { F **rr = &r; (void)rr; }\n\
               typedef const char *const *SP(int);\n\
               static const char *const *impl(int n) { (void)n; return 0; }\n\
               SP *sp = impl;\n\
               void h(void) { const char **s = sp(0); (void)s; }\n\
               int main(void) { return pp != 0 && qq != 0 && x != 0; }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let warnings: alloc::vec::Vec<String> =
        program.warnings.iter().map(|w| w.to_string()).collect();
    for (line, text) in [
        (
            7,
            "(declared=`double (**)(double)`, init=`double (* const *)(double)`)",
        ),
        (
            8,
            "(declared=`double (**)(double)`, init=`double (* const *)(double)`)",
        ),
        (
            10,
            "(declared=`int (**)(int, int)`, init=`int (* const *)(int, int)`)",
        ),
        (
            11,
            "(declared=`double (**)(double)`, init=`double (* const *)(double)`)",
        ),
        // The return type's own qualifiers stay below the absorbed level.
        (15, "(declared=const char**, init=const char* const *)"),
    ] {
        let at = |w: &str| warning_at(w, line, "discards `const`");
        assert!(
            warnings.iter().any(|w| at(w) && w.contains(text)),
            "line {line}: {warnings:?}"
        );
    }
    assert_eq!(warnings.len(), 5, "{warnings:?}");
}

/// C99 6.4.2.2p1 declares `__func__` as `static const char __func__[]`, so
/// it decays to a pointer to `const char` in an expression and in a
/// constant initializer alike, and a conversion to `char *` drops the
/// `const`.
#[test]
fn func_name_points_to_const_char() {
    use crate::{Compiler, Target};
    let src = "int f(void) {\n\
               \tchar *p = __func__;\n\
               \tstatic char *q = __func__;\n\
               \tconst char *ok = __func__;\n\
               \tstatic const char *sok = __func__;\n\
               \tchar *r;\n\
               \tr = __FUNCTION__;\n\
               \treturn p[0] + q[0] + ok[0] + sok[0] + r[0];\n\
               }\n\
               int main(void) { return f() == 5 * 'f' ? 0 : 1; }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let warnings: alloc::vec::Vec<String> =
        program.warnings.iter().map(|w| w.to_string()).collect();
    for (line, text) in [
        (2, "in initializer (declared=char*, init=const char*)"),
        (3, "in initializer (declared=char*, init=const char*)"),
        (7, "in assignment (lhs=char*, rhs=const char*)"),
    ] {
        let at = |w: &str| warning_at(w, line, "discards `const`");
        assert!(
            warnings.iter().any(|w| at(w) && w.contains(text)),
            "line {line}: {warnings:?}"
        );
    }
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert_eq!(super::run_str(src), 0);
}

/// C99 6.5.16.1p1: a pointer converts as if by assignment to a pointer to a
/// compatible type, and between any object pointer and a pointer to `void`;
/// a `char *` is no `void *`. Any other pair of pointers is B3029
/// incompatible-pointer-types, an error by default and a warning under
/// `-Wno-error=incompatible-pointer-types`, in an initializer, an
/// assignment, an argument and a return alike. Pointers to integer types
/// that differ only in signedness warn under B3032 pointer-sign, and
/// pointed-to types that differ only in nested qualifiers under B3011.
#[test]
fn an_incompatible_object_pointer_conversion_is_an_error() {
    use crate::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let src = "struct A { int a; }; struct B { int b; };\n\
               enum E { E0 }; enum F { F0 }; enum G { G0 = -1 };\n\
               void take(int *p);\n\
               char **ret(const char **p) { return p; }\n\
               void t(struct B *b, char *c, struct A *a, long *l, int two[2][3],\n\
               \tenum E *e, enum F *f, char **pp, double *d, long long *ll) {\n\
               \tstruct A *x1 = b; a = c; take(l); int *x2 = two; int (*x3)[4] = two;\n\
               \tint *x4 = e; enum E *x5 = f; const char *const *x6 = pp; void **x7 = (int **)0;\n\
               \tunsigned char **x8 = pp; float *x9 = d; long *x10 = ll;\n\
               \t(void)x1; (void)x2; (void)x3; (void)x4; (void)x5; (void)x6; (void)x7;\n\
               \t(void)x8; (void)x9; (void)x10;\n\
               }\n\
               void s(unsigned *u, unsigned char *uc, signed char *sc, unsigned short *us,\n\
               \tunsigned __int128 *uw) {\n\
               \tint *y1 = u; char *y2 = uc; char *y3 = sc; short *y4 = us; __int128 *y5 = uw;\n\
               \t(void)y1; (void)y2; (void)y3; (void)y4; (void)y5;\n\
               }\n\
               void ok(void *v, char *c, struct A *a, enum E *e, enum G *g, int (*n)[],\n\
               \tint (*q)[3], int *i) {\n\
               \tchar *z1 = v; void *z2 = c; struct A *z3 = v; unsigned *z4 = e; int *z5 = g;\n\
               \tint (*z6)[3] = n; const int (*z7)[3] = q; const int *z8 = i; const void *z9 = a;\n\
               \t(void)z1; (void)z2; (void)z3; (void)z4; (void)z5; (void)z6; (void)z7; (void)z8;\n\
               \t(void)z9;\n\
               }\n\
               int main(void) { return 0; }\n";
    let compile = |config: Config| {
        let opts = CompileOptions::default().with_diag(config);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile()
    };
    let msg = compile(Config::new())
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        msg.contains(":7:17: error: incompatible pointer types in initializer")
            && msg.contains("(declared=struct A*, init=struct B*) [B3029]"),
        "{msg}"
    );
    let mut lowered = Config::new();
    lowered.set_level(Code::INCOMPATIBLE_POINTER_TYPES, Level::Warning);
    let program = compile(lowered).unwrap_or_else(|e| panic!("{e}"));
    let warnings: alloc::vec::Vec<String> =
        program.warnings.iter().map(|w| w.to_string()).collect();
    let incompatible = [
        (7, "in initializer (declared=struct A*, init=struct B*)"),
        (7, "in assignment (lhs=struct A*, rhs=char*)"),
        (7, "in argument 1 of `take` (param=int*, arg=long*)"),
        (7, "in initializer (declared=int*, init=int (*)[3])"),
        (7, "in initializer (declared=int (*)[4], init=int (*)[3])"),
        (8, "(declared=int*, init=enum E*)"),
        (8, "(declared=enum E*, init=enum F*)"),
        (8, "(declared=void**, init=int**)"),
        (9, "(declared=unsigned char**, init=char**)"),
        (9, "(declared=float*, init=double*)"),
        (9, "(declared=long*, init=long long*)"),
    ];
    let nested = [
        (4, "in return (declared=char**, returned=const char**)"),
        (8, "(declared=const char* const *, init=char**)"),
    ];
    let sign = [
        (15, "(declared=int*, init=unsigned int*)"),
        (15, "(declared=char*, init=unsigned char*)"),
        (15, "(declared=char*, init=signed char*)"),
        (15, "(declared=short*, init=unsigned short*)"),
        (15, "__int128*, init=unsigned "),
    ];
    let found = |line: usize, code: &str, text: &str| {
        let at = |w: &str| warning_at(w, line, "");
        warnings
            .iter()
            .any(|w| at(w) && w.contains(text) && w.contains(code))
    };
    for (line, text) in incompatible {
        assert!(
            found(line, "[B3029]", text),
            "line {line} {text}: {warnings:?}"
        );
    }
    for (line, text) in sign {
        assert!(
            found(line, "[B3032]", text),
            "line {line} {text}: {warnings:?}"
        );
    }
    for (line, text) in nested {
        assert!(
            found(line, "[B3011]", text),
            "line {line} {text}: {warnings:?}"
        );
    }
    assert_eq!(
        warnings.len(),
        incompatible.len() + sign.len() + nested.len(),
        "{warnings:?}"
    );
    let mut quiet = Config::new();
    quiet.set_level(Code::INCOMPATIBLE_POINTER_TYPES, Level::Ignore);
    quiet.set_level(Code::POINTER_SIGN, Level::Ignore);
    quiet.set_level(Code::NESTED_QUALIFIERS, Level::Ignore);
    let program = compile(quiet).unwrap_or_else(|e| panic!("{e}"));
    assert!(program.warnings.is_empty(), "{:?}", program.warnings);
}

/// A pointer to a function is no pointer to its return type. It converts to
/// and from `void *` (C99 J.5.7) with no qualifier check; a return type's
/// qualifiers do not take part in compatibility (C17 6.7.6.3p5); against any
/// other object pointer it is incompatible (B3029). A parameter that leads
/// to a function is compared by its function type, at a call and inside
/// another function type, and every diagnostic prints the declarators. Only
/// a pointer to a function pointer, an object pointer, can discard a
/// qualifier of what it points to.
#[test]
fn a_pointer_to_a_function_converts_as_one() {
    use crate::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let src = "const void *get(void);\n\
               typedef int (*probe_t)(void);\n\
               void take_vp(void *p);\n\
               void take_lp(long *p);\n\
               void take_fp(probe_t p);\n\
               void take_cb(void (*cb)(int (*)(void)));\n\
               int (*fp)(void);\n\
               const int (*cfp)(void);\n\
               int g(int);\n\
               struct ops { probe_t probe; };\n\
               static probe_t s1 = (const void *)0;\n\
               static struct ops s2 = { (const void *)0 };\n\
               void c1(struct ops *o) { int (*f)(void) = get(); o->probe = get(); take_fp(get()); (void)f; }\n\
               void c2(void) { const int (*f)(void) = 0; void *v = f; take_vp(cfp); fp = cfp; take_fp(cfp); (void)v; }\n\
               void *c3(void) { return cfp; }\n\
               probe_t c4(void) { return get(); }\n\
               void c5(void) { long *q = &fp; int *ip = fp; take_lp(&fp); (void)q; (void)ip; }\n\
               long *c6(void) { return fp; }\n\
               void c7(void) { int (*const *pp)(void) = &fp; int (**qq)(void) = pp; (void)qq; }\n\
               void c8(void (*h)(int (*)(int))) { take_fp(g); take_cb(h); }\n";
    let compile = |config: Config| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_diag(config);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile()
    };
    let err = compile(Config::new()).err().map(|e| e.to_string());
    assert!(
        err.as_deref().is_some_and(|e| e.contains(":17:27: error")),
        "{err:?}"
    );
    let mut lowered = Config::new();
    lowered.set_level(Code::INCOMPATIBLE_POINTER_TYPES, Level::Warning);
    let program = compile(lowered).unwrap_or_else(|e| panic!("{e}"));
    let got: alloc::vec::Vec<(u32, Code, String)> = program
        .warnings
        .iter()
        .filter_map(|w| w.loc.as_ref().map(|l| (l.line, w.code, w.text.clone())))
        .collect();
    let incompatible = Code::INCOMPATIBLE_POINTER_TYPES;
    let want = [
        (
            17,
            incompatible,
            "(declared=`long*`, init=`int (**)(void)`)",
        ),
        (17, incompatible, "(declared=`int*`, init=`int (*)(void)`)"),
        (17, incompatible, "(param=`long*`, arg=`int (**)(void)`)"),
        (
            18,
            incompatible,
            "(declared=`long*`, returned=`int (*)(void)`)",
        ),
        (
            19,
            Code::DISCARDED_QUALIFIERS,
            "(declared=`int (**)(void)`, init=`int (* const *)(void)`)",
        ),
        (
            20,
            incompatible,
            "(param=`int (*)(void)`, arg=`int (*)(int)`)",
        ),
        (
            20,
            incompatible,
            "(param=`void (*)(int (*)(void))`, arg=`void (*)(int (*)(int))`)",
        ),
    ];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for ((line, code, text), (wline, wcode, wtext)) in got.iter().zip(want) {
        assert!(
            *line == wline && *code == wcode && text.contains(wtext),
            "{got:?}"
        );
    }
}

/// C99 6.5.2.2p7 converts each argument as if by assignment to its
/// parameter's type, whatever form the callee expression takes: a member,
/// an element, a dereferenced pointer, a conditional, a cast or a call's
/// result checks its arguments as a named function does, and the diagnostic
/// spells the callee as written. A callee with no prototype takes the
/// default argument promotions.
#[test]
fn a_call_through_any_callee_checks_its_arguments() {
    use crate::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let src = "typedef void (*int_fn)(int);\n\
               typedef void (*ptr_fn)(long *);\n\
               typedef void (*str_fn)(char *);\n\
               typedef void (*cb_fn)(int (*)(void));\n\
               struct S { int_fn cb; ptr_fn cq; str_fn cs; cb_fn cf; };\n\
               int_fn tab[1];\n\
               int_fn *pp;\n\
               int_fn get_int(void);\n\
               int x;\n\
               const char *ro;\n\
               int g(int);\n\
               void (*unproto)();\n\
               void calls(struct S *s, struct S v, int c, void *p) {\n\
               \ts->cb(\"x\");\n\
               \tv.cq(&x);\n\
               \ttab[0](\"y\");\n\
               \t(*pp)(\"z\");\n\
               \t(c ? s->cs : v.cs)(ro);\n\
               \t((cb_fn)p)(g);\n\
               \tget_int()(&x);\n\
               \tunproto(1.0f, \"w\");\n\
               \ts->cb(1);\n\
               \t(*pp)(2);\n\
               }\n";
    let compile = |config: Config| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_diag(config);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile()
    };
    let err = compile(Config::new()).err().map(|e| e.to_string());
    let stops = ":14:8: error: pointer assigned to integer in argument 1 of `s->cb`";
    assert!(err.as_deref().is_some_and(|e| e.contains(stops)), "{err:?}");
    let mut lowered = Config::new();
    lowered.set_level(Code::INCOMPATIBLE_POINTER_TYPES, Level::Warning);
    lowered.set_level(Code::INT_CONVERSION, Level::Warning);
    let program = compile(lowered).unwrap_or_else(|e| panic!("{e}"));
    let got: alloc::vec::Vec<(u32, Code, Level, String)> = program
        .warnings
        .iter()
        .filter_map(|w| {
            let line = w.loc.as_ref()?.line;
            Some((line, w.code, w.level, w.text.clone()))
        })
        .collect();
    let (int_conv, pointers) = (Code::INT_CONVERSION, Code::INCOMPATIBLE_POINTER_TYPES);
    let want = [
        (14, int_conv, "argument 1 of `s->cb` (param=int, arg=char*)"),
        (15, pointers, "argument 1 of `v.cq` (param=long*, arg=int*)"),
        (
            16,
            int_conv,
            "argument 1 of `tab[0]` (param=int, arg=char*)",
        ),
        (17, int_conv, "argument 1 of `(*pp)` (param=int, arg=char*)"),
        (
            18,
            Code::DISCARDED_QUALIFIERS,
            "argument 1 of `(c ? s->cs : v.cs)` (param=char*, arg=const char*)",
        ),
        (
            19,
            pointers,
            "argument 1 of `((cb_fn)p)` (param=`int (*)(void)`, arg=`int (*)(int)`)",
        ),
        (
            20,
            int_conv,
            "argument 1 of `get_int()` (param=int, arg=int*)",
        ),
    ];
    assert_eq!(got.len(), want.len(), "{got:?}");
    for ((line, code, level, text), (wline, wcode, wtext)) in got.iter().zip(want) {
        assert!(
            *line == wline && *code == wcode && *level == Level::Warning && text.contains(wtext),
            "{got:?}"
        );
    }
}

/// C99 6.7.8p11 converts each scalar of a brace initializer as by
/// assignment, so a pointer to a function initializes one only from a
/// compatible function type (6.7.5.3p15): a member, an element, a nested
/// aggregate's leaf, a designated one and a compound literal's alike, in
/// static and automatic objects. An incompatible one is the B3029 error; a
/// compatible one, a null pointer and a cast are silent.
#[test]
fn a_brace_initializer_compares_function_pointer_leaves() {
    use crate::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let src = "int f(void);\n\
               int g(int);\n\
               typedef int (*fn_t)(void);\n\
               struct T { fn_t m; fn_t arr[2]; };\n\
               struct T s1 = { g };\n\
               struct T s2 = { f, { f, g } };\n\
               fn_t a1[2] = { f, g };\n\
               fn_t a2[] = { g };\n\
               fn_t a3[2][1] = { { f }, { g } };\n\
               struct T s3 = { .m = g };\n\
               fn_t a4[3] = { [2] = g };\n\
               struct T st[2] = { { f }, { g } };\n\
               static fn_t *cl = (fn_t[]){ g };\n\
               fn_t ok[3] = { f, 0, (fn_t)g };\n\
               void h(int c) {\n\
               \tstruct T t1 = { g };\n\
               \tfn_t b1[2] = { f, g };\n\
               \tfn_t b2[1] = { c ? f : f };\n\
               \tstatic fn_t b3[1] = { g };\n\
               \tstruct T t2 = { .arr = { f, g } };\n\
               \tstruct T *t3 = &(struct T){ g };\n\
               \tfn_t *b4 = (fn_t[1]){ g };\n\
               \t(void)t1; (void)b1; (void)b2; (void)b3; (void)t2; (void)t3; (void)b4;\n\
               }\n";
    let compile = |config: Config| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_diag(config);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile()
    };
    let err = compile(Config::new()).err().map(|e| e.to_string());
    let stops = ":5:17: error: incompatible function pointer types in initializer";
    assert!(err.as_deref().is_some_and(|e| e.contains(stops)), "{err:?}");
    let mut lowered = Config::new();
    lowered.set_level(Code::INCOMPATIBLE_POINTER_TYPES, Level::Warning);
    let program = compile(lowered).unwrap_or_else(|e| panic!("{e}"));
    let lines: alloc::vec::Vec<u32> = program
        .warnings
        .iter()
        .filter(|w| {
            w.code == Code::INCOMPATIBLE_POINTER_TYPES
                && w.text
                    .contains("(declared=`int (*)(void)`, init=`int (*)(int)`)")
        })
        .filter_map(|w| w.loc.as_ref().map(|l| l.line))
        .collect();
    let want = [5, 6, 7, 8, 9, 10, 11, 12, 13, 16, 17, 19, 20, 21, 22];
    assert_eq!(lines, want, "{:?}", program.warnings);
    assert_eq!(program.warnings.len(), want.len(), "{:?}", program.warnings);
}

/// C99 6.5.16.1p1 lets a pointer gain qualifiers only on the type it points
/// to; a qualifier difference further down (`T **` as `const T **`) makes
/// the pointed-to types incompatible (6.7.3p9). That alone is B3011
/// incompatible-pointer-types-discards-qualifiers, a warning on every
/// target, in either direction and at any depth. A qualifier the pointed-to
/// type loses stays B3031, a gained one is silent, and any other mismatch is
/// still the B3029 error. A `wchar_t *` passed by address to a `PCWSTR *`
/// parameter (`const wchar_t **`) through a `WINAPI` function pointer is the
/// first shape.
#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn a_nested_qualifier_difference_between_pointer_targets_warns() {
    use crate::diag::Code;
    use crate::{CompileOptions, Compiler, Target};
    let src = "void f(char **pp, const char **cpp, char *const *pcp, char ***ppp) {\n\
               \tconst char **a = pp;\n\
               \tchar **b = cpp;\n\
               \tchar *const *c = pp;\n\
               \tchar **d = pcp;\n\
               \tconst char *const *e = pp;\n\
               \tconst char ***g = ppp;\n\
               \t(void)a; (void)b; (void)c; (void)d; (void)e; (void)g;\n\
               }\n";
    let shape = "#include <windows.h>\n\
                 typedef HRESULT (WINAPI *describe_fn)(HANDLE, PCWSTR *);\n\
                 static describe_fn get;\n\
                 int describe(void) {\n\
                 \twchar_t *name = 0;\n\
                 \tHRESULT hr = get(GetCurrentThread(), &name);\n\
                 \treturn hr >= 0 && name != 0;\n\
                 }\n";
    let codes = |src: &str, target: Target| -> alloc::vec::Vec<(u32, Code)> {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{}: {e}", target.id_str()))
            .warnings
            .iter()
            .filter_map(|w| w.loc.as_ref().map(|l| (l.line, w.code)))
            .collect()
    };
    let (nested, discarded) = (Code::NESTED_QUALIFIERS, Code::DISCARDED_QUALIFIERS);
    for target in [Target::LinuxX64, Target::MacOSAarch64, Target::WindowsX64] {
        assert_eq!(
            codes(src, target),
            [
                (2, nested),
                (3, nested),
                (5, discarded),
                (6, nested),
                (7, nested)
            ],
            "{}",
            target.id_str()
        );
    }
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        assert_eq!(codes(shape, target), [(6, nested)], "{}", target.id_str());
    }
    // clang's group name reaches both rows; gcc's name only the top-level
    // discard.
    let pragma = |p: &str| format!("#pragma {p}\n{src}");
    let ignored = codes(
        &pragma(r#"clang diagnostic ignored "-Wincompatible-pointer-types-discards-qualifiers""#),
        Target::LinuxX64,
    );
    assert!(ignored.is_empty(), "{ignored:?}");
    let gcc = codes(
        &pragma(r#"GCC diagnostic ignored "-Wdiscarded-qualifiers""#),
        Target::LinuxX64,
    );
    assert!(
        gcc.iter().all(|&(_, c)| c == nested) && gcc.len() == 4,
        "{gcc:?}"
    );
    let msg = Compiler::with_target(
        "void f(int *ip) { long *l = ip; (void)l; }\nint main(void) { return 0; }\n".to_string(),
        Target::LinuxX64,
    )
    .compile()
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(msg.contains("[B3029]"), "{msg}");
}

/// C99 6.5.16p2, 6.5.2.4p1 and 6.5.3.1p1: the left operand of an
/// assignment operator, and the operand of `++` and `--`, is a modifiable
/// lvalue, which an object of const-qualified type is not, nor a structure
/// or union with a const member at any depth (6.3.2.1p1). Each form is
/// B3033 modifiable-lvalue, an error: a const
/// object, a const pointer, a target through a pointer to const, a const
/// member, a member of a const object, a bit-field of either, and a whole
/// aggregate with a const member.
#[test]
fn an_assignment_to_a_read_only_object_is_an_error() {
    use crate::{Compiler, Target};
    let pre = "struct S { int a; const int c; unsigned bf : 3; };\n\
               struct W { struct S in; int b; };\n\
               union U { const int c; int i; };\n\
               int g;\n";
    let compile = |body: &str| {
        let src = format!("{pre}void f(void) {{ {body} }}\nint main(void) {{ return 0; }}\n");
        Compiler::with_target(src, Target::LinuxX64).compile()
    };
    for (body, text) in [
        (
            "const int x = 1; x = 2;",
            "assignment of a read-only object of type `const int`",
        ),
        (
            "const int x = 1; x += 2;",
            "assignment of a read-only object of type `const int`",
        ),
        (
            "const int x = 1; x++;",
            "increment of a read-only object of type `const int`",
        ),
        (
            "const int x = 1; --x;",
            "decrement of a read-only object of type `const int`",
        ),
        (
            "int *const p = &g; p = 0;",
            "assignment of a read-only object of type `int* const`",
        ),
        (
            "int *const p = &g; p++;",
            "increment of a read-only object of type `int* const`",
        ),
        (
            "const int *cp = &g; *cp = 1;",
            "assignment of a read-only object of type `const int`",
        ),
        (
            "const int *cp = &g; (*cp)++;",
            "increment of a read-only object of type `const int`",
        ),
        (
            "struct S s = {0}; s.c = 1;",
            "assignment of a read-only object of type `const int`",
        ),
        (
            "struct S s = {0}, t = {0}; s = t;",
            "assignment of a `struct S` object, whose member `c` is read-only",
        ),
        (
            "struct W w = {0}, v = {0}; w = v;",
            "assignment of a `struct W` object, whose member `in.c` is read-only",
        ),
        (
            "union U u = {0}, w = {0}; u = w;",
            "assignment of a `union U` object, whose member `c` is read-only",
        ),
        (
            "const struct S cs = {0}; cs.a = 1;",
            "assignment of a read-only object of type `const int`",
        ),
        (
            "const struct S cs = {0}; cs.bf++;",
            "increment of a read-only object of type `const unsigned int`",
        ),
        (
            "struct S s = {0}; struct S *sp = &s; sp->c = 1;",
            "assignment of a read-only object of type `const int`",
        ),
        (
            "int a[2]; const int (*pa)[2] = &a; (*pa)[0] = 1;",
            "assignment of a read-only object of type `const int`",
        ),
    ] {
        let msg = compile(body)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(
            msg.contains(text) && msg.contains("[B3033]"),
            "`{body}`: {msg}"
        );
    }
    for body in [
        "const int *cp = &g; cp = 0; cp++;",
        "struct W w = {0}; w.in.a = 1; w.b = 2; w.in.bf++;",
        "int x = 0; x = 1; x += 2; x++; --x;",
    ] {
        compile(body).unwrap_or_else(|e| panic!("`{body}`: {e}"));
    }
}

/// C99 6.7.3, 6.7.5.1: in `char *const (*p)[2]` the `const` qualifies the
/// array's element pointers and `p` itself is modifiable, while
/// `char *(*const p)[2]` qualifies `p`. A pointer to an array of pointers
/// keeps each qualifier at its own derivation, spelled with parentheses,
/// through an array typedef, and as a member.
#[test]
fn a_pointer_to_an_array_of_pointers_keeps_each_qualifier_at_its_level() {
    use crate::{Compiler, Target};
    let pre = "typedef char *const A[2];\n\
               struct M { const char *const (*names)[2]; };\n";
    let compile = |body: &str| {
        let src =
            format!("{pre}void f(struct M *m) {{ {body} }}\nint main(void) {{ return 0; }}\n");
        Compiler::with_target(src, Target::LinuxX64).compile()
    };
    for body in [
        "char *const (*p)[2]; p = 0;",
        "char *const *(*p)[2]; p = 0;",
        "char *const (**pp)[2]; *pp = 0; pp = 0;",
        "A *p; p = 0;",
        "m->names = 0;",
    ] {
        compile(body).unwrap_or_else(|e| panic!("`{body}`: {e}"));
    }
    for (body, ty) in [
        ("char *(*const p)[2] = 0; p = 0;", "char* (* const)[2]"),
        (
            "char *const (*const p)[2] = 0; p = 0;",
            "char* const (* const)[2]",
        ),
        (
            "char *const (*const *pp)[2] = 0; *pp = 0;",
            "char* const (* const)[2]",
        ),
        ("A *const p = 0; p = 0;", "char* const (* const)[2]"),
        ("char *const (*p)[2] = 0; (*p)[0] = 0;", "char* const"),
    ] {
        let msg = compile(body)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        let text = format!("assignment of a read-only object of type `{ty}`");
        assert!(msg.contains(&text), "`{body}`: {msg}");
    }
}

/// C99 6.3.1.3: an integer converted to an integer type that cannot
/// represent it changes value. For an integer constant converted
/// implicitly -- in an initializer, an assignment, an argument or a
/// return, to an object or a bit-field -- B3010 constant-conversion warns
/// by default. A value that fits the width at the other signedness keeps
/// its bits (`unsigned g = -1;`, `char c = 255;`); an explicit cast states the
/// conversion; `_Bool` takes any value. The lines and values below are the
/// ones gcc 16.2.1 reports on both Linux targets.
#[test]
fn an_implicit_conversion_that_changes_a_constant_warns() {
    use crate::diag::{Code, Config, Level};
    use crate::{CompileOptions, Compiler, Target};
    let src = "struct BF { int x : 3; unsigned y : 2; };\n\
               void fc(char c);\n\
               char r1(void) { return 300; }\n\
               unsigned char r2(void) { return -1; }\n\
               int g1 = 0x100000000LL;\n\
               unsigned g2 = -1;\n\
               char g3 = 255 - 128 * 2 + 255;\n\
               short g4 = 70000;\n\
               _Bool g5 = 2;\n\
               struct BF g6 = { 8, 4 };\n\
               char g7 = (char)300;\n\
               char g8[2] = { 256, 1 };\n\
               void f(void) {\n\
               \tchar c = 300;\n\
               \tunsigned char u = 255;\n\
               \tstruct BF s = { 0, 5 };\n\
               \tc = 1 << 8;\n\
               \ts.x = 8;\n\
               \ts.y = 3;\n\
               \tfc(-129);\n\
               \tc = (char)300 + 0;\n\
               \t(void)c; (void)u; (void)s;\n\
               }\n";
    let compile = |config: Config, target: Target| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_diag(config);
        Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{}: {e}", target.id_str()))
    };
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = compile(Config::new(), target);
        let lines: alloc::vec::Vec<u32> = program
            .warnings
            .iter()
            .filter(|w| w.code == Code::CONSTANT_CONVERSION)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect();
        assert_eq!(
            lines,
            [3, 5, 8, 10, 10, 12, 14, 16, 17, 18, 20],
            "{}: {:?}",
            target.id_str(),
            program.warnings
        );
        let text: alloc::vec::Vec<&str> =
            program.warnings.iter().map(|w| w.text.as_str()).collect();
        for want in [
            "implicit conversion from `long long` to `int` changes value from 4294967296 to 0",
            "implicit conversion from `int` to a 3-bit `int` bit-field changes value from 8 to 0",
            "implicit conversion from `int` to a 2-bit `unsigned int` bit-field changes value from 5 to 1",
            "implicit conversion from `int` to `char` changes value from 256 to 0",
        ] {
            assert!(
                text.contains(&want),
                "{}: {want}: {text:?}",
                target.id_str()
            );
        }
    }
    assert_eq!(
        Code::from_selector("overflow"),
        Some(Code::CONSTANT_CONVERSION)
    );
    let mut quiet = Config::new();
    quiet.set_level(Code::CONSTANT_CONVERSION, Level::Ignore);
    let program = compile(quiet, Target::LinuxX64);
    assert!(program.warnings.is_empty(), "{:?}", program.warnings);
    // An operand that is not evaluated converts nothing (C99 6.5.3.4p2,
    // 6.5.13p4, 6.5.14p4, 6.5.15p4), and a folded `__builtin_object_size`
    // is no integer constant expression: only lines 13, 16 and 17 warn.
    let src = "unsigned int u32(unsigned int n);\n\
               void use(char *p);\n\
               void sink(long v);\n\
               void f(char *addr, int order, int k) {\n\
               \tint sz = __builtin_object_size(addr, 0);\n\
               \tsink(sizeof((long)(order > u32(0x400000000ULL))));\n\
               \tsink(__builtin_constant_p(0x400000000ULL) ? 1 : u32(0x400000000ULL));\n\
               \tsink(0 && u32(0x400000000ULL));\n\
               \tsink(1 || u32(0x400000000ULL));\n\
               \tsink(_Generic(u32(0x400000000ULL), unsigned int: 1, default: 0));\n\
               \t__typeof__(u32(0x400000000ULL)) g = _Alignof(u32(0x400000000ULL));\n\
               \tsink(1 ? 0 : u32(0x400000000ULL));\n\
               \tsink(k ? u32(0x400000000ULL) : 0);\n\
               \tsink(0 ? u32(0x400000000ULL) : 0);\n\
               \tsink(g + sz);\n\
               \tsink(k && u32(0x400000000ULL));\n\
               \tchar q = 300;\n\
               \tsink(q);\n\
               }\n";
    let opts = CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let lines: alloc::vec::Vec<u32> = program
        .warnings
        .iter()
        .filter(|w| w.code == Code::CONSTANT_CONVERSION)
        .filter_map(|w| w.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [13, 16, 17], "{:?}", program.warnings);
}

/// C99 6.5.3.2p1: the operand of `&` is not declared `register`, nor a
/// member or element of such an object; 6.3.2.1p3 leaves a `register`
/// array's conversion to a pointer undefined, and badc rejects it as the
/// same request, except as either operand of a subscript. A `register`
/// struct's array member that converts is accepted. The outcomes below are
/// gcc 16's, the last one clang 22's.
#[test]
fn the_address_of_a_register_object_is_an_error() {
    use crate::{CompileOptions, Compiler, Target};
    let pre = "struct S { int m; int a[2]; };\nvoid use(int *);\n";
    let compile = |body: &str| {
        let src = format!("{pre}int f(register int p, int *x, int n) {{ {body} return 0; }}\n");
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src, Target::LinuxX64, opts).compile()
    };
    let arr = "register int a[2] = {1, 2};";
    let st = "register struct S s = {1, {2, 3}};";
    let ptr = "register int *q = x;";
    let one = "register int l = 1;";
    let refused = [
        ("p", String::from("int *r = &p; (void)r;")),
        ("l", format!("{one} int *r = &l; (void)r;")),
        ("l", format!("{one} (void)sizeof &l;")),
        ("l", format!("{one} __typeof__(&l) r = 0; (void)r;")),
        ("a", format!("{arr} int *r = a; (void)r;")),
        ("a", format!("{arr} (void)*a;")),
        ("a", format!("{arr} (void)(a + 1);")),
        ("a", format!("{arr} use(a);")),
        ("a", format!("{arr} (void)sizeof(a + 1);")),
        ("a", format!("{arr} __typeof__(a + 1) r = 0; (void)r;")),
        ("a", format!("{arr} (void)_Generic(a, int *: 1, int: 0);")),
        ("a", format!("{arr} int *r = &a[1]; (void)r;")),
        ("s", format!("{st} int *r = &s.m; (void)r;")),
        ("s", format!("{st} int *r = &s.a[1]; (void)r;")),
    ];
    for (name, body) in &refused {
        let err = compile(body).map(|_| ()).expect_err(body).to_string();
        let want = format!("address of `register` object `{name}` requested");
        assert!(err.contains(&want), "{body}\n{err}");
    }
    let accepted = [
        format!("{arr} (void)a[0]; (void)(a)[1]; (void)1[a];"),
        format!("{arr} (void)sizeof a; (void)sizeof(a); (void)sizeof((a));"),
        format!("{arr} (void)_Alignof(a); (void)__alignof__ a; __typeof__(a) b = {{0}}; (void)b;"),
        String::from("register int a[2][2] = {{1, 2}, {3, 4}}; (void)a[1][1];"),
        String::from("register int a[n]; a[0] = 1;"),
        format!("{st} (void)s.m; (void)s.a[1]; int *r = s.a; (void)r; struct S t = s; (void)t;"),
        format!("{ptr} (void)q[1]; int *r = &q[1]; r = &*q; (void)r;"),
    ];
    for body in &accepted {
        compile(body).unwrap_or_else(|e| panic!("{body}\n{e}"));
    }
}

/// `-flax-vector-conversions`: two vector types of one size convert
/// implicitly, any two under `all` (the bare flag, and `--msvc`, whose NEON
/// vectors are all one `__n128`) and two integer ones under `integer`; by
/// default neither. The conversion keeps the bits.
#[test]
fn lax_vector_conversions_admit_vectors_of_one_size() {
    use crate::{CompileOptions, Compiler, LaxVectors, Target};
    const INT: &str = "typedef int v4si __attribute__((vector_size(16)));\n\
        typedef long long v2di __attribute__((vector_size(16)));\n\
        typedef float v4sf __attribute__((vector_size(16)));\n\
        v2di widen(v4si v) { return v; }\n\
        void store(v2di *p, v4si v) { *p = v; }\n";
    const FLOAT: &str = "v4sf as_float(v4si v) { return v; }\n";
    let compiles = |src: &str, lax: Option<LaxVectors>, msvc: bool| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_lax_vectors(lax)
            .with_msvc(msvc);
        Compiler::with_options(src.to_string(), Target::WindowsAarch64, opts)
            .compile()
            .is_ok()
    };
    let both = alloc::format!("{INT}{FLOAT}");
    assert!(!compiles(INT, None, false));
    assert!(compiles(INT, Some(LaxVectors::Integer), false));
    assert!(!compiles(&both, Some(LaxVectors::Integer), false));
    assert!(compiles(&both, Some(LaxVectors::All), false));
    assert!(compiles(&both, None, true));
    assert!(!compiles(INT, Some(LaxVectors::None), true));
    let run = alloc::format!(
        "{INT}int main(void) {{ v4si a = {{1, 2, 3, 4}}; v2di b = widen(a); \
         return b[0] == 0x200000001LL && b[1] == 0x400000003LL ? 0 : 1; }}\n"
    );
    let opts = CompileOptions::default().with_lax_vectors(Some(LaxVectors::Integer));
    let program = Compiler::with_options(run, Target::LinuxX64, opts)
        .compile()
        .expect("compiles");
    assert_eq!(super::Vm::new(program).run().expect("run"), 0);
}

/// A bare `__attribute__((aligned))` takes `__BIGGEST_ALIGNMENT__`: 16 on
/// the x86-64 baseline and 32 under AVX (`-mavx`).
#[test]
fn bare_aligned_follows_the_biggest_alignment() {
    use super::Vm;
    use crate::{CompileOptions, Compiler, Target, X86Features};
    let src = "struct s { char c __attribute__((aligned)); };\n\
               _Static_assert(_Alignof(struct s) == __BIGGEST_ALIGNMENT__, \"\");\n\
               int main(void) { return _Alignof(struct s); }";
    let run = |ext: Option<&str>| -> i64 {
        let mut f = X86Features::NONE;
        if let Some(ext) = ext {
            f.enable(ext);
        }
        let opts = CompileOptions::default().with_x86_features(f);
        let program = Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
            .compile()
            .unwrap();
        Vm::new(program).run().unwrap()
    };
    assert_eq!(run(None), 16);
    assert_eq!(run(Some("sse4.2")), 16);
    assert_eq!(run(Some("avx")), 32);
}

/// The ACLE macros by target and extension set: ARMv8-A's off macOS and
/// the Apple M1's on it, a 2-byte `wchar_t` and no AAPCS64 macro on
/// Windows, `__ARM_NEON` with the Advanced SIMD set, and
/// `-mgeneral-regs-only` dropping the floating-point and SIMD ones.
#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn aarch64_targets_predefine_the_acle_macros() {
    use crate::{Aarch64Features, CompileOptions, Compiler, Target};
    let compiles = |target: Target, opts: CompileOptions, checks: &str| {
        let src = format!("{checks}\nint main(void) {{ return 0; }}\n");
        Compiler::with_options(src, target, opts)
            .compile()
            .map_err(|e| format!("{target:?}: {e:?}"))
            .unwrap();
    };
    let common = "_Static_assert(__ARM_ARCH == 8 && __ARM_ARCH_PROFILE == 'A', \"\");\n\
                  _Static_assert(__ARM_64BIT_STATE && __ARM_FP == 14, \"\");\n\
                  _Static_assert(__ARM_NEON == 1, \"\");\n";
    compiles(
        Target::LinuxAarch64,
        CompileOptions::default(),
        &format!(
            "{common}_Static_assert(__ARM_SIZEOF_WCHAR_T == 4 && __ARM_PCS_AAPCS64, \"\");\n\
             #ifdef __ARM_FEATURE_CRC32\n#error CRC32\n#endif"
        ),
    );
    compiles(
        Target::MacOSAarch64,
        CompileOptions::default(),
        &format!("{common}_Static_assert(__ARM_FEATURE_CRC32 && __ARM_FEATURE_SHA3, \"\");"),
    );
    compiles(
        Target::WindowsAarch64,
        CompileOptions::default(),
        &format!(
            "{common}_Static_assert(__ARM_SIZEOF_WCHAR_T == 2, \"\");\n\
             #ifdef __ARM_PCS_AAPCS64\n#error PCS\n#endif"
        ),
    );
    let mut v81 = Aarch64Features::for_arch("armv8.1-a").unwrap();
    v81.apply("crypto").unwrap();
    compiles(
        Target::LinuxAarch64,
        CompileOptions::default().with_aarch64_features(Some(v81)),
        "_Static_assert(__ARM_FEATURE_ATOMICS && __ARM_FEATURE_CRYPTO, \"\");",
    );
    compiles(
        Target::LinuxAarch64,
        CompileOptions::default().with_no_fp_regs(true),
        "#if defined __ARM_FP || defined __ARM_FEATURE_FMA || defined __ARM_NEON\n#error FP\n#endif",
    );
    // The Advanced SIMD extensions whose intrinsics <arm_neon.h> carries
    // predefine their macros, and code keyed on them takes those paths.
    let keyed = "#include <arm_neon.h>\n\
        #if !defined __ARM_FEATURE_DOTPROD || !defined __ARM_FEATURE_QRDMX \\\n\
            || !defined __ARM_FEATURE_FRINT || !defined __ARM_FEATURE_NUMERIC_MAXMIN\n\
        #error keyed\n#endif\n\
        uint32x4_t d(uint32x4_t r, uint8x16_t a, uint8x16_t b) { return vdotq_u32(r, a, b); }\n\
        int16x4_t q(int16x4_t r, int16x4_t a, int16x4_t b) { return vqrdmlah_s16(r, a, b); }\n\
        float32x4_t f(float32x4_t a) { return vrnd32xq_f32(a); }\n\
        float64x2_t m(float64x2_t a, float64x2_t b) { return vmaxnmq_f64(a, b); }";
    compiles(Target::MacOSAarch64, CompileOptions::default(), keyed);
    compiles(
        Target::LinuxAarch64,
        CompileOptions::default(),
        "#if !defined __ARM_FEATURE_NUMERIC_MAXMIN || defined __ARM_FEATURE_DOTPROD\n#error v8\n#endif",
    );
    let v86 = Aarch64Features::for_arch("armv8.6-a").unwrap();
    compiles(
        Target::LinuxAarch64,
        CompileOptions::default().with_aarch64_features(Some(v86)),
        "_Static_assert(__ARM_FEATURE_MATMUL_INT8 && __ARM_FEATURE_DOTPROD, \"\");",
    );
    compiles(
        Target::LinuxX64,
        CompileOptions::default(),
        "#ifdef __ARM_ARCH\n#error ARM\n#endif",
    );
}

/// C17 6.7.3 and 6.5.16.1: restrict qualifies the pointer it follows.
/// Only the outermost qualification is lost on value conversion.
#[test]
fn pointer_qualifiers_preserve_nested_restrict() {
    use super::Vm;
    use crate::diag::Code;
    let program = compile_str(
        r#"
        typedef int *P;
        void f(int **pp) { (void)pp; }
        void g(int *restrict *q) { f(q); }
        void h(int p[restrict]) {
            _Static_assert(_Generic(&p, int *restrict *: 1, default: 0), "array adjustment");
        }
        int main(void) {
            int *restrict *pp = 0;
            int **plain = 0;
            _Static_assert(!__builtin_types_compatible_p(int **, int *restrict *), "nested");
            _Static_assert(__builtin_types_compatible_p(int *restrict, int *), "outer");
            _Static_assert(__builtin_types_compatible_p(restrict P *, int *restrict *), "typedef");
            _Static_assert(_Generic((int *restrict)0, int *: 1, default: 0), "cast");
            _Static_assert(_Generic(1 ? pp : plain, int *restrict *: 1, default: 0), "conditional");
            return _Generic(pp, int **: 1, int *restrict *: 2, default: 3);
        }
        "#,
    );
    assert!(program.warnings.iter().any(|w| {
        w.code == Code::DISCARDED_QUALIFIERS
            && w.text.contains("restrict")
            && w.text.contains("argument 1")
    }));
    assert_eq!(Vm::new(program).run().unwrap(), 2);
}

#[test]
fn pointer_qualifiers_on_deep_objects_and_pointees() {
    use super::Vm;
    use crate::diag::Code;
    use crate::{Compiler, Target};
    for src in [
        "void f(void) { int ******** const p = 0; p = 0; }",
        "void g(int ******** const *q) { *q = 0; }",
    ] {
        let msg = Compiler::with_target(src.to_string(), Target::LinuxX64)
            .compile()
            .expect_err("assignment to a const-qualified pointer")
            .to_string();
        assert!(
            msg.contains("[B3033]") && msg.contains("int******** const"),
            "{msg}"
        );
    }
    let program = compile_str(
        r#"
        void h(int ******** volatile *r) { int ******** *x = r; (void)x; }
        int **** _Atomic a;
        int ******** _Atomic b;
        int main(void) {
            b = 0;
            _Static_assert(_Generic(&b, int ******** _Atomic *: 1, default: 0), "atomic");
            _Static_assert(!__builtin_types_compatible_p(int ********_Atomic *, int *********), "pointee");
            return b != 0;
        }
        "#,
    );
    assert!(program.warnings.iter().any(|w| {
        w.code == Code::DISCARDED_QUALIFIERS && w.text.contains("int******** volatile *")
    }));
    assert_eq!(Vm::new(program).run().unwrap(), 0);
}

/// The maximum derivation count is independent of how many levels carry
/// qualifiers. The same levels reached through a typedef compare equal.
#[test]
fn pointer_qualifiers_at_every_derivation() {
    let prefix = "*const volatile restrict ".repeat(47);
    compile_str(&format!(
        r#"
        typedef int {prefix} *const volatile restrict P;
        int main(void) {{
            P *p = 0;
            _Static_assert(_Generic(p, int {prefix} *const volatile restrict *: 1, default: 0), "all");
            _Static_assert(!__builtin_types_compatible_p(P *, int {prefix} *const volatile *), "last");
            _Static_assert(_Generic(*p, int {prefix} *: 1, default: 0), "outer removed");
            return 0;
        }}
        "#,
    ));
}
