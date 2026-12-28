use super::include::include_parent_dir;
use super::text::{
    ends_in_open_block_comment_once, scan_steps_taken, strip_c_comments, strip_c_comments_ref,
    unfold_and_strip, unfold_line_continuations, unfold_ref,
};
use super::*;
use crate::badc_codegen::diag::{Config, Level};

fn process(source: &str) -> String {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process(source).expect("preprocessor failed")
}

/// The `-H` trace for what `pp` recorded.
fn trace_lines(pp: &Preprocessor) -> Vec<String> {
    pp.include_records
        .iter()
        .map(IncludeRecord::trace_line)
        .collect()
}

/// Codes reported by the diagnostics of one pass, in order.
fn codes(pp: &Preprocessor) -> Vec<Code> {
    pp.sink.diagnostics().iter().map(|d| d.code).collect()
}

fn process_err(source: &str) -> String {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    match pp.process(source) {
        Ok(out) => panic!("expected error, got: {out}"),
        Err(e) => format!("{e}"),
    }
}

/// A chain of function-like macros, each passing its parenthesized argument
/// on: every `)` of the argument came from another macro of the chain and
/// had a hide set of its own, merged again at each level, the cube of the
/// chain (1,200 macros: 1.57 s, now 0.04 s). A union held by one of its
/// operands is that operand, so the tokens come to share the invocation's
/// set. The expansion is what it was, and the elements merged grow with the
/// square of the chain.
#[test]
fn a_chain_of_macros_shares_its_hide_sets() {
    let merged = |n: usize| {
        let mut src = String::from("#define A0(x) x\n");
        for k in 1..n {
            src += &format!("#define A{k}(x) A{}((x) + {k})\n", k - 1);
        }
        src += &format!("int v = A{}(1);\n", n - 1);
        super::expand::HS_MERGED.with(|c| c.set(0));
        let out = process(&src);
        let want: String = (0..n - 1).map(|_| "(").collect::<String>() + "1";
        let got: String = out.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(got.contains(&format!("intv={want})+{}", n - 1)), "{out}");
        super::expand::HS_MERGED.with(|c| c.get())
    };
    let (short, long) = (merged(40), merged(160));
    assert!(
        long <= 24 * short,
        "{short} elements merged for 40 macros, {long} for 160"
    );
}

#[test]
fn if_signed_right_shift_is_arithmetic() {
    for e in ["(-2 >> 1) == -1", "(-1 >> 1) == -1", "(-8 >> 2) == -2"] {
        let out = process(&format!("#if {e}\nTAKEN\n#else\nNOT\n#endif\n"));
        assert!(out.contains("TAKEN"), "{e}: {out}");
    }
    // Unsigned operands keep the logical (zero-fill) shift: an
    // over-i64 literal and a `u`-suffixed literal are both unsigned.
    let out = process("#if ((18446744073709551615 >> 31) >> 31) == 3\nY\n#else\nN\n#endif\n");
    assert!(out.contains('Y'), "{out}");
    let out = process("#if (0xFFFFFFFFFFFFFFFFu >> 63) == 1\nY\n#else\nN\n#endif\n");
    assert!(out.contains('Y'), "{out}");
}

#[test]
fn if_char_literal_takes_a_universal_character_name() {
    // C11 6.4.3: a universal character name in a `#if` character
    // constant means what it means outside one -- the UTF-8 bytes of its
    // code point, packed per C99 6.4.4.4p10 and read at the constant's
    // `int` type, so four of them give a negative value.
    for e in [
        r"'\u0024' == 0x24",
        r"'\u00E9' == 0xC3A9",
        r"'\U0001F600' == -257976192",
        r"'a\u00E9' == 0x61C3A9",
    ] {
        let out = process(&format!("#if {e}\nTAKEN\n#else\nNOT\n#endif\n"));
        assert!(out.contains("TAKEN"), "{e}: {out}");
    }
    // 6.4.3p2 bars the surrogates, a value below 00A0 outside {0024,
    // 0040, 0060}, and anything past the code space; p1 fixes the digit
    // count. The evaluator rejects rather than folding a wrong value.
    for e in [
        r"'\uD800' == 0",
        r"'\u0041' == 0x41",
        r"'\U00110000' == 0",
        r"'\u12' == 0",
    ] {
        let err = process_err(&format!("#if {e}\nX\n#endif\n"));
        assert!(err.contains("universal character name"), "{e}: {err}");
    }
}

#[test]
fn if_division_by_zero_is_error() {
    for src in [
        "#if 1/0\nX\n#endif\n",
        "#if 1%0\nX\n#endif\n",
        "#if 3/(2-2)\nX\n#endif\n",
    ] {
        assert!(
            process_err(src).contains("division by zero"),
            "expected division-by-zero error: {src}"
        );
    }
    // A short-circuited or not-taken zero divisor is unevaluated and
    // must not be diagnosed.
    for src in [
        "#if 1 ? 2 : 1/0\nX\n#endif\n",
        "#if 1 || 1/0\nX\n#endif\n",
        "#if 0 && 1/0\nZ\n#endif\n",
    ] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        assert!(pp.process(src).is_ok(), "dead branch must not error: {src}");
    }
}

/// A trailing operand in an `#if` expression is reported against the
/// file the directive is in, as every other `#if` diagnostic is.
#[test]
fn if_trailing_junk_names_the_file() {
    let err = process_err("#if 1 2\n#endif\n");
    assert!(
        err.starts_with("<source>:1: error: trailing junk in `#if` expression"),
        "{err}"
    );
}

#[test]
fn if_string_literal_equality_extension() {
    // c5 extension over C99 6.10.1p4: two strings compare by spelling
    // under `==` / `!=`, the encoding prefix excluded and escapes
    // undecoded, through parentheses and a macro expanding to a string.
    for (src, taken) in [
        ("#if __BADC_TARGET__ == \"macos-aarch64\"", true),
        ("#if __BADC_VERSION__ == \"0.1.0\"", true),
        ("#if __BADC_TARGET__ != \"win-x64\"", true),
        ("#if \"a\" == \"b\"", false),
        ("#if (\"a\") != (\"b\")", true),
        ("#if L\"a\" == \"a\"", true),
        ("#if \"a\\x41\" == \"aA\"", false),
        ("#define S \"a\"\n#if S == \"a\" && defined(S)", true),
        ("#if 0 || __BADC_TARGET__ == \"macos-aarch64\"", true),
        ("#if 0\n#elif __BADC_TARGET__ == \"macos-aarch64\"", true),
    ] {
        let out = process(&format!("{src}\ntaken_arm\n#else\nelse_arm\n#endif\n"));
        assert_eq!(out.contains("taken_arm"), taken, "{src}: {out}");
        assert_eq!(out.contains("else_arm"), !taken, "{src}: {out}");
    }
}

#[test]
fn if_string_operand_outside_equality_is_rejected() {
    // Every other operand position refuses a string by operator name,
    // evaluated or not, as does an integer on the other side of `==` /
    // `!=`; the controlling expression itself is the `#if` operand.
    for (expr, op) in [
        ("\"a\"", "#if"),
        ("\"\"", "#if"),
        ("(\"a\")", "#if"),
        ("!\"a\"", "!"),
        ("~\"a\"", "~"),
        ("-\"a\"", "-"),
        ("+\"a\"", "+"),
        ("\"a\" + 1", "+"),
        ("1 - \"a\"", "-"),
        ("\"a\" * 2", "*"),
        ("\"a\" / 2", "/"),
        ("\"a\" % 2", "%"),
        ("\"a\" << 1", "<<"),
        ("1 >> \"a\"", ">>"),
        ("\"a\" < \"b\"", "<"),
        ("\"a\" <= 1", "<="),
        ("\"a\" > \"b\"", ">"),
        ("\"a\" >= \"b\"", ">="),
        ("\"a\" & 1", "&"),
        ("\"a\" | 1", "|"),
        ("\"a\" ^ 1", "^"),
        ("\"a\" && 1", "&&"),
        ("0 && \"a\"", "&&"),
        ("\"a\" || 0", "||"),
        ("1 || \"a\"", "||"),
        ("\"a\" ? 1 : 2", "?:"),
        ("1 ? \"a\" : 2", "?:"),
        ("0 ? 1 : \"b\"", "?:"),
        ("\"1\" == 1", "=="),
        ("1 != \"1\"", "!="),
        ("__BADC_TARGET__ == 1", "=="),
        ("0 && \"a\" == 1", "=="),
    ] {
        let err = process_err(&format!("#if {expr}\nx\n#endif\n"));
        assert!(
            err.contains(&format!("string operand of `{op}`")),
            "{expr}: {err}"
        );
    }
    let err = process_err("#if 0\n#elif \"a\"\n#endif\n");
    assert!(err.contains("string operand of `#if`"), "{err}");
}

#[test]
fn if_identifier_left_by_expansion_is_zero() {
    // C99 6.10.1p4: an identifier remaining after macro expansion is 0,
    // a self-referential macro included; it is not a string operand.
    let out = process(
        "#define X X\n#define Y Y\n#if X\nx_arm\n#endif\n#if X == Y && !X\ny_arm\n#endif\n",
    );
    assert!(!out.contains("x_arm") && out.contains("y_arm"), "{out}");
}

#[test]
fn function_like_macro_arity_is_checked() {
    // C99 6.10.3p4: argument count must match parameter count.
    assert!(process_err("#define ID(x) (x)\nint a = ID(1, 2);\n").contains("ID"));
    assert!(process_err("#define ADD(a,b) ((a)+(b))\nint x = ADD(1);\n").contains("ADD"));
    assert!(process_err("#define FOO() 42\nint x = FOO(1);\n").contains("FOO"));
    // A fixed parameter with no argument is rejected even for a
    // variadic macro.
    assert!(process_err("#define F(a, b, ...) g(a, b)\nint x = F(1);\n").contains('F'));
    // Valid arities: zero-param called empty, variadic empty tail,
    // variadic surplus absorbed.
    assert!(process("#define FOO() 42\nint x = FOO();\n").contains("42"));
    let out =
        process("#define LOG(fmt, ...) f(fmt, __VA_ARGS__)\nLOG(\"a\");\nLOG(\"a\", 1, 2);\n");
    assert!(out.contains("f("), "{out}");
}

#[test]
fn predefined_macros_expand() {
    let out = process("char *t = __BADC_TARGET__;\nchar *v = __BADC_VERSION__;\n");
    assert!(out.contains("\"macos-aarch64\""));
    assert!(out.contains("\"0.1.0\""));
}

#[test]
fn sizeof_int128_is_predefined() {
    // Headers gate their own 128-bit typedefs on `__SIZEOF_INT128__`
    // rather than probing for the type, so it is predefined
    // unconditionally (not behind `--gnu`) and reads 16.
    let probe = "#ifdef __SIZEOF_INT128__\nyes __SIZEOF_INT128__\n#else\nno\n#endif\n";
    let out = process(probe);
    assert!(
        out.contains("yes 16"),
        "expected __SIZEOF_INT128__ predefined as 16, got: {out}"
    );
}

/// On Linux the feature-test macros come from the program's request, as
/// the GNU C library's `<features.h>` derives them, once a C library header
/// is included: nothing is predefined, the defaults stand when nothing is
/// requested, a requested POSIX level stands alone and silently, and
/// `_GNU_SOURCE` implies the rest. `<features.h>` is served there.
#[cfg(feature = "headers")]
#[test]
fn feature_test_macros_derive_from_the_request_on_linux() {
    let probe = "_DEFAULT_SOURCE _POSIX_SOURCE _POSIX_C_SOURCE _XOPEN_SOURCE";
    let derived = |target: Target, head: &str| {
        let mut pp = Preprocessor::new(target.id_str(), target, "0.1.0");
        let out = pp
            .process(&alloc::format!("{head}\n{probe}\n"))
            .expect("preprocessor failed");
        assert!(codes(&pp).is_empty(), "{head}: {:?}", codes(&pp));
        String::from(
            out.lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim(),
        )
    };
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        assert_eq!(derived(target, ""), probe);
        for (head, want) in [
            ("#include <stdio.h>", "1 1 200809L _XOPEN_SOURCE"),
            (
                "#define _POSIX_C_SOURCE 202405L\n#include <unistd.h>",
                "_DEFAULT_SOURCE _POSIX_SOURCE 202405L _XOPEN_SOURCE",
            ),
            (
                "#define _GNU_SOURCE\n#include <string.h>",
                "1 1 200809L 700",
            ),
            (
                "#define _XOPEN_SOURCE 600\n#include <stdlib.h>",
                "_DEFAULT_SOURCE 1 200112L 600",
            ),
            ("#include <features.h>", "1 1 200809L _XOPEN_SOURCE"),
            ("#include <stddef.h>", probe),
        ] {
            assert_eq!(derived(target, head), want, "{head}");
        }
    }
    assert_eq!(derived(Target::MacOSAarch64, "#include <stdio.h>"), probe);
}

#[test]
fn trigraphs_are_replaced_in_phase_one_when_enabled() {
    // C17 5.2.1.1: the nine trigraphs, `???=` keeping its first `?`, and
    // `??/` before a newline splicing the lines; any other `??x` stays.
    let src = "??=define X 1 ??/\n+ 1\nint a??(2??) = ??< X ??>; \"??!??'??-???=??z\"\n";
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.set_trigraphs(true);
    let out = pp.process(src).expect("preprocessor failed");
    assert!(out.contains("int a[2] = { 1 + 1 }; \"|^~?#??z\""), "{out}");
    let out = process(src);
    assert!(
        out.contains("??=define X 1"),
        "replaced without -trigraphs: {out}"
    );
}

#[test]
fn gnu_identity_macros_are_opt_in() {
    // `__GNUC__` and `__STRICT_ANSI__` are undefined by default.
    let probe = "#ifdef __GNUC__\nG yes\n#else\nG no\n#endif\n\
                 #ifdef __STRICT_ANSI__\nS yes\n#else\nS no\n#endif\n";
    let out = process(probe);
    assert!(
        out.contains("G no") && out.contains("S no"),
        "default: {out}"
    );

    // `enable_gnu` (the `--gnu` flag) defines both.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.enable_gnu(false, true);
    let out = pp.process(probe).expect("preprocessor failed");
    assert!(
        out.contains("G yes") && out.contains("S yes"),
        "--gnu: {out}"
    );

    // `-std=gnu*` keeps `__GNUC__` and drops `__STRICT_ANSI__`, the
    // combination a GNU dialect predefines. A header that gates a GNU
    // declaration on the pair -- an anonymous union naming both `rip` and
    // `eip` -- then reaches that declaration.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.enable_gnu(false, false);
    let out = pp.process(probe).expect("preprocessor failed");
    assert!(
        out.contains("G yes") && out.contains("S no"),
        "--gnu -std=gnu11: {out}"
    );
}

#[test]
fn msvc_identity_set_is_locked() {
    // `--msvc` adds cl 19.28's identity and removes `__STDC__`, as cl
    // leaves it undefined; the `_M_*` macro follows the architecture. cl's
    // C17 mode reports no atomics and no variable length arrays.
    for (target, arch) in [
        (
            Target::WindowsX64,
            &[("_M_AMD64", "100"), ("_M_X64", "100")][..],
        ),
        (Target::WindowsAarch64, &[("_M_ARM64", "1")][..]),
    ] {
        let base = Preprocessor::new(target.id_str(), target, "0.1.0");
        let mut msvc = Preprocessor::new(target.id_str(), target, "0.1.0");
        msvc.enable_msvc(target);
        let mut added: Vec<(String, String)> = msvc
            .macros
            .iter()
            .filter(|(k, _)| !base.macros.contains_key(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        added.sort();
        let mut want: Vec<(String, String)> = [
            ("_INTEGRAL_MAX_BITS", "64"),
            ("_MSC_BUILD", "0"),
            ("_MSC_EXTENSIONS", "1"),
            ("_MSC_FULL_VER", "192829333"),
            ("_MSC_VER", "1928"),
            ("__STDC_NO_ATOMICS__", "1"),
            ("__STDC_NO_VLA__", "1"),
        ]
        .iter()
        .chain(arch)
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
        want.sort();
        assert_eq!(added, want, "{target:?}");
        let removed: Vec<&String> = base
            .macros
            .keys()
            .filter(|k| !msvc.macros.contains_key(*k))
            .collect();
        assert_eq!(removed, ["__STDC__"], "{target:?}");
    }
}

#[test]
fn gnu_predefine_set_is_locked() {
    // Every macro `--gnu` adds over the default set, with its value. A
    // capability macro here is a promise about what badc backs, so the
    // list is exact in both directions: adding one requires backing the
    // feature, dropping one requires removing the promise.
    let base = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    let mut gnu = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    gnu.enable_gnu(false, true);
    let mut added: Vec<(String, String)> = gnu
        .macros
        .iter()
        .filter(|(k, _)| !base.macros.contains_key(*k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    added.sort();
    let version = crate::GNU_COMPAT_VERSION;
    let mut want: Vec<(String, String)> = [
        ("__GCC_ASM_FLAG_OUTPUTS__", "1"),
        ("__GCC_ATOMIC_BOOL_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_CHAR16_T_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_CHAR32_T_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_CHAR_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_INT_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_LLONG_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_LONG_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_POINTER_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_SHORT_LOCK_FREE", "2"),
        ("__GCC_ATOMIC_TEST_AND_SET_TRUEVAL", "1"),
        ("__GCC_ATOMIC_WCHAR_T_LOCK_FREE", "2"),
        ("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_1", "1"),
        ("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_2", "1"),
        ("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_4", "1"),
        ("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_16", "1"),
        ("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_8", "1"),
        ("__GNUC_STDC_INLINE__", "1"),
        ("__STRICT_ANSI__", "1"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
    .collect();
    let mut claim = version.split('.');
    for name in ["__GNUC__", "__GNUC_MINOR__", "__GNUC_PATCHLEVEL__"] {
        want.push((name.to_string(), claim.next().expect("x.y.z").to_string()));
    }
    want.push((
        "__VERSION__".to_string(),
        format!(
            "\"{version} Compatible badc {}\"",
            env!("CARGO_PKG_VERSION")
        ),
    ));
    want.sort();
    assert_eq!(added, want, "the --gnu predefine set changed");
    // `-std=gnu*` drops the ISO-conformance macro and nothing else.
    let mut gnu_dialect = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    gnu_dialect.enable_gnu(false, false);
    assert!(!gnu_dialect.macros.contains_key("__STRICT_ANSI__"));
    // The inline-model macro follows `gnu89_inline`; exactly one is set.
    let mut gnu89 = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    gnu89.enable_gnu(true, true);
    assert!(gnu89.macros.contains_key("__GNUC_GNU_INLINE__"));
    assert!(!gnu89.macros.contains_key("__GNUC_STDC_INLINE__"));
    // The asm flag-output macro is x86-only, as the feature is.
    let mut arm = Preprocessor::new("linux-aarch64", Target::LinuxAarch64, "0.1.0");
    arm.enable_gnu(false, true);
    assert!(!arm.macros.contains_key("__GCC_ASM_FLAG_OUTPUTS__"));
}

#[test]
fn segment_and_utf_capability_macros_track_the_feature() {
    // `__SEG_FS` / `__SEG_GS` report the x86 named address spaces, so
    // they follow the target rather than the dialect; the C11 UTF
    // encoding macros hold on every target.
    let probe = "#ifdef __SEG_GS\nGS yes\n#else\nGS no\n#endif\n\
                 #ifdef __SEG_FS\nFS yes\n#else\nFS no\n#endif\n\
                 U16 __STDC_UTF_16__\nU32 __STDC_UTF_32__\n";
    let mut x86 = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    let out = x86.process(probe).expect("preprocessor failed");
    assert!(out.contains("GS yes") && out.contains("FS yes"), "{out}");
    assert!(out.contains("U16 1") && out.contains("U32 1"), "{out}");
    let mut arm = Preprocessor::new("linux-aarch64", Target::LinuxAarch64, "0.1.0");
    let out = arm.process(probe).expect("preprocessor failed");
    assert!(out.contains("GS no") && out.contains("FS no"), "{out}");
    assert!(out.contains("U16 1") && out.contains("U32 1"), "{out}");
}

/// `-fgnuc-version=`: the identity claims the given version in the
/// `__GNUC__` triple and in `__VERSION__`.
#[test]
fn gnu_identity_claims_a_set_version() {
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.set_gnuc_version([4, 7, 0]);
    pp.enable_gnu(false, true);
    let out = pp
        .process("v __GNUC__ __GNUC_MINOR__ __GNUC_PATCHLEVEL__ __VERSION__\n")
        .expect("preprocessor failed");
    assert!(out.contains("v 4 7 0 \"4.7.0 Compatible badc "), "{out}");
}

#[test]
fn gnu_identity_version_derives_from_the_shared_claim() {
    // The `__GNUC__` triple and `__VERSION__` must state
    // `GNU_COMPAT_VERSION` -- the same claim `--version` prints --
    // and `__VERSION__` must name badc as the producer, in the
    // "<dialect> Compatible <producer>" form.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.enable_gnu(false, true);
    let out = pp
        .process("maj __GNUC__\nmin __GNUC_MINOR__\npat __GNUC_PATCHLEVEL__\nver __VERSION__\n")
        .expect("preprocessor failed");
    let mut claim = crate::GNU_COMPAT_VERSION.split('.');
    for label in ["maj", "min", "pat"] {
        let want = format!("{label} {}", claim.next().expect("x.y.z"));
        assert!(
            out.contains(&want),
            "expected {want:?} (GNU_COMPAT_VERSION component): {out}"
        );
    }
    let want_ver = format!(
        "ver \"{} Compatible badc {}\"",
        crate::GNU_COMPAT_VERSION,
        env!("CARGO_PKG_VERSION")
    );
    assert!(
        out.contains(&want_ver),
        "__VERSION__ does not identify badc: {out}"
    );
}

#[test]
fn vendor_and_stdc_pragmas_are_silent() {
    // The GCC / clang vendor pragmas c5 does not act on and the C99
    // 6.10.6 STDC pragmas must not warn. A `diagnostic` pragma naming
    // a catalog row is acted on, and is equally silent.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process(
        "#pragma GCC diagnostic push\n\
         #pragma GCC diagnostic ignored \"-Wunknown-pragmas\"\n\
         #pragma GCC diagnostic pop\n\
         #pragma GCC optimize(\"O2\")\n\
         #pragma clang loop unroll(disable)\n\
         #pragma STDC FP_CONTRACT OFF\n\
         int x;\n",
    )
    .expect("preprocessor failed");
    assert!(
        pp.sink.diagnostics().is_empty(),
        "unexpected warnings: {:?}",
        pp.sink.diagnostics()
    );

    // An unrecognized pragma still surfaces a warning.
    let mut pp2 = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp2.process("#pragma frobnicate widgets\nint y;\n")
        .expect("preprocessor failed");
    assert!(
        !pp2.sink.diagnostics().is_empty(),
        "unknown pragma should warn"
    );
}

#[test]
fn builtins_reach_the_parser_unexpanded() {
    // A builtin's call stays in the preprocessed output, so the parser
    // takes it from `-E` text as from a source file.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = "int f(int v) { return __builtin_expect(v > 1, 1) + __builtin_isdigit(v); }\n";
    let out = pp.process(src).expect("preprocessor failed");
    assert!(out.contains(src.trim_end()), "got: {out}");
}

#[test]
fn va_builtins_are_preregistered() {
    // The __builtin_va_* intrinsics are registered with no header, so
    // freestanding code reaches them directly; <stdarg.h>'s
    // `#pragma intrinsic` re-registration maps to the same ids.
    let pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    for name in [
        "__builtin_va_start",
        "__builtin_va_arg",
        "__builtin_va_end",
        "__builtin_va_copy",
    ] {
        assert!(pp.intrinsics.contains_key(name), "{name} not preregistered");
    }
}

#[test]
fn pragma_intrinsic_bare_and_quoted_forms() {
    // MSVC's `#pragma intrinsic(name, name, ...)` names bare identifiers
    // as an inlining hint; c5 registers the ones it lowers specially and
    // leaves the rest to the compiler, which reports those no intrinsic
    // header declares as MSVC's C4163. The quoted single-name form stays
    // strict.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process("#pragma intrinsic(alloca, _rotl8, __ll_lshift)\nint x;\n")
        .expect("bare intrinsic list must parse");
    assert!(
        pp.intrinsics.contains_key("alloca"),
        "known bare intrinsic registers"
    );
    assert!(
        !pp.intrinsics.contains_key("_rotl8"),
        "unknown bare intrinsic is left to the compiler, not registered"
    );
    let unresolved: Vec<&str> = (pp.unresolved_intrinsics.iter())
        .map(|(n, _)| n.as_str())
        .collect();
    assert_eq!(unresolved, ["_rotl8", "__ll_lshift"]);
    assert!(codes(&pp).is_empty(), "{:?}", pp.sink.diagnostics());
    assert_eq!(Code::from_msvc_number(4163), Some(IGNORED_PRAGMA_INTRINSIC));

    let mut pq = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pq.process("#pragma intrinsic(\"alloca\")\nint x;\n")
        .expect("quoted known intrinsic must parse");
    assert!(pq.intrinsics.contains_key("alloca"));

    // The quoted form stays strict: an unknown name is a typo, not a
    // silent no-op.
    let mut pr = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    assert!(
        pr.process("#pragma intrinsic(\"bogus\")\nint x;\n")
            .is_err(),
        "quoted unknown intrinsic must error"
    );
}

#[test]
fn self_referential_function_macro_in_nested_arg() {
    // C99 6.10.3.4: a self-referential function-like macro
    // (`#define M(x) M(inner(x))`) expands once and the recurring `M`
    // is not re-expanded, while `inner` in an argument still expands.
    // The blue-paint carries the painted `M(` through a nested call.
    let out = process(
        "#define TO_CAST(t, e) ((t)(e))\n\
         #define OBJ_CAST(op) TO_CAST(void*, (op))\n\
         #define GET(m) GET(OBJ_CAST(m))\n\
         #define DECREF(o) DECREF(OBJ_CAST(o))\n\
         void f(void *self) { DECREF(GET(self)); }\n",
    );
    assert!(
        out.contains("DECREF(((void*)((GET(((void*)((self))))))))"),
        "self-referential macros expanded wrong: {out}"
    );
    assert!(!out.contains("OBJ_CAST"), "leftover macro: {out}");
}

#[test]
fn lp64_predefined_for_lp64_targets_only() {
    let src = "#ifdef __LP64__\nint lp64;\n#endif\n#ifdef _LP64\nint _lp64;\n#endif\n";
    for t in [Target::MacOSAarch64, Target::LinuxAarch64, Target::LinuxX64] {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        let out = pp.process(src).expect("preprocessor failed");
        assert!(out.contains("int lp64;"), "{t:?} should define __LP64__");
        assert!(out.contains("int _lp64;"), "{t:?} should define _LP64");
    }
    // Windows is LLP64 (32-bit long), so neither macro is defined.
    for t in [Target::WindowsX64, Target::WindowsAarch64] {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        let out = pp.process(src).expect("preprocessor failed");
        assert!(!out.contains("int lp64;"), "{t:?} must not define __LP64__");
    }
}

/// `-mavx2`'s predefines are gcc 16's: the extension, those it implies,
/// and `__BIGGEST_ALIGNMENT__` 32.
#[test]
fn x86_extensions_predefine_their_macros() {
    let mut f = crate::badc_codegen::X86Features::NONE;
    f.enable("avx2");
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.set_x86_features(f);
    let out = pp
        .process("__AVX2__ __AVX__ __SSE4_2__ __POPCNT__ __XSAVE__ __BIGGEST_ALIGNMENT__ __FMA__\n")
        .expect("preprocessor failed");
    assert!(out.contains("1 1 1 1 1 32 __FMA__"), "{out}");
}

/// `set_unit_model` re-selects the whole data-model group, so an ILP32
/// unit carries no macro from the LP64 one and back again is exact.
/// Values are gcc 16.1.1's for `-m32` / `-m64` on `linux-x64`, the
/// x86-64 baseline ISA (`__MMX__`, `__SSE2__`) with the 64-bit model only.
#[test]
fn elf_class_selects_the_data_model_predefines() {
    use crate::{CodeModel, ElfClass};
    let probe = concat!(
        "#ifdef __x86_64__\nx86_64\n#endif\n#ifdef __amd64__\namd64\n#endif\n",
        "#ifdef __i386__\ni386\n#endif\n#ifdef __i386\ni386_bare\n#endif\n",
        "#ifdef __LP64__\nlp64\n#endif\n#ifdef __ILP32__\nilp32\n#endif\n",
        "#ifdef __SIZEOF_INT128__\nint128\n#endif\n",
        "#ifdef __MMX__\nmmx\n#endif\n#ifdef __SSE2__\nsse2\n#endif\n",
        "#ifdef __code_model_32__\ncm32\n#endif\n",
        "#ifdef __code_model_small__\ncmsmall\n#endif\n",
        "sizes __SIZEOF_POINTER__ __SIZEOF_LONG__ __SIZEOF_SIZE_T__ __SIZEOF_PTRDIFF_T__\n",
        "types __SIZE_TYPE__ / __PTRDIFF_TYPE__\n",
        "wchar __WCHAR_TYPE__ .\n",
    );
    let names64 = [
        "x86_64", "amd64", "lp64", "int128", "cmsmall", "mmx", "sse2",
    ];
    let names32 = ["i386", "i386_bare", "ilp32", "cm32"];
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.set_unit_model(ElfClass::Elf32, CodeModel::Small, false);
    let out = pp.process(probe).expect("preprocessor failed");
    for n in names32 {
        assert!(out.contains(n), "ELFCLASS32 must define {n}: {out}");
    }
    for n in names64 {
        assert!(!out.contains(n), "ELFCLASS32 must not define {n}: {out}");
    }
    assert!(out.contains("sizes 4 4 4 4"), "ILP32 widths: {out}");
    assert!(
        out.contains("types unsigned int / int"),
        "ILP32 size_t / ptrdiff_t: {out}"
    );
    assert!(out.contains("wchar long int ."), "i386 wchar_t: {out}");
    // Back to ELFCLASS64: no i386 macro survives the round trip.
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.set_unit_model(ElfClass::Elf32, CodeModel::Small, false);
    pp.set_unit_model(ElfClass::Elf64, CodeModel::Small, false);
    let out = pp.process(probe).expect("preprocessor failed");
    for n in names64 {
        assert!(out.contains(n), "ELFCLASS64 must define {n}: {out}");
    }
    for n in names32 {
        assert!(!out.contains(n), "ELFCLASS64 must not define {n}: {out}");
    }
    assert!(out.contains("sizes 8 8 8 8"), "LP64 widths: {out}");
    assert!(
        out.contains("types unsigned long / long"),
        "LP64 size_t / ptrdiff_t: {out}"
    );
    assert!(out.contains("wchar int ."), "LP64 wchar_t: {out}");
    // An ELFCLASS32 AArch64 object would be AArch32, which badc neither
    // encodes nor describes; the target's own model stands.
    let mut pp = Preprocessor::new(Target::LinuxAarch64.id_str(), Target::LinuxAarch64, "0.1.0");
    pp.set_unit_model(ElfClass::Elf32, CodeModel::Small, false);
    let out = pp.process(probe).expect("preprocessor failed");
    assert!(out.contains("lp64") && !out.contains("ilp32"), "{out}");
    assert!(out.contains("sizes 8 8 8 8"), "{out}");
}

/// The `__code_model_*__` name follows `-mcmodel` on the x86-64
/// targets, `-m16` / `-m32` override it to the 32-bit model, and the
/// aarch64 targets define none (measured with gcc 16.1.1).
#[test]
fn the_code_model_predefine_names_the_selected_model() {
    use crate::{CodeModel, ElfClass};
    let probe = concat!(
        "#ifdef __code_model_32__\ncm32\n#endif\n",
        "#ifdef __code_model_small__\ncmsmall\n#endif\n",
        "#ifdef __code_model_kernel__\ncmkernel\n#endif\n",
    );
    let cases = [
        (ElfClass::Elf64, CodeModel::Small, "cmsmall"),
        (ElfClass::Elf64, CodeModel::Kernel, "cmkernel"),
        (ElfClass::Elf32, CodeModel::Small, "cm32"),
    ];
    for (class, model, want) in cases {
        for t in [Target::LinuxX64, Target::WindowsX64] {
            let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
            pp.set_unit_model(class, model, false);
            let out = pp.process(probe).expect("preprocessor failed");
            for n in ["cm32", "cmsmall", "cmkernel"] {
                assert_eq!(
                    out.contains(n),
                    n == want,
                    "{t:?} {class:?} {model:?}: {out}"
                );
            }
        }
    }
    for t in [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        let out = pp.process(probe).expect("preprocessor failed");
        assert!(
            !out.contains("cm"),
            "{t:?} must define no code-model macro: {out}"
        );
    }
}

/// Sizes and underlying types the layout engine fixes across targets:
/// `long double` takes the target ABI's storage size (16 on both Linux
/// targets, 8 elsewhere; no `__float80` / `__float128` exists to
/// describe), `wint_t` is the bundled <wchar.h>'s `int` and on Windows
/// the C runtime's `unsigned short` (gcc for x86_64-w64-mingw32 predefines
/// `short unsigned int` and 2), a bare
/// `__attribute__((aligned))` resolves to 16, and `__WCHAR_TYPE__`
/// agrees with `__SIZEOF_WCHAR_T__` on every target.
/// `__CHAR16_TYPE__` / `__CHAR32_TYPE__` name the types C11
/// 6.4.4.4p3-p4 give `u'c'` and `U'c'`; neither tracks `wchar_t`, so
/// both hold on every target.
#[test]
fn type_size_predefines_match_the_layout_engine() {
    let probe = concat!(
        "ld __SIZEOF_LONG_DOUBLE__ wint __SIZEOF_WINT_T__ ",
        "align __BIGGEST_ALIGNMENT__ .\n",
        "winttype __WINT_TYPE__ .\n",
        "wchar __WCHAR_TYPE__ = __SIZEOF_WCHAR_T__ .\n",
        "c16 __CHAR16_TYPE__ c32 __CHAR32_TYPE__ .\n",
        "#if defined(__SIZEOF_FLOAT80__) || defined(__SIZEOF_FLOAT128__)\n",
        "phantom-float\n#endif\n",
    );
    for (t, wchar, ld, (wint, wint_size)) in [
        (Target::LinuxX64, "int = 4", 16, ("unsigned int", 4)),
        (
            Target::LinuxAarch64,
            "unsigned int = 4",
            16,
            ("unsigned int", 4),
        ),
        (Target::MacOSAarch64, "int = 4", 8, ("int", 4)),
        (
            Target::WindowsX64,
            "unsigned short = 2",
            8,
            ("unsigned short", 2),
        ),
        (
            Target::WindowsAarch64,
            "unsigned short = 2",
            8,
            ("unsigned short", 2),
        ),
    ] {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        let out = pp.process(probe).expect("preprocessor failed");
        assert!(
            out.contains(&format!("ld {ld} wint {wint_size} align 16 .")),
            "{t:?}: {out}"
        );
        assert!(out.contains(&format!("winttype {wint} .")), "{t:?}: {out}");
        assert!(out.contains(&format!("wchar {wchar} .")), "{t:?}: {out}");
        assert!(
            out.contains("c16 unsigned short c32 unsigned int ."),
            "{t:?}: {out}"
        );
        assert!(!out.contains("phantom-float"), "{t:?}: {out}");
    }
}

/// `-fshort-wchar` moves `__SIZEOF_WCHAR_T__` and `__WCHAR_TYPE__`
/// together on every target: 2 and an unsigned 16-bit spelling, which
/// is what gcc 16.1.1 reports (`short unsigned int`, the same type).
/// The Windows targets are already there, so the flag leaves them and
/// its absence does not widen them. `<stddef.h>` keys its typedef on
/// `__SIZEOF_WCHAR_T__`, so the pair is the type the unit sees.
#[test]
fn short_wchar_moves_the_wchar_predefines() {
    use crate::{CodeModel, ElfClass};
    let probe = "wchar __WCHAR_TYPE__ = __SIZEOF_WCHAR_T__ .\n";
    for (t, wide) in [
        (Target::LinuxX64, "int = 4"),
        (Target::LinuxAarch64, "unsigned int = 4"),
        (Target::MacOSAarch64, "int = 4"),
        (Target::WindowsX64, "unsigned short = 2"),
        (Target::WindowsAarch64, "unsigned short = 2"),
    ] {
        for (short_wchar, want) in [(false, wide), (true, "unsigned short = 2")] {
            let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
            pp.set_unit_model(ElfClass::Elf64, CodeModel::Small, short_wchar);
            let out = pp.process(probe).expect("preprocessor failed");
            assert!(
                out.contains(&format!("wchar {want} .")),
                "{t:?} short_wchar={short_wchar}: {out}"
            );
        }
    }
    // The i386 spelling is `long int` at the default width; the
    // narrowed one wins over it, as the width does.
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.set_unit_model(ElfClass::Elf32, CodeModel::Small, true);
    let out = pp.process(probe).expect("preprocessor failed");
    assert!(out.contains("wchar unsigned short = 2 ."), "ILP32: {out}");
}

/// C99 5.2.4.2.2 characteristics, in the `__FLT_*` / `__DBL_*` /
/// `__LDBL_*` spellings third-party headers test directly. `float` is
/// binary32 and `double` binary64 everywhere; the LDBL row describes
/// the storage format badc gives the type per target: x87 80-bit on
/// linux-x64 and IEEE binary128 on linux-aarch64, as their psABIs
/// define it, and binary64 on the targets whose ABI defines it that way.
/// `__DECIMAL_DIG__` follows the widest format (5.2.4.2.2p11).
#[test]
fn float_characteristic_predefines_describe_the_target_formats() {
    let probe = concat!(
        "flt __FLT_MANT_DIG__ __FLT_DIG__ __FLT_DECIMAL_DIG__ .\n",
        "dbl __DBL_MANT_DIG__ __DBL_DIG__ __DBL_MAX_EXP__ .\n",
        "ldbl __LDBL_MANT_DIG__ __LDBL_DIG__ __LDBL_MAX_EXP__ .\n",
        "radix __FLT_RADIX__ decimal __DECIMAL_DIG__ .\n",
        "#if __LDBL_MANT_DIG__ == __DBL_MANT_DIG__\n",
        "ldbl-is-dbl\n#endif\n",
        "traits __FLT_HAS_DENORM__ __DBL_HAS_INFINITY__ __LDBL_HAS_QUIET_NAN__ .\n",
    );
    for (t, ldbl, decimal, is_dbl) in [
        (Target::LinuxX64, "ldbl 64 18 16384 .", 21, false),
        (Target::LinuxAarch64, "ldbl 113 33 16384 .", 36, false),
        (Target::MacOSAarch64, "ldbl 53 15 1024 .", 17, true),
        (Target::WindowsX64, "ldbl 53 15 1024 .", 17, true),
        (Target::WindowsAarch64, "ldbl 53 15 1024 .", 17, true),
    ] {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        let out = pp.process(probe).expect("preprocessor failed");
        assert!(out.contains("flt 24 6 9 ."), "{t:?}: {out}");
        assert!(out.contains("dbl 53 15 1024 ."), "{t:?}: {out}");
        assert!(out.contains(ldbl), "{t:?}: {out}");
        assert!(
            out.contains(&format!("radix 2 decimal {decimal} .")),
            "{t:?}: {out}"
        );
        assert_eq!(out.contains("ldbl-is-dbl"), is_dbl, "{t:?}: {out}");
        assert!(out.contains("traits 1 1 1 ."), "{t:?}: {out}");
    }
}

#[test]
fn glibc_predefined_for_linux_targets_only() {
    let probe = "#ifdef __GLIBC__\nint have;\n#endif\n\
                 #if defined(__GLIBC__) && __GLIBC__==2 && __GLIBC_MINOR__==17\n\
                 int baseline;\n#endif\n";
    for t in [Target::LinuxAarch64, Target::LinuxX64] {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        let out = pp.process(probe).expect("preprocessor failed");
        assert!(out.contains("int have;"), "{t:?} should define __GLIBC__");
        assert!(
            out.contains("int baseline;"),
            "{t:?} should define __GLIBC__==2 / __GLIBC_MINOR__==17"
        );
    }
    // Not glibc: macOS is Darwin libc, Windows links the CRT.
    for t in [
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        let out = pp.process(probe).expect("preprocessor failed");
        assert!(
            !out.contains("int have;"),
            "{t:?} must not define __GLIBC__"
        );
    }
}

#[test]
fn glibc_cli_define_and_undef_win() {
    // The CLI define/undef lists are applied after the target
    // predefines (compiler::configure_preprocessor), so an explicit
    // `-U __GLIBC__` removes the Linux baseline and `-D __GLIBC__=<v>`
    // overrides its value. This mirrors that exact ordering.
    let undef = "#ifdef __GLIBC__\nint present;\n#endif\n";
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.undef("__GLIBC__");
    let out = pp.process(undef).expect("preprocessor failed");
    assert!(!out.contains("int present;"), "-U __GLIBC__ must remove it");

    let over = "#if __GLIBC__==9\nint nine;\n#endif\n";
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.define("__GLIBC__", "9");
    let out = pp.process(over).expect("preprocessor failed");
    assert!(out.contains("int nine;"), "-D __GLIBC__=9 must override");
}

#[test]
fn define_substitutes_in_subsequent_lines() {
    let out = process("#define FOO 42\nint x = FOO;\n");
    assert!(out.contains("int x = 42;"));
}

#[test]
fn macro_body_block_comment_spanning_lines() {
    // A `\`-continued macro whose body holds a block comment that
    // spans a physical-line break, where the comment-opening line
    // carries no trailing `\`. The newline inside the comment must
    // not terminate the definition (C99 5.1.1.2). Before the fix the
    // body truncated at the comment and `b = 1;` leaked to file scope.
    let src = "#define M(x) \\\n    do { \\\n        /* one\n           two */ \\\n        x = 1; \\\n    } while (0)\nint after;\nM(after);\n";
    let out = process(src);
    // The whole body is one macro, so `do {` and `while (0)` land on
    // the expansion line together and `after` is the only file-scope
    // object before the expansion.
    assert!(out.contains("do {"), "macro body lost: {out:?}");
    assert!(out.contains("while (0)"), "macro tail leaked: {out:?}");
    assert!(out.contains("int after;"), "{out:?}");
}

#[test]
fn block_comment_open_detector() {
    assert!(ends_in_open_block_comment_once("foo /* bar"));
    assert!(!ends_in_open_block_comment_once("foo /* bar */ baz"));
    assert!(!ends_in_open_block_comment_once("foo // /* not open"));
    assert!(!ends_in_open_block_comment_once("s = \"/*\""));
    assert!(ends_in_open_block_comment_once("c = '/' ; /* open"));
}

#[test]
fn cli_empty_define_expands_to_nothing() {
    // `-D NAME` (no `=`) is `1`; `-D NAME=` (with `=`, empty) stays
    // empty and expands to nothing -- the cpp convention, e.g.
    // `-DPRIVATE=` so `PRIVATE void f();` is `void f();`.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.define("EMPTY", "");
    pp.define("ONE", "1");
    let out = pp
        .process("EMPTY void f(void);\nint x = ONE;\n")
        .expect("preprocessor failed");
    assert!(out.contains("void f(void);"), "got: {out:?}");
    assert!(
        !out.contains("1 void f"),
        "empty define leaked a 1: {out:?}"
    );
    assert!(out.contains("int x = 1;"));
}

/// C99 6.10.3p2: a macro redefined with another kind, parameter list or
/// replacement list draws a warning, the new definition replacing the old;
/// an identical list (white-space separation alike, 6.10.3p1) and a
/// redefinition inside a system header do not. The lines are the ones gcc
/// 16 and clang 22 report for the same unit.
#[cfg(feature = "headers")]
#[test]
fn a_macro_redefined_differently_is_reported() {
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    let out = pp
        .process(
            "#define A(x) x\n#define A(x) L##x\n\
             #define B 1\n#define B 2\n\
             #define C(x, y) x + y\n#define C(x,  y)   x   +   y\n\
             #define D a+b\n#define D a + b\n\
             #define E \"a  b\"\n#define E \"a b\"\n\
             #define F(x) x\n#define F(y) y\n\
             #define G 1\n#define G(x) 1\n\
             #define H(...) __VA_ARGS__\n#define H(...) __VA_ARGS__\n\
             #define EXIT_SUCCESS 1\n#include <stdlib.h>\n\
             int b = B, s = EXIT_SUCCESS;\n",
        )
        .expect("preprocessor failed");
    assert!(out.contains("int b = 2, s = 0;"), "{out}");
    let lines: Vec<u32> = pp
        .sink
        .diagnostics()
        .iter()
        .filter(|d| d.code == super::MACRO_REDEFINED)
        .filter_map(|d| d.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [2, 4, 8, 10, 12, 14]);
    assert_eq!(
        pp.sink.diagnostics()[0].text,
        "`A` redefined",
        "{:?}",
        pp.sink.diagnostics()
    );
}

/// The empty `__counted_by` family is badc's fallback for an attribute it
/// does not implement, which neither gcc nor clang predefines, so a
/// definition replaces it with no diagnostic; a definition replacing that
/// one, or a predefine they also make, is reported.
#[test]
fn a_definition_replaces_a_fallback_predefine_silently() {
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.process(
        "#define __counted_by(member) __attribute__((__counted_by__(member)))\n\
         #define __counted_by_le(member) __counted_by(member)\n\
         #define __counted_by_be\n\
         #define __counted_by(member) member\n\
         #define __CHAR_BIT__ 9\n",
    )
    .expect("preprocessor failed");
    let lines: Vec<u32> = pp
        .sink
        .diagnostics()
        .iter()
        .filter(|d| d.code == super::MACRO_REDEFINED)
        .filter_map(|d| d.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [4, 5]);
}

/// `-D NAME[=BODY]` reads as `#define NAME BODY` (`1` without `=`, as POSIX
/// `c99` specifies), so a name with a parameter list defines a function-like
/// macro and an operand the directive rejects is an error. The expansions
/// are gcc 16's and clang 22's for the same options.
#[test]
fn cli_define_takes_the_define_directives_operand() {
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    for (name, body) in [
        ("SQ(x)", "((x)*(x))"),
        ("ONE(x)", "1"),
        ("ADD(a,b)", "a+b"),
        ("V(...)", "f(__VA_ARGS__)"),
        ("E()", "e=1"),
        ("OBJ", "a=b"),
    ] {
        pp.define(name, body);
    }
    let out = pp
        .process("#ifdef SQ\nint a = SQ(7), b = ONE(5), c = ADD(2, 3);\n#endif\nV(1, 2) E() OBJ\n")
        .expect("preprocessor failed");
    assert!(
        out.contains("int a = ((7)*(7)), b = 1, c = 2+3;"),
        "got: {out:?}"
    );
    assert!(out.contains("f(1, 2) e=1 a=b"), "got: {out:?}");
    for (name, text) in [
        ("1X", "macro name must be an identifier"),
        ("F(1)", "`1` is not a macro parameter"),
        ("F(x,x)", "duplicate macro parameter `x`"),
        ("F(x", "expected `,` or `)` after macro parameter `x`"),
    ] {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        pp.define(name, "x");
        let err = pp.process("int i;\n").unwrap_err().to_string();
        assert!(
            err.contains(&format!("<command-line>:1: error: `-D {name}`: {text}")),
            "{name}: {err}"
        );
    }
}

/// C99 6.10.3p10 closes a function-like macro's identifier list with `)`;
/// a line ending inside it is an error that defines nothing, and none in a
/// skipped group.
#[test]
fn an_unclosed_macro_parameter_list_is_an_error() {
    for (src, text) in [
        ("F(x 1", "expected `,` or `)` after macro parameter `x`"),
        ("F(x", "expected `)` before end of line"),
        ("F(x, y", "expected `)` before end of line"),
        ("F(", "macro parameter expected before end of line"),
        ("F(x,", "macro parameter expected before end of line"),
        ("F(...", "expected `)` after `...`"),
        ("F(x...", "expected `)` after `...`"),
    ] {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        let err = pp
            .process(&format!("#define {src}\nint F;\n"))
            .unwrap_err()
            .to_string();
        assert!(err.contains(&format!(":1: error: {text}")), "{src}: {err}");
    }
    let out = process("#if 0\n#define F(x\n#endif\nint F;\n");
    assert!(out.contains("int F;"), "{out}");
}

#[test]
fn macro_to_macro_substitution_chains() {
    let out = process("#define A B\n#define B 5\nint x = A;\n");
    assert!(out.contains("int x = 5;"));
}

#[test]
fn pragma_operator_once_marks_file() {
    // C99 6.10.9: `_Pragma("once")` in the main file is handled like
    // `#pragma once` and leaves no tokens in the output.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process("_Pragma(\"once\")\nint x = 1;\n")
        .expect("preprocessor failed");
    assert!(!out.contains("_Pragma"), "operator leaked: {out:?}");
    assert!(out.contains("int x = 1;"));
}

#[test]
fn variadic_stringize_keeps_the_source_spacing() {
    // C99 6.10.3.2p2: the stringized spelling keeps the argument tokens
    // as written -- a space only where the source had one. gcc 16:
    // S(left-a,right-b) is "left-a,right-b", S1(one, two ,three)
    // is "one, two ,three".
    let out = process(
        "#define S1(x...) #x\n#define S(x...) S1(x)\n\
         const char *a = S(left-a,right-b);\n\
         const char *b = S1(one, two ,three);\n",
    );
    assert!(out.contains("\"left-a,right-b\""), "{out}");
    assert!(out.contains("\"one, two ,three\""), "{out}");
}

#[test]
fn pragma_operator_via_macro_stringize() {
    // The operand can be produced by the `#x` stringize feeding the
    // operator (`_Pragma(#x)`), the common `DO_PRAGMA` idiom.
    let out = process("#define DO_PRAGMA(x) _Pragma(#x)\nDO_PRAGMA(once)\nint y = 2;\n");
    assert!(!out.contains("_Pragma"), "operator leaked: {out:?}");
    assert!(out.contains("int y = 2;"));
}

#[test]
fn pragma_operator_pack_emits_inline_directive() {
    // `pack` is position-sensitive, so the operator re-emits an
    // inline `#pragma pack` for the lexer to fold at this point.
    let out = process("_Pragma(\"pack(1)\")\nstruct S { char a; };\n");
    assert!(out.contains("#pragma pack(1)"), "no inline pack: {out:?}");
}

#[test]
fn a_pragma_operator_leaves_its_line_numbered() {
    // The re-emitted directive takes a line of its own; a marker after it
    // gives the rest of the source line its number back.
    let out = process("int a;\n_Pragma(\"pack(1)\") struct S { char a; };\nint b;\n");
    assert!(
        out.contains("\n#pragma pack(1)\n# 2 \"<source>\"\n struct S { char a; };\nint b;"),
        "{out:?}"
    );
}

#[test]
fn preprocessed_output_keeps_the_pragmas_the_pass_consumes() {
    // `-E` output is compiled again, so a pragma the pass acted on is
    // written where it stood, directive or operator. A compile keeps
    // its output free of them; both register the intrinsics.
    let src = "#pragma intrinsic(\"alloca\")\n\
               #define FABS _Pragma(\"intrinsic(\\\"fabs\\\")\")\n\
               FABS int x;\n";
    for keep in [true, false] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.set_keep_pragmas(keep);
        let out = pp.process(src).expect("preprocessor failed");
        assert!(pp.intrinsics.contains_key("alloca") && pp.intrinsics.contains_key("fabs"));
        assert_eq!(
            out.contains("\n#pragma intrinsic(\"alloca\")\n"),
            keep,
            "{out:?}"
        );
        assert_eq!(
            out.contains("\n#pragma intrinsic(\"fabs\")\n# 3 \"<source>\"\n int x;"),
            keep,
            "{out:?}"
        );
        assert_eq!(out.matches("intrinsic").count(), if keep { 2 } else { 0 });
    }
}

#[test]
fn preprocessed_input_is_not_preprocessed_again() {
    // A `.i` unit: no text is expanded, `#define`
    // has no effect, line markers and pragmas act, and nothing is
    // force-included.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.set_preprocessed(true);
    pp.force_includes.push("never_opened.h".to_string());
    let src = "# 7 \"orig.c\"\n\
               #define A 1\n\
               int a = A + __LINE__;\n\
               #pragma intrinsic(\"alloca\")\n\
               #\n\
               _Pragma(\"pack(1)\") int b;\n";
    let out = pp.process(src).expect("preprocessed input passes");
    assert!(
        out.contains("# 7 \"orig.c\"\n\nint a = A + __LINE__;\n"),
        "{out:?}"
    );
    assert!(out.contains("_Pragma(\"pack(1)\") int b;"), "{out:?}");
    assert!(!out.contains("never_opened"), "{out:?}");
    assert!(pp.intrinsics.contains_key("alloca"));

    for directive in ["#include \"x.h\"", "#if 0", "#error no"] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.set_preprocessed(true);
        let err = pp
            .process(&format!("int x;\n{directive}\n"))
            .expect_err(directive);
        let d = &err.diagnostics()[0];
        assert_eq!(
            (d.code, d.loc.as_ref().map(|l| l.line)),
            (Code::DIRECTIVE, Some(2))
        );
    }
}

#[test]
fn pragma_operator_ignored_inside_string_literal() {
    // The operator name inside a string literal is ordinary text.
    let out = process("const char *s = \"_Pragma(\\\"once\\\")\";\n");
    assert!(out.contains("\"_Pragma(\\\"once\\\")\""), "got: {out:?}");
}

#[test]
fn msvc_pragma_operator_warning_leaves_no_tokens() {
    // MSVC `__pragma(tokens)` carries a `#pragma` directive with a raw
    // token operand; `warning(...)` is handled and contributes no tokens.
    let out = process("__pragma(warning(disable : 4201))\nint x = 1;\n");
    assert!(!out.contains("__pragma"), "operator leaked: {out:?}");
    assert!(out.contains("int x = 1;"));
}

#[test]
fn pragma_warning_tolerates_space_before_paren() {
    // MSVC allows a space between the keyword and its argument list:
    // `#pragma warning ( disable : N )`. That must dispatch like the
    // no-space form, not fall through to the unknown-pragma warning.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process("#pragma warning ( disable : 4214 )\nint x = 1;\n")
        .expect("preprocessor failed");
    assert!(
        !pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("unknown")),
        "spaced warning pragma warned as unknown: {:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn msvc_pragma_operator_pack_emits_inline_directive() {
    // `pack` via `__pragma` re-emits an inline `#pragma pack` like the
    // C99 `_Pragma` path, so the lexer folds it at this position.
    let out = process("__pragma(pack(1))\nstruct S { char a; };\n");
    assert!(out.contains("#pragma pack(1)"), "no inline pack: {out:?}");
}

#[test]
fn msvc_pragma_operator_ignored_inside_string_literal() {
    // The operator name inside a string literal is ordinary text.
    let out = process("const char *s = \"__pragma(warning(pop))\";\n");
    assert!(out.contains("\"__pragma(warning(pop))\""), "got: {out:?}");
}

#[test]
fn push_macro_saves_a_definition_and_pop_macro_reinstates_it() {
    // A stack per name keeps what `push_macro` saw: an object-like or
    // function-like definition, or none.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process(
            "#define X 1\n\
             #pragma push_macro(\"X\")\n\
             #undef X\n\
             #define X 2\n\
             x2 = X;\n\
             #pragma pop_macro(\"X\")\n\
             x1 = X;\n\
             #define F(a) (a + 1)\n\
             #pragma push_macro ( \"F\" )\n\
             #undef F\n\
             #define F 7\n\
             f7 = F(0);\n\
             _Pragma(\"pop_macro(\\\"F\\\")\")\n\
             f1 = F(0);\n\
             __pragma(push_macro(\"U\"))\n\
             #define U 3\n\
             #pragma pop_macro(\"U\")\n\
             #ifdef U\n\
             u_defined;\n\
             #endif\n\
             #define N 1\n\
             #define M 9\n\
             #pragma push_macro(\"N\")\n\
             #pragma push_macro(\"M\")\n\
             #undef N\n\
             #define N 2\n\
             #pragma push_macro(\"N\")\n\
             #undef M\n\
             #undef N\n\
             #pragma pop_macro(\"N\")\n\
             n2 = N, m = M;\n\
             #pragma pop_macro(\"N\")\n\
             n1 = N;\n\
             #pragma pop_macro(\"M\")\n\
             m9 = M;\n",
        )
        .expect("preprocessor failed");
    for want in [
        "x2 = 2;",
        "x1 = 1;",
        "f7 = 7(0);",
        "f1 = (0 + 1);",
        "n2 = 2, m = M;",
        "n1 = 1;",
        "m9 = 9;",
    ] {
        assert!(out.contains(want), "{want}: {out:?}");
    }
    assert!(!out.contains("u_defined"), "{out:?}");
    assert!(
        pp.sink.diagnostics().is_empty(),
        "{:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn a_pop_macro_with_no_matching_push_is_reported_and_keeps_the_definition() {
    // Nothing to pop: the pragma is reported and changes no definition.
    let src = "#define X 1\n\
               #pragma pop_macro(\"X\")\n\
               x = X;\n\
               #pragma push_macro(\"X\")\n\
               #pragma pop_macro(\"X\")\n\
               #pragma pop_macro(\"X\")\n\
               y = X;\n";
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp.process(src).expect("preprocessor failed");
    assert!(out.contains("x = 1;") && out.contains("y = 1;"), "{out:?}");
    assert_eq!(
        codes(&pp),
        vec![PRAGMA_POP_WITHOUT_PUSH, PRAGMA_POP_WITHOUT_PUSH]
    );
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process(&format!("#pragma warning(disable : 4602)\n{src}"))
        .expect("preprocessor failed");
    assert!(
        pp.sink.diagnostics().is_empty(),
        "{:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn a_push_macro_operand_other_than_one_string_literal_is_an_error() {
    // The operand is one parenthesized string literal.
    for pragma in [
        "push_macro(X)",
        "push_macro",
        "pop_macro()",
        "push_macro(\"X\" \"Y\")",
        "pop_macro(\"X)",
        "push_macro(\"X\\\")",
        "push_macro(L\"X\")",
        "pop_macro(\"X\"",
    ] {
        let err = process_err(&format!("#pragma {pragma}\n"));
        assert!(
            err.contains("expects a macro name in quotes"),
            "{pragma}: {err}"
        );
    }
    // A longer pragma name is another pragma.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process("#pragma push_macros(\"X\")\n")
        .expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA]);
}

#[test]
fn push_macro_and_pop_macro_leave_nothing_in_preprocessed_output() {
    // `-E` consumes the pair: the expansion already reflects it.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.set_keep_pragmas(true);
    let out = pp
        .process(
            "#define X 1\n\
             #pragma push_macro(\"X\")\n\
             #undef X\n\
             _Pragma(\"pop_macro(\\\"X\\\")\")\n\
             int x = X;\n",
        )
        .expect("preprocessor failed");
    assert!(!out.contains("_macro"), "{out:?}");
    assert!(out.contains("int x = 1;"), "{out:?}");
}

#[test]
fn a_macro_stack_operator_applies_where_the_rescan_meets_it() {
    // C99 6.10.9; gcc 16 and clang: the tokens after the operator on its
    // line, from the source, a replacement or an argument, expand under the
    // state it leaves. An argument's own expansion leaves the operator to
    // the rescan, which meets it once per use of the parameter, and not at
    // all for an unused or stringized one.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process(
            "#define ID(a) a\n\
             #define TWICE(a) a a\n\
             #define DROP(a)\n\
             #define STR(a) #a\n\
             #define X 1\n\
             #pragma push_macro(\"X\")\n\
             #undef X\n\
             _Pragma(\"pop_macro(\\\"X\\\")\") x1 = X;\n\
             #define Y 2\n\
             #pragma push_macro(\"Y\")\n\
             #undef Y\n\
             #define POP_Y _Pragma(\"pop_macro(\\\"Y\\\")\") Y\n\
             y2 = POP_Y, Y;\n\
             #define Z 3\n\
             #pragma push_macro(\"Z\")\n\
             #undef Z\n\
             z3 = ID(_Pragma(\"pop_macro(\\\"Z\\\")\") Z);\n\
             #define W 4\n\
             #pragma push_macro(\"W\")\n\
             #undef W\n\
             #define W 5\n\
             #pragma push_macro(\"W\")\n\
             #undef W\n\
             w4 = TWICE(_Pragma(\"pop_macro(\\\"W\\\")\")) W;\n\
             #define V 6\n\
             #pragma push_macro(\"V\")\n\
             #undef V\n\
             v = DROP(_Pragma(\"pop_macro(\\\"V\\\")\")) V;\n\
             s = STR(_Pragma(\"pop_macro(\\\"V\\\")\")) V;\n\
             v6 = __pragma(pop_macro(\"V\")) V;\n",
        )
        .expect("preprocessor failed");
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for want in [
        "x1 = 1;",
        "y2 = 2, 2;",
        "z3 = 3;",
        "w4 = 4;",
        "v = V;",
        "s = \"_Pragma(\\\"pop_macro(\\\\\\\"V\\\\\\\")\\\")\" V;",
        "v6 = 6;",
    ] {
        assert!(out.contains(want), "{want}: {out:?}");
    }
    assert!(
        pp.sink.diagnostics().is_empty(),
        "{:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn preprocessed_output_writes_an_expanded_pragma_operator_where_it_stands() {
    // `-E` writes each operator of an expansion as a `#pragma` line at
    // its position among the tokens around it.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.set_keep_pragmas(true);
    let out = pp
        .process(
            "#define QUIET(s) _Pragma(\"GCC diagnostic push\") \
             _Pragma(\"GCC diagnostic ignored \\\"-Wint-conversion\\\"\") s \
             _Pragma(\"GCC diagnostic pop\")\n\
             QUIET(int *d1 = 1;) int *d2 = 2;\n",
        )
        .expect("preprocessor failed");
    let mut from = 0;
    for want in [
        "\n#pragma GCC diagnostic push\n",
        "\n#pragma GCC diagnostic ignored \"-Wint-conversion\"\n",
        " int *d1 = 1;",
        "\n#pragma GCC diagnostic pop\n",
        " int *d2 = 2;",
    ] {
        let at = out[from..]
            .find(want)
            .unwrap_or_else(|| panic!("{want:?}: {out:?}"));
        from += at + want.len();
    }
}

#[test]
fn named_rest_variadic_macro_binds_tail() {
    // `#define foo(rest...)` reaches the trailing args through `rest`.
    let out = process("#define F(args...) g(args)\nF(1, 2, 3);\n");
    assert!(out.contains("g(1, 2, 3);"), "got: {out:?}");
}

#[test]
fn named_rest_variadic_macro_fixed_plus_tail() {
    let out = process("#define F(a, rest...) g(a, rest)\nF(1, 2, 3);\n");
    assert!(out.contains("g(1, 2, 3);"), "got: {out:?}");
}

#[test]
fn named_rest_variadic_macro_paste_elides_comma() {
    // `, ##rest` drops the comma when the tail is empty, matching the
    // `, ##__VA_ARGS__` GNU behavior.
    let out = process("#define F(a, rest...) g(a, ##rest)\nF(1);\nF(1, 2);\n");
    assert!(out.contains("g(1);"), "empty tail not elided: {out:?}");
    assert!(out.contains("g(1, 2);"), "non-empty tail: {out:?}");
}

// GNU `, ## __VA_ARGS__` keeps the comma before a written, empty argument.
#[test]
fn comma_paste_keeps_the_comma_before_an_empty_written_tail() {
    let out = process(
        "#define H(a, ...) h(a, ## __VA_ARGS__)\n#define N(a, rest...) n(a, ## rest)\n\
         #define G(...) g(x, ## __VA_ARGS__)\n#define E(a, ...) e(a, ## __VA_ARGS__ end)\n\
         H(1); H(1,); H(); H(,); N(1); N(1,); G(); E(1); E(1,);\n",
    );
    let words: alloc::string::String = out
        .lines()
        .filter(|l| !l.starts_with('#'))
        .collect::<alloc::vec::Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect();
    assert_eq!(
        words, "h(1);h(1,);h();h(,);n(1);n(1,);g(x);e(1end);e(1,end);",
        "got: {out:?}"
    );
}

#[test]
fn named_rest_variadic_macro_stringize() {
    let out = process("#define S(rest...) #rest\nconst char *s = S(a, b);\n");
    assert!(out.contains("\"a, b\""), "got: {out:?}");
}

#[test]
fn function_like_macro_substitutes_params() {
    let out = process("#define ADD(a, b) ((a) + (b))\nint x = ADD(1, 2);\n");
    assert!(
        out.contains("int x = ((1) + (2));"),
        "fn-like macro should substitute both params:\n{out}"
    );
}

#[test]
fn function_like_macro_preserves_nested_call_args() {
    // Args with nested parens / calls shouldn't be split by the
    // top-level comma scanner.
    let out = process("#define WRAP(x) f(x)\nint y = WRAP(g(1, 2));\n");
    assert!(
        out.contains("int y = f(g(1, 2));"),
        "nested-paren args should round-trip:\n{out}"
    );
}

#[test]
fn function_like_macro_only_fires_when_followed_by_paren() {
    // `va_end` style: calling with parens expands; the bare name
    // (no parens) stays a plain identifier.
    let out = process("#define NOOP(x)\nNOOP(arg);\nint NOOP;\n");
    assert!(out.contains(";\nint NOOP;"));
}

#[test]
fn function_like_macro_fires_with_paren_on_next_line() {
    // C99 6.10.3: white space, including a newline, may separate a
    // function-like macro's name from the `(` that invokes it. A name at
    // the end of a line with its `(` on the following line is still a
    // call and must expand.
    let out = process("#define ADD(a, b) ((a) + (b))\nint x = ADD\n    (1, 2);\n");
    assert!(out.contains("((1) + (2))"), "got: {out:?}");
}

#[test]
#[cfg(feature = "std")]
fn guarded_mutual_include_is_not_cyclic() {
    // Two headers may include each other when an include guard breaks the
    // recursion: the second pass over a guarded header skips its body
    // (C99 6.10.1 / 6.10.2). The preprocessor must process the re-include
    // rather than reject it as a cycle on the bare observation that the
    // name is already on the include path.
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("badc_pp_guard_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::File::create(dir.join("a.h"))
        .unwrap()
        .write_all(b"#ifndef A_H\n#define A_H\n#include \"b.h\"\nint a_marker;\n#endif\n")
        .unwrap();
    std::fs::File::create(dir.join("b.h"))
        .unwrap()
        .write_all(b"#ifndef B_H\n#define B_H\n#include \"a.h\"\nint b_marker;\n#endif\n")
        .unwrap();
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(dir.to_str().unwrap());
    let out = pp
        .process("#include \"a.h\"\n")
        .expect("guarded mutual include must not be reported cyclic");
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(
        out.matches("a_marker").count(),
        1,
        "a body included once:\n{out}"
    );
    assert_eq!(
        out.matches("b_marker").count(),
        1,
        "b body included once:\n{out}"
    );
}

#[test]
fn stringify_operator_quotes_argument() {
    let out = process("#define STR(x) #x\nchar *s = STR(hello world);\n");
    assert!(
        out.contains("\"hello world\""),
        "stringification should produce a string literal:\n{out}"
    );
}

#[test]
fn stringify_escapes_quote_and_backslash() {
    // The arg is the string-literal token `"hi"` (a balanced-quoted
    // pair) -- macro_args parses it as one arg whose text is
    // literally `"hi"`. Stringification must wrap that in another
    // pair of quotes and escape the inner ones, yielding
    // `"\"hi\""`.
    let out = process("#define STR(x) #x\nchar *s = STR(\"hi\");\n");
    assert!(
        out.contains("\"\\\"hi\\\"\""),
        "stringification must escape `\"`:\n{out}"
    );
}

#[test]
fn a_file_name_is_escaped_wherever_it_becomes_a_string_literal() {
    // A Windows path is what reaches this: `\U` opens a universal
    // character name, so `__FILE__` naming `...\UefiApp\...` failed to
    // lex once the lexer diagnosed an incomplete one. `\` and `"` are
    // escaped in both positions.
    let name = "R:\\src\\UefiApp\\a\"b.c";
    let want = "\"R:\\\\src\\\\UefiApp\\\\a\\\"b.c\"";
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.set_source_label(name);
    let out = pp.process("__FILE__\n").expect("preprocessor failed");
    assert!(
        out.contains(want),
        "__FILE__ must expand to a valid string literal:\n{out}"
    );
    // The line marker names the same file, and the two escaped
    // independently -- only the marker did. Assert they agree so a
    // third copy cannot drift from either.
    assert_eq!(
        super::directive::format_line_marker(1, name),
        alloc::format!("# 1 {want}\n")
    );
}

#[test]
fn token_paste_joins_tokens() {
    let out = process("#define PASTE(a, b) a ## b\nint PASTE(x, y) = 0;\n");
    assert!(
        out.contains("int xy = 0;"),
        "## should produce the joined identifier:\n{out}"
    );
}

// C99 6.10.3.3p2 applies `##` to both macro forms, so the object-like
// replacement list pastes exactly as the function-like one does.
#[test]
fn token_paste_in_object_like_body() {
    let out = process("#define CAT a ## b\n#define PRE NV ## 907D\nint CAT; int PRE;\n");
    assert!(
        out.contains("int ab; int NV907D;"),
        "object-like ## should paste:\n{out}"
    );
}

#[test]
fn token_paste_chain_in_object_like_body() {
    let out = process("#define CHAIN a ## b ## c\nint CHAIN;\n");
    assert!(
        out.contains("int abc;"),
        "several ## in one list paste left to right:\n{out}"
    );
}

// The paste result is not rescanned as part of the paste, but the
// ordinary C99 6.10.3.4 rescan of the replacement list expands it.
#[test]
fn object_like_paste_result_is_rescanned() {
    let out = process("#define FOO 42\n#define MK F ## OO\nint x = MK;\n");
    assert!(
        out.contains("int x = 42;"),
        "a pasted macro name expands on rescan:\n{out}"
    );
}

#[test]
fn object_like_paste_through_function_like_argument() {
    let src = "#define OBJ x ## y\n#define ID(a) a\n#define STR(a) #a\n#define XSTR(a) STR(a)\n\
               int p = ID(OBJ); const char *s = XSTR(OBJ); const char *t = STR(OBJ);\n";
    let out = process(src);
    assert!(
        out.contains("int p = xy;") && out.contains("\"xy\"") && out.contains("\"OBJ\""),
        "object-like paste must survive argument expansion and stringizing:\n{out}"
    );
}

// C99 6.10.3.2 gives `#` meaning only in a function-like replacement
// list; in an object-like one it stays an ordinary punctuator.
#[test]
fn hash_is_not_stringize_in_object_like_body() {
    let out = process("#define TWOHASH a # b\nint v = TWOHASH;\n");
    assert!(
        out.contains("int v = a # b;"),
        "object-like # is literal:\n{out}"
    );
}

// C99 6.4.6p3: `%:` and `%:%:` behave as `#` and `##` in directives and
// replacement lists; the output keeps every digraph's spelling.
#[test]
fn digraphs_open_directives_and_operate_in_replacement_lists() {
    let out = process(
        "%:define S(x) %:x\n  %: define C(a, b) a %:%: b\n%:ifdef S\n\
         const char *s = S(<: %>);\nint C(x, y)<:2:> = <% 1 %>;\n%:endif\n",
    );
    assert!(out.contains("const char *s = \"<: %>\";"), "{out}");
    assert!(out.contains("int xy<:2:> = <% 1 %>;"), "{out}");
    let e = process_err("%:define T(a) a %:%:\n");
    assert!(e.contains("`##` cannot appear at either end"), "{e}");
}

// C99 7.12.2: `FP_CONTRACT` holds from its position, so the directive and
// the `_Pragma` form reach the lexer as a line of their own.
#[test]
fn fp_contract_pragma_passes_through() {
    let out =
        process("#pragma STDC FP_CONTRACT OFF\nint x; _Pragma(\"STDC FP_CONTRACT ON\") int y;\n");
    assert!(out.contains("#pragma STDC FP_CONTRACT OFF\n"), "{out}");
    assert!(out.contains("\n#pragma STDC FP_CONTRACT ON\n"), "{out}");
}

// C99 6.10.3.4p3: an expansion that starts a line with `#` is text; the
// output indents it so, as GNU cpp writes it, except for assembler input.
#[test]
fn a_hash_an_expansion_puts_first_stays_text() {
    let src = "#define H #\nH pragma pack(1)\n";
    assert!(
        process(src).contains("\n # pragma pack(1)\n"),
        "{}",
        process(src)
    );
    assert!(
        process_asm(src).contains("\n# pragma pack(1)\n"),
        "{}",
        process_asm(src)
    );
}

// GNU cpp reads assembler input without digraphs: a `%:` line is text.
#[test]
fn asm_source_has_no_digraphs() {
    let out = process_asm("%:define X 1\nX\n");
    assert!(out.contains("%:define X 1\nX\n"), "{out}");
}

// C99 6.10.3.3p1 constraint, stated for either form of definition.
#[test]
fn paste_at_replacement_list_end_is_an_error() {
    for src in [
        "#define LEAD ## b\n",
        "#define TRAIL a ##\n",
        "#define FL(a) ## a\n",
        "#define FT(a) a ##\n",
    ] {
        let e = process_err(src);
        assert!(
            e.contains("`##` cannot appear at either end"),
            "{src:?} must be diagnosed, got: {e}"
        );
    }
}

// `##` between the comma and the variadic tail is mid-list, so the
// constraint above must not fire on it.
#[test]
fn paste_before_variadic_tail_is_accepted() {
    let out = process("#define P(f, ...) pr(f, ## __VA_ARGS__)\nP(\"x\");\nP(\"x\", 1);\n");
    assert!(
        out.contains("pr(\"x\");") && out.contains("pr(\"x\", 1);"),
        "mid-list ## stays legal:\n{out}"
    );
}

// The variadic tail after `, ##` is a paste operand, so it substitutes
// unexpanded (C99 6.10.3.1p1). A macro name in it must survive to the
// rescan, where a further `##` operand keeps it and a plain position
// expands it.
#[test]
fn comma_paste_tail_substitutes_unexpanded() {
    let src = "#define FALSE (1 == 0)\n#define P(a, b) a ## _ ## b\n\
               #define Q(A...) P(x, ##A)\n#define R(A...) f(0, ##A)\n\
               int v = Q(FALSE); int w = R(FALSE);\n";
    let out = process(src);
    assert!(
        out.contains("int v = x_FALSE;"),
        "a ## operand must reach the paste unexpanded:\n{out}"
    );
    assert!(
        out.contains("(1 == 0)"),
        "a plain position still expands on rescan:\n{out}"
    );
}

// Each `, ##` use substitutes the tail afresh, so a tail whose
// expansion is not idempotent yields a separate result per use.
#[test]
fn comma_paste_tail_expands_once_per_use() {
    let src = "#define P(a,b) a##b\n#define Q(a,b) P(a,b)\n#define U(p) Q(Q(id_, p), __COUNTER__)\n\
               #define TWICE(f, ...) do { g(f, ##__VA_ARGS__); h(f, ##__VA_ARGS__); } while (0)\n\
               TWICE(\"m\", U(x_));\n";
    let out = process(src);
    assert!(
        out.contains("g(\"m\", id_x_0)") && out.contains("h(\"m\", id_x_1)"),
        "each use must draw its own __COUNTER__:\n{out}"
    );
}

#[test]
fn variadic_macro_expands_va_args() {
    let out = process("#define CALL(...) f(__VA_ARGS__)\nCALL(1, 2, 3);\n");
    assert!(
        out.contains("f(1, 2, 3);"),
        "__VA_ARGS__ should join the variadic args with `, `:\n{out}"
    );
}

#[test]
fn variadic_macro_with_fixed_param() {
    let out = process("#define LOG(level, ...) printf(level, __VA_ARGS__)\nLOG(\"x\", 1, 2);\n");
    assert!(
        out.contains("printf(\"x\", 1, 2);"),
        "fixed param + __VA_ARGS__ should both substitute:\n{out}"
    );
}

#[test]
fn fn_like_macro_recurses_through_other_macros() {
    // An object-like macro whose body contains a function-like
    // macro call should re-expand: TWICE -> INC(INC(0)) -> the
    // INC names disappear and a `+ 1` appears twice. The exact
    // paren shape depends on what each INC step adds, so the
    // test pins the structural facts rather than the literal
    // spelling.
    let out = process("#define INC(n) ((n) + 1)\n#define TWICE INC(INC(0))\nint x = TWICE;\n");
    assert!(!out.contains("INC"), "INC should be fully expanded:\n{out}");
    assert_eq!(
        out.matches("+ 1").count(),
        2,
        "two increments expected:\n{out}"
    );
}

#[test]
fn define_strips_trailing_line_comment() {
    // Without the strip, the substitution would expand to
    // `int x = 42 // a constant ;` and the lexer's `//` would
    // swallow the trailing `;`, breaking parsing entirely.
    let out = process("#define FOO 42 // a constant\nint x = FOO;\n");
    assert!(
        out.contains("int x = 42;"),
        "expected `int x = 42;` after macro expansion, got:\n{out}"
    );
    assert!(!out.contains("// a constant"));
}

#[test]
fn define_body_keeps_slashes_inside_string_literal() {
    // Comment removal happens in translation phase 3 (C99
    // 5.1.1.2), where a quoted string is opaque; `//` and `/*`
    // inside one are literal content, not comment openers.
    let out = process(
        "#define URL \"http://x.com/*y*/\"\n#define P 'a' // note\nconst char *u = URL;\nchar c = P;\n",
    );
    assert!(
        out.contains("const char *u = \"http://x.com/*y*/\";"),
        "string body truncated:\n{out}"
    );
    assert!(out.contains("char c = 'a';"), "{out}");
}

#[test]
fn if_string_comparison_keeps_slashes_inside_literal() {
    // The `#if` expression strip must also treat literals as
    // opaque; `//` inside a compared string is not a comment.
    let src = "#define U \"a//b\"\n#if U == \"a//b\"\nint yes;\n#else\nint no;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int yes;"), "{out:?}");
    assert!(!out.contains("int no;"), "{out:?}");
}

/// C99 6.4.4.4 and 6.4.5: a character constant or string literal is
/// bounded by its line. Phase 3 used to scan an unterminated quote to
/// the next matching quote or to end of file, so an apostrophe in an
/// assembly `#` comment left every following comment unstripped and
/// carried it into macro bodies.
#[test]
fn unterminated_quote_stops_at_end_of_line() {
    let src = "# Don't do it\n\
               #define FLAG_64 (1<<0)\n\
               # define F0 FLAG_64\t/* 64-bit image */\n\
               \t.word F0\n";
    let out = process_asm(src);
    let last = out
        .lines()
        .rfind(|l| !l.trim().is_empty())
        .expect("output has a content line");
    assert_eq!(last, "\t.word (1<<0)", "{out}");
    assert!(!out.contains("64-bit image"), "comment leaked: {out}");
}

/// A chain of macros each naming the one before it twice doubles the
/// tokens a link: forty links are 2^39 tokens. The expansion ran until the
/// 32-bit index of its hideset arena wrapped, 14 s and 14 GB in, and a
/// slice from it panicked. A line's expansion is bounded
/// (`set_expansion_limit`, 2^24 by default) and refused past the bound;
/// one within it expands as before.
#[test]
fn a_line_that_expands_past_the_token_bound_is_refused() {
    let chain = |links: usize| {
        let mut src = String::from("#define A0 x\n");
        for k in 1..=links {
            src += &format!("#define A{k} A{} A{}\n", k - 1, k - 1);
        }
        src + &format!("A{links}\n")
    };
    let run = |links: usize| {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.set_expansion_limit(1 << 12);
        pp.process(&chain(links)).map_err(|e| format!("{e}"))
    };
    let within = run(11).expect("within the bound");
    let refused = run(40).expect_err("past the bound");
    assert_eq!(within.matches('x').count(), 1 << 11);
    assert!(
        refused.contains("a macro expands to more than 4096 tokens"),
        "{refused}"
    );
}

/// The bound applies to the primitive: text after an unterminated quote
/// is line-local, so the next line's comment is stripped as usual.
#[test]
fn strip_c_comments_bounds_literals_at_the_line() {
    assert_eq!(strip_c_comments("a 'b\n/* c */ d\n"), "a 'b\n  d\n");
    assert_eq!(strip_c_comments("a \"b\n// c\nd\n"), "a \"b\n \nd\n");
    // A `\` at end of line escapes nothing; phase 2 already spliced
    // every continuation away.
    assert_eq!(strip_c_comments("'a\\\n/* c */ b\n"), "'a\\\n  b\n");
}

/// An unterminated quote runs to end of line and its text passes
/// through verbatim: comments are not opened and macro names are not
/// expanded behind it.
#[test]
fn unterminated_quote_shields_the_rest_of_its_line() {
    let out = process("#define ONE (1<<0)\n\t.byte 'a /* c */ ONE\n\t.byte ONE\n");
    assert!(out.contains("\t.byte 'a /* c */ ONE"), "{out}");
    assert!(out.contains("\t.byte (1<<0)"), "{out}");
}

/// Terminated literals keep working in assembly text: a character
/// constant in a macro body expands as one, and an apostrophe inside a
/// string is literal content.
#[test]
fn char_constants_still_lex_in_assembly_text() {
    let src = "#define STR 'q'\n\
               #define ONE 1\n\
               \t.byte 'a'\n\
               \t.byte STR\n\
               \t.ascii \"it's fine\"\n\
               \t.byte ONE\n";
    let out = process(src);
    assert!(out.contains("\t.byte 'a'"), "{out}");
    assert!(out.contains("\t.byte 'q'"), "{out}");
    assert!(out.contains("\t.ascii \"it's fine\""), "{out}");
    assert!(out.contains("\t.byte 1"), "{out}");
}

/// C sources are unaffected: a literal spliced across a `\`-newline is
/// still one literal after phase 2, and an unterminated quote still
/// reaches the lexer, which is what diagnoses it.
#[test]
fn c_literals_are_unaffected_by_the_line_bound() {
    let out = process("#define S \"ab\\\ncd\"\nconst char *s = S;\n");
    assert!(out.contains("const char *s = \"abcd\";"), "{out}");
    let out = process("char c = 'a;\nint x = 1; /* note */\n");
    assert!(out.contains("char c = 'a;"), "{out}");
    assert!(out.contains("int x = 1;"), "{out}");
    assert!(!out.contains("note"), "comment leaked: {out}");
}

fn process_asm(source: &str) -> String {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.set_asm_source(true);
    pp.process(source).expect("preprocessor failed")
}

/// `__STDC_VERSION__` follows the edition `-std=` selects, undefined for
/// C90 (C99 6.10.8), and C23 reads `true` and `false` in `#if` as 1 and 0
/// (C23 6.10.2) without a definition of either; the values are gcc 16's.
#[test]
fn the_edition_sets_stdc_version_and_the_c23_if_keywords() {
    let src = "#ifdef __STDC_VERSION__\nv = __STDC_VERSION__;\n#endif\n\
               #if true && !false\nc23 = 1;\n#endif\n#ifdef true\nmacro = 1;\n#endif\n";
    let run = |std: Option<crate::c5::CStd>| {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        if let Some(std) = std {
            pp.set_std(std);
        }
        pp.process(src).expect("preprocessor failed")
    };
    let edition = |name| crate::c5::CStd::from_dialect(name);
    assert!(run(None).contains("v = 201710L;"));
    assert!(!run(edition("c90")).contains("v ="));
    assert!(run(edition("gnu99")).contains("v = 199901L;"));
    let c23 = run(edition("c23"));
    assert!(
        c23.contains("v = 202311L;") && c23.contains("c23 = 1;"),
        "{c23}"
    );
    assert!(!c23.contains("macro") && !run(edition("c17")).contains("c23 ="));
}

/// `$` is an identifier character in C and not in assembler-with-cpp
/// (`-fdollars-in-identifiers` is on for C): `$FOO` is one name in C,
/// while assembly expands the `FOO` of `$FOO`. The expansions are gcc 16's
/// and clang 22's for the same lines.
#[test]
fn dollar_forms_identifiers_in_c_and_not_in_assembly() {
    let lines = "#define FOO 5\n#define CAT(a, b) a##b\n\
                 movl $FOO, %eax\na$FOO FOO$ 1$FOO CAT($, FOO)\n";
    let c = process(&format!(
        "#define __$allowed_on_parameter\n#define __allowed(p) __$allowed_##p\n\
         #ifdef __$allowed_on_parameter\n__allowed(on_parameter) int x;\n#endif\n{lines}"
    ));
    assert!(c.contains("int x;\n") && !c.contains("allowed"), "{c}");
    assert!(
        c.contains("movl $FOO, %eax\na$FOO FOO$ 1$FOO $FOO\n"),
        "{c}"
    );
    let asm = process_asm(lines);
    assert!(asm.contains("movl $5, %eax\na$5 5$ 1$5 $5\n"), "{asm}");
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.set_asm_source(true);
    let err = pp.process("#define $x 1\n").unwrap_err().to_string();
    assert!(err.contains("macro name must be an identifier"), "{err}");
}

/// Assembler-with-cpp: a `#` line naming no directive is text, passed
/// through with the surrounding phase-3 rules intact, as GNU cpp emits
/// it for assembler input: an apostrophe in such a line, then a comment
/// in a `# define` body.
#[test]
fn asm_hash_comment_line_passes_through() {
    let src = "#define HAVE_64 1\n\
               #define FLAG_64 (1<<0)\n\
               \t\t\t\t\t# set by the loader (header v1.5). Don't\n\
               #ifdef HAVE_64\n\
               # define F0 FLAG_64\t\t\t/* 64-bit image */\n\
               #else\n\
               # define F0 0\n\
               #endif\n\
               \t\t\t.word F0 | F1\n";
    let out = process_asm(src);
    assert!(
        out.contains("# set by the loader (header v1.5). Don't"),
        "{out}"
    );
    assert!(out.contains("\t\t\t.word (1<<0) | F1"), "{out}");
    assert!(!out.contains("64-bit image"), "comment leaked: {out}");
}

/// The passed-through line's tail is macro-expanded and its comments
/// are stripped (`gcc -E -x assembler-with-cpp` produces `# hello 1`);
/// an inactive branch still drops the line; C input rejects an unknown
/// directive instead of passing it through.
#[test]
fn asm_hash_line_tail_is_macro_expanded() {
    let out = process_asm("#define BAR 1\n# hello BAR /* gone */\n");
    assert!(out.contains("# hello 1"), "{out}");
    assert!(!out.contains("gone"), "{out}");
    let out = process_asm("#if 0\n# hidden\n#endif\n\t.word 1\n");
    assert!(!out.contains("hidden"), "{out}");
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp.process_to_end("# hello\nint x;\n").expect("preprocess");
    assert!(!out.contains("# hello"), "{out}");
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("`#hello`")),
        "{:?}",
        pp.sink.diagnostics()
    );
}

/// A keyword-less line marker is text in assembler input and a directive
/// in C. `#` opens a comment for several assemblers, so GNU cpp passes
/// every `# <n> ...` line through unchanged there -- flag digits and the
/// file-less form included -- and honors only `#line`; consuming one
/// re-homes the unit's diagnostics onto a file it never read and drops the
/// line's own text.
#[test]
fn asm_keeps_line_markers_as_text() {
    let src = "nop1\n# 42 \"injected.h\"\nnop2\n# 7 \"flagged.h\" 1\n\
               nop3\n# 99\nnop4\n#line 55 \"real.h\"\nnop5\n";
    let out = process_asm(src);
    for text in ["# 42 \"injected.h\"", "# 7 \"flagged.h\" 1", "# 99"] {
        assert!(out.contains(text), "{text} not passed through: {out}");
    }
    // `#line` is a directive in both languages, and renders as a marker.
    assert!(out.contains("# 55 \"real.h\""), "{out}");
    assert!(!out.contains("#line"), "{out}");

    // C input keeps the GNU spelling, which generated sources rely on: the
    // marker is consumed and re-rendered from the tracked position, so the
    // flag digit goes and a file-less form acquires the current file.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process("# 7 \"flagged.h\" 1\nint x;\n# 99\nint y;\n")
        .expect("preprocess");
    assert!(
        out.contains("# 7 \"flagged.h\"") && !out.contains(" 1\n"),
        "{out}"
    );
    assert!(out.contains("# 99 \"flagged.h\""), "{out}");
    assert!(
        pp.sink.diagnostics().is_empty(),
        "{:?}",
        pp.sink.diagnostics()
    );
}

/// C99 6.10p9: `#` with nothing after it is the null directive,
/// consumed without effect and without diagnostic in either language.
#[test]
fn null_directive_is_silent() {
    for asm in [false, true] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.set_asm_source(asm);
        let out = pp.process("#\nline1\n").expect("preprocess");
        assert!(out.contains("line1"), "{out}");
        assert!(
            pp.sink.diagnostics().is_empty(),
            "{:?}",
            pp.sink.diagnostics()
        );
    }
}

#[test]
fn ifdef_keeps_active_branch() {
    let src = "#define FOO 1\n#ifdef FOO\nint a;\n#else\nint b;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int a;"));
    assert!(!out.contains("int b;"));
}

#[test]
fn elifdef_and_elifndef_test_the_unexpanded_name_in_an_eligible_arm() {
    let out = process(
        "#define ZERO 0\n#define F(x) x\n\
         #if 0\nbad\n#elifdef ZERO\none\n#elifndef MISS\nbad\n#endif\n\
         #if 0\n#elifdef MISS\nbad\n#elifndef F\nbad\n#elifdef F\ntwo\n#endif\n\
         #if 0\n#elifndef MISS\nthree\n#else\nbad\n#endif\n\
         #if 0\n#if 0\n#elifdef F\nbad\n#endif\n#endif\n\
         #if 1\nfour\n#elifdef 123\nbad\n#endif\n",
    );
    assert_eq!(
        out.lines()
            .filter(|line| !line.starts_with('#'))
            .flat_map(str::split_whitespace)
            .collect::<Vec<_>>(),
        ["one", "two", "three", "four"]
    );
}

#[test]
fn elif_macro_tests_enforce_the_operand_and_branch_order() {
    for name in ["elifdef", "elifndef"] {
        for bad in ["", "123", "A B", "(A)"] {
            let err = process_err(&format!("#if 0\n#{name} {bad}\n#endif\n"));
            assert!(err.contains("identifier"), "{err}");
        }
        let err = process_err(&format!("#{name} A\n"));
        assert!(err.contains(name) && err.contains("no matching"), "{err}");
        let err = process_err(&format!("#if 0\n#else\n#{name} A\n#endif\n"));
        assert!(err.contains(name) && err.contains("after"), "{err}");
    }
}

#[test]
fn ifdef_sees_function_like_macro() {
    // C99 6.10.1: `#ifdef` / `#ifndef` test definedness for any
    // macro, including function-like ones (kept in a separate
    // table from object-like macros).
    let src = "#define F(x) ((x)+1)\n#ifdef F\nint a;\n#else\nint b;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int a;"), "#ifdef should see fn-like macro F");
    assert!(!out.contains("int b;"));
    let src2 = "#define F(x) ((x)+1)\n#ifndef F\nint a;\n#else\nint b;\n#endif\n";
    let out2 = process(src2);
    assert!(
        out2.contains("int b;"),
        "#ifndef of a defined fn-like macro takes #else"
    );
    assert!(!out2.contains("int a;"));
}

#[test]
fn ifndef_keeps_inactive_branch() {
    let src = "#ifndef BAR\nint a;\n#else\nint b;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int a;"));
    assert!(!out.contains("int b;"));
}

#[test]
fn if_equality_checks_macro_value() {
    let src = "#if __BADC_TARGET__ == \"macos-aarch64\"\nint mac;\n#else\nint other;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int mac;"));
    assert!(!out.contains("int other;"));
}

#[test]
fn if_inequality_negates() {
    let src = "#if __BADC_TARGET__ != \"windows-x64\"\nint here;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int here;"));
}

#[test]
fn nested_conditionals_respect_parent() {
    let src = "#ifdef ABSENT\n#ifdef __BADC_VERSION__\nint inner;\n#endif\n#endif\nint outer;\n";
    let out = process(src);
    assert!(!out.contains("int inner;"));
    assert!(out.contains("int outer;"));
}

#[test]
fn pragma_records_dylib() {
    let src = "\
#pragma dylib(libfoo, \"libfoo.so\")
#pragma dylib(bar, \"bar.dll\")
";
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process(src).unwrap();
    let entries: Vec<(&str, &str)> = pp
        .dylibs
        .iter()
        .map(|d| (d.name.as_str(), d.path.as_str()))
        .collect();
    assert_eq!(entries, vec![("libfoo", "libfoo.so"), ("bar", "bar.dll")]);
}

#[test]
fn pragma_binding_attaches_to_named_dylib() {
    let src = "\
#pragma dylib(libfoo, \"libfoo.so\")
#pragma dylib(libbar, \"libbar.so\")
#pragma binding(libfoo::printf, \"_printf\")
#pragma binding(libbar::exit, \"ExitProcess\")
#pragma binding(libfoo::malloc, \"_malloc\")
";
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process(src).unwrap();
    assert_eq!(pp.dylibs.len(), 2);
    assert_eq!(pp.dylibs[0].name, "libfoo");
    assert_eq!(pp.dylibs[0].bindings.len(), 2);
    assert_eq!(pp.dylibs[0].bindings[0].local_name, "printf");
    assert_eq!(pp.dylibs[0].bindings[0].real_symbol, "_printf");
    assert_eq!(pp.dylibs[0].bindings[1].local_name, "malloc");
    assert_eq!(pp.dylibs[1].name, "libbar");
    assert_eq!(pp.dylibs[1].bindings.len(), 1);
    assert_eq!(pp.dylibs[1].bindings[0].local_name, "exit");
    assert_eq!(pp.dylibs[1].bindings[0].real_symbol, "ExitProcess");
}

#[test]
fn pragma_binding_for_undeclared_dylib_errors() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp
        .process("#pragma binding(libnothing::printf, \"_printf\")\n")
        .unwrap_err();
    assert!(format!("{err}").contains("no `#pragma dylib(libnothing, ...)`"));
}

#[test]
fn pragma_binding_without_qualifier_errors() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp
        .process("#pragma dylib(libfoo, \"x\")\n#pragma binding(printf, \"p\")\n")
        .unwrap_err();
    assert!(format!("{err}").contains("LHS must be `dylib_name::local_name`"));
}

#[test]
fn pragma_dylib_duplicate_errors() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp
        .process("#pragma dylib(libfoo, \"x\")\n#pragma dylib(libfoo, \"y\")\n")
        .unwrap_err();
    assert!(format!("{err}").contains("already declared"));
}

#[test]
fn unmatched_endif_is_an_error() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp.process("#endif\n").unwrap_err();
    assert!(format!("{err}").contains("`#endif` with no matching `#if`"));
}

#[test]
fn unterminated_block_is_an_error() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp.process("#ifdef FOO\nint x;\n").unwrap_err();
    assert!(format!("{err}").contains("unterminated"));
}

#[test]
fn leading_marker_names_top_level_source() {
    // every preprocessed buffer opens with a GNU line
    // marker so the lexer attributes the first source line to
    // `(<source>, 1)` rather than letting its initial state
    // decide. Without this, an `#include` later in the buffer
    // would never have a "previous file" to return to.
    let out = process("int x;\n");
    assert!(out.starts_with("# 1 \"<source>\"\n"));
}

#[test]
fn line_directive_retargets_file_and_line() {
    // `#line N "file"` rewrites the lexer's
    // `(file, line)` state so the next source line is
    // attributed to `(file, N)`.
    let out = process("#line 100 \"fakegen.c\"\nint x;\n");
    // The `#line` line itself is consumed by the marker; the
    // next non-blank output should be a `# 100 "fakegen.c"`
    // marker followed (eventually) by `int x;`.
    assert!(out.contains("# 100 \"fakegen.c\""));
    assert!(out.contains("int x;"));
}

/// C99 6.10.4: `#line`'s file name is the string literal's value, and it
/// becomes the presumed name `__FILE__` gives (6.10.8): the escapes are
/// decoded once, then written back escaped in the marker and the literal.
#[test]
fn line_directive_names_the_presumed_file_by_its_literal_value() {
    let out = process("#line 10 \"C:\\\\dir\\\\x.c\"\nconst char *f = __FILE__;\n");
    assert!(out.contains("# 10 \"C:\\\\dir\\\\x.c\""), "{out}");
    assert!(
        out.contains("const char *f = \"C:\\\\dir\\\\x.c\";"),
        "{out}"
    );
    let out = process("#line 5 \"caf\\303\\251.c\"\nconst char *f = __FILE__;\n");
    assert!(out.contains("const char *f = \"caf\u{e9}.c\";"), "{out}");
}

#[test]
fn line_directive_without_filename_keeps_current_file() {
    // C99 6.10.4: bare `#line N` retargets the line counter
    // but leaves the filename alone.
    let out = process("#line 50\nint x;\n");
    // The marker re-uses the current filename (`<source>`).
    assert!(out.contains("# 50 \"<source>\""));
}

#[test]
fn directives_become_blank_lines_for_line_alignment() {
    // The preprocessor prepends a `# 1 "<source>"\n` GNU line
    // marker so the lexer can attribute later tokens to a
    // specific (file, line). Skip it before counting.
    let src = "#define X 1\nint a = X;\n";
    let out = process(src);
    let lines: Vec<&str> = out.lines().skip_while(|l| l.starts_with('#')).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "");
    assert!(lines[1].contains("int a = 1;"));
}

#[test]
fn string_literals_are_not_substituted() {
    let src = "#define X 1\nchar *s = \"X is a letter\";\n";
    let out = process(src);
    assert!(out.contains("\"X is a letter\""));
}

#[test]
fn defined_form_works_in_if() {
    let src = "#if defined(__BADC_VERSION__)\nint a;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int a;"));
}

#[test]
fn a_defined_a_replacement_produces_takes_its_operand_as_written() {
    // C99 6.10.1p4 leaves it undefined; the operand is tested as the
    // rescan meets it, pasted or not, from the replacement or from
    // the source after it. A parameter's argument is expanded before it
    // is substituted (6.10.3.1), so its operand is the expansion.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process(
            "#define PROLOG(name) (!defined(DONE_ ## name) && !defined DONE_ ## name)\n\
             #define DONE_foo\n\
             #define ALIAS NOT_DEFINED\n\
             #define IS_DEF(x) defined(x)\n\
             #define D defined\n\
             #define BOTH defined(ALIAS) && defined ALIAS\n\
             #define OUTER BOTH\n\
             #if PROLOG(foo)\n\
             foo_wrong;\n\
             #endif\n\
             #if PROLOG(bar)\n\
             bar_right;\n\
             #endif\n\
             #if IS_DEF(ALIAS)\n\
             argument_wrong;\n\
             #endif\n\
             #if D(ALIAS) && D ALIAS && OUTER\n\
             produced_right;\n\
             #endif\n\
             #if defined ALIAS && defined(OUTER)\n\
             written_right;\n\
             #endif\n",
        )
        .expect("preprocessor failed");
    for (arm, taken) in [
        ("foo_wrong", false),
        ("bar_right", true),
        ("argument_wrong", false),
        ("produced_right", true),
        ("written_right", true),
    ] {
        assert_eq!(out.contains(arm), taken, "{arm}: {out:?}");
    }
    assert!(
        pp.sink.diagnostics().is_empty(),
        "{:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn a_defined_inside_a_macro_argument_takes_the_expanded_operand() {
    // The argument is expanded before substitution as any other, so a
    // `defined` there meets the operand's expansion: an alias of an
    // undefined name tests false, a name defined
    // as a number leaves no identifier.
    let src = "#define F(x) x\n\
               #define ALIAS NOT_DEFINED\n\
               #if F(defined(ALIAS))\n\
               alias_wrong;\n\
               #endif\n";
    assert!(!process(src).contains("alias_wrong"));
    let err = process_err("#define F(x) x\n#define ONE 1\n#if F(defined(ONE))\n#endif\n");
    assert!(err.contains("identifier expected after `defined`"), "{err}");
}

#[test]
#[cfg(feature = "std")]
fn a_produced_defined_is_reported_under_wextra_outside_a_system_header() {
    // -Wexpansion-to-defined is under -Wextra and -Wpedantic, and nothing
    // of a system header is reported.
    let text = "#define P(n) defined(D_ ## n)\n#if P(x)\n#endif\n#if defined(D_x)\n#endif\n";
    let dir = std::env::temp_dir().join(format!("badc_pp_produced_defined_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let hdr = dir.join("produced_defined.h");
    std::fs::write(&hdr, text).unwrap();
    let run = |src: &str, extra: bool| {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.add_isystem_path(dir.to_str().unwrap());
        if extra {
            let mut config = Config::new();
            config.enable_group(crate::badc_codegen::diag::Groups::EXTRA);
            pp.sink.set_config(config);
        }
        pp.process(src).expect("preprocessor failed");
        codes(&pp)
    };
    assert_eq!(run(text, false), vec![]);
    assert_eq!(run(text, true), vec![EXPANSION_TO_DEFINED]);
    assert_eq!(run("#include <produced_defined.h>\n", true), vec![]);
    std::fs::remove_file(&hdr).ok();
    std::fs::remove_dir(&dir).ok();
}

#[test]
fn wide_char_constant_in_if() {
    // C11 6.4.4.4: a character constant in a `#if` controlling
    // expression may carry an `L` / `u` / `U` encoding prefix.
    let src = "#define SEP L'/'\n#if SEP == '/'\nint yes;\n#else\nint no;\n#endif\n";
    let out = process(src);
    assert!(out.contains("int yes;"), "{out:?}");
    assert!(!out.contains("int no;"), "{out:?}");
}

/// C99 6.10.1p4 evaluates `#if` in `intmax_t`, but a character constant
/// enters that evaluation at the type 6.4.4.4p10 gives it -- `int` -- so
/// bytes that fill the width read as a negative value. The expected values
/// are gcc 16's.
#[test]
fn if_character_constant_narrows_to_int() {
    for (e, want) in [
        (r"'a' == 97", true),
        (r"'ab' == 24930", true),
        (r"'abc' == 6382179", true),
        (r"'abcd' == 1633837924", true),
        (r"'\xF0\x9F\x98\x80' < 0", true),
        (r"'\xF0\x9F\x98\x80' == -257976192", true),
        (r"'\xF0\x9F\x98\x80' == 4036991104", false),
        (r"'\x7F\xFF\xFF\xFF' == 2147483647", true),
        (r"'\x80\x00\x00\x00' == -2147483648", true),
        // Fewer than four bytes cannot reach the sign bit.
        (r"'\xF0\x9F' == 61599", true),
        (r"'\xF0\x9F\x98' == 15769496", true),
    ] {
        let out = process(&format!("#if {e}\nTAKEN\n#else\nNOT\n#endif\n"));
        assert_eq!(out.contains("TAKEN"), want, "{e}: {out}");
    }
}

/// A prefixed character constant holds one code point at the `wchar_t` /
/// `char16_t` / `char32_t` width (C99 6.4.4.4p11), not the UTF-8 bytes an
/// unprefixed one packs. `#if` must read it the way the lexer does
/// outside one, so the same constant cannot mean two things.
#[test]
fn if_prefixed_character_constant_holds_a_code_point() {
    for e in [
        // A hex escape is not truncated to a byte at these widths.
        r"L'\xFFFF' == 65535",
        r"U'\U0001F600' == 128512",
        // Written as a universal character name and as the source's own
        // UTF-8, which both name U+00E9.
        r"L'\U000000E9' == 233",
        r"u'\U000000E9' == 233",
        "L'\u{e9}' == 233",
        // Unprefixed, the same code point packs its UTF-8 bytes.
        "'\u{e9}' == 0xC3A9",
    ] {
        let out = process(&format!("#if {e}\nTAKEN\n#else\nNOT\n#endif\n"));
        assert!(out.contains("TAKEN"), "{e}: {out}");
    }
}

/// C99 6.10.1p4: a character constant evaluates at its type's signedness.
#[test]
fn if_character_constant_takes_the_signedness_of_its_type() {
    let take = |t: Target, char_signed: Option<bool>, e: &str| {
        let mut pp = Preprocessor::new(t.id_str(), t, "0.1.0");
        if let Some(signed) = char_signed {
            pp.set_plain_char_signed(signed);
        }
        let out = pp.process(&format!("#if {e}\nTAKEN\n#endif\n"));
        out.expect("preprocessor failed").contains("TAKEN")
    };
    // (expression, taken with signed plain char, with unsigned)
    for (e, signed, unsigned) in [
        ("(~'a') <= 1ll", true, false),
        ("-'a' < 0", true, false),
        ("'a' - 98 < 0", true, false),
        ("'a' / -1 < 0", true, false),
        ("(-'a' >> 63) == 1", false, true),
        ("(1 ? -1 : 'a') < 0", true, false),
        (r"'\xff' < 0", true, false),
        (r"'\377' == 255", false, true),
        ("'ab' - 0x6163 < 0", true, true),
        (r"'\xff\xff\xff\xff' < 0", true, true),
        ("u'a' - 98 < 0", false, false),
        ("U'a' - 98 < 0", false, false),
    ] {
        for t in [Target::LinuxX64, Target::LinuxAarch64] {
            let default = t.plain_char_signed();
            assert_eq!(
                take(t, None, e),
                if default { signed } else { unsigned },
                "{t:?} {e}"
            );
            assert_eq!(take(t, Some(true), e), signed, "{t:?} -fsigned-char {e}");
            assert_eq!(
                take(t, Some(false), e),
                unsigned,
                "{t:?} -funsigned-char {e}"
            );
        }
    }
    for e in [r"L'\xffffffff' == -1", "L'a' - 98 < 0"] {
        assert!(take(Target::LinuxX64, None, e), "{e}");
        assert!(!take(Target::LinuxAarch64, None, e), "{e}");
    }
}

#[test]
fn has_include_operator_in_if() {
    // C23 6.10.1: `__has_include(<header>)` is 1 when the header
    // resolves, 0 otherwise; `defined(__has_include)` is the guard.
    let src = "#if defined(__has_include) && __has_include(<stdint.h>)\nint found;\n#endif\n\
               #if __has_include(<no_such_header_zz.h>)\nint bogus;\n#endif\n";
    let out = process(src);
    assert_eq!(
        out.contains("int found;"),
        cfg!(feature = "headers"),
        "{out:?}"
    );
    assert!(!out.contains("int bogus;"), "{out:?}");
}

/// A bundled header is found only on the targets whose C library, SDK or
/// compiler ships it, by `__has_include` and by `#include` alike: Apple
/// clang finds `<mach/mach.h>` and none of `<sys/epoll.h>`, `<windows.h>`
/// and `<sys/inotify.h>`, and gcc installs `<immintrin.h>` for x86 alone.
#[cfg(feature = "headers")]
#[test]
fn bundled_headers_are_found_only_where_the_target_ships_them() {
    const NAMES: [&str; 9] = [
        "sys/epoll.h",
        "windows.h",
        "mach/mach.h",
        "sys/inotify.h",
        "immintrin.h",
        "arm_neon.h",
        "malloc.h",
        "dlfcn.h",
        "stdio.h",
    ];
    let probe: String = (NAMES.iter().enumerate())
        .map(|(i, n)| format!("#if __has_include(<{n}>)\nfound_{i}\n#endif\n"))
        .collect();
    let shared = ["dlfcn.h", "stdio.h"];
    let expect = [
        (Target::MacOSAarch64, &["mach/mach.h", "arm_neon.h"][..]),
        (
            Target::LinuxX64,
            &["sys/epoll.h", "sys/inotify.h", "immintrin.h", "malloc.h"],
        ),
        (
            Target::LinuxAarch64,
            &["sys/epoll.h", "sys/inotify.h", "arm_neon.h", "malloc.h"],
        ),
        (
            Target::WindowsX64,
            &["windows.h", "immintrin.h", "malloc.h"],
        ),
        (
            Target::WindowsAarch64,
            &["windows.h", "arm_neon.h", "malloc.h"],
        ),
    ];
    for (target, own) in expect {
        let id = target.id_str();
        let out = Preprocessor::new(id, target, "0").process(&probe).unwrap();
        for (i, name) in NAMES.iter().enumerate() {
            let ships = own.contains(name) || shared.contains(name);
            let has = out.lines().any(|l| l.trim() == format!("found_{i}"));
            assert_eq!(has, ships, "{id}: __has_include(<{name}>)");
            let include =
                Preprocessor::new(id, target, "0").process(&format!("#include <{name}>\n"));
            match include {
                Ok(_) => assert!(ships, "{id}: <{name}> found"),
                Err(e) => assert!(
                    !ships && e.to_string().contains("[B1010]"),
                    "{id}: <{name}>: {e}"
                ),
            }
        }
    }
}

/// A name the target is not served stays unfound when the installed header
/// tree carries it, since that tree serves every target; a bundled header
/// still reaches it, as `<winsock2.h>` reaches `<sys/socket.h>` on Windows.
#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn a_withheld_bundled_name_is_reached_only_from_the_bundled_headers() {
    let root = std::env::temp_dir().join(format!("badc-withheld-{}", std::process::id()));
    std::fs::create_dir_all(root.join("sys")).unwrap();
    std::fs::write(root.join("sys/epoll.h"), "int installed_epoll;\n").unwrap();
    std::fs::write(root.join("extra.h"), "int installed_extra;\n").unwrap();
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0");
    pp.add_own_header_root(root.to_str().unwrap());
    let out = pp
        .process("#if __has_include(<sys/epoll.h>)\nint epoll;\n#endif\n#include <extra.h>\n")
        .unwrap();
    std::fs::remove_dir_all(&root).ok();
    assert!(!out.contains("epoll"), "{out}");
    assert!(out.contains("int installed_extra;"), "{out}");
    let windows =
        |src: &str| Preprocessor::new("windows-x64", Target::WindowsX64, "0").process(src);
    let socket = windows("#include <sys/socket.h>\n").expect_err("not a mingw-w64 header");
    assert!(socket.to_string().contains("[B1010]"), "{socket}");
    let out = windows("#include <winsock2.h>\n").unwrap();
    assert!(
        out.contains("SOCK_STREAM") || out.contains("socket"),
        "{out}"
    );
}

#[test]
fn unknown_include_is_a_hard_error() {
    // A header that resolves nowhere aborts the compile; continuing with
    // an empty body would miscompile.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp
        .process("#include <not-a-real-header.h>\nint main() { return 0; }\n")
        .expect_err("missing include must fail");
    let msg = err.to_string();
    assert!(msg.contains("not-a-real-header.h"), "{msg}");
    assert!(msg.contains("not found"), "{msg}");
}

#[test]
fn counter_monotonically_increases() {
    // Each `__COUNTER__` expansion advances the per-TU
    // counter, starting from 0. The `##` paste here mints
    // unique identifiers, the canonical use case. Three levels
    // of indirection are required: `##` operands use the
    // unexpanded argument (C99 6.10.3.1), so the extra `CAT`
    // layer forces `__COUNTER__` to expand before the paste.
    let src = "\
#define CAT_(a, b) a##b
#define CAT(a, b)  CAT_(a, b)
#define UNIQUE(prefix) CAT(prefix, __COUNTER__)
int UNIQUE(x_);
int UNIQUE(x_);
int x_2 = __COUNTER__;
";
    let out = process(src);
    assert!(out.contains("int x_0;"), "first counter use: {out}");
    assert!(out.contains("int x_1;"), "second counter use: {out}");
    assert!(out.contains("int x_2 = 2"), "third counter use: {out}");
}

#[test]
fn counter_resets_per_preprocessor_instance() {
    // Each fresh Preprocessor starts its counter at 0 -- two
    // separate translation units don't share state.
    let mut pp1 = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out1 = pp1.process("int a = __COUNTER__;\n").unwrap();
    assert!(out1.contains("int a = 0"));
    let mut pp2 = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out2 = pp2.process("int a = __COUNTER__;\n").unwrap();
    assert!(out2.contains("int a = 0"));
}

/// `#pragma frobnicate` reports B1004; MSVC calls the same thing 4068.
const UNKNOWN_PRAGMA_LINE: &str = "#pragma frobnicate\n";

#[test]
fn pragma_warning_disable_silences_the_ids_it_names() {
    // The IDs badc has no row for are ignored, as MSVC-only numbers.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp
        .process("#pragma warning(disable : 4054 4055 4090)\n")
        .expect("preprocessor failed");
    assert!(
        pp.sink.diagnostics().is_empty(),
        "expected no warnings: {:?}",
        pp.sink.diagnostics()
    );

    // 4068 is `unknown-pragmas`, so the following pragma is silent.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("#pragma warning(disable : 4068)\n{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), Vec::<Code>::new());
}

/// MSVC expands macros in a `#pragma warning` action's IDs, which its own
/// headers rely on, and documents `#pragma region` / `#pragma endregion`
/// as outline markers, which gcc 16 and clang 22 accept silently on every
/// target; clang for a windows-msvc triple accepts the unit with `-Wall`.
/// clang accepts `#pragma mark` silently on every target, too.
#[test]
fn pragma_warning_expands_its_ids_and_region_is_silent() {
    let mut pp = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
    let src = format!(
        "#define DISABLED_WARNINGS 4514 4068\n\
         #pragma warning(push)\n\
         #pragma warning(disable : DISABLED_WARNINGS)\n\
         {UNKNOWN_PRAGMA_LINE}\
         #pragma region Desktop Family\n\
         int x;\n\
         #pragma endregion\n\
         #pragma warning(pop)\n\
         #pragma region\n\
         #pragma endregion trailing text\n\
         #pragma mark --- Attribute keys ---\n\
         {UNKNOWN_PRAGMA_LINE}"
    );
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA]);
    assert_eq!(pp.sink.diagnostics()[0].loc.as_ref().unwrap().line, 12);
}

#[test]
fn an_msvc_number_with_no_row_silences_nothing() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("#pragma warning(disable : 4267)\n{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA]);
}

#[test]
fn pragma_warning_enable_and_default_restore_reporting() {
    for action in ["enable", "default"] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        let src = format!(
            "#pragma warning(disable : 4068)\n\
             {UNKNOWN_PRAGMA_LINE}\
             #pragma warning({action} : 4068)\n\
             {UNKNOWN_PRAGMA_LINE}"
        );
        let _ = pp.process(&src).expect("preprocessor failed");
        assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA], "{action}");
    }
}

/// A level specifier (`3 : N`, MSVC's warning-level assignment) is
/// accepted without effect, and a clause after it still applies.
#[test]
fn pragma_warning_level_specifiers_are_accepted() {
    let mut pp = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
    let src = format!(
        "#pragma warning(3: 4189 4100)\n\
         #pragma warning(4: 4201; disable: 4068)\n\
         {UNKNOWN_PRAGMA_LINE}"
    );
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), Vec::<Code>::new());
}

#[test]
fn pragma_warning_error_raises_the_level_and_fails_the_pass() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("#pragma warning(error : 4068)\n{UNKNOWN_PRAGMA_LINE}");
    let err = pp
        .process(&src)
        .expect_err("a raised warning fails the pass");
    assert!(
        format!("{err}").contains("error: unknown `#pragma frobnicate`"),
        "unexpected error: {err}"
    );
    assert_eq!(
        pp.sink
            .diagnostics()
            .iter()
            .map(|d| d.level)
            .collect::<Vec<_>>(),
        vec![Level::Error]
    );
}

#[test]
fn pragma_warning_once_reports_the_first_occurrence_only() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("#pragma warning(once : 4068)\n{UNKNOWN_PRAGMA_LINE}{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA]);
}

#[test]
fn pragma_warning_suppress_covers_exactly_one_line() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src =
        format!("#pragma warning(suppress : 4068)\n{UNKNOWN_PRAGMA_LINE}{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA]);
    assert_eq!(pp.sink.diagnostics()[0].loc.as_ref().unwrap().line, 3);
}

#[test]
fn pragma_warning_push_pop_restores_state() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!(
        "#pragma warning(push)\n\
         #pragma warning(disable : 4068)\n\
         {UNKNOWN_PRAGMA_LINE}\
         #pragma warning(pop)\n\
         {UNKNOWN_PRAGMA_LINE}"
    );
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA]);
    assert_eq!(pp.sink.diagnostics()[0].loc.as_ref().unwrap().line, 5);
}

#[test]
fn pragma_warning_pop_without_push_warns() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp.process("#pragma warning(pop)\n").unwrap();
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("no matching push")),
        "expected unmatched-pop warning: {:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn pragma_warning_bad_action_warns() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp.process("#pragma warning(silence : 4267)\n").unwrap();
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("silence")),
        "expected unrecognized-action warning: {:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn pragma_warning_bad_id_warns() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp.process("#pragma warning(disable : abc)\n").unwrap();
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("expected an integer")),
        "expected bad-ID warning: {:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn pragma_warning_push_with_level_accepted() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp
        .process(
            "#pragma warning(push, 3)\n\
             #pragma warning(disable : 100)\n\
             #pragma warning(pop)\n",
        )
        .unwrap();
    assert!(
        pp.sink.diagnostics().is_empty(),
        "got warnings: {:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn pragma_warn_disable_codes_recorded() {
    // Borland / Watcom form: `-<code>` per warning category
    // to silence. Multiple tokens per line are accepted.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp
        .process(
            "#pragma warn -rch\n\
             #pragma warn -aus -csu\n",
        )
        .unwrap();
    assert!(
        pp.sink.diagnostics().is_empty(),
        "got warnings: {:?}",
        pp.sink.diagnostics()
    );
    let codes: Vec<&str> = pp.warn_disabled.iter().map(|s| s.as_str()).collect();
    assert_eq!(codes, vec!["aus", "csu", "rch"]);
}

#[test]
fn pragma_warn_plus_and_dot_clear() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp
        .process(
            "#pragma warn -rch -aus -csu\n\
             #pragma warn +aus\n\
             #pragma warn .csu\n",
        )
        .unwrap();
    let codes: Vec<&str> = pp.warn_disabled.iter().map(|s| s.as_str()).collect();
    assert_eq!(codes, vec!["rch"]);
}

#[test]
fn pragma_warn_bad_sign_warns() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp.process("#pragma warn rch\n").unwrap();
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("leading")),
        "expected bad-sign warning: {:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn pragma_warn_empty_warns() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp.process("#pragma warn\n").unwrap();
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("no payload")),
        "expected empty-payload warning: {:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn counted_by_predefined_empty() {
    // `__counted_by(m)` and its endian variants annotate a flexible array
    // member with its count field (a bounds hint, GCC 15 / Clang). badc
    // does not implement the attribute; the macros are predefined empty
    // (the kernel UAPI fallback for a compiler without it), so a header
    // reaching for them without its own guard still compiles.
    for macro_name in ["__counted_by", "__counted_by_le", "__counted_by_be"] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        let src = format!("struct s {{ unsigned n; int a[] {macro_name}(n); }};\n");
        let out = pp.process(&src).expect("preprocessor failed");
        assert!(out.contains("int a[]"), "{out}");
        assert!(
            !out.contains(macro_name),
            "{macro_name} should expand away: {out}"
        );
    }
}

#[test]
fn show_includes_records_resolution_trace() {
    // gcc `-H`-shape trace -- one line per `#include`, with
    // leading dots marking nesting depth. A missing header
    // emits a `! name (missing)` line in the same trace.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.set_track_includes(true);
    let _ = pp
        .process("#include <not-a-real-header.h>\nint main() { return 0; }\n")
        .expect_err("missing include must fail");
    let trace = trace_lines(&pp);
    assert!(
        trace
            .iter()
            .any(|l| l.starts_with("!") && l.contains("not-a-real-header.h")),
        "trace should mark missing header: {trace:?}"
    );
}

/// The trace names the path an include resolved to, so a header found
/// through a search directory prints that directory; the spelling
/// alone cannot tell two directories carrying the same name apart.
#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn show_includes_names_the_resolved_path() {
    let (mut pp, base) = pp_with_headers("h-path", &[("found.h", "int found;\n")]);
    pp.set_track_includes(true);
    pp.process("#include <found.h>\n#include <stddef.h>\n")
        .unwrap();
    let trace = trace_lines(&pp);
    std::fs::remove_dir_all(&base).ok();
    let dir = base.to_str().unwrap();
    assert!(trace.contains(&format!(". {dir}/found.h")), "{trace:?}");
    assert!(trace.iter().any(|l| l.ends_with("stddef.h")), "{trace:?}");
}

#[test]
#[cfg(feature = "std")]
fn quoted_include_form_is_recognized() {
    // `"foo.h"` resolves through the same search chain as
    // `<foo.h>` (C99 6.10.2p2/p3), so a search-path hit works
    // for both spellings.
    let base = std::env::temp_dir().join(format!("badc-quoted-inc-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("foo.h"), "int from_quoted;\n").unwrap();
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    let out = pp.process("#include \"foo.h\"\nint main() {}\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("from_quoted"), "{out}");
    assert!(out.contains("int main()"), "{out}");
}

#[test]
#[cfg(feature = "std")]
fn iquote_paths_apply_to_quoted_includes_only() {
    // `-iquote` scope: probed for `#include "..."` (after the
    // including file's directory, before `-I`), never for `<...>`.
    let base = std::env::temp_dir().join(format!("badc-iquote-{}", std::process::id()));
    let qdir = base.join("q");
    let adir = base.join("a");
    std::fs::create_dir_all(&qdir).unwrap();
    std::fs::create_dir_all(&adir).unwrap();
    std::fs::write(qdir.join("pick.h"), "int from_quote_dir;\n").unwrap();
    std::fs::write(adir.join("pick.h"), "int from_angle_dir;\n").unwrap();
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_quote_path(qdir.to_str().unwrap());
    pp.add_search_path(adir.to_str().unwrap());
    // Quoted form: the -iquote dir wins over -I.
    let out = pp.process("#include \"pick.h\"\n").unwrap();
    assert!(out.contains("from_quote_dir"), "{out}");
    // Angle form: the -iquote dir is invisible.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_quote_path(qdir.to_str().unwrap());
    pp.add_search_path(adir.to_str().unwrap());
    let out = pp.process("#include <pick.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("from_angle_dir"), "{out}");
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn isystem_paths_follow_the_i_paths_and_precede_the_bundled_headers() {
    // `-isystem` scope: probed after `-I` for both include forms and
    // ahead of the standard headers, which an `#include_next` there
    // reaches; the headers found there are system headers.
    let base = std::env::temp_dir().join(format!("badc-isystem-{}", std::process::id()));
    let (idir, sdir) = (base.join("i"), base.join("s"));
    std::fs::create_dir_all(&idir).unwrap();
    std::fs::create_dir_all(&sdir).unwrap();
    std::fs::write(idir.join("pick.h"), "int from_i;\n").unwrap();
    std::fs::write(sdir.join("pick.h"), "int from_isystem;\n").unwrap();
    std::fs::write(sdir.join("only.h"), "int only_isystem;\n").unwrap();
    std::fs::write(
        sdir.join("stdint.h"),
        "int wrapped;\n#include_next <stdint.h>\n",
    )
    .unwrap();
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.add_search_path(idir.to_str().unwrap());
    pp.add_isystem_path(sdir.to_str().unwrap());
    let out = pp
        .process("#include \"pick.h\"\n#include \"only.h\"\n#include <stdint.h>\n")
        .unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(
        out.contains("from_i") && !out.contains("from_isystem"),
        "{out}"
    );
    assert!(
        out.contains("only_isystem") && out.contains("wrapped"),
        "{out}"
    );
    assert!(
        out.contains("uint64_t"),
        "the bundled <stdint.h> follows: {out}"
    );
    let only = format!("{}/only.h", sdir.to_str().unwrap());
    assert!(pp.system_headers.contains(&only), "{:?}", pp.system_headers);
}

#[test]
fn pp_number_is_one_token_in_substitution() {
    // C99 6.4.8: `2op` is a single pp-number; the `op` tail is not
    // a parameter reference, so pasting forms `T_2op`.
    let out = process(
        "#define GLUE(a,b) a##b\n\
         #define E3(op, arg) GLUE(T_, arg) GLUE(gen_, op)\n\
         #define E1(op) E3(op, 2op)\n\
         E1(FOO)\n",
    );
    let line = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    assert_eq!(line.trim(), "T_2op gen_FOO", "{out}");
    // An object-like macro name embedded in a pp-number stays put.
    let out = process("#define f 99\nx = 1.f;\n");
    let line = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    assert_eq!(line.trim(), "x = 1.f;", "{out}");
}

#[test]
fn expansion_seams_do_not_paste_tokens() {
    // Substituted text must not re-lex into its neighbors: `-x`
    // with `x` = `-22` keeps two `-` tokens (C99 6.10.3.3 reserves
    // gluing for `##`).
    let out = process("#define E 22\n#define M(x) (-x)\nint v = M(-E);\n");
    let line = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    assert_eq!(line.trim(), "int v = (- -22);", "{out}");
    // Object-like expansion head seam.
    let out = process("#define MINUS22 -22\nint w = 30 - MINUS22;\n");
    let line = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    assert_eq!(line.trim(), "int w = 30 - -22;", "{out}");
    // `##` still glues.
    let out = process("#define CAT(x,y) x##y\nint CAT(v,1) = 9;\n");
    let line = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    assert_eq!(line.trim(), "int v1 = 9;", "{out}");
}

#[test]
fn include_parent_dir_resolves_bare_filename_to_cwd() {
    // A bare source filename names a file in the current directory,
    // so a quoted include in it must search the cwd (empty dir,
    // joined cwd-relative by find_include), not be skipped.
    assert_eq!(include_parent_dir("src.c"), Some(String::new()));
    assert_eq!(include_parent_dir("dir/src.c"), Some("dir".to_string()));
    assert_eq!(
        include_parent_dir("/abs/dir/src.c"),
        Some("/abs/dir".to_string())
    );
    // The stdin label behaves like a bare filename: a quoted include in
    // piped source resolves against the working directory.
    assert_eq!(include_parent_dir("-"), Some(String::new()));
}

#[test]
fn object_like_alias_chain_blue_paints_intermediates() {
    // C99 6.10.3.4p2: every name replaced on the way to the terminal
    // body stays painted for the rescan. Without that, the rescan of
    // `B x` re-fires B -> C -> `B x` and duplicates the tail.
    let out = process("#define A B\n#define B C\n#define C B x\nA\n");
    let line = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    assert_eq!(line.trim(), "B x", "{out}");
    // Mutual recursion through an alias stops at the painted name.
    let out = process("#define P Q\n#define Q P\nP\n");
    let line = out.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
    assert_eq!(line.trim(), "P", "{out}");
}

#[test]
fn if_char_constant_decodes_hex_and_octal_escapes() {
    for e in [
        "'\\x41' == 65",
        "'\\101' == 65",
        // Signed plain char on this target: '\xff' sign-extends.
        "'\\xff' == -1",
        "'\\x7f' == 127",
        "'\\0' == 0",
        "'\\11' == 9",
        "'AB' == 0x4142",
    ] {
        let out = process(&format!("#if {e}\nTAKEN\n#else\nNOT\n#endif\n"));
        assert!(out.contains("TAKEN"), "{e}: {out}");
    }
}

#[test]
fn if_ternary_applies_usual_arithmetic_conversions() {
    // C99 6.5.15p5: the arms convert to a common type, so an
    // unsigned arm makes the picked signed arm's value unsigned.
    for e in ["(1 ? -1 : 0u) > 0", "(0 ? 0u : -1) > 0"] {
        let out = process(&format!("#if {e}\nTAKEN\n#else\nNOT\n#endif\n"));
        assert!(out.contains("TAKEN"), "{e}: {out}");
    }
    // Both arms signed: the value stays signed.
    let out = process("#if (1 ? -1 : 0) < 0\nTAKEN\n#endif\n");
    assert!(out.contains("TAKEN"), "{out}");
}

#[test]
fn macro_args_split_across_an_enclosing_conditional() {
    // An `#else` / `#endif` seen while joining macro-argument lines
    // with no locally opened frame belongs to the enclosing
    // conditional: the joiner must apply it to the outer stack, skip
    // the inactive branch's lines, and leave the block terminated.
    let src =
        "#define m(a,b) a+b\n#define A 1\n#if A\nint x = m(1,\n#else\nint x = m(2,\n#endif\n3);\n";
    let out = process(src);
    assert!(out.contains("1+3"), "{out}");
    assert!(!out.contains("2+"), "{out}");
    // The not-taken arm joins the other branch's argument line.
    let src = "#define m(a,b) a+b\n#if 0\nint x = m(1,\n#else\nint x = m(2,\n#endif\n3);\n";
    let out = process(src);
    assert!(out.contains("2+3"), "{out}");
}

#[test]
fn conditional_inside_macro_argument_list() {
    let out =
        process("#define ID(x) x\nint a = ID(\n#if 0\n1\n#elifdef ID\n2\n#else\n3\n#endif\n);\n");
    assert!(out.contains("int a = 2;"), "{out}");
    // C99 6.10.3p11 leaves directives inside an argument list
    // undefined; they are evaluated and the surviving tokens kept as
    // argument text. Output checked against gcc -E.
    let src = "#define CALL(x,y) f(x,y)\nint g(void) { return CALL(1,\n#if 1\n2\n#else\n3\n#endif\n); }\n";
    let out = process(src);
    assert!(out.contains("f(1,2)") || out.contains("f(1, 2)"), "{out}");
    let src = "#define CALL(x,y) f(x,y)\nint g(void) { return CALL(1,\n#if 0\n2\n#else\n3\n#endif\n); }\n";
    let out = process(src);
    assert!(out.contains("f(1,3)") || out.contains("f(1, 3)"), "{out}");
}

#[test]
fn define_inside_macro_argument_list() {
    // A `#define` between macro arguments is processed; the new name
    // expands in the argument text.
    let src = "#define CALL(x,y) f(x,y)\nint g(void) { return CALL(1,\n#define TWO 2\nTWO\n); }\n";
    let out = process(src);
    assert!(out.contains("f(1,2)") || out.contains("f(1, 2)"), "{out}");
    // The definition persists past the invocation.
    let src = "#define CALL(x,y) f(x,y)\nint g(void) { return CALL(1,\n#define TWO 2\nTWO\n); }\nint t = TWO;\n";
    let out = process(src);
    assert!(out.contains("int t = 2;"), "{out}");
}

#[test]
fn nested_conditionals_inside_macro_argument_list() {
    let src = "#define CALL(x,y) f(x,y)\nint g(void) { return CALL(CALL(1,\n#if 1\n9\n#endif\n),\n#if 1\n#if 0\n5\n#else\n2\n#endif\n#else\n3\n#endif\n); }\n";
    let out = process(src);
    assert!(
        out.contains("f(f(1,9),2)") || out.contains("f(f(1, 9), 2)"),
        "{out}"
    );
}

#[test]
fn macro_argument_list_closed_inside_conditional_arm() {
    // The call's `)` sits inside a conditional arm, so argument
    // collection ends while the `#if` is still open and the `#endif`
    // arrives after the invocation. The conditional stack is shared
    // with the top level; a private per-invocation stack loses the
    // open frame and misreports the trailing `#endif` as unmatched.
    for (cond, picked) in [("#ifdef ZZZ", "3"), ("#ifndef ZZZ", "2")] {
        let src = format!(
            "#define M(a) f(a)\nint g(int c) {{ return M(c ? 1 :\n{cond}\n2);\n#else\n3);\n#endif\n}}\n"
        );
        let out = process(&src);
        assert!(out.contains(&format!("f(c ? 1 : {picked})")), "{out}");
    }
}

#[test]
#[cfg(feature = "std")]
fn has_include_quoted_form_searches_the_including_dir() {
    // C99 6.10.2p2 via C23 6.10.1: the quoted `__has_include` form
    // probes the including file's directory exactly as the matching
    // `#include "h"` would.
    let base = std::env::temp_dir().join(format!("badc-hasinc-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("inner.h"), "int inner;\n").unwrap();
    std::fs::write(
        base.join("probe.h"),
        "#if __has_include(\"inner.h\")\nint FOUND;\n#else\nint MISSING;\n#endif\n",
    )
    .unwrap();
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    let out = pp.process("#include <probe.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("FOUND"), "{out}");
}

#[test]
#[cfg(feature = "std")]
fn has_include_next_resumes_after_the_current_entry() {
    // `__has_include_next` must answer what `#include_next` would
    // resolve: found through a later search-path entry, not the
    // probing shim's own file.
    let base = std::env::temp_dir().join(format!("badc-hasincnext-{}", std::process::id()));
    let d1 = base.join("d1");
    let d2 = base.join("d2");
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&d2).unwrap();
    std::fs::write(
        d1.join("foo.h"),
        "#if __has_include_next(<foo.h>)\nint NEXT_FOUND;\n#else\nint NEXT_MISSING;\n#endif\n",
    )
    .unwrap();
    std::fs::write(d2.join("foo.h"), "int real;\n").unwrap();

    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(d1.to_str().unwrap());
    pp.add_search_path(d2.to_str().unwrap());
    let out = pp.process("#include <foo.h>\n").unwrap();
    assert!(out.contains("NEXT_FOUND"), "{out}");

    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(d1.to_str().unwrap());
    let out = pp.process("#include <foo.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("NEXT_MISSING"), "{out}");
}

#[test]
#[cfg(feature = "std")]
fn foreign_header_sharing_a_bundled_name_keeps_search_path_order() {
    // An OS source tree carries its own `linux/cdrom.h` and
    // `linux/fs.h`, names the embedded registry also has. The tree's
    // cdrom.h is not part of the compiler's own header set, so its
    // `#include <linux/fs.h>` must resolve through `-I` to the tree's
    // fs.h, not be pulled into the embedded set by the closed-set
    // rule. Classification is by the including file's provenance;
    // a spelling collision with a bundled name must not reclassify it.
    let base = std::env::temp_dir().join(format!("badc-ostree-{}", std::process::id()));
    let lnx = base.join("linux");
    std::fs::create_dir_all(&lnx).unwrap();
    std::fs::write(
        lnx.join("cdrom.h"),
        "#ifndef _OS_CDROM_H\n#define _OS_CDROM_H\n#include <linux/fs.h>\n\
         int os_tree_cdrom_marker;\n#endif\n",
    )
    .unwrap();
    std::fs::write(
        lnx.join("fs.h"),
        "#ifndef _OS_FS_H\n#define _OS_FS_H\nint os_tree_fs_marker;\n#endif\n",
    )
    .unwrap();
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    let out = pp.process("#include <linux/cdrom.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("os_tree_cdrom_marker"), "{out}");
    assert!(
        out.contains("os_tree_fs_marker"),
        "the tree's cdrom.h must reach the tree's fs.h:\n{out}"
    );
    assert!(
        !out.contains("file_clone_range"),
        "the embedded linux/fs.h must stay out of a foreign tree's chain:\n{out}"
    );
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn bundled_header_resolves_bundled_includes_over_search_paths() {
    // The closed-set rule itself: a header served from the embedded
    // set resolves the bundled names it includes within the set, even
    // when a `-I` directory shadows one of them. The embedded
    // `linux/fs.h` includes `<linux/ioctl.h>`; a poisoned copy on the
    // search path must not be spliced into it. The direct include of a
    // name the search path does not carry falls through to the
    // embedded set as before.
    let base = std::env::temp_dir().join(format!("badc-poison-{}", std::process::id()));
    let lnx = base.join("linux");
    std::fs::create_dir_all(&lnx).unwrap();
    std::fs::write(lnx.join("ioctl.h"), "#error poisoned ioctl.h\n").unwrap();
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    let out = pp
        .process("#include <linux/fs.h>\n")
        .expect("the embedded fs.h must keep its own ioctl.h");
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("file_clone_range"), "{out}");
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn nostdinc_withdraws_the_bundled_headers_compilers_included() {
    // `-nostdinc` takes the bundled headers off the search, so a name only
    // the bundled set carries stops resolving; a `-I` directory that
    // carries it still does. The compiler's own headers go too; the
    // directory `-print-file-name=include` names brings them back, and
    // `-nostdlibinc` keeps them.
    let base = std::env::temp_dir().join(format!("badc-nostdinc-{}", std::process::id()));
    let sys = base.join("sys");
    std::fs::create_dir_all(&sys).unwrap();
    std::fs::write(sys.join("types.h"), "int tree_types_marker;\n").unwrap();

    let mut off = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    off.process("#include <sys/types.h>\n")
        .expect("the bundled sys/types.h resolves without the flag");

    let mut on = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    on.set_nostdinc(true);
    let err = on
        .process("#include <sys/types.h>\n")
        .expect_err("under -nostdinc no search path carries the name");
    assert!(format!("{err:?}").contains("not found"), "{err:?}");

    let mut named = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    named.set_nostdinc(true);
    named.add_search_path(base.to_str().unwrap());
    let out = named
        .process("#include <sys/types.h>\n")
        .expect("a -I directory still resolves the name");
    assert!(out.contains("tree_types_marker"), "{out}");

    std::fs::remove_dir_all(&base).ok();
    let inc = "/opt/badc/lib/badc/include";
    let run = |nostdinc: bool, nostdlibinc: bool, dir: Option<&str>, src: &str| {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        pp.set_nostdinc(nostdinc);
        pp.set_nostdlibinc(nostdlibinc);
        pp.set_hosted(false);
        pp.set_compiler_include_dir(inc);
        if let Some(dir) = dir {
            pp.add_isystem_path(dir);
        }
        pp.process(src)
    };
    let compiler = "#include <x86intrin.h>\n#include <stdarg.h>\n#include <stdint.h>\n";
    let err = run(true, false, None, compiler).expect_err("-nostdinc drops them");
    assert!(not_found(&err, "x86intrin.h"), "{err:?}");
    for (nostdinc, nostdlibinc, dir) in [
        (true, false, Some(inc)),
        (true, false, Some("/opt/badc/lib/badc/include/")),
        (false, true, None),
    ] {
        let out = run(nostdinc, nostdlibinc, dir, compiler).expect("the compiler's headers");
        assert!(out.contains("__bsfd") && out.contains("int32_t"), "{out}");
        let err = run(nostdinc, nostdlibinc, dir, "#include <stdio.h>\n")
            .expect_err("the C library's stay off");
        assert!(not_found(&err, "stdio.h"), "{err:?}");
    }
}

/// Whether `err` reports `name` as an include no search step resolves.
fn not_found(err: &impl core::fmt::Debug, name: &str) -> bool {
    format!("{err:?}").contains(&format!("`{name}` not found"))
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn a_compiler_header_under_nostdinc_searches_for_the_library_header_it_includes() {
    // The hosted `<xmmintrin.h>` includes `<mm_malloc.h>`,
    // which includes `<stdlib.h>`; under `-nostdinc` with the compiler's
    // directory restored, or `-nostdlibinc`, that is not found unless a
    // search path carries it. Freestanding, `<mm_malloc.h>` is not included.
    let base = std::env::temp_dir().join(format!("badc-nostdinc-lib-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("stdlib.h"), "int tree_stdlib_marker;\n").unwrap();
    std::fs::write(base.join("malloc.h"), "int tree_malloc_marker;\n").unwrap();
    let inc = "/opt/badc/lib/badc/include";
    let run = |hosted: bool, nostdlibinc: bool, tree: bool| {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        pp.set_nostdinc(!nostdlibinc);
        pp.set_nostdlibinc(nostdlibinc);
        pp.set_hosted(hosted);
        pp.set_compiler_include_dir(inc);
        pp.add_isystem_path(inc);
        if tree {
            pp.add_search_path(base.to_str().unwrap());
        }
        pp.process("#include <xmmintrin.h>\n")
    };
    for nostdlibinc in [false, true] {
        let err = run(true, nostdlibinc, false).expect_err("hosted reaches <stdlib.h>");
        assert!(not_found(&err, "stdlib.h"), "{err:?}");
        let out = run(true, nostdlibinc, true).expect("a -I directory carries it");
        assert!(out.contains("tree_stdlib_marker"), "{out}");
        run(false, nostdlibinc, false).expect("freestanding includes no library header");
    }
    std::fs::remove_dir_all(&base).ok();
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn asm_unistd_on_a_search_path_shadows_the_bundled_copy() {
    // A `-I` copy of <asm/unistd.h> wins for a unit that includes it. The
    // bundled <sys/syscall.h> includes the bundled copy (closed-set rule).
    let base = std::env::temp_dir().join(format!("badc-asm-unistd-{}", std::process::id()));
    std::fs::create_dir_all(base.join("asm")).unwrap();
    std::fs::write(base.join("asm/unistd.h"), "#define __NR_read 7001\n").unwrap();
    let run = |src: &str| {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        pp.add_search_path(base.to_str().unwrap());
        pp.process(src).unwrap()
    };
    let direct = run("#include <asm/unistd.h>\nlong a = __NR_read;\n");
    let nested = run("#include <sys/syscall.h>\nlong s = SYS_read;\n");
    std::fs::remove_dir_all(&base).ok();
    assert!(direct.contains("long a = 7001;"), "{direct}");
    assert!(nested.contains("long s = 0;"), "{nested}");
}

#[test]
#[cfg(feature = "std")]
fn nostdinc_takes_the_unistd_headers_from_the_uapi_paths_alone() {
    // `-nostdinc` with a source tree's uapi directories on `-I`: the unistd
    // headers resolve there, and a name they lack is not found.
    let base = std::env::temp_dir().join(format!("badc-uapi-{}", std::process::id()));
    let arch = base.join("arch/x86/include/uapi");
    let generic = base.join("include/uapi");
    std::fs::create_dir_all(arch.join("asm")).unwrap();
    std::fs::create_dir_all(generic.join("linux")).unwrap();
    std::fs::write(arch.join("asm/unistd.h"), "#define __NR_read 7002\n").unwrap();
    std::fs::write(generic.join("linux/unistd.h"), "#include <asm/unistd.h>\n").unwrap();
    let run = |dirs: &[&std::path::PathBuf], src: &str| {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        pp.set_nostdinc(true);
        for dir in dirs {
            pp.add_search_path(dir.to_str().unwrap());
        }
        pp.process(src).map_err(|e| format!("{e:?}"))
    };
    let src = "#include <linux/unistd.h>\nlong a = __NR_read;\n";
    let tree = run(&[&arch, &generic], src);
    let no_asm = run(&[&generic], src);
    let no_sys = run(&[&arch, &generic], "#include <sys/syscall.h>\n");
    std::fs::remove_dir_all(&base).ok();
    let tree = tree.unwrap();
    let (no_asm, no_sys) = (no_asm.unwrap_err(), no_sys.unwrap_err());
    assert!(tree.contains("long a = 7002;"), "{tree}");
    assert!(no_asm.contains("`asm/unistd.h` not found"), "{no_asm}");
    assert!(no_sys.contains("`sys/syscall.h` not found"), "{no_sys}");
}

/// The computed-include macro chain of the tests below: the header
/// name is assembled from a parameter inside `<dir/n.h>`, so a
/// digit-leading argument substitutes as the tokens `1x` `.` `h`.
const COMPUTED_ANGLE: &str = "#define NAME_D 1x\n#define NAME_A ab\n\
                              #define ANGLE_(n) <ev/n.h>\n#define ANGLE(n) ANGLE_(n)\n";

fn computed_include_dir(tag: &str) -> std::path::PathBuf {
    let base = std::env::temp_dir().join(format!("badc-{tag}-{}", std::process::id()));
    let ev = base.join("ev");
    std::fs::create_dir_all(&ev).unwrap();
    std::fs::write(ev.join("1x.h"), "int marker_1x;\n").unwrap();
    std::fs::write(ev.join("ab.h"), "int marker_ab;\n").unwrap();
    base
}

#[test]
#[cfg(feature = "std")]
fn computed_include_combines_pp_number_spelling() {
    // C99 6.10.2p4: the expanded operand is reparsed as a header
    // name built from the token spellings, a space only where the
    // source had white space. `1x` followed by `.h` must reassemble
    // as `ev/1x.h`; a re-lex separator would misname
    // the file.
    let base = computed_include_dir("cinc");
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    let src = format!("{COMPUTED_ANGLE}#include ANGLE(NAME_A)\n#include ANGLE(NAME_D)\n");
    let out = pp.process(&src).unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("marker_ab"), "{out}");
    assert!(out.contains("marker_1x"), "{out}");
}

#[test]
#[cfg(feature = "std")]
fn computed_has_include_combines_pp_number_spelling() {
    // C23 6.10.1: a pp-token `__has_include` operand expands and
    // reparses as a header name under the same spelling rule as the
    // computed `#include`.
    let base = computed_include_dir("chas");
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    let src = format!(
        "{COMPUTED_ANGLE}#if __has_include(ANGLE(NAME_D))\nint FOUND;\n#else\nint MISSING;\n#endif\n"
    );
    let out = pp.process(&src).unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("FOUND"), "{out}");
}

#[test]
fn stringize_and_expansion_spacing_around_pp_numbers() {
    // `1x.h` is one pp-number (C99 6.4.8), so `#`
    // spells it whole; the substitution-created `1x` `.` `h`
    // adjacency stringizes with no space (C99 6.10.3.2 inserts one
    // only where the argument had white space). Plain expanded text
    // keeps the re-lex separator: `ND.h` prints as `1x .h`, which
    // lexes back to the same three tokens.
    let src = "#define STR_(x) #x\n#define STR(x) STR_(x)\n#define ND 1x\n\
               STR_(1x.h)\nSTR(ND.h)\nSTR_(1x .h)\nSTR(tr/ND.h)\nND.h\n";
    let out = process(src);
    let lines: Vec<&str> = out
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(
        lines,
        ["\"1x.h\"", "\"1x.h\"", "\"1x .h\"", "\"tr/1x.h\"", "1x .h"],
        "{out}"
    );
}

#[test]
#[cfg(feature = "std")]
fn include_next_resumes_after_the_current_files_search_path() {
    // Two search paths each hold a `foo.h`. The first is a shim that
    // declares a symbol and forwards via `#include_next <foo.h>`; the
    // forward must resolve the second path's copy, not re-read itself.
    let base = std::env::temp_dir().join(format!("badc-incnext-{}", std::process::id()));
    let d1 = base.join("d1");
    let d2 = base.join("d2");
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&d2).unwrap();
    std::fs::write(
        d1.join("foo.h"),
        "int from_shim(void);\n#include_next <foo.h>\n",
    )
    .unwrap();
    std::fs::write(d2.join("foo.h"), "int from_system(void);\n").unwrap();

    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(d1.to_str().unwrap());
    pp.add_search_path(d2.to_str().unwrap());
    let out = pp.process("#include <foo.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();

    assert!(
        out.contains("from_shim") && out.contains("from_system"),
        "include_next must reach the next foo.h; got: {out}"
    );
    assert!(
        pp.sink.diagnostics().is_empty(),
        "unexpected warnings: {:?}",
        pp.sink.diagnostics()
    );
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn system_fallback_resolves_third_party_but_not_standard_headers() {
    // A system-fallback directory holds `zlib.h` (only there) and a
    // decoy `stdlib.h` that also exists in the embedded set. The
    // embedded standard header must win (it carries the binding
    // metadata); the third-party header resolves from the fallback.
    let base = std::env::temp_dir().join(format!("badc-sysfb-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("zlib.h"), "int ZLIB_FROM_FALLBACK;\n").unwrap();
    std::fs::write(base.join("stdlib.h"), "int DECOY_STDLIB;\n").unwrap();

    let mut pp = Preprocessor::new("linux-aarch64", Target::LinuxAarch64, "0.1.0");
    pp.add_system_fallback_path(base.to_str().unwrap());
    let z = pp.process("#include <zlib.h>\n").unwrap();

    let mut pp2 = Preprocessor::new("linux-aarch64", Target::LinuxAarch64, "0.1.0");
    pp2.add_system_fallback_path(base.to_str().unwrap());
    let s = pp2.process("#include <stdlib.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();

    assert!(
        z.contains("ZLIB_FROM_FALLBACK"),
        "third-party zlib.h should resolve from the system fallback: {z}"
    );
    assert!(
        !s.contains("DECOY_STDLIB"),
        "embedded stdlib.h must win over a system-fallback decoy"
    );
}

#[test]
#[cfg(feature = "std")]
fn include_next_skips_a_later_path_aliasing_the_current_dir() {
    // The shim directory is on the search path twice under different
    // strings (an explicit entry and an aliased duplicate, as the
    // relative `./include` overlay duplicates an absolute `-I` when badc
    // runs from a directory that has an `include/`). `#include_next` must
    // recognize the alias and not re-resolve the guarded shim through it,
    // which would yield an empty body and drop the next header.
    let base = std::env::temp_dir().join(format!("badc-incnext-alias-{}", std::process::id()));
    let d1 = base.join("d1");
    let d2 = base.join("d2");
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&d2).unwrap();
    std::fs::write(
        d1.join("foo.h"),
        "#ifndef FOO_SHIM\n#define FOO_SHIM\nint from_shim(void);\n\
         #include_next <foo.h>\n#endif\n",
    )
    .unwrap();
    std::fs::write(d2.join("foo.h"), "int from_system(void);\n").unwrap();

    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(d1.to_str().unwrap());
    // Aliased duplicate of d1, ordered before d2: a canonical match must
    // skip it so the forward reaches d2 rather than the guarded shim.
    pp.add_search_path(&format!("{}/.", d1.to_str().unwrap()));
    pp.add_search_path(d2.to_str().unwrap());
    let out = pp.process("#include <foo.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();

    assert!(
        out.contains("from_shim") && out.contains("from_system"),
        "include_next must skip the aliased dir and reach the next foo.h; got: {out}"
    );
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn include_next_under_nostdinc_reaches_no_bundled_header() {
    // Under `-nostdinc` no step follows the shim's directory; without the
    // flag the bundled header does.
    let base = std::env::temp_dir().join(format!("badc-incnext-nostdinc-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(
        base.join("stdio.h"),
        "#include_next <stdio.h>\n#define WRAPPED 1\n",
    )
    .unwrap();
    let run = |nostdinc: bool| {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        pp.set_nostdinc(nostdinc);
        pp.add_search_path(base.to_str().unwrap());
        pp.process("#include <stdio.h>\nint r = WRAPPED;\n")
            .map_err(|e| format!("{e}"))
    };
    let (on, off) = (run(true), run(false));
    std::fs::remove_dir_all(&base).ok();
    let err = on.expect_err("under -nostdinc nothing follows the shim");
    assert!(err.contains("`stdio.h` not found"), "{err}");
    let out = off.expect("the bundled stdio.h follows the shim");
    assert!(
        out.contains("int r = 1;") && out.contains("printf"),
        "{out}"
    );
}

#[test]
#[cfg(feature = "std")]
fn include_next_resumes_past_the_directory_a_nested_name_was_found_through() {
    // `sys/x.h` is found through `d1`, not `d1/sys`, so the forward resumes
    // at `d2`. In the primary source the directive searches as `#include`.
    let base = std::env::temp_dir().join(format!("badc-incnext-nested-{}", std::process::id()));
    let (d1, d2) = (base.join("d1"), base.join("d2"));
    std::fs::create_dir_all(d1.join("sys")).unwrap();
    std::fs::create_dir_all(d2.join("sys")).unwrap();
    std::fs::write(
        d1.join("sys/x.h"),
        "#define FROM_D1 1\n#if __has_include_next(<sys/x.h>)\nint has_next;\n#endif\n\
         #include_next <sys/x.h>\n",
    )
    .unwrap();
    std::fs::write(d2.join("sys/x.h"), "#define FROM_D2 2\n").unwrap();
    let run = |src: &str| {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        pp.add_search_path(d1.to_str().unwrap());
        pp.add_search_path(d2.to_str().unwrap());
        pp.process(src).map_err(|e| format!("{e}"))
    };
    let included = run("#include <sys/x.h>\nint v = FROM_D1 + FROM_D2;\n");
    let primary = run("#include_next <sys/x.h>\nint w = FROM_D1 + FROM_D2;\n");
    std::fs::remove_dir_all(&base).ok();
    let out = included.unwrap();
    assert!(
        out.contains("int has_next;") && out.contains("int v = 1 + 2;"),
        "{out}"
    );
    let out = primary.unwrap();
    assert!(out.contains("int w = 1 + 2;"), "{out}");
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn include_next_in_a_bundled_header_resumes_past_the_own_set() {
    // A bundled header reached through the closed-set rule forwards past the
    // own set to the system directories, never to itself or to an `-I` copy.
    let base = std::env::temp_dir().join(format!("badc-incnext-own-{}", std::process::id()));
    let (own, user, sys) = (base.join("own"), base.join("user"), base.join("sys"));
    for dir in [&own, &user, &sys] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(own.join("a.h"), "#include <b.h>\n").unwrap();
    std::fs::write(own.join("b.h"), "int b_own;\n#include_next <b.h>\n").unwrap();
    std::fs::write(
        own.join("stdio.h"),
        "int own_stdio;\n#include_next <stdio.h>\n",
    )
    .unwrap();
    std::fs::write(user.join("b.h"), "int b_user;\n").unwrap();
    std::fs::write(sys.join("b.h"), "int b_sys;\n").unwrap();
    let run = |spec: &str, target: Target, src: &str| {
        let mut pp = Preprocessor::new(spec, target, "0.1.0");
        pp.add_own_header_root(own.to_str().unwrap());
        pp.add_search_path(user.to_str().unwrap());
        pp.add_system_fallback_path(sys.to_str().unwrap());
        pp.process(src).map_err(|e| format!("{e}"))
    };
    let chained = run("linux-x64", Target::LinuxX64, "#include <a.h>\n");
    // Windows matches the in-binary set again without regard to case after
    // the system directories; that is the own set too.
    let last = [
        run("linux-x64", Target::LinuxX64, "#include <stdio.h>\n"),
        run("windows-x64", Target::WindowsX64, "#include <stdio.h>\n"),
    ];
    std::fs::remove_dir_all(&base).ok();
    let out = chained.unwrap();
    assert!(
        out.contains("b_own") && out.contains("b_sys") && !out.contains("b_user"),
        "{out}"
    );
    for result in last {
        let err = result.expect_err("nothing follows the own set's stdio.h");
        assert!(err.contains("`stdio.h` not found"), "{err}");
    }
}

#[test]
#[cfg(feature = "std")]
fn include_next_resumes_past_the_including_files_directory_and_the_quote_paths() {
    // Past the including file's directory, skipping an `-I` alias of it, and
    // past one `-iquote` path to the next.
    let base = std::env::temp_dir().join(format!("badc-incnext-quote-{}", std::process::id()));
    let (src, user, q1, q2) = (
        base.join("src"),
        base.join("user"),
        base.join("q1"),
        base.join("q2"),
    );
    for dir in [&src, &user, &q1, &q2] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(src.join("x.h"), "int x_src;\n#include_next <x.h>\n").unwrap();
    std::fs::write(user.join("x.h"), "int x_user;\n").unwrap();
    std::fs::write(q1.join("y.h"), "int y_q1;\n#include_next <y.h>\n").unwrap();
    std::fs::write(q2.join("y.h"), "int y_q2;\n").unwrap();
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.set_source_label(src.join("main.c").to_str().unwrap());
    pp.add_search_path(&format!("{}/.", src.to_str().unwrap()));
    pp.add_search_path(user.to_str().unwrap());
    pp.add_quote_path(q1.to_str().unwrap());
    pp.add_quote_path(q2.to_str().unwrap());
    let out = pp.process("#include \"x.h\"\n#include \"y.h\"\n");
    std::fs::remove_dir_all(&base).ok();
    let out = out.unwrap();
    assert_eq!(out.matches("x_src").count(), 1, "{out}");
    assert!(
        out.contains("x_user") && out.contains("y_q1") && out.contains("y_q2"),
        "{out}"
    );
}

#[test]
#[cfg(feature = "std")]
fn include_of_an_absolute_name_opens_that_file() {
    // Not joined onto the including file's directory; `#include_next` in
    // the file searches as `#include` does.
    let base = std::env::temp_dir().join(format!("badc-inc-abs-{}", std::process::id()));
    let (src, abs, user) = (base.join("src"), base.join("abs"), base.join("user"));
    for dir in [&src, &abs, &user] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(abs.join("x.h"), "int abs_x;\n#include_next <y.h>\n").unwrap();
    std::fs::write(user.join("y.h"), "int user_y;\n").unwrap();
    let header = abs.join("x.h");
    let header = header.to_str().unwrap();
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.set_source_label(src.join("main.c").to_str().unwrap());
    pp.add_search_path(user.to_str().unwrap());
    let out = pp.process(&format!(
        "#include \"{header}\"\n#if __has_include(<{header}>)\nint angle;\n#endif\n"
    ));
    std::fs::remove_dir_all(&base).ok();
    let out = out.unwrap();
    assert!(
        out.contains("abs_x") && out.contains("user_y") && out.contains("int angle;"),
        "{out}"
    );
}

#[test]
#[cfg(feature = "std")]
fn include_next_takes_a_macro_operand() {
    // C99 6.10.2p4's expanded operand, for `#include_next` as for `#include`.
    let base = std::env::temp_dir().join(format!("badc-incnext-macro-{}", std::process::id()));
    let (d1, d2) = (base.join("d1"), base.join("d2"));
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&d2).unwrap();
    std::fs::write(
        d1.join("foo.h"),
        "#define NEXT_FOO <foo.h>\nint shim;\n#include_next NEXT_FOO\n",
    )
    .unwrap();
    std::fs::write(d2.join("foo.h"), "int real;\n").unwrap();
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.add_search_path(d1.to_str().unwrap());
    pp.add_search_path(d2.to_str().unwrap());
    let out = pp.process("#include <foo.h>\n");
    std::fs::remove_dir_all(&base).ok();
    let out = out.unwrap();
    assert!(
        out.contains("int shim;") && out.contains("int real;"),
        "{out}"
    );
    assert!(
        pp.sink.diagnostics().is_empty(),
        "{:?}",
        pp.sink.diagnostics()
    );
}

#[test]
fn expansion_result_meets_source_parens() {
    // C99 6.10.3.4: the replacement joins the rest of the source, so
    // a trailing function-like name in a multi-token result takes the
    // following source `(...)` as its arguments.
    let out = process("#define f(a) a*g\n#define g(a) f(a)\nint x = f(2)(9);\n");
    assert!(out.contains("2*9*g"), "{out}");
}

#[test]
fn expanded_arg_tail_meets_arg_parens() {
    // An argument's own pre-expansion is a single scan too: a name
    // produced at the tail of a nested expansion combines with the
    // parens that follow inside the same argument.
    let out = process("#define TAIL x F\n#define F(a) [a]\n#define M(y) y\nint q = M(TAIL (7));\n");
    assert!(out.contains("x [7]"), "{out}");
}

#[test]
fn cross_expansion_invocation_hideset_is_strict() {
    // A doubly-spliced argument juxtaposes one copy's trailing macro
    // name with the next copy's parens. What C99 6.10.3.4 hides for
    // that invocation is unspecified; the strict per-token reading
    // keeps the intersection of the name's and the paren's hidesets,
    // so the mutual partner stays painted (gcc/clang scope disabling
    // to each expansion buffer and re-fire it once more).
    let out = process(
        "#define TWICE(...) __VA_ARGS__ __VA_ARGS__\n#define R(a) a*S\n#define S(a) R(a)\nTWICE(R(()))\n",
    );
    assert!(out.contains("()*R()*S"), "{out}");
}

/// Recursively collect files under `dir` whose extension is in `exts`.
fn collect_sources(dir: &std::path::Path, exts: &[&str], out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sources(&path, exts, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e))
        {
            out.push(path);
        }
    }
}

/// The incremental line-continuation collapse must match the full-rescan
/// reference byte for byte on every C source and header in the tree.
#[test]
fn unfold_matches_reference_on_repo_sources() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect_sources(&root.join("tests/fixtures/c"), &["c"], &mut files);
    collect_sources(&root.join("libc/include"), &["h"], &mut files);
    collect_sources(&root.join("libc/compiler/include"), &["h"], &mut files);
    let mut checked = 0usize;
    for path in &files {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        // unfold operates on &str; skip any file that is not UTF-8, as
        // the preprocessor requires UTF-8 input in any case.
        let Ok(src) = String::from_utf8(bytes) else {
            continue;
        };
        assert_eq!(
            unfold_line_continuations(&src),
            unfold_ref(&src),
            "unfold mismatch on {}",
            path.display()
        );
        checked += 1;
    }
    assert!(checked > 900, "expected many sources, checked {checked}");
}

/// Differential fuzz: the incremental collapse must match the full-rescan
/// reference on random inputs built from the tokens the scanner tracks
/// (comment openers/closers, quotes, escapes, and CR/LF line endings)
/// plus curated edge cases.
#[test]
fn unfold_matches_reference_fuzz() {
    const CHUNKS: &[&[u8]] = &[
        b"/", b"*", b"\"", b"'", b"\\", b"\n", b"\r", b"\r\n", b" ", b"a", b"b", b"x", b"/*",
        b"*/", b"//", b"\\\n", b"\\\r\n", b"\"\\", b"'\\", b"**", b"*/*", b";",
    ];
    let curated: &[&str] = &[
        "code\\",
        "/* open",
        "/* a\nb\n*/ c",
        "\"str \\\nmore\"",
        "'c' /* x */ y",
        "a // /* \\\nnot open",
        "\"\\\"/*\" real /* open",
        "line1\\\r\nline2 /* c\r\n*/ end",
        "x /*",
        "*/",
        "\\\n\\\n\\\n",
        "/*/",
    ];
    for &c in curated {
        assert_eq!(
            unfold_line_continuations(c),
            unfold_ref(c),
            "unfold mismatch on curated case {c:?}"
        );
    }
    // Deterministic xorshift64; fixed seed keeps failures reproducible.
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let cases = 6000;
    for _ in 0..cases {
        let len = (next() % 48) as usize + 1;
        let mut bytes = Vec::new();
        for _ in 0..len {
            bytes.extend_from_slice(CHUNKS[(next() as usize) % CHUNKS.len()]);
        }
        // Every chunk is ASCII, so the join is valid UTF-8.
        let src = String::from_utf8(bytes).unwrap();
        assert_eq!(
            unfold_line_continuations(&src),
            unfold_ref(&src),
            "unfold mismatch on fuzz case {src:?}"
        );
    }
}

/// Scanner work must grow linearly with the size of a multi-line block
/// comment. Contrast the incremental scanner (each byte visited once)
/// with the full-rescan reference (quadratic) via the step counter, so
/// the assertion is exact and cannot flake on timing.
#[test]
fn unfold_block_comment_scan_is_linear() {
    let mk = |lines: usize| {
        let mut s = String::from("/*\n");
        for _ in 0..lines {
            s.push_str("x comment line\n");
        }
        s.push_str("*/\ncode;\n");
        s
    };
    let small = mk(1500);
    let big = mk(3000);

    assert_eq!(unfold_line_continuations(&small), unfold_ref(&small));
    assert_eq!(unfold_line_continuations(&big), unfold_ref(&big));

    let _ = scan_steps_taken();
    unfold_line_continuations(&small);
    let new_small = scan_steps_taken();
    unfold_line_continuations(&big);
    let new_big = scan_steps_taken();
    // Doubling the comment doubles the work, not quadruples it.
    assert!(
        new_big < new_small * 3,
        "incremental scan not linear: {new_small} -> {new_big}"
    );

    unfold_ref(&small);
    let ref_small = scan_steps_taken();
    unfold_ref(&big);
    let ref_big = scan_steps_taken();
    // The reference re-reads the growing buffer on each join, so doubling
    // the comment quadruples its work: the quadratic being removed.
    assert!(
        ref_big > ref_small * 3,
        "reference expected quadratic: {ref_small} -> {ref_big}"
    );
}

/// A single very large block comment must collapse quickly. The
/// pre-incremental full rescan did not finish this in minutes; the
/// incremental scan handles it in milliseconds. The ceiling is generous
/// so a slow machine does not flake while a return to quadratic still
/// trips it.
#[test]
fn unfold_80k_line_block_comment_is_fast() {
    let mut s = String::from("/*\n");
    for _ in 0..80_000 {
        s.push_str("comment\n");
    }
    s.push_str("*/\ncode;\n");
    let start = std::time::Instant::now();
    let out = unfold_line_continuations(&s);
    let elapsed = start.elapsed();
    assert!(elapsed.as_secs() < 20, "unfold too slow: {elapsed:?}");
    // Total line count is preserved by blank padding, and the code past
    // the comment survives.
    assert_eq!(out.matches('\n').count(), s.lines().count());
    assert!(out.contains("code;"));
    // The fused pass walks the same comment once as well.
    let start = std::time::Instant::now();
    let fused = unfold_and_strip(&s);
    let elapsed = start.elapsed();
    assert!(elapsed.as_secs() < 20, "fused pass too slow: {elapsed:?}");
    assert_eq!(fused, strip_c_comments(&out));
}

/// Deterministic pseudo-random source generator for the phase-2 /
/// phase-3 differential tests: emits the byte classes that drive the
/// scanners (quotes, escapes, slashes, stars, newlines, backslash
/// continuations, non-ASCII) at rates high enough to hit every state
/// transition.
fn fuzz_source(seed: u64, len: usize) -> String {
    const ALPHABET: [&str; 20] = [
        "a", " ", "\n", "/", "*", "\"", "'", "\\", "x", "\t", "/*", "*/", "//", "\\\n", ";", "#",
        "define", "(", ")", "\u{e9}",
    ];
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut s = String::with_capacity(len * 2);
    while s.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        s.push_str(ALPHABET[(state % ALPHABET.len() as u64) as usize]);
    }
    s
}

/// The span-copying `strip_c_comments` must agree byte for byte with
/// the byte-at-a-time reference over every embedded libc header and
/// over 6000 generated sources.
#[test]
fn strip_c_comments_matches_reference_over_corpus_and_fuzz() {
    for (name, _, body) in crate::c5::headers::embedded_headers() {
        assert_eq!(
            strip_c_comments(body),
            strip_c_comments_ref(body),
            "strip_c_comments diverged on embedded header `{name}`"
        );
    }
    for seed in 0..6000u64 {
        let src = fuzz_source(seed, 200);
        assert_eq!(
            strip_c_comments(&src),
            strip_c_comments_ref(&src),
            "strip_c_comments diverged on seed {seed}: {src:?}"
        );
    }
}

/// `unfold_line_continuations` short-circuits lines that neither
/// continue nor open a block comment; it must still agree with the
/// full-rescan reference over the same corpus and generated sources.
#[test]
fn unfold_matches_reference_over_corpus_and_fuzz() {
    for (name, _, body) in crate::c5::headers::embedded_headers() {
        assert_eq!(
            unfold_line_continuations(body),
            unfold_ref(body),
            "unfold diverged on embedded header `{name}`"
        );
    }
    for seed in 0..6000u64 {
        let src = fuzz_source(seed, 200);
        assert_eq!(
            unfold_line_continuations(&src),
            unfold_ref(&src),
            "unfold diverged on seed {seed}: {src:?}"
        );
    }
}

/// The fused phase-2 / phase-3 pass must agree byte for byte with the
/// two-pass composition over the header corpus, the fuzz generator, and
/// CR-bearing variants (the generator's alphabet has no `\r`, so CRLF
/// terminators and lone CRs are grafted onto every fuzzed source).
#[test]
fn unfold_and_strip_matches_composition_over_corpus_and_fuzz() {
    let reference = |s: &str| strip_c_comments(&unfold_line_continuations(s));
    for (name, _, body) in crate::c5::headers::embedded_headers() {
        assert_eq!(
            unfold_and_strip(body),
            reference(body),
            "fused pass diverged on embedded header `{name}`"
        );
    }
    for seed in 0..6000u64 {
        let src = fuzz_source(seed, 200);
        assert_eq!(
            unfold_and_strip(&src),
            reference(&src),
            "fused pass diverged on seed {seed}: {src:?}"
        );
        let crlf = src.replace('\n', "\r\n");
        assert_eq!(
            unfold_and_strip(&crlf),
            reference(&crlf),
            "fused pass diverged on CRLF seed {seed}: {crlf:?}"
        );
        let lone_cr = src.replace('*', "\r");
        assert_eq!(
            unfold_and_strip(&lone_cr),
            reference(&lone_cr),
            "fused pass diverged on lone-CR seed {seed}: {lone_cr:?}"
        );
    }
}

/// Edges the fusion has to get right, locked against literal expected
/// bytes rather than only the reference composition.
#[test]
fn unfold_and_strip_edge_cases() {
    let cases: &[(&str, &str)] = &[
        // A `\`-run followed by empty lines: phase 2 pops one trailing
        // backslash per joined line, reaching back through the run.
        ("x\\\\\n\ny\n", "xy\n\n\n"),
        ("\"ab\\\\\n\nz\n", "\"abz\n\n\n"),
        ("a;\\\\\\\\\n\n\n\nb\n", "a;b\n\n\n\n\n"),
        // A line of backslashes only merges into the deferred run.
        ("x\\\\\n\\\n\ny\n", "xy\n\n\n\n"),
        // Comment openers and closers split across a splice.
        ("a /\\\n* c *\\\n/ b\n", "a   b\n\n\n"),
        ("a /\\\n/ c\nb\n", "a  \n\nb\n"),
        ("/*x*\\\n/y\n", " y\n\n"),
        // A newline between `*` and `/` is no splice: the comment stays open.
        ("/* a *\n/ b */ c\nx\n", "  c\n\nx\n"),
        ("/* a *\r\n/ b */ c\r\nx\n", "  c\n\nx\n"),
        // A pending `/` whose splice pops the following backslash but
        // no comment forms.
        ("x/\\\nay\n", "x/ay\n\n"),
        ("x/\\\n\nz\n", "x/\n\nz\n"),
        ("x/\\\\\ny\n", "x/\\y\n\n"),
        // Escapes rebuilt across a splice inside a literal.
        ("\"a\\\n\\\"b\"c\n", "\"a\\\"b\"c\n\n"),
        // Unterminated literal ends at its line; the next line's
        // comment is stripped.
        (
            "char *s = \"abc\nint x; /* c */ int y;\n",
            "char *s = \"abc\nint x;   int y;\n",
        ),
        // EOF while joining.
        ("xyz\\", "xyz\n\n"),
        ("x/\\\\", "x/\\\n\n"),
        ("a /* x", "a \n\n "),
        ("a /* x\n", "a \n\n "),
        ("a // x\\", "a  \n\n"),
        ("int a; // t", "int a;  \n"),
        // CRLF: the CR joins the newline in the splice and the line
        // terminator, and survives when no LF follows.
        ("#define M \\\r\n 1\r\nM\r\n", "#define M  1\n\nM\n"),
        ("a\rb\n", "a\rb\n"),
        ("abc\r", "abc\r\n"),
        ("x\\\r", "x\\\r\n"),
        // Degenerate inputs.
        ("", ""),
        ("\n", "\n"),
        ("\\\n", "\n\n"),
        ("\\", "\n\n"),
    ];
    for (src, expect) in cases {
        assert_eq!(unfold_and_strip(src), *expect, "fused output for {src:?}");
        assert_eq!(
            strip_c_comments(&unfold_line_continuations(src)),
            *expect,
            "reference composition disagrees with the expectation for {src:?}"
        );
    }
}

/// Phase 3 must not re-encode source bytes. A non-ASCII byte outside a
/// string or char literal used to be widened from Latin-1 to UTF-8, so
/// the identifier reaching the lexer no longer matched its definition.
#[test]
fn strip_c_comments_preserves_non_ascii_outside_literals() {
    let src = "int \u{e9}v = 1; /* c */ char *s = \"\u{e9}k\";";
    let out = strip_c_comments(src);
    assert!(out.contains('\u{e9}'), "non-ASCII must survive: {out:?}");
    assert_eq!(
        out.matches('\u{e9}').count(),
        2,
        "both occurrences pass through unchanged: {out:?}"
    );
    assert_eq!(process(src).matches('\u{e9}').count(), 2);
}

/// C99 6.10: a directive name is one preprocessing token, so a
/// keyword run together with what follows names no directive. Before
/// the shared word-boundary check only `if`, `elif`, `else`, `endif`,
/// `error` and `warning` enforced it, so `#undefX` silently undefined
/// `X` and `#definex FOO 1` defined a macro named `x`.
#[test]
fn directive_keyword_requires_a_word_boundary() {
    let process = |src: &str| embed_pp().process_to_end(src).expect("preprocess");
    let out = process("#define X 1\n#undefX\nint a = X;\n");
    assert!(
        out.contains("int a = 1;"),
        "`#undefX` must not undefine `X`: {out}"
    );
    let out = process("#definex FOO 1\nint b = x;\n");
    assert!(
        out.contains("int b = x;"),
        "`#definex` must not define `x`: {out}"
    );
    // The boundary rule admits every operand form that is not an
    // identifier continuation.
    assert!(process("#define Y 2\n#if(Y)\nok\n#endif\n").contains("ok"));
    #[cfg(feature = "headers")]
    assert!(process("#include<stddef.h>\n").contains("size_t"));
    // And the real spellings still parse.
    let out = process("#define Z 3\n#undef Z\nint c = Z;\n");
    assert!(out.contains("int c = Z;"), "`#undef Z` must work: {out}");
}

/// One builtin table answers all three questions. The three predicates
/// used to be separate hardcoded lists and disagreed: `#pragma
/// intrinsic("__builtin_bswap64")` rejected a name badc lowers, and
/// `__has_builtin(__builtin_trap)` reported 1 for a name that was
/// unusable without <assert.h>. C23 6.10.1 makes `__has_builtin` 1 when
/// the builtin is supported, so the no-header groups below report 1 and
/// the library group, which badc supplies only through its header,
/// reports 0.
#[test]
fn builtin_table_answers_all_three_roles() {
    use super::builtins;
    let pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    // Registry entries usable with no header are seeded, answer 1 to
    // `__has_builtin`, and are accepted by `#pragma intrinsic`.
    for name in [
        "__builtin_clz",
        "__builtin_clzl",
        "__builtin_bswap16",
        "__builtin_bswap32",
        "__builtin_bswap64",
        "__builtin_unreachable",
        "__builtin_trap",
        "__builtin_alloca",
        "__builtin_frame_address",
        "__builtin_va_start",
    ] {
        assert!(pp.intrinsics.contains_key(name), "`{name}` must be seeded");
        assert!(
            builtins::has_builtin(name, Target::MacOSAarch64),
            "__has_builtin({name}) must be 1"
        );
        assert!(
            builtins::intrinsic_id(name, Target::MacOSAarch64).is_some(),
            "`#pragma intrinsic(\"{name}\")` must resolve"
        );
    }
    // Builtins the parser handles have no registry id, yet `#pragma
    // intrinsic` accepts them and `__has_builtin` reports 1.
    for name in [
        "__builtin_constant_p",
        "__builtin_choose_expr",
        "__builtin_types_compatible_p",
        "__builtin_object_size",
        "__builtin_add_overflow",
        "__builtin_expect",
        "__builtin_prefetch",
    ] {
        assert!(
            builtins::has_builtin(name, Target::MacOSAarch64),
            "__has_builtin({name}) must be 1"
        );
        assert!(
            builtins::is_builtin(name),
            "`{name}` must be a known builtin"
        );
        assert!(
            builtins::intrinsic_id(name, Target::MacOSAarch64).is_none(),
            "`{name}` has no registry id"
        );
    }
    // Builtins equivalent to a library function: no registry id, and
    // `__has_builtin` reports 1. The
    // library name they bind to is derived from the builtin spelling.
    for (name, fn_name) in [
        ("__builtin_strlen", "strlen"),
        ("__builtin_memcmp", "memcmp"),
        ("__builtin_strchr", "strchr"),
        ("__builtin_malloc", "malloc"),
        ("__builtin_printf", "printf"),
        ("__builtin_vsnprintf", "vsnprintf"),
        ("__builtin_puts", "puts"),
        ("__builtin_sqrt", "sqrt"),
        ("__builtin_copysign", "copysign"),
        ("__builtin_toupper", "toupper"),
        ("__builtin_wcslen", "wcslen"),
        ("__builtin__exit", "_exit"),
        ("__builtin___clear_cache", "__clear_cache"),
        ("__builtin___memcpy_chk", "__memcpy_chk"),
        ("__builtin___vsnprintf_chk", "__vsnprintf_chk"),
    ] {
        assert!(
            builtins::has_builtin(name, Target::MacOSAarch64),
            "__has_builtin({name}) must be 1"
        );
        assert_eq!(
            builtins::library_alias(name),
            Some(fn_name),
            "`{name}` must bind to `{fn_name}`"
        );
        assert!(
            builtins::intrinsic_id(name, Target::MacOSAarch64).is_none(),
            "`{name}` has no registry id"
        );
        assert!(
            !pp.intrinsics.contains_key(name),
            "`{name}` must not be seeded into the registry"
        );
    }
    assert_eq!(builtins::library_alias("__builtin_clz"), None);
    assert_eq!(builtins::library_alias("strlen"), None);
    // gcc's `__builtin_setjmp` / `__builtin_longjmp` take a five-word buffer,
    // and the <math.h> classifications are macros, not library functions.
    for name in [
        "__builtin_setjmp",
        "__builtin_longjmp",
        "__builtin_isnan",
        "__builtin_fpclassify",
    ] {
        assert_eq!(builtins::library_alias(name), None, "`{name}`");
    }
    // The classifications that fold from the operand and the absolute
    // values are no calls, so a freestanding unit can take them.
    for name in [
        "__builtin_isnan",
        "__builtin_isinf_sign",
        "__builtin_fpclassify",
        "__builtin_signbitl",
        "__builtin_isdigit",
        "__builtin_isascii",
        "__builtin_toascii",
        "__builtin_abs",
        "__builtin_llabs",
        "__builtin_imaxabs",
        "__builtin_fabsl",
    ] {
        assert_eq!(builtins::library_alias(name), None, "`{name}`");
        assert!(
            builtins::has_builtin(name, Target::MacOSAarch64),
            "__has_builtin({name}) must be 1"
        );
    }
    // The binary search needs the list sorted, and a builtin that the
    // other table supplies is not also an alias.
    assert!(
        builtins::LIBRARY_BUILTINS
            .windows(2)
            .all(|w| w[0].0 < w[1].0),
        "the library builtins must be sorted and unique"
    );
    for b in builtins::BUILTINS {
        assert_eq!(builtins::library_alias(b.name), None, "`{}`", b.name);
    }
    // Names `#pragma intrinsic` binds: not seeded and not reported by
    // `__has_builtin`, but the pragma registers them.
    for name in ["alloca", "sqrt", "fma", "__c5_aarch64_setjmp"] {
        assert!(
            !pp.intrinsics.contains_key(name),
            "`{name}` must need its header"
        );
        assert!(
            !builtins::has_builtin(name, Target::MacOSAarch64),
            "__has_builtin({name}) must be 0"
        );
        assert!(
            builtins::intrinsic_id(name, Target::MacOSAarch64).is_some(),
            "`#pragma intrinsic(\"{name}\")` must resolve"
        );
    }
    assert!(!builtins::is_builtin("__builtin_bitreverse32"));
    assert!(!builtins::has_builtin(
        "__builtin_bswap128",
        Target::MacOSAarch64
    ));
}

/// Each builtin's prototype agrees with the declaration in the bundled
/// header that declares its library function for the target: redeclared
/// after it, the function compiles, `size_t`, `wchar_t`, `wint_t` and
/// `va_list` taking the target's types.
#[cfg(feature = "headers")]
#[test]
fn builtin_prototypes_agree_with_the_bundled_headers() {
    use super::builtins::{FALLBACK_FUNCTIONS, LIBRARY_BUILTINS};
    use crate::{CompileOptions, Compiler};
    for target in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::MacOSAarch64,
    ] {
        let mut headers: alloc::collections::BTreeSet<&str> =
            ["stdarg.h", "stddef.h", "stdio.h", "time.h", "wchar.h"].into();
        let mut decls = String::new();
        for &(name, proto) in LIBRARY_BUILTINS.iter().chain(FALLBACK_FUNCTIONS) {
            let Some(header) = crate::c5::headers::header_declaring(name, target) else {
                continue;
            };
            headers.insert(header);
            let open = proto.find('(').expect("a parameter list");
            decls += &format!("{} {name}{};\n", &proto[..open], &proto[open..]);
        }
        let mut src = String::from("#define _GNU_SOURCE 1\n");
        for h in headers {
            src += &format!("#include <{h}>\n");
        }
        src += &decls;
        let opts = CompileOptions::default().with_no_entry_point(true);
        if let Err(e) = Compiler::with_options(src, target, opts).compile() {
            panic!("{target:?}: {e}");
        }
    }
}

/// With no header, a call to each `__builtin_` alias calls its library
/// function with the type the prototype spells: the type a declaration
/// spelling it over the predefined types gives.
#[test]
fn builtin_calls_take_the_prototype_they_spell() {
    use super::builtins::LIBRARY_BUILTINS;
    use crate::{CompileOptions, Compiler};
    const TYPES: &str = "typedef __SIZE_TYPE__ size_t;\n\
                         typedef __WCHAR_TYPE__ wchar_t;\n\
                         typedef __WINT_TYPE__ wint_t;\n\
                         typedef __builtin_va_list va_list;\n\
                         static va_list ap;\n\
                         typedef int pid_t;\n\
                         typedef void FILE;\n";
    for target in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::MacOSAarch64,
    ] {
        let mut src = String::from(TYPES);
        for &(name, proto) in LIBRARY_BUILTINS {
            let open = proto.find('(').expect("a parameter list");
            let params = &proto[open + 1..proto.len() - 1];
            let fixed = params.split(", ").filter(|p| !matches!(*p, "void" | "..."));
            let args: Vec<&str> = fixed
                .map(|p| if p == "va_list" { "ap" } else { "0" })
                .collect();
            let spelled = proto.replace("struct tm", "void");
            let (ret, list) = spelled.split_at(spelled.find('(').expect("a parameter list"));
            src += &format!(
                "void call_{name}(void) {{ if (0) __builtin_{name}({}); }}\n\
                 {ret} spelled_{name}{list};\n",
                args.join(", ")
            );
        }
        let opts = CompileOptions::default()
            .with_nostdinc(true)
            .with_no_entry_point(true);
        let program = Compiler::with_options(src, target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let symbol = |name: &str| {
            let s = program.symbols.iter().find(|s| s.name == name);
            let s = s.unwrap_or_else(|| panic!("{target:?}: no `{name}`"));
            let params = &s.fn_type.params;
            (s.type_, params.types.clone(), params.variadic)
        };
        for &(name, _) in LIBRARY_BUILTINS {
            if super::builtins::library_alias_intrinsic(&format!("__builtin_{name}")).is_some() {
                continue;
            }
            let (called, spelled) = (format!("{name}.builtin"), format!("spelled_{name}"));
            assert_eq!(symbol(&called), symbol(&spelled), "{target:?} {name}");
        }
    }
}

/// `__has_builtin` answers 1 for every builtin badc accepts, however it is
/// supplied: each row of the table, each library alias, on the x86 targets
/// each vector builtin, and on the AArch64 targets each AArch64 builtin,
/// which the other targets refuse. No `__builtin_` name is a predefined
/// macro.
#[test]
fn has_builtin_reports_every_accepted_builtin() {
    use super::builtins;
    assert!(
        PREDEFINED_FN_MACROS
            .iter()
            .all(|m| !m.0.starts_with("__builtin_")),
        "a builtin defined as a macro is unknown in preprocessed input"
    );
    let mut names: Vec<String> = builtins::BUILTINS
        .iter()
        .filter(|b| {
            !matches!(
                b.supply,
                builtins::Supply::Library(_)
                    | builtins::Supply::Aarch64(_)
                    | builtins::Supply::Wasm(_)
                    | builtins::Supply::VaList(..)
            )
        })
        .map(|b| b.name.to_string())
        .collect();
    let a64: Vec<&str> = (builtins::BUILTINS.iter())
        .filter(|b| matches!(b.supply, builtins::Supply::Aarch64(_)))
        .map(|b| b.name)
        .collect();
    assert!(a64.contains(&"__builtin_sponentry"));
    let wasm: Vec<&str> = (builtins::BUILTINS.iter())
        .filter(|b| matches!(b.supply, builtins::Supply::Wasm(_)))
        .map(|b| b.name)
        .collect();
    names.extend(
        builtins::LIBRARY_BUILTINS
            .iter()
            .map(|(f, _)| format!("__builtin_{f}")),
    );
    let mut x86: Vec<&str> = (builtins::BUILTINS.iter())
        .filter(|b| matches!(b.supply, builtins::Supply::VaList(..)))
        .map(|b| b.name)
        .collect();
    assert!(x86.contains(&"__builtin_ms_va_start"));
    x86.extend(crate::badc_codegen::x86_simd::OPS.iter().map(|o| o.name));
    let mut src = String::new();
    for n in (names.iter().map(String::as_str))
        .chain(x86.iter().copied())
        .chain(a64.iter().copied())
        .chain(wasm.iter().copied())
    {
        src.push_str(&format!(
            "#if __has_builtin({n})\nY {n}\n#else\nN {n}\n#endif\n"
        ));
    }
    for target in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::MacOSAarch64,
    ] {
        let out = Preprocessor::new(target.id_str(), target, "0.1.0")
            .process(&src)
            .expect("preprocess");
        for n in &names {
            assert!(
                out.contains(&format!("Y {n}\n")),
                "{target:?}: __has_builtin({n})"
            );
        }
        let want = if target.is_x86_64() { 'Y' } else { 'N' };
        for n in &x86 {
            assert!(
                out.contains(&format!("{want} {n}\n")),
                "{target:?}: __has_builtin({n})"
            );
        }
        let want = if target.is_aarch64() { 'Y' } else { 'N' };
        for n in &a64 {
            assert!(
                out.contains(&format!("{want} {n}\n")),
                "{target:?}: __has_builtin({n})"
            );
        }
        for n in &wasm {
            assert!(
                out.contains(&format!("N {n}\n")),
                "{target:?}: __has_builtin({n})"
            );
        }
    }
    for target in [Target::Wasm32, Target::Wasm32Wasi] {
        let out = Preprocessor::new(target.id_str(), target, "0.1.0")
            .process(&src)
            .expect("preprocess");
        for n in &wasm {
            assert!(
                out.contains(&format!("Y {n}\n")),
                "{target:?}: __has_builtin({n})"
            );
        }
    }
}

/// Every GNU C atomic builtin the table reports is one the parser lowers.
#[test]
fn every_gcc_atomic_builtin_in_the_table_compiles() {
    use super::builtins;
    let call = |n: &str| -> String {
        let rmw = [
            "add", "sub", "and", "or", "xor", "nand", "min", "max", "umin", "umax",
        ];
        let fetch_first = n
            .strip_prefix("__atomic_fetch_")
            .or(n.strip_prefix("__sync_fetch_and_"));
        let op_first = n
            .strip_prefix("__atomic_")
            .and_then(|r| r.strip_suffix("_fetch"))
            .or(n
                .strip_prefix("__sync_")
                .and_then(|r| r.strip_suffix("_and_fetch")));
        match n {
            _ if fetch_first.or(op_first).is_some_and(|o| rmw.contains(&o)) => {
                if n.starts_with("__sync_") {
                    format!("r = {n}(p, v);")
                } else {
                    format!("r = {n}(p, v, 5);")
                }
            }
            "__atomic_load_n" => format!("r = {n}(p, 5);"),
            "__atomic_load" => format!("{n}(p, &r, 5);"),
            "__atomic_store_n" => format!("{n}(p, v, 5);"),
            "__atomic_store" => format!("{n}(p, &v, 5);"),
            "__atomic_exchange_n" => format!("r = {n}(p, v, 5);"),
            "__atomic_compare_exchange_n" => format!("r = {n}(p, &e, v, 0, 5, 5);"),
            "__atomic_exchange" => format!("{n}(p, &v, &r, 5);"),
            "__atomic_compare_exchange" => format!("r = {n}(p, &e, &v, 0, 5, 5);"),
            "__atomic_test_and_set" | "__atomic_clear" => format!("{n}(b, 5);"),
            "__atomic_thread_fence" | "__atomic_signal_fence" => format!("{n}(5);"),
            "__atomic_is_lock_free" | "__atomic_always_lock_free" => format!("r = {n}(4, 0);"),
            "__sync_val_compare_and_swap" | "__sync_bool_compare_and_swap" => {
                format!("r = {n}(p, e, v);")
            }
            "__sync_lock_test_and_set" => format!("r = {n}(p, v);"),
            "__sync_lock_release" => format!("{n}(p);"),
            "__sync_synchronize" => format!("{n}();"),
            _ => panic!("`{n}`: give the test a call of it"),
        }
    };
    let atomics: Vec<&str> = builtins::BUILTINS
        .iter()
        .map(|b| b.name)
        .filter(|n| n.starts_with("__atomic_") || n.starts_with("__sync_"))
        .collect();
    assert!(atomics.len() >= 30, "{atomics:?}");
    for n in atomics {
        let src = format!(
            "int f(int *p, unsigned char *b, int v, int e) {{ int r = 0; {} return r; }}\n",
            call(n)
        );
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let opts = crate::CompileOptions::default().with_no_entry_point(true);
            if let Err(e) = crate::Compiler::with_options(src.clone(), target, opts).compile() {
                panic!("{target:?}: `{n}` does not compile: {e}");
            }
        }
    }
}

/// The `l`-suffixed bit builtins follow the target's `long` width, and
/// the seeded id matches what `#pragma intrinsic` would record.
#[test]
fn long_width_builtins_track_the_target() {
    use super::builtins;
    use crate::badc_codegen::op::Intrinsic;
    for (target, spec, want) in [
        (Target::MacOSAarch64, "macos-aarch64", Intrinsic::Clzll),
        (Target::WindowsX64, "windows-x64", Intrinsic::Clz),
    ] {
        let pp = Preprocessor::new(spec, target, "0.1.0");
        assert_eq!(pp.intrinsics.get("__builtin_clzl"), Some(&(want as i64)));
        assert_eq!(
            builtins::intrinsic_id("__builtin_clzl", target),
            Some(want as i64)
        );
    }
}

/// `#pragma intrinsic` accepts every name in the builtin table. The
/// quoted form used to reject names badc lowers unconditionally.
#[test]
fn pragma_intrinsic_accepts_every_table_name() {
    for name in [
        "__builtin_bswap64",
        "__builtin_unreachable",
        "__builtin_clz",
        "__builtin_expect",
        "__builtin_object_size",
    ] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.process(&format!("#pragma intrinsic(\"{name}\")\nint x;\n"))
            .unwrap_or_else(|e| panic!("`#pragma intrinsic(\"{name}\")` rejected: {e}"));
    }
    // A name badc does not provide is still a hard error, so a typo is
    // not a silent no-op.
    let err = process_err("#pragma intrinsic(\"__builtin_nope\")\n");
    assert!(err.contains("not a builtin"), "unexpected message: {err}");
}

/// `#ifdef X` and `defined(X)` answer the same question for every name,
/// including the feature-test operators and function-like macros.
#[test]
fn ifdef_and_defined_agree_on_every_name() {
    for name in [
        "__has_include",
        "__has_include_next",
        "__has_builtin",
        "__has_attribute",
        "__builtin_expect",
        "OBJ",
        "FN",
        "NOPE",
    ] {
        let src = format!(
            "#define OBJ 1\n#define FN(a) a\n\
             #ifdef {name}\nifdef_yes\n#endif\n\
             #if defined({name})\ndefined_yes\n#endif\n"
        );
        let out = process(&src);
        assert_eq!(
            out.contains("ifdef_yes"),
            out.contains("defined_yes"),
            "`#ifdef {name}` and `defined({name})` disagree: {out}"
        );
    }
}

/// The `__has_*` and `defined` operand scanners are one scanner, so
/// every spelling of the operand parses the same way.
#[test]
fn operator_operands_accept_the_same_spellings() {
    for form in [
        "__has_attribute(packed)",
        "__has_attribute ( packed )",
        "__has_attribute\t(packed)",
    ] {
        let out = process(&format!("#if {form}\nyes\n#endif\n"));
        assert!(out.contains("yes"), "`{form}` must resolve to 1: {out}");
    }
    // A word-boundary violation is not the operator: the glued name is
    // an ordinary undefined identifier, so the operand is left unparsed.
    let err = process_err("#if x__has_attribute_y(packed)\nyes\n#endif\n");
    assert!(err.contains("(packed)"), "glued name must not match: {err}");
    // Reached through a macro alias, the operator still resolves --
    // that path runs the same scanner after substitution.
    let out = process("#define ALIAS __has_attribute\n#if ALIAS(packed)\nyes\n#endif\n");
    assert!(out.contains("yes"), "alias must resolve: {out}");
}

/// C99 6.10.1p4: `#if` operands are integer constants. The token extent
/// comes from `pp_number_len`, so a pp-number that is not one is
/// diagnosed whole instead of splitting into a number and an identifier.
#[test]
fn if_rejects_non_integer_pp_numbers() {
    for src in [
        "#if 1.5\n#endif\n",
        "#if 1e5\n#endif\n",
        "#if 0x1p+3\n#endif\n",
    ] {
        let err = process_err(src);
        assert!(
            err.contains("not an integer constant") || err.contains("malformed integer"),
            "unexpected diagnostic for {src:?}: {err}"
        );
    }
    // `0x1e+5` is one pp-number, not `0x1e` `+` `5`, so it is rejected
    // rather than folded to 35.
    let err = process_err("#if 0x1e+5 == 35\nyes\n#endif\n");
    assert!(err.contains("0x1e+5"), "unexpected diagnostic: {err}");
    // Through a macro the operand is already three tokens, so the sum
    // folds, as it does in both references.
    assert!(process("#define M 0x1e\n#if M+5 == 35\nyes\n#endif\n").contains("yes"));
    // The integer forms still parse, including the suffixes and the
    // widest-unsigned case.
    assert!(process("#if 0x10ULL == 16\nyes\n#endif\n").contains("yes"));
    assert!(process("#if 18446744073709551615U > 0\nyes\n#endif\n").contains("yes"));
    assert!(process("#if 1 << 4 == 16\nyes\n#endif\n").contains("yes"));
}

/// The serializer's adjacency test must cover every two-byte punctuator
/// `punct_len` lexes; a punctuator added to the table without one used
/// to paste silently across an expansion seam.
#[test]
fn merge_test_covers_every_punctuator_pair() {
    use super::expand::pp_tokens_would_merge;
    for a in 0u8..=255 {
        for b in 0u8..=255 {
            if super::expand::punct_len(&[a, b], 0) == 2 {
                assert!(
                    pp_tokens_would_merge(
                        super::expand::TokKind::Punct,
                        &[a],
                        &[b],
                        crate::c5::ident::Dollar::Ident
                    ),
                    "punctuator {:?} is not separated by the serializer",
                    core::str::from_utf8(&[a, b]).unwrap_or("<non-utf8>")
                );
            }
        }
    }
}

/// A pp-number must not absorb what follows it across an expansion seam:
/// `0x10` then `...` re-lexes as one pp-number (C99 6.4.8) unless the
/// serializer separates them.
/// An identifier ending in the same bytes needs no separation.
#[test]
fn serializer_separates_only_real_pastes() {
    let out = process("#define LO 0x10\n#define HI 0x20\nint x[] = { LO...HI };\n");
    assert!(
        out.contains("0x10 ..."),
        "a pp-number must not absorb `...`: {out}"
    );
    let out = process("#define P p\n#define E e\nint y = P->a + E->b + P++ + E++;\n");
    assert!(
        out.contains("p->a + e->b + p++ + e++"),
        "identifiers need no separation before `-`/`+`: {out}"
    );
    // The paste-preventing spaces the byte-level rules do call for.
    let out = process("#define PLUS +\nint z = PLUS+1;\n");
    assert!(out.contains("+ +1"), "`+` `+` must not paste: {out}");
}

/// An encoding prefix and a following literal are two tokens unless `##`
/// joins them (C99 6.10.3.2, 6.10.3.3), so the serializer separates them
/// however the adjacency arises: a literal prefix written before `#param`
/// in the replacement list, or a parameter substituting to the prefix
/// before a literal.
#[test]
fn serializer_separates_an_encoding_prefix_from_a_literal() {
    for (prefix, sep) in [("L", " "), ("u", " "), ("U", " "), ("u8", " ")] {
        let out = process(&format!("#define S(x) {prefix}#x\nchar *s = S(hi);\n"));
        assert!(
            out.contains(&format!("{prefix}{sep}\"hi\"")),
            "`{prefix}#x` must stay two tokens: {out}"
        );
        let out = process(&format!("#define A(x) x\"s\"\nchar *s = A({prefix});\n"));
        assert!(
            out.contains(&format!("{prefix}{sep}\"s\"")),
            "`{prefix}` before a string literal must stay two tokens: {out}"
        );
    }
    // 6.4.4.4p2 has no `u8` character constant, so `u8` and `'c'` are
    // already two tokens and need no separator.
    for (prefix, sep) in [("L", " "), ("u", " "), ("U", " "), ("u8", "")] {
        let out = process(&format!("#define C(x) x'c'\nchar c = C({prefix});\n"));
        assert!(
            out.contains(&format!("{prefix}{sep}'c'")),
            "`{prefix}` before a character constant: {out}"
        );
    }
    // An identifier that is not an encoding prefix cannot absorb a quote,
    // so no separator is inserted there.
    let out = process("#define S(x) foo#x\nchar *s = S(hi);\n");
    assert!(out.contains("foo\"hi\""), "no gratuitous separator: {out}");
    // `##` is the operator that does join them (6.10.3.3p3).
    let out = process("#define P(a, b) a##b\nchar *s = P(u8, \"hi\");\n");
    assert!(out.contains("u8\"hi\""), "`##` must still paste: {out}");
}

/// `__has_include` resolves through the same code path as `#include`,
/// so the operator cannot answer differently from what the directive
/// would find. The quoted form probes the including file's directory
/// (C99 6.10.2p2); the angle form does not.
#[test]
#[cfg(feature = "std")]
fn has_include_matches_what_include_resolves() {
    let base = std::env::temp_dir().join(format!("badc-hasincl-{}", std::process::id()));
    let sub = base.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("beside.h"), "int beside;\n").unwrap();
    std::fs::write(
        sub.join("probe.h"),
        "#if __has_include(\"beside.h\")\n#include \"beside.h\"\n#endif\n\
         #if __has_include(<beside.h>)\nangle_found\n#endif\n",
    )
    .unwrap();
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    let out = pp.process("#include <sub/probe.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(
        out.contains("int beside;"),
        "quoted `__has_include` must agree with `#include \"...\"`: {out}"
    );
    assert!(
        !out.contains("angle_found"),
        "the angle form must not search the including file's directory: {out}"
    );
}

#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
#[cfg(feature = "std")]
fn msvcs_neon_header_name_binds_the_embedded_neon_header() {
    // MSVC's <intrin.h> includes <arm64_neon.h> on arm64, as badc's includes
    // <arm_neon.h>: the name binds badc's NEON header over a copy in a system
    // directory, so the two do not define the vector types twice.
    let dir = std::env::temp_dir().join(format!("badc-arm64-neon-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("arm64_neon.h"), "typedef int float32x2_t;\n").unwrap();
    let mut pp = Preprocessor::new("windows-arm64", Target::WindowsAarch64, "0.1.0");
    pp.add_isystem_path(dir.to_str().unwrap());
    let out =
        (pp.process("#include <intrin.h>\n#include <arm64_neon.h>\n")).expect("both names resolve");
    assert!(!out.contains("typedef int float32x2_t"), "{out}");
    assert!(
        out.contains("vld1q_u8"),
        "the embedded NEON header expected"
    );
    // MSVC's unions are storage beside the vector types.
    let src = "#include <arm64_neon.h>\n\
               union u { __n128 n128; unsigned int ul[4]; };\n\
               int f(void) { union u x = { .n128 = { .n128_u64 = { 1, 2 } } };\n\
               __n64 d = { .n64_u8 = { 3 } };\n\
               return (int)x.n128.n128_u64[1] + d.n64_u8[0] + (int)sizeof(__n128) + _Alignof(__n128); }\n";
    let opts = crate::CompileOptions::default().with_no_entry_point(true);
    (crate::Compiler::with_options(src.to_string(), Target::WindowsAarch64, opts).compile())
        .expect("the unions compile");
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn a_foreign_intrinsic_header_on_a_search_path_binds_the_embedded_copy() {
    // An intrinsic header (arm_neon.h) resolves to the embedded copy where a
    // `-I` directory holds a same-named file (a foreign toolchain's private
    // include directory folded onto the search path), with or without
    // `-nostdinc`. Any other name (stdarg.h) keeps `-I`-shadows-embedded.
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("badc-owned-hdr-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::File::create(dir.join("arm_neon.h"))
        .unwrap()
        .write_all(b"int foreign_neon_marker;\n")
        .unwrap();
    std::fs::File::create(dir.join("stdarg.h"))
        .unwrap()
        .write_all(b"int shadow_stdarg_marker;\n")
        .unwrap();
    for nostdinc in [false, true] {
        let mut pp = Preprocessor::new("linux-aarch64", Target::LinuxAarch64, "0.1.0");
        pp.set_nostdinc(nostdinc);
        pp.add_search_path(dir.to_str().unwrap());
        let out = pp
            .process("#include <arm_neon.h>\n#include <stdarg.h>\n")
            .expect("owned + shadowed includes resolve");
        assert!(
            !out.contains("foreign_neon_marker"),
            "arm_neon.h must resolve to the embedded copy: {out}"
        );
        assert!(
            out.contains("vld1q_u8"),
            "embedded arm_neon.h body expected: {}",
            &out[..out.len().min(400)]
        );
        assert!(
            out.contains("shadow_stdarg_marker"),
            "a -I shadow of stdarg.h must win, as in gcc/clang"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn a_projects_intrin_h_in_a_user_directory_is_used() {
    // A project ships an `<intrin.h>` of its own over badc's builtins (the
    // MSVC intrinsics badc's leaves out); in a `-I` directory it stands,
    // where another intrinsic header there binds badc's.
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("badc-user-intrin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["intrin.h", "emmintrin.h"] {
        std::fs::File::create(dir.join(name))
            .unwrap()
            .write_all(b"int project_header_marker;\n")
            .unwrap();
    }
    for (name, project) in [("intrin.h", true), ("emmintrin.h", false)] {
        let mut pp = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
        pp.add_search_path(dir.to_str().unwrap());
        let out = pp
            .process(&format!("#include <{name}>\n"))
            .expect("the header resolves");
        assert_eq!(
            out.contains("project_header_marker"),
            project,
            "{name}: {out}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(feature = "headers")]
#[test]
#[cfg(feature = "std")]
fn msvc_intrin_h_on_a_system_path_binds_the_embedded_copy() {
    // MSVC's include directory carries an `<intrin.h>` written against cl's
    // builtins; on a Windows target the name binds badc's. Off Windows,
    // where badc serves none, the file stands.
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("badc-msvc-intrin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::File::create(dir.join("intrin.h"))
        .unwrap()
        .write_all(b"int foreign_intrin_marker;\n")
        .unwrap();
    for (target, foreign) in [
        (Target::WindowsX64, false),
        (Target::WindowsAarch64, false),
        (Target::LinuxX64, true),
    ] {
        let mut pp = Preprocessor::new(target.id_str(), target, "0.1.0");
        pp.add_isystem_path(dir.to_str().unwrap());
        let out = pp
            .process("#include <intrin.h>\n")
            .expect("intrin.h resolves");
        assert_eq!(
            out.contains("foreign_intrin_marker"),
            foreign,
            "{target:?}: {out}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Scratch directory holding the given (name, body) headers, on the
/// search path of a fresh preprocessor. The caller removes it.
fn pp_with_headers(tag: &str, files: &[(&str, &str)]) -> (Preprocessor, std::path::PathBuf) {
    let base = std::env::temp_dir().join(format!(
        "badc-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&base).unwrap();
    for (name, body) in files {
        std::fs::write(base.join(name), body).unwrap();
    }
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    (pp, base)
}

/// With the Microsoft extensions of a Windows target,
/// a `\` in a header name separates directories, in the quoted and the
/// angled form and in a nested include, and the names the files go by in
/// line markers and `__FILE__` use `/`. Another target keeps `\` as an
/// ordinary character, so on a POSIX host the name finds no file.
#[test]
#[cfg(feature = "std")]
fn a_backslash_in_a_header_name_separates_directories_for_a_windows_target() {
    let (_, base) = pp_with_headers("backslash-include", &[]);
    for dir in ["sub/deep", "inc/sys"] {
        std::fs::create_dir_all(base.join(dir)).unwrap();
    }
    for (name, body) in [
        (
            "sub/h.h",
            "#pragma once\n#include \"deep\\d.h\"\nconst char *h_file = __FILE__;\n",
        ),
        ("sub/deep/d.h", "const char *d_file = __FILE__;\n"),
        ("inc/sys/s.h", "#pragma once\nint s_def;\n"),
    ] {
        std::fs::write(base.join(name), body).unwrap();
    }
    let src = "#include \"sub\\h.h\"\n#include \"sub/h.h\"\n#include \"sub\\\\h.h\"\n\
               #include <sys\\s.h>\n#include <sys/s.h>\n";
    let run = |spec: &str, target: Target| {
        let mut pp = Preprocessor::new(spec, target, "0.1.0");
        pp.set_source_label(base.join("m.c").to_str().unwrap());
        pp.add_search_path(base.join("inc").to_str().unwrap());
        pp.process(src)
    };
    let out = run("windows-x64", Target::WindowsX64).expect("preprocessor failed");
    let linux = run("linux-x64", Target::LinuxX64);
    std::fs::remove_dir_all(&base).ok();
    for (text, want) in [
        ("/sub/h.h\";", 1),
        ("/sub/deep/d.h\";", 1),
        ("int s_def;", 1),
    ] {
        assert_eq!(out.matches(text).count(), want, "{text}: {out}");
    }
    let marker = |tail: &str| {
        out.lines()
            .any(|l| l.starts_with("# ") && l.ends_with(tail))
    };
    // The search directories end as the host spells them; the header names
    // after them use `/`.
    assert!(marker("/sub/h.h\"") && marker("inc/sys/s.h\""), "{out}");
    if cfg!(unix) {
        let err = linux.expect_err("a backslash is no separator off Windows");
        assert!(format!("{err}").contains("not found"), "{err}");
    }
}

/// `_Pragma("once")` from an expansion, with a declaration after it on its
/// line, marks the header as the directive does.
#[test]
#[cfg(feature = "std")]
fn a_pragma_once_operator_from_an_expansion_marks_its_header() {
    let (mut pp, base) = pp_with_headers(
        "once-expansion",
        &[(
            "o.h",
            "#define ONCE _Pragma(\"once\")\nONCE int once_by_macro;\n",
        )],
    );
    let out = pp.process("#include <o.h>\n#include <o.h>\n");
    std::fs::remove_dir_all(&base).ok();
    let out = out.expect("preprocessor failed");
    assert_eq!(out.matches("int once_by_macro;").count(), 1, "{out}");
}

/// `#pragma once` and the include-guard drop identify a file by device
/// and file number, so another spelling of the same file
/// (`./`, `//`, an absolute path, a symbolic or a hard link, another case
/// where the file system folds it) is the same file, and a file of the
/// same name in another directory is another.
#[test]
#[cfg(feature = "std")]
fn import_reads_a_file_once_and_not_after_the_unit_read_it() {
    // gcc and clang: an imported file is read once, whatever guards it,
    // and never where the unit read it before, the primary source among
    // them; a later `#include` of it is dropped as under `#pragma once`.
    // Under --gnu outside a system header the directive warns, as gcc's
    // -Wdeprecated does.
    let (mut pp, base) = pp_with_headers(
        "import-once",
        &[
            ("a.h", "int a_def;\n"),
            ("b.h", "int b_def;\n"),
            ("self.c", "int self_def;\n#import \"self.c\"\n"),
        ],
    );
    pp.set_source_label(base.join("self.c").to_str().unwrap());
    let src = "int self_def;\n#import \"self.c\"\n\
               #import \"a.h\"\n#import <a.h>\n#include \"a.h\"\n\
               #include \"b.h\"\n#define B <b.h>\n#import B\n";
    let out = pp.process(src).expect("preprocessor failed");
    for decl in ["int self_def;", "int a_def;", "int b_def;"] {
        assert_eq!(out.matches(decl).count(), 1, "{decl}: {out}");
    }
    assert_eq!(codes(&pp), vec![]);
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(base.to_str().unwrap());
    pp.enable_gnu(false, true);
    pp.process("#import \"a.h\"\n")
        .expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![super::IMPORT_DIRECTIVE]);
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    std::fs::write(base.join("sys.h"), "#import \"a.h\"\n").unwrap();
    pp.add_isystem_path(base.to_str().unwrap());
    pp.enable_gnu(false, true);
    let out = pp
        .process("#include <sys.h>\n")
        .expect("preprocessor failed");
    std::fs::remove_dir_all(&base).ok();
    assert_eq!((out.matches("int a_def;").count(), codes(&pp)), (1, vec![]));
}

#[test]
#[cfg(feature = "std")]
fn pragma_once_and_the_guard_drop_identify_a_file_by_its_identity() {
    let (mut pp, base) = pp_with_headers(
        "once-identity",
        &[
            ("b.h", "#pragma once\nint once_def;\n"),
            ("p.h", "_Pragma(\"once\")\nint operator_def;\n"),
            ("g.h", "#ifndef G_H\n#define G_H\nint guard_def;\n#endif\n"),
        ],
    );
    std::fs::create_dir_all(base.join("sub")).unwrap();
    std::fs::write(base.join("sub/b.h"), "#pragma once\nint other_def;\n").unwrap();
    let dir = base.to_str().unwrap();
    let mut spellings = vec![
        "<b.h>".to_string(),
        "<./b.h>".to_string(),
        "<././b.h>".to_string(),
        "<sub/../b.h>".to_string(),
        format!("\"{dir}/b.h\""),
        format!("\"{dir}//./b.h\""),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(base.join("b.h"), base.join("link.h")).unwrap();
        spellings.push("<link.h>".to_string());
    }
    std::fs::hard_link(base.join("b.h"), base.join("hard.h")).unwrap();
    spellings.push("<hard.h>".to_string());
    if base.join("B.H").exists() {
        spellings.push("<B.H>".to_string());
    }
    let mut src: String = spellings
        .iter()
        .map(|s| format!("#include {s}\n"))
        .collect();
    src.push_str("#include <p.h>\n#include <./p.h>\n#include <g.h>\n#include <./g.h>\n");
    src.push_str("#include <sub/b.h>\n");
    pp.set_track_includes(true);
    let out = pp.process(&src).expect("preprocessor failed");
    std::fs::remove_dir_all(&base).ok();
    for (decl, want) in [
        ("int once_def;", 1),
        ("int operator_def;", 1),
        ("int guard_def;", 1),
        ("int other_def;", 1),
    ] {
        assert_eq!(out.matches(decl).count(), want, "{decl}: {out}");
    }
    let cached = |name: &str| {
        pp.include_records
            .iter()
            .filter(|r| r.spelling == name && r.status == IncludeStatus::Cached)
            .count()
    };
    assert_eq!((cached("./g.h"), cached("./p.h")), (1, 1));
}

/// A header wholly wrapped in `#ifndef G` / `#endif` contributes nothing
/// on re-inclusion while `G` is defined, so the repeat `#include` is
/// dropped without reading the file.
#[test]
#[cfg(feature = "std")]
fn guarded_header_is_included_once() {
    let (mut pp, base) = pp_with_headers(
        "mi-once",
        &[("g.h", "#ifndef G_H\n#define G_H\nint g;\n#endif\n")],
    );
    let out = pp
        .process("#include <g.h>\n#include <g.h>\nint main() {}\n")
        .unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert_eq!(out.matches("int g;").count(), 1, "{out}");
    assert!(out.contains("int main()"), "{out}");
}

/// `#undef` of the controlling macro puts the body back in play: the
/// drop tracks whether the macro is defined, not whether the file has
/// been seen.
#[test]
#[cfg(feature = "std")]
fn undefining_the_guard_reinstates_the_header() {
    let (mut pp, base) = pp_with_headers(
        "mi-undef",
        &[("g.h", "#ifndef G_H\n#define G_H\nint g;\n#endif\n")],
    );
    let out = pp
        .process("#include <g.h>\n#undef G_H\n#include <g.h>\nint main() {}\n")
        .unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert_eq!(out.matches("int g;").count(), 2, "{out}");
}

/// Anything outside the guard would be lost by dropping the file, so
/// only a wholly wrapped header qualifies.
#[test]
#[cfg(feature = "std")]
fn partially_guarded_headers_are_reprocessed() {
    for (tag, body, marker, want) in [
        (
            "pre",
            "int lead;\n#ifndef G\n#define G\nint g;\n#endif\n",
            "int lead;",
            2,
        ),
        (
            "post",
            "#ifndef G\n#define G\nint g;\n#endif\nint tail;\n",
            "int tail;",
            2,
        ),
        // Two sibling conditionals: neither wraps the file, and the
        // second never defines `H`, so its body emits on every pass.
        (
            "two",
            "#ifndef G\n#define G\n#endif\n#ifndef H\nint h;\n#endif\n",
            "int h;",
            2,
        ),
    ] {
        let (mut pp, base) = pp_with_headers(&format!("mi-{tag}"), &[("g.h", body)]);
        let out = pp.process("#include <g.h>\n#include <g.h>\n").unwrap();
        std::fs::remove_dir_all(&base).ok();
        assert_eq!(out.matches(marker).count(), want, "{tag}: {out}");
    }
}

/// The guard's own `#else` / `#elif` arm is what runs once the macro is
/// defined, so such a file is not silent on re-inclusion.
#[test]
#[cfg(feature = "std")]
fn guard_with_an_else_arm_is_reprocessed() {
    for (tag, body) in [
        (
            "else",
            "#ifndef G\n#define G\nint g;\n#else\nint other;\n#endif\n",
        ),
        (
            "elif",
            "#ifndef G\n#define G\nint g;\n#elif 1\nint other;\n#endif\n",
        ),
        (
            "elifdef",
            "#ifndef G\n#define G\nint g;\n#elifdef G\nint other;\n#endif\n",
        ),
        (
            "elifndef",
            "#ifndef G\n#define G\nint g;\n#elifndef Z\nint other;\n#endif\n",
        ),
    ] {
        let (mut pp, base) = pp_with_headers(&format!("mi-{tag}"), &[("g.h", body)]);
        let out = pp.process("#include <g.h>\n#include <g.h>\n").unwrap();
        std::fs::remove_dir_all(&base).ok();
        assert_eq!(out.matches("int g;").count(), 1, "{tag}: {out}");
        assert_eq!(out.matches("int other;").count(), 1, "{tag}: {out}");
    }
    // A nested `#else` inside the guarded body is not the guard's own
    // arm and leaves the file skippable.
    let (mut pp, base) = pp_with_headers(
        "mi-nested-else",
        &[(
            "g.h",
            "#ifndef G\n#define G\n#if 0\nint a;\n#else\nint b;\n#endif\n#endif\n",
        )],
    );
    let out = pp.process("#include <g.h>\n#include <g.h>\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert_eq!(out.matches("int b;").count(), 1, "{out}");
}

/// A `#define` after the guard's `#endif` is a side effect the second
/// inclusion still performs.
#[test]
#[cfg(feature = "std")]
fn trailing_directive_disqualifies_the_guard() {
    let (mut pp, base) = pp_with_headers(
        "mi-trail",
        &[(
            "g.h",
            "#ifndef G\n#define G\n#endif\n#define N N_BODY\n#undef N\n",
        )],
    );
    let out = pp.process("#include <g.h>\n#include <g.h>\nN\n").unwrap();
    std::fs::remove_dir_all(&base).ok();
    assert!(out.contains("N"), "{out}");
}

/// `#if !defined(G)` is the other spelling of the same test.
#[test]
#[cfg(feature = "std")]
fn if_not_defined_guard_form_is_recognized() {
    for open in [
        "#if !defined(G_H)",
        "#if !defined G_H",
        "#if ! defined ( G_H )",
        // A trailing comment becomes trailing white space in phase 3.
        "#if !defined(G_H) /* guard */",
    ] {
        let (mut pp, base) = pp_with_headers(
            "mi-ifnd",
            &[("g.h", &format!("{open}\n#define G_H\nint g;\n#endif\n"))],
        );
        let out = pp.process("#include <g.h>\n#include <g.h>\n").unwrap();
        std::fs::remove_dir_all(&base).ok();
        assert_eq!(out.matches("int g;").count(), 1, "{open}: {out}");
    }
    // Operands that are not the plain absence test must not be taken for
    // a guard: the file is processed on every inclusion.
    for open in ["#if !defined(A) && !defined(G_H)", "#if !G_H", "#ifdef G_H"] {
        let (mut pp, base) = pp_with_headers(
            "mi-ifnd-no",
            &[(
                "g.h",
                &format!("{open}\n#define G_H 1\n#else\nint other;\n#endif\n"),
            )],
        );
        let out = pp.process("#include <g.h>\n#include <g.h>\n").unwrap();
        std::fs::remove_dir_all(&base).ok();
        assert!(out.contains("int other;"), "{open}: {out}");
    }
}

/// The cost of a unit that includes one guarded header n times must not
/// scale with the header's size: the repeats are dropped rather than
/// read and scanned. Counted off the include trace, which marks a
/// dropped inclusion `(cached)`, so the claim holds exactly rather than
/// to within timer noise: whatever n is, the body is read once.
#[test]
#[cfg(feature = "std")]
fn repeat_inclusion_cost_is_independent_of_header_size() {
    let mut body = String::from("#ifndef BIG_H\n#define BIG_H\n");
    for i in 0..500 {
        body.push_str(&format!("int f{i}(void); /* decl {i} */\n"));
    }
    body.push_str("#endif\n");
    let (_, base) = pp_with_headers("mi-cost", &[("big.h", &body)]);
    let dir = base.to_str().unwrap().to_string();
    let once = |n: usize| -> (usize, usize) {
        let src = "#include <big.h>\n".repeat(n);
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.add_search_path(&dir);
        pp.set_track_includes(true);
        pp.process(&src).unwrap();
        let trace = trace_lines(&pp);
        let dropped = trace.iter().filter(|l| l.ends_with("(cached)")).count();
        (trace.len() - dropped, dropped)
    };
    let small = once(4);
    let large = once(16);
    std::fs::remove_dir_all(&base).ok();
    assert_eq!(
        (small, large),
        ((1, 3), (1, 15)),
        "(read, dropped) inclusions: the repeats must be dropped, not \
         re-read and re-scanned",
    );
}

/// C23 6.10.5.2 `__VA_OPT__`: the content survives when the variable arguments
/// hold at least one token and is a placemarker otherwise, including as a `##`
/// operand and under `#`. Every expansion here matches gcc's, which accepts the
/// construct in every language mode.
#[test]
fn va_opt_expands_on_a_non_empty_variadic_tail() {
    let cases: &[(&str, &str, &str)] = &[
        // (definition, invocation, expected tokens)
        (
            "#define TAIL(a, ...) f(a __VA_OPT__(,) __VA_ARGS__)",
            "TAIL(1)",
            "f(1)",
        ),
        (
            "#define TAIL(a, ...) f(a __VA_OPT__(,) __VA_ARGS__)",
            "TAIL(1, 2)",
            "f(1 , 2)",
        ),
        // Present but holding no token: a placemarker, as when omitted.
        (
            "#define TAIL(a, ...) f(a __VA_OPT__(,) __VA_ARGS__)",
            "TAIL(1, )",
            "f(1)",
        ),
        ("#define LEAD(...) __VA_OPT__(x) y", "LEAD()", "y"),
        ("#define LEAD(...) __VA_OPT__(x) y", "LEAD(1)", "x y"),
        // A placemarker on either side of `##` leaves the other operand.
        ("#define PL(a, ...) a##__VA_OPT__(b)", "PL(1)", "1"),
        ("#define PL(a, ...) a##__VA_OPT__(b)", "PL(1, 2)", "1b"),
        ("#define PR(a, ...) __VA_OPT__(b)##a", "PR(1)", "1"),
        ("#define PR(a, ...) __VA_OPT__(b)##a", "PR(1, 2)", "b1"),
        // `#` stringizes the content after argument substitution.
        ("#define STR(...) #__VA_OPT__(a b)", "STR()", "\"\""),
        ("#define STR(...) #__VA_OPT__(a b)", "STR(1)", "\"a b\""),
        ("#define SA(...) #__VA_OPT__(__VA_ARGS__)", "SA()", "\"\""),
        (
            "#define SA(...) #__VA_OPT__(__VA_ARGS__)",
            "SA(1 + 2)",
            "\"1 + 2\"",
        ),
        // Parentheses inside the content are content, not the terminator.
        ("#define PN(...) __VA_OPT__((a, b)) z", "PN()", "z"),
        ("#define PN(...) __VA_OPT__((a, b)) z", "PN(9)", "(a, b) z"),
        // The GNU named-rest spelling reaches the same tail.
        ("#define NR(a, rest...) a __VA_OPT__(,) rest", "NR(1)", "1"),
        (
            "#define NR(a, rest...) a __VA_OPT__(,) rest",
            "NR(1, 2, 3)",
            "1 , 2, 3",
        ),
        (
            "#define IN(...) __VA_OPT__(__VA_ARGS__ ,) end",
            "IN()",
            "end",
        ),
        (
            "#define IN(...) __VA_OPT__(__VA_ARGS__ ,) end",
            "IN(7, 8)",
            "7, 8 , end",
        ),
        // Only special in a variadic replacement list.
        ("#define PLAIN(a) a __VA_OPT__", "PLAIN(1)", "1 __VA_OPT__"),
    ];
    for (def, call, want) in cases {
        let out = process(&format!("{def}\nMARK {call}\n"));
        let got = out
            .lines()
            .find_map(|l| l.trim().strip_prefix("MARK"))
            .unwrap_or_else(|| panic!("no expansion line for {call}: {out}"))
            .trim();
        assert_eq!(got, *want, "{def} / {call}");
    }
}

/// A fresh preprocessor of the fixed test target.
fn reuse_pp() -> Preprocessor {
    Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0")
}

#[cfg(feature = "headers")]
#[test]
fn retry_reuses_the_source_pass_when_the_extension_is_disjoint() {
    // The source's observations (its macros, conditionals, an embedded
    // include, dylib/binding/export pragmas) share nothing with what
    // <string.h> installs, so a re-run that only appends that
    // force-include must reuse the recorded pass -- and match a full
    // re-run in text and side outputs exactly.
    let src = "#include <stdbool.h>\n\
               #define W 3\n\
               #ifdef W\n\
               int picked = W;\n\
               #endif\n\
               #pragma dylib(mylib, \"libmy.so\")\n\
               #pragma binding(mylib::hook, \"hook_impl\")\n\
               #pragma export(picked_up)\n\
               #pragma intrinsic(\"alloca\")\n\
               #pragma intrinsic(alloca, nonesuch_hint)\n\
               #pragma comment(linker, \"/EXPORT:picked\")\n\
               #pragma detect_mismatch(\"key\", \"1\")\n\
               bool flag = true;\n\
               int untouched_name;\n";
    let (_, cache) = reuse_pp()
        .process_recording(src)
        .expect("recording run succeeds");

    let mut reused = reuse_pp();
    reused.add_force_include("string.h");
    let out_reused = reused
        .process_reusing(&cache)
        .expect("a disjoint extension reuses the pass");

    let mut full = reuse_pp();
    full.add_force_include("string.h");
    let out_full = full.process(src).expect("full run succeeds");

    assert_eq!(out_reused, out_full, "spliced text differs from a full run");
    // A warning the replayed appliers would repeat comes back once, at
    // the recording run's offset.
    let shape = |pp: &Preprocessor| {
        pp.sink
            .diagnostics()
            .iter()
            .map(|d| {
                (
                    d.code,
                    d.loc.as_ref().map(|l| (l.file.clone(), l.line, l.offset)),
                    d.text.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(shape(&reused), shape(&full));
    assert_eq!(
        reused.sink.diagnostics().len(),
        2,
        "{:?}",
        reused.sink.diagnostics()
    );
    assert_eq!(format!("{:?}", reused.dylibs), format!("{:?}", full.dylibs));
    assert_eq!(reused.exports, full.exports);
    assert_eq!(reused.intrinsics, full.intrinsics);
    assert_eq!(
        format!("{:?}", reused.unresolved_intrinsics),
        format!("{:?}", full.unresolved_intrinsics)
    );
    assert_eq!(reused.unresolved_intrinsics.len(), 1);
    assert_eq!(reused.linker_directives, full.linker_directives);
    assert_eq!(reused.entrypoint, full.entrypoint);
    assert_eq!(reused.subsystem, full.subsystem);
}

#[test]
fn retry_reuse_declines_when_the_extension_defines_an_observed_name() {
    // The recorded pass expanded the conditional with `NULL` undefined;
    // <string.h> defines it, so the pass is not reusable.
    let src = "#ifndef NULL\n#define NULL 0\n#endif\nchar *p = NULL;\n";
    let (_, cache) = reuse_pp()
        .process_recording(src)
        .expect("recording run succeeds");
    let mut reused = reuse_pp();
    reused.add_force_include("string.h");
    assert!(
        reused.process_reusing(&cache).is_none(),
        "an observed-name redefinition must fall back to a full run"
    );
}

#[test]
#[cfg(feature = "std")]
fn retry_reuse_declines_when_the_extension_reads_a_file_the_source_imports() {
    // An unguarded header the extension reads turns the source's
    // `#import` of it from open to skip, with no macro or registry change.
    let (mut pp, base) = pp_with_headers("reuse-import", &[("x.h", "int x_def;\n")]);
    let src = "#import \"x.h\"\n";
    let (_, cache) = pp.process_recording(src).expect("recording run succeeds");
    let (mut reused, _) = pp_with_headers("reuse-import", &[]);
    reused.add_force_include("x.h");
    let declined = reused.process_reusing(&cache).is_none();
    std::fs::remove_dir_all(&base).ok();
    assert!(declined, "an import the extension pre-empts must fall back");
}

#[cfg(feature = "headers")]
#[test]
fn retry_reuse_declines_when_the_extension_covers_a_source_include() {
    // The extension once-registers (and pre-defines) what the source's
    // own `#include` supplied, flipping that include from open to skip.
    let src = "#include <stdbool.h>\nbool ok = true;\n";
    let (_, cache) = reuse_pp()
        .process_recording(src)
        .expect("recording run succeeds");
    let mut reused = reuse_pp();
    reused.add_force_include("stdbool.h");
    assert!(
        reused.process_reusing(&cache).is_none(),
        "overlap with the source's own reading must fall back"
    );
}

#[test]
#[cfg(feature = "std")]
fn retry_reuse_follows_the_counter_position() {
    // A preamble that consumes `__COUNTER__` values shifts every later
    // expansion: reuse must decline for a source that used the counter
    // and engage for one that did not.
    let dir = std::env::temp_dir().join(format!("badc_pp_reuse_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let hdr = dir.join("ctr.h");
    std::fs::write(&hdr, "int consumed = __COUNTER__;\n").unwrap();

    for (src, engages) in [
        ("int uses = __COUNTER__;\n", false),
        ("int plain = 1;\n", true),
    ] {
        let (_, cache) = reuse_pp()
            .process_recording(src)
            .expect("recording run succeeds");
        let mut reused = reuse_pp();
        reused.add_search_path(dir.to_str().unwrap());
        reused.add_force_include("ctr.h");
        let got = reused.process_reusing(&cache);
        if engages {
            let mut full = reuse_pp();
            full.add_search_path(dir.to_str().unwrap());
            full.add_force_include("ctr.h");
            let out_full = full.process(src).expect("full run succeeds");
            assert_eq!(got.expect("counter unused: pass reusable"), out_full);
        } else {
            assert!(
                got.is_none(),
                "a shifted counter the source read must fall back"
            );
        }
    }
    std::fs::remove_file(&hdr).ok();
    std::fs::remove_dir(&dir).ok();
}

#[test]
#[cfg(feature = "std")]
fn retry_reuse_declines_when_the_extension_pushes_a_name_the_source_pops() {
    // The macro tables at source entry agree, but the extension leaves a
    // `push_macro` save of `N` that the source's `pop_macro` reinstates.
    let dir = std::env::temp_dir().join(format!("badc_pp_reuse_push_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let hdr = dir.join("push.h");
    std::fs::write(&hdr, "#define N 5\n#pragma push_macro(\"N\")\n#undef N\n").unwrap();
    let src = "#pragma pop_macro(\"N\")\nint n = N;\n";
    let (_, cache) = reuse_pp()
        .process_recording(src)
        .expect("recording run succeeds");
    let extended = || {
        let mut pp = reuse_pp();
        pp.add_search_path(dir.to_str().unwrap());
        pp.add_force_include("push.h");
        pp
    };
    assert!(
        extended().process_reusing(&cache).is_none(),
        "a save the source pops must fall back to a full run"
    );
    let out = extended().process(src).expect("full run succeeds");
    assert!(out.contains("int n = 5;"), "{out:?}");
    std::fs::remove_file(&hdr).ok();
    std::fs::remove_dir(&dir).ok();
}

/// C99 6.10 makes the directive name one preprocessing token: a longer
/// identifier names no directive, and a punctuator ends the name the way
/// white space does: `#elseelse` is rejected, `#else(x)` reads as
/// `#else`, and `#error(x)` reports the diagnostic `(x)`.
#[test]
fn a_directive_name_is_one_preprocessing_token() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process_to_end("#if 1\nA\n#elseelse\nB\n#endif\n")
        .expect("preprocess");
    assert!(out.contains('A') && out.contains('B'), "{out}");
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("`#elseelse`")),
        "{:?}",
        pp.sink.diagnostics()
    );

    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp
        .process("#if 1\nA\n#endifendif\n")
        .expect_err("the conditional stays open");
    assert!(format!("{err}").contains("unterminated"), "{err}");

    // A punctuator after the name leaves the directive with an operand.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process("#if 0\nA\n#else(x)\nB\n#endif(y)\n")
        .expect("preprocess");
    assert!(!out.contains('A') && out.contains('B'), "{out}");
    assert!(
        pp.sink.diagnostics().is_empty(),
        "{:?}",
        pp.sink.diagnostics()
    );

    let err = process_err("#error(x)\n");
    assert!(err.contains("#error (x)"), "{err}");

    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.process("#warning(x)\nint v;\n").expect("preprocess");
    assert!(
        pp.sink
            .diagnostics()
            .iter()
            .any(|w| w.text.contains("#warning (x)")),
        "{:?}",
        pp.sink.diagnostics()
    );
}

/// The directive a `#` line names, as a stable label.
fn directive_kind(line: &str) -> &'static str {
    match parse_directive(line, false) {
        Directive::Define(..) => "define",
        Directive::DefineFn(..) => "define-fn",
        Directive::DefineUnclosed(..) => "define-unclosed",
        Directive::Undef(_) => "undef",
        Directive::Ifdef(_) => "ifdef",
        Directive::Ifndef(_) => "ifndef",
        Directive::If(_) => "if",
        Directive::Elif(test) => test.name(),
        Directive::Else => "else",
        Directive::Endif => "endif",
        Directive::Pragma(_) => "pragma",
        Directive::Include { kind, .. } => kind.name(),
        Directive::IncludeMacro { .. } => "include-macro",
        Directive::Line { .. } => "line",
        Directive::LineMacro(_) => "line-macro",
        Directive::Error(_) => "error",
        Directive::Warning(_) => "warning",
        Directive::Embed(_) => "embed",
        Directive::Ident => "ident",
        Directive::Shebang => "shebang",
        Directive::Other => "other",
    }
}

/// Directive recognition, including the spellings that share a prefix
/// with another directive. The whole name decides, so the answer cannot
/// depend on the order the names are tried in.
#[test]
fn directives_are_recognized_by_their_whole_name() {
    for (line, want) in [
        ("define A 1", "define"),
        ("define A(x) x", "define-fn"),
        ("defined A", "other"),
        ("undef A", "undef"),
        ("undefine A", "other"),
        ("if 1", "if"),
        ("ifdef A", "ifdef"),
        ("ifndef A", "ifndef"),
        ("ifdefined(A)", "other"),
        ("embed \"d.bin\"", "embed"),
        ("embedded", "other"),
        ("ident \"v\"", "ident"),
        ("sccs \"v\"", "ident"),
        ("elif 1", "elif"),
        ("elifdef A", "elifdef"),
        ("elifndef A", "elifndef"),
        ("elifdefined(A)", "other"),
        ("elifndefine", "other"),
        ("else", "else"),
        ("elseelse", "other"),
        ("endif", "endif"),
        ("endif GUARD", "endif"),
        ("endifendif", "other"),
        ("pragma once", "pragma"),
        ("pragmatic", "other"),
        ("include <stdio.h>", "include"),
        ("include \"a.h\"", "include"),
        ("include HEADER", "include-macro"),
        ("include_next <stdio.h>", "include_next"),
        ("include_nextx <stdio.h>", "other"),
        ("import \"a.h\"", "import"),
        ("importx \"a.h\"", "other"),
        ("includex <stdio.h>", "other"),
        ("line 5", "line"),
        ("line 5 \"a.c\"", "line"),
        ("line LINENO", "line-macro"),
        ("linear 5", "other"),
        ("error boom", "error"),
        ("errors boom", "other"),
        ("warning careful", "warning"),
        ("warnings careful", "other"),
        ("1 \"a.c\"", "line"),
        ("!/usr/bin/env badc", "shebang"),
        ("", "other"),
    ] {
        assert_eq!(directive_kind(line), want, "#{line}");
    }
}

/// C99 6.10.3.1p1: a parameter next to `#` or `##` substitutes its
/// argument unexpanded, every other position substitutes it expanded.
/// `subst` decides that twice -- once to count the plain uses whose
/// memoized expansion can be moved rather than cloned, once while
/// substituting -- and the two must agree.
#[test]
fn a_parameter_position_reads_the_same_argument_twice() {
    let out = process("#define V 7\n#define M(a) #a | a | a ## Z | a | Q ## a\nM(V)\n");
    let line = out.lines().last().expect("output");
    assert_eq!(line.replace(' ', ""), "\"V\"|7|VZ|7|QV", "{out}");
}

/// `#pragma export` and `#pragma dylib` keep declaration order and
/// admit each name once; the export tables and the import records are
/// written in that order.
#[test]
fn export_and_dylib_declarations_are_ordered_and_unique() {
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.process(
        "#pragma export(beta)\n#pragma export(alpha)\n#pragma export(beta)\n\
         #pragma dylib(libb, \"libb.so\")\n#pragma dylib(liba, \"liba.so\")\n\
         #pragma dylib(libb, \"libb.so\")\n#pragma binding(liba::f, \"f_impl\")\n",
    )
    .expect("preprocess");
    assert_eq!(pp.exports, ["beta", "alpha"]);
    let names: Vec<&str> = pp.dylibs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["libb", "liba"]);
    assert_eq!(pp.dylibs[1].bindings.len(), 1);
    assert!(pp.dylibs[0].bindings.is_empty());
}

/// `#pragma weak` takes a name or `name = target`, through either form
/// of the directive, in source order; a malformed operand is reported
/// and ignored.
#[test]
fn pragma_weak_records_names_and_aliases() {
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.process(
        "#pragma weak a\n_Pragma(\"weak b = c\")\n#pragma weak d=e\n\
         #pragma weak 1x\n#pragma weak f =\n",
    )
    .expect("preprocess");
    let got: Vec<(&str, Option<&str>)> = (pp.weak_pragmas.iter())
        .map(|(n, t)| (n.as_str(), t.as_deref()))
        .collect();
    assert_eq!(got, [("a", None), ("b", Some("c")), ("d", Some("e"))]);
    assert_eq!(codes(&pp), vec![PRAGMA_SYNTAX, PRAGMA_SYNTAX]);
}

/// The lexed-body cache is keyed by macro name; a redefinition must
/// re-lex even when the new body is the same length as the old.
#[test]
fn a_redefinition_replaces_the_cached_body() {
    let out = process("#define X 111\nX\n#define X 222\nX\n");
    assert!(out.contains("111") && out.contains("222"), "{out}");
    let out = process("#define M(a) (a + 1)\nM(9)\n#undef M\n#define M(a) (a - 1)\nM(9)\n");
    assert!(out.contains("(9 + 1)") && out.contains("(9 - 1)"), "{out}");
}

const PREDEFINE_TARGETS: [(&str, Target); 13] = [
    ("linux-x64", Target::LinuxX64),
    ("linux-aarch64", Target::LinuxAarch64),
    ("macos-aarch64", Target::MacOSAarch64),
    ("windows-x64", Target::WindowsX64),
    ("windows-aarch64", Target::WindowsAarch64),
    ("corgos-x64", Target::CorgosX64),
    ("corgos-aarch64", Target::CorgosAarch64),
    ("uefi-x64", Target::UefiX64),
    ("uefi-aarch64", Target::UefiAarch64),
    ("wasm32", Target::Wasm32),
    ("wasm32-wasi", Target::Wasm32Wasi),
    ("wasm64", Target::Wasm64),
    ("wasm64-wasi", Target::Wasm64Wasi),
];

/// `Preprocessor::new` installs exactly the predefine rows covering the
/// unit's target, and no row it does not cover unless another row of the
/// same name does.
#[test]
fn the_predefine_table_drives_every_target() {
    for (spec, target) in PREDEFINE_TARGETS {
        let pp = Preprocessor::new(spec, target, "0.1.0");
        for (on, rows) in PREDEFINES {
            for (name, body) in *rows {
                if on.covers(target) {
                    assert_eq!(
                        pp.macros.get(*name).map(String::as_str),
                        Some(*body),
                        "{spec} {name}"
                    );
                } else if !PREDEFINES
                    .iter()
                    .any(|(o, r)| o.covers(target) && r.iter().any(|(n, _)| n == name))
                {
                    assert!(!pp.macros.contains_key(*name), "{spec} defines {name}");
                }
            }
        }
    }
}

/// The target-keyed predefines, per target, in both directions: a name
/// its target defines with that body and no other target defines at all.
/// Adding one here is a promise about that target's surface.
#[test]
fn target_predefines_are_locked() {
    const AARCH64: &[(&str, &str)] = &[
        ("__aarch64__", "1"),
        ("__arm64__", "1"),
        ("__AARCH64EL__", "1"),
    ];
    const X86_64: &[(&str, &str)] = &[("__SEG_FS", "1"), ("__SEG_GS", "1")];
    const CORGOS: &[(&str, &str)] = &[("__corgos__", "1")];
    const UEFI: &[(&str, &str)] = &[("__UEFI__", "1")];
    const MACOS: &[(&str, &str)] = &[
        ("__APPLE__", "1"),
        ("__APPLE_CC__", "1"),
        ("__MACH__", "1"),
        ("__ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__", "110000"),
        ("__ENVIRONMENT_OS_VERSION_MIN_REQUIRED__", "110000"),
    ];
    const LINUX: &[(&str, &str)] = &[
        ("__linux__", "1"),
        ("__unix__", "1"),
        ("__GLIBC__", "2"),
        ("__GLIBC_MINOR__", "17"),
    ];
    // The object format's, not the OS's: the Linux targets are the ELF ones.
    const ELF: &[(&str, &str)] = &[("__ELF__", "1")];
    const ALWAYS_PIC: &[(&str, &str)] = &[("__pic__", "2"), ("__PIC__", "2")];
    const WINDOWS: &[(&str, &str)] = &[
        ("_WIN32", "1"),
        ("_WIN64", "1"),
        ("__BADC_WINDOWS__", "1"),
        ("__int8", "char"),
        ("__int16", "short"),
        ("__int32", "int"),
        ("__int64", "long long"),
    ];
    const WASM: &[(&str, &str)] = &[
        ("__wasm__", "1"),
        ("__wasm", "1"),
        ("__wasm_sign_ext__", "1"),
        ("__wasm_bulk_memory__", "1"),
        ("__wasm_nontrapping_fptoint__", "1"),
    ];
    const WASM32: &[(&str, &str)] = &[("__wasm32__", "1"), ("__wasm32", "1")];
    const WASM64: &[(&str, &str)] = &[
        ("__wasm64__", "1"),
        ("__wasm64", "1"),
        ("__wasm_memory64__", "1"),
    ];
    const WASI: &[(&str, &str)] = &[("__wasi__", "1")];
    let every: Vec<(&str, &str)> = AARCH64
        .iter()
        .chain(X86_64)
        .chain(MACOS)
        .chain(LINUX)
        .chain(CORGOS)
        .chain(UEFI)
        .chain(ELF)
        .chain(ALWAYS_PIC)
        .chain(WINDOWS)
        .chain(WASM)
        .chain(WASM32)
        .chain(WASM64)
        .chain(WASI)
        .copied()
        .collect();
    for (spec, target) in PREDEFINE_TARGETS {
        let want: Vec<(&str, &str)> = match target {
            Target::LinuxX64 => X86_64.iter().chain(LINUX).chain(ELF).copied().collect(),
            Target::LinuxAarch64 => AARCH64.iter().chain(LINUX).chain(ELF).copied().collect(),
            Target::CorgosX64 => X86_64.iter().chain(CORGOS).chain(ELF).copied().collect(),
            Target::CorgosAarch64 => AARCH64.iter().chain(CORGOS).chain(ELF).copied().collect(),
            Target::UefiX64 => X86_64
                .iter()
                .chain(UEFI)
                .chain(ALWAYS_PIC)
                .copied()
                .collect(),
            Target::UefiAarch64 => AARCH64
                .iter()
                .chain(UEFI)
                .chain(ALWAYS_PIC)
                .copied()
                .collect(),
            Target::MacOSAarch64 => AARCH64
                .iter()
                .chain(MACOS)
                .chain(ALWAYS_PIC)
                .copied()
                .collect(),
            Target::WindowsX64 => X86_64
                .iter()
                .chain(WINDOWS)
                .chain(ALWAYS_PIC)
                .copied()
                .collect(),
            Target::WindowsAarch64 => AARCH64
                .iter()
                .chain(WINDOWS)
                .chain(ALWAYS_PIC)
                .copied()
                .collect(),
            Target::Wasm32 => WASM.iter().chain(WASM32).copied().collect(),
            Target::Wasm32Wasi => WASM.iter().chain(WASM32).chain(WASI).copied().collect(),
            Target::Wasm64 => WASM.iter().chain(WASM64).copied().collect(),
            Target::Wasm64Wasi => WASM.iter().chain(WASM64).chain(WASI).copied().collect(),
        };
        let pp = Preprocessor::new(spec, target, "0.1.0");
        for (name, _) in &every {
            let got = pp.macros.get(*name).map(String::as_str);
            let expect = want.iter().find(|(n, _)| n == name).map(|(_, b)| *b);
            assert_eq!(got, expect, "{spec} {name}");
        }
        // Plain `char`'s signedness and `long double`'s storage size
        // follow the target ABI, so their predefines do too.
        assert_eq!(
            pp.macros.contains_key("__CHAR_UNSIGNED__"),
            !target.plain_char_signed(),
            "{spec} __CHAR_UNSIGNED__"
        );
        assert_eq!(
            pp.macros.get("__SIZEOF_LONG_DOUBLE__").map(String::as_str),
            Some(target.long_double().size().to_string().as_str()),
            "{spec} __SIZEOF_LONG_DOUBLE__"
        );
        // A C identifier's assembler spelling: Mach-O's underscore.
        let mach_o = target.binary_format() == crate::badc_codegen::target::BinaryFormat::MachO;
        assert_eq!(
            pp.macros.get("__USER_LABEL_PREFIX__").map(String::as_str),
            Some(if mach_o { "_" } else { "" }),
            "{spec} __USER_LABEL_PREFIX__"
        );
    }
}

#[test]
fn preprocessor_codes_are_live_catalog_rows() {
    for code in [
        WARNING_DIRECTIVE,
        MALFORMED_DIRECTIVE,
        UNKNOWN_PRAGMA,
        PRAGMA_SYNTAX,
        PRAGMA_POP_WITHOUT_PUSH,
        IGNORED_PRAGMA_INTRINSIC,
        DATE_TIME,
        UNDEF,
        super::MACRO_REDEFINED,
        super::EXPANSION_TO_DEFINED,
        super::IMPORT_DIRECTIVE,
        UNKNOWN_WARNING_OPTION,
        crate::badc_codegen::diag::Code::UNIMPLEMENTED_WARNING_OPTION,
    ] {
        let row = code.row().unwrap_or_else(|| panic!("{code} has no row"));
        assert_eq!(
            row.status,
            crate::badc_codegen::diag::Status::Live,
            "{code}"
        );
        assert_eq!(
            row.class,
            crate::badc_codegen::diag::Class::Controllable,
            "{code} must be selectable by a pragma"
        );
    }
}

/// A system header's warnings are suppressed, all
/// but `#warning`; `#error` stays an error. The same lines in a user header
/// warn.
#[test]
#[cfg(feature = "std")]
fn a_system_headers_warnings_are_suppressed_but_warning_directives() {
    let body = "#pragma deprecated(old_name)\n#pragma intrinsic(no_such_builtin)\n\
                #pragma frobnicate\n#warning from the header\n";
    let (_, dir) = pp_with_headers("system-header-warnings", &[("noisy.h", body)]);
    let mut system = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
    system.add_isystem_path(dir.to_str().unwrap());
    let _ = system
        .process("#include <noisy.h>\n")
        .expect("system header");
    assert_eq!(codes(&system), vec![WARNING_DIRECTIVE]);
    assert!(system.unresolved_intrinsics.is_empty());
    let mut user = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
    user.add_search_path(dir.to_str().unwrap());
    let _ = user.process("#include \"noisy.h\"\n").expect("user header");
    assert_eq!(
        codes(&user),
        vec![UNKNOWN_PRAGMA, UNKNOWN_PRAGMA, WARNING_DIRECTIVE]
    );
    assert_eq!(user.unresolved_intrinsics.len(), 1);
    std::fs::write(dir.join("fatal.h"), "#error from the header\n").unwrap();
    let mut fatal = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
    fatal.add_isystem_path(dir.to_str().unwrap());
    let _ = fatal.process("#include <fatal.h>\n");
    assert_eq!(codes(&fatal), vec![Code::ERROR_DIRECTIVE]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn preprocessor_diagnostics_carry_their_code() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp
        .process(
            "#pragma frobnicate\n\
             #warning hello\n",
        )
        .expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA, WARNING_DIRECTIVE]);
    let rendered = pp.sink.diagnostics()[0].to_string();
    assert!(
        rendered.ends_with("[B1004] [-Wunknown-pragmas]"),
        "unexpected rendering: {rendered}"
    );
}

#[test]
fn gcc_and_clang_diagnostic_pragmas_take_each_action() {
    for vendor in ["GCC", "clang"] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        let src = format!(
            "#pragma {vendor} diagnostic ignored \"-Wunknown-pragmas\"\n\
             {UNKNOWN_PRAGMA_LINE}\
             #pragma {vendor} diagnostic warning \"-Wunknown-pragmas\"\n\
             {UNKNOWN_PRAGMA_LINE}\
             #pragma {vendor} diagnostic error \"-Wunknown-pragmas\"\n\
             {UNKNOWN_PRAGMA_LINE}"
        );
        let _ = pp.process(&src);
        let levels: Vec<Level> = pp.sink.diagnostics().iter().map(|d| d.level).collect();
        assert_eq!(levels, vec![Level::Warning, Level::Error], "{vendor}");
        assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA, UNKNOWN_PRAGMA], "{vendor}");
    }
}

#[test]
fn a_gcc_diagnostic_selector_takes_a_code_or_an_alias() {
    for selector in ["unknown-pragmas", "B1004", "C4068"] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        let src = format!("#pragma GCC diagnostic ignored \"-W{selector}\"\n{UNKNOWN_PRAGMA_LINE}");
        let _ = pp.process(&src).expect("preprocessor failed");
        assert_eq!(codes(&pp), Vec::<Code>::new(), "{selector}");
    }
}

#[test]
fn a_group_selector_in_a_pragma_covers_its_rows_only() {
    // `unknown-pragmas` is in `-Wall` and not in `-Wextra`.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("#pragma GCC diagnostic ignored \"-Wall\"\n{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), Vec::<Code>::new());

    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("#pragma GCC diagnostic ignored \"-Wextra\"\n{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA]);
}

#[test]
fn gcc_diagnostic_push_and_pop_nest() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!(
        "#pragma GCC diagnostic push\n\
         #pragma GCC diagnostic ignored \"-Wunknown-pragmas\"\n\
         #pragma GCC diagnostic push\n\
         #pragma GCC diagnostic error \"-Wunknown-pragmas\"\n\
         {UNKNOWN_PRAGMA_LINE}\
         #pragma GCC diagnostic pop\n\
         {UNKNOWN_PRAGMA_LINE}\
         #pragma GCC diagnostic pop\n\
         {UNKNOWN_PRAGMA_LINE}"
    );
    let _ = pp.process(&src);
    let reported: Vec<(u32, Level)> = pp
        .sink
        .diagnostics()
        .iter()
        .map(|d| (d.loc.as_ref().unwrap().line, d.level))
        .collect();
    assert_eq!(reported, vec![(5, Level::Error), (9, Level::Warning)]);
}

#[test]
fn a_diagnostic_pragma_pop_with_no_push_is_reported() {
    for pragma in [
        "#pragma GCC diagnostic pop\n",
        "#pragma clang diagnostic pop\n",
        "#pragma warning(pop)\n",
    ] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        let _ = pp.process(pragma).expect("preprocessor failed");
        assert_eq!(codes(&pp), vec![PRAGMA_POP_WITHOUT_PUSH], "{pragma}");
    }
}

#[test]
fn an_unknown_pragma_selector_is_reported_and_covers_nothing() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("#pragma GCC diagnostic ignored \"-Wno-such-option\"\n{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_WARNING_OPTION, UNKNOWN_PRAGMA]);
}

/// A diagnostic pragma naming a warning gcc or clang defines and badc does
/// not implement asks for nothing badc reports: `ignored` holds already,
/// and `warning` or `error` has no effect, which B7012 says. A name
/// neither compiler defines is B7002 under every kind; one badc implements
/// applies.
#[test]
fn a_pragma_naming_another_compilers_warning_is_not_unknown() {
    use crate::badc_codegen::diag::Code;
    let unimplemented = Code::UNIMPLEMENTED_WARNING_OPTION;
    // gcc only, gcc with a value, clang only, neither, badc.
    let names = [
        ("-Wsuggest-attribute=format", Some(unimplemented)),
        ("-Wformat-overflow=2", Some(unimplemented)),
        ("-Wshorten-64-to-32", Some(unimplemented)),
        ("-Wsuggest-attribute=bogus", None),
        ("-Wunused-variable", Some(Code::UNUSED_VARIABLE)),
    ];
    for (name, raised) in names {
        for (vendor, kind) in [("GCC", "ignored"), ("clang", "warning"), ("GCC", "error")] {
            let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
            let src = format!("#pragma {vendor} diagnostic {kind} \"{name}\"\n");
            let _ = pp.process(&src).expect("preprocessor failed");
            let want = match raised {
                None => vec![UNKNOWN_WARNING_OPTION],
                Some(code) if code == unimplemented && kind != "ignored" => vec![code],
                Some(_) => vec![],
            };
            assert_eq!(codes(&pp), want, "{src}");
        }
    }
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = "#pragma GCC diagnostic push\n\
               #pragma GCC diagnostic ignored \"-Wmissing-prototypes\"\n\
               #pragma GCC diagnostic ignored \"-Woverride-init\"\n\
               #pragma GCC diagnostic pop\n";
    let _ = pp.process(src).expect("preprocessor failed");
    assert!(codes(&pp).is_empty(), "{:?}", codes(&pp));
}

#[test]
fn a_diagnostic_pragma_operand_must_be_a_quoted_option() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp
        .process("#pragma GCC diagnostic ignored unknown-pragmas\n")
        .expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![PRAGMA_SYNTAX]);
}

#[test]
fn other_gcc_pragmas_stay_silent() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let _ = pp
        .process(
            "#pragma GCC optimize(\"O2\")\n\
             #pragma GCC diagnostic ignored_attributes \"x\"\n\
             #pragma clang loop unroll(disable)\n",
        )
        .expect("preprocessor failed");
    assert_eq!(codes(&pp), Vec::<Code>::new());
}

#[test]
#[cfg(feature = "std")]
fn a_push_inside_a_header_does_not_leak_past_it() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("badc-diag-scope-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::File::create(dir.join("balanced.h"))
        .unwrap()
        .write_all(
            b"#pragma GCC diagnostic push\n\
              #pragma GCC diagnostic ignored \"-Wunknown-pragmas\"\n\
              #pragma frobnicate\n\
              #pragma GCC diagnostic pop\n",
        )
        .unwrap();
    std::fs::File::create(dir.join("leaky.h"))
        .unwrap()
        .write_all(
            b"#pragma GCC diagnostic ignored \"-Wunknown-pragmas\"\n\
              #pragma frobnicate\n",
        )
        .unwrap();
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(dir.to_str().unwrap());
    let _ = pp
        .process("#include \"balanced.h\"\n#pragma frobnicate\n")
        .expect("preprocessor failed");
    assert_eq!(codes(&pp), vec![UNKNOWN_PRAGMA], "a balanced header scopes");

    // Without the pop the header says the state outlives it, and it does.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.add_search_path(dir.to_str().unwrap());
    let _ = pp
        .process("#include \"leaky.h\"\n#pragma frobnicate\n")
        .expect("preprocessor failed");
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(codes(&pp), Vec::<Code>::new(), "an unbalanced header leaks");
}

#[test]
fn a_pragma_wins_over_the_command_line_where_it_applies() {
    let werror = || {
        let mut config = Config::new();
        config.warnings_as_errors(true);
        config
    };

    // No pragma: `-Werror` decides, and the raised level fails the pass.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.sink.set_config(werror());
    assert!(pp.process(UNKNOWN_PRAGMA_LINE).is_err());
    assert_eq!(pp.sink.diagnostics()[0].level, Level::Error);

    // A pragma covering the position wins over it.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    pp.sink.set_config(werror());
    let src = format!(
        "#pragma GCC diagnostic warning \"-Wunknown-pragmas\"\n\
         {UNKNOWN_PRAGMA_LINE}\
         #pragma GCC diagnostic ignored \"-Wunknown-pragmas\"\n\
         {UNKNOWN_PRAGMA_LINE}"
    );
    pp.process(&src)
        .expect("a pragma-lowered level does not fail the pass");
    let levels: Vec<Level> = pp.sink.diagnostics().iter().map(|d| d.level).collect();
    assert_eq!(levels, vec![Level::Warning]);

    // `-w` where no pragma applies.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let mut config = Config::new();
    config.inhibit_warnings(true);
    pp.sink.set_config(config);
    let _ = pp
        .process(UNKNOWN_PRAGMA_LINE)
        .expect("preprocessor failed");
    assert_eq!(codes(&pp), Vec::<Code>::new());
}

/// The `-W` family reaches this pass through the front end, not only
/// through a sink a test hands it: the compiler installs
/// `CompileOptions::diag` before the source is read, so a selector on
/// the command line silences or raises a preprocessor row.
#[test]
fn the_front_end_installs_the_command_line_on_this_passs_sink() {
    use crate::{CompileOptions, Compiler, Target};
    let src = alloc::format!("{UNKNOWN_PRAGMA_LINE}int main(void) {{ return 0; }}\n");
    let compile = |config: Config| {
        Compiler::with_options(
            src.clone(),
            Target::default_target(),
            CompileOptions::default().with_diag(config),
        )
        .compile()
    };

    let plain = compile(Config::new()).expect("an unknown pragma is not an error");
    assert_eq!(plain.warnings.len(), 1, "{:?}", plain.warnings);

    let mut silenced = Config::new();
    silenced.set_level(UNKNOWN_PRAGMA, Level::Ignore);
    let quiet = compile(silenced).expect("compiles");
    assert!(quiet.warnings.is_empty(), "{:?}", quiet.warnings);

    let mut raised = Config::new();
    raised.warnings_as_errors(true);
    assert!(compile(raised).is_err(), "-Werror must fail the unit");
}

/// A hard error leaves the pass with the diagnostics reported before
/// it, in order; the sink hands them over rather than keeping them.
#[test]
fn a_hard_error_carries_the_diagnostics_reported_before_it() {
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let err = pp
        .process("#pragma frobnicate\n#warning first\n#include \"no-such-header.h\"\n")
        .expect_err("a missing include fails the pass");
    let reported: Vec<Code> = err.diagnostics().iter().map(|d| d.code).collect();
    let row = |name: &str| Code::from_selector(name).expect("cataloged");
    assert_eq!(
        reported,
        [row("unknown-pragmas"), row("#warnings"), Code::DIRECTIVE]
    );
    assert!(
        codes(&pp).is_empty(),
        "the sink handed its diagnostics to the error"
    );
}

#[test]
fn a_msvc_pragma_operator_records_at_its_own_position() {
    // `__pragma(...)` on a content line reaches the same recorder.
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let src = format!("__pragma(warning(disable : 4068)) int x;\n{UNKNOWN_PRAGMA_LINE}");
    let _ = pp.process(&src).expect("preprocessor failed");
    assert_eq!(codes(&pp), Vec::<Code>::new());
}

#[cfg(feature = "headers")]
#[test]
fn a_source_pass_with_a_diagnostic_pragma_is_not_reused() {
    // The pragma's events are keyed on output offsets, which the
    // extension's longer preamble shifts, so the retry runs a full
    // pass and reaches the same state a first run would.
    let src = "#pragma GCC diagnostic ignored \"-Wunknown-pragmas\"\n\
               #pragma frobnicate\n\
               int x;\n";
    let (_, cache) = reuse_pp()
        .process_recording(src)
        .expect("recording run succeeds");

    let mut reused = reuse_pp();
    reused.add_force_include("string.h");
    assert!(
        reused.process_reusing(&cache).is_none(),
        "a recorded diagnostic pragma blocks reuse"
    );

    let mut full = reuse_pp();
    full.add_force_include("string.h");
    full.process(src).expect("full run succeeds");
    assert_eq!(codes(&full), Vec::<Code>::new());
}

#[test]
fn translation_time_seeds_date_and_time() {
    // C99 6.10.8p1: the date and time of translation, in the fixed
    // `"Mmm dd yyyy"` / `"hh:mm:ss"` shapes, rendered in UTC from the
    // instant the driver names rather than from badc's own build.
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    let last_line = |text: String| text.lines().last().unwrap().trim().to_string();
    let mut expand = |secs: i64| {
        pp.set_translation_time(secs);
        last_line(pp.process("__DATE__ __TIME__\n").unwrap())
    };
    assert_eq!(expand(0), "\"Jan  1 1970\" \"00:00:00\"");
    assert_eq!(expand(1_700_000_000), "\"Nov 14 2023\" \"22:13:20\"");
    // A leap day at the end of its last second.
    assert_eq!(
        expand(1_709_164_800 + 86_399),
        "\"Feb 29 2024\" \"23:59:59\""
    );
    // Without a named instant the pair still has the C99 shape.
    let out = last_line(process("__DATE__ __TIME__\n"));
    let out = out.as_str();
    assert_eq!(out.len(), 13 + 1 + 10, "{out}");
    assert_eq!(&out[4..5], " ");
    assert_eq!(&out[7..8], " ");
    assert_eq!(&out[17..18], ":");
    assert_eq!(&out[20..21], ":");
}

#[test]
fn subsystem_pragma_takes_every_kind_in_any_case_and_with_dashes() {
    // The pragma and `--subsystem=` share one lookup, so a spelling one
    // entry point takes, the other takes too.
    use Subsystem::*;
    for (spelling, want) in [
        ("console", Console),
        ("CONSOLE", Console),
        ("Console", Console),
        ("CUI", Console),
        ("WINDOWS", Windows),
        ("gui", Windows),
        ("nt", Native),
        ("native", Native),
        ("DRIVER", Driver),
        ("efi-application", EfiApplication),
        ("EFI_Application", EfiApplication),
        ("EFI-BOOT-SERVICE-DRIVER", EfiBootServiceDriver),
        ("efi_runtime_driver", EfiRuntimeDriver),
        ("EFI-ROM", EfiRom),
        ("Efi-Rom", EfiRom),
    ] {
        let mut pp = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
        pp.process(&format!("#pragma subsystem({spelling})\nint x;\n"))
            .expect(spelling);
        assert_eq!(pp.subsystem, Some(want), "{spelling}");
        assert_eq!(Subsystem::parse(spelling), Some(want), "{spelling}");
    }
    let mut pp = Preprocessor::new("windows-x64", Target::WindowsX64, "0.1.0");
    let err = pp.process("#pragma subsystem(efi)\n").unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.contains("`#pragma subsystem(efi)` -- expected one of")
            && msg.contains(Subsystem::KINDS),
        "got: {msg}"
    );
}

#[test]
fn identifier_spellings_of_one_character_name_one_macro() {
    // C99 6.4.2.1: a universal character name and the UTF-8 spelling of its
    // character are one identifier as a macro name, a parameter and the
    // operand of `defined`, `#undef` and `#ifndef`.
    let out = process(
        "#define F(\u{e9}) \u{e9} + 1\nint a = F(40);\n\
         #define G(\\u00e9) \\u00e9 + 2\nint b = G(40);\n\
         #define M(\\u00e9) \u{e9} + 3\nint c = M(40);\n\
         #define caf\\u00e9 7\nint d = caf\u{e9};\n\
         #if defined(caf\u{e9}) && defined caf\\u00E9\nint e;\n#endif\n\
         #undef caf\u{e9}\n#ifndef caf\\u00e9\nint f;\n#endif\n\
         #define N(x) x\u{e9} x\nint g = N(1);\n\
         #define \u{e9}(x) x\n#define CALL \u{e9}\nint j = \u{e9}\n(2) + CALL\n(3);\n\
         #if \u{e9}defined\nint wrong;\n#else\nint right;\n#endif\n",
    );
    for want in [
        "int a = 40 + 1;",
        "int b = 40 + 2;",
        "int c = 40 + 3;",
        "int d = 7;",
        "int e;",
        "int f;",
        "int g = x\u{e9} 1;",
        "int j = 2 + 3;",
        "int right;",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
}

#[test]
fn stringizing_and_pasting_keep_extended_identifier_spellings() {
    // `#` keeps the argument's spelling (C99 6.10.3.2); a paste forms one
    // identifier whose rescan finds the macro under either spelling. A
    // pp-number runs on through an identifier character, and tokens that
    // would re-lex as one identifier are serialized apart.
    let out = process(
        "#define S(x) #x\nconst char *s = S(\\u00e9 \u{e9});\n\
         #define CAT(a, b) a ## b\n#define caf\u{e9} 5\n\
         int p = CAT(caf, \\u00e9) + CAT(caf, \u{e9});\n\
         #define \u{e9} X\nint r = 1\u{e9} + \u{e9};\n\
         #define ID(x) x\n#define E \u{fc}\nint ID(caf)E;\n\
         #define BS(x) \\x\nBS(u00e9)\n",
    );
    for want in [
        "const char *s = \"\\u00e9 \u{e9}\";",
        "int p = 5 + 5;",
        "int r = 1\u{e9} + X;",
        "int caf \u{fc};",
        "\\ u00e9",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
}

#[test]
fn identifier_constraints_apply_to_macro_names_and_parameters() {
    // C99 6.4.2.1p3 and the `# define identifier` form of 6.10.3.
    for (src, needle) in [
        (
            "#define F(\\u00d7) 1\n",
            "`\\u00d7` is not valid in an identifier",
        ),
        (
            "#define \\u0663x 1\n",
            "`\\u0663` is not valid at the start of an identifier",
        ),
        ("#define 1x 2\n", "macro name must be an identifier"),
        (
            "#define F(\u{e9}, \\u00e9) 1\n",
            "duplicate macro parameter `\\u00e9`",
        ),
        (
            "#if \\u0041\n#endif\n",
            "`\\u0041` is not valid in an identifier",
        ),
    ] {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        let msg = format!("{}", pp.process(src).unwrap_err());
        assert!(msg.contains(needle), "{src}: {msg}");
    }
    // A UTF-8 character outside Annex D is not an identifier character.
    let out = process("#define A(x) x\u{d7}x\nint A(y);\n");
    assert!(out.contains("int y\u{d7}y;"), "{out}");
}

#[test]
fn macro_parameter_names_are_declared_once() {
    // C99 6.10.3p6, the GNU named variadic parameter included. A skipped
    // group is not checked.
    for (src, name) in [
        ("#define F(a, a) a\n", "a"),
        ("#define F(a, b, a) a\n", "a"),
        ("#define F(x, y, x...) x\n", "x"),
    ] {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        let msg = format!("{}", pp.process(src).unwrap_err());
        let needle = format!("duplicate macro parameter `{name}`");
        assert!(
            msg.contains(&needle) && msg.contains("[B1014]"),
            "{src}: {msg}"
        );
    }
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    let out = pp
        .process("#if 0\n#define F(a, a) a\n#endif\n#define G(a, b, c...) a b c\nG(1, 2, 3, 4)\n")
        .expect("preprocessor failed");
    assert!(out.contains("1 2 3, 4"), "{out}");
}

#[test]
fn macro_parameters_are_separated_by_commas() {
    // C99 6.10.3p1: the parameters are identifiers separated by `,`; the last
    // may be `...` or GNU `name...`. A skipped group is not checked.
    for (src, needle) in [
        (
            "#define F(a b) a\n",
            "expected `,` or `)` after macro parameter `a`",
        ),
        ("#define F(a,,b) a\n", "macro parameter expected before `,`"),
        ("#define F(a,) a\n", "macro parameter expected before `)`"),
        ("#define F(, a) a\n", "macro parameter expected before `,`"),
        ("#define F(a, 1) a\n", "`1` is not a macro parameter"),
    ] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        let msg = format!("{}", pp.process(src).unwrap_err());
        assert!(
            msg.contains(needle) && msg.contains("[B1014]"),
            "{src}: {msg}"
        );
    }
    let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
    let out = pp
        .process(
            "#define E() 1\n#define S( a , b ) a+b\n#define V(f, ...) f(__VA_ARGS__)\n\
             #define N(args...) g(args)\n#if 0\n#define X(a b)\n#endif\n\
             E() S(2, 3) V(h, 4, 5) N(6, 7)\n",
        )
        .expect("preprocessor failed");
    assert!(
        out.contains("h(4, 5) g(6, 7)") && out.contains("1 2+3"),
        "{out}"
    );
}

/// C99 6.10.3.4p1: the rescan takes the rest of the source with the
/// replacement, so a function-like macro name that ends an expansion is
/// invoked by a `(` on a later line, past blank lines. A token between
/// them, a directive line or an argument's own expansion ends the
/// lookahead, and a discarded first expansion leaves `__COUNTER__` as it
/// was. The expected lines are gcc's and clang's.
#[test]
fn an_expansion_ending_in_a_function_like_name_takes_a_later_lines_paren() {
    let out = process(
        "#define tail(x) x tailfn\n#define tailfn(y) <y>\n#define EMPTY\n\
         #define obj tailfn\n#define id(x) x\n\
         A: tail(1)\n(3)\n\
         B: tail(1) EMPTY\n(3)\n\
         C: tail(1)\n\n(3)\n\
         D: obj\n(4)\n\
         E: id(tailfn)\n(5)\n\
         F: tail(1)\n#define Z 9\n(6)\n\
         G: tail(1)\n  (7) after\n\
         H: tail(1)\n(tail(2)\n)\n(8)\n\
         I: tailfn\n\n(9)\n\
         K: tail(__COUNTER__)\n(__COUNTER__)\n\
         L: __COUNTER__\n",
    );
    let lines: Vec<String> = out
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(
        lines,
        [
            "A: 1 <3>",
            "B: 1 tailfn",
            "(3)",
            "C: 1 <3>",
            "D: <4>",
            "E: <5>",
            "F: 1 tailfn",
            "(6)",
            "G: 1 <7> after",
            "H: 1 <2 tailfn>",
            "(8)",
            "I: <9>",
            "K: 0 <1>",
            "L: 2",
        ],
        "{out}"
    );
}

/// An invocation an expansion forms may take its argument list from the
/// lines after it, its `(` included; the expected lines are gcc's and
/// clang's.
#[test]
fn an_invocation_an_expansion_forms_takes_arguments_from_later_lines() {
    let out = process(
        "#define print(f, ...) P(f, __VA_ARGS__)\n#define dprint if (d) print\n\
         #define call(f) f\n#define nest(x) x nest2\n#define nest2(a, b) [a|b]\n\
         A: call(print)(\"x\",\n 1);\n\
         B: dprint(\"y\",\n 2);\n\
         C: nest(0)(1,\n 2) tail\n\
         D: call(print)(\"z\", (1,\n 2), 3);\n",
    );
    let lines: Vec<String> = out
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(
        lines,
        [
            "A: P(\"x\", 1);",
            "B: if (d) P(\"y\", 2);",
            "C: 0 [1|2] tail",
            "D: P(\"z\", (1, 2), 3);",
        ],
        "{out}"
    );
}

/// C99 6.10.8: `__LINE__` is the line of the source token the expansion
/// is at, also inside a joined invocation and after one; the expected
/// lines are gcc's and, but for the replacement list's in C, clang's.
#[test]
fn line_in_an_invocation_spanning_lines_is_its_own_tokens_line() {
    let out = process(
        "#define L __LINE__\n#define f(x, y) x y\n#define g(x) x __LINE__\n\
         A f(1,\n2\n) __LINE__\n\
         B f(L,\nL)\n\
         C g(\n__LINE__\n)\n\
         D __LINE__ f(__LINE__,\n__LINE__), __LINE__\n\
         E g(1 &&\n 3)\n",
    );
    let lines: Vec<String> = out
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(
        lines,
        [
            "A 1 2 6",
            "B 7 8",
            "C 10 9",
            "D 12 12 13, 13",
            "E 1 && 3 14"
        ],
        "{out}"
    );
}

/// `-Wdate-time`: each expansion of `__DATE__` or `__TIME__`,
/// through another macro too, at the line of the name expanded; a test of
/// whether one is defined expands nothing. Off unless asked for.
#[test]
fn date_time_reports_each_expansion() {
    let src = "const char *d = __DATE__;\n\
               #ifdef __DATE__\n\
               #endif\n\
               #if defined(__TIME__)\n\
               #endif\n\
               #define STAMP __TIME__\n\
               const char *t = STAMP;\n";
    let lines = |src: &str| -> Vec<(u32, Code)> {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        let _ = pp.process(src).expect("preprocessor failed");
        pp.sink
            .diagnostics()
            .iter()
            .map(|d| (d.loc.as_ref().unwrap().line, d.code))
            .collect()
    };
    assert_eq!(lines(src), vec![]);
    let asked = format!("#pragma GCC diagnostic warning \"-Wdate-time\"\n{src}");
    assert_eq!(lines(&asked), vec![(2, DATE_TIME), (8, DATE_TIME)]);
}

/// `-Wundef`: an identifier left in an evaluated `#if` / `#elif`
/// operand after expansion, which is 0. A short-circuited or not-taken
/// operand, a `defined` operand, a skipped group and an `#elif` after a
/// taken group evaluate nothing. Off unless asked for.
#[test]
fn undef_reports_each_evaluated_identifier() {
    let src = "#if FOO\n#endif\n\
               #if 0 && BAR\n#endif\n\
               #if 1 || BAZ\n#endif\n\
               #if 1 ? 2 : QUX\n#endif\n\
               #if defined(NOPE) || defined NOPE2\n#endif\n\
               #if X1 + X2\n#endif\n\
               #define F(x) x\n\
               #if F(Y1)\n#endif\n\
               #if F\n#endif\n\
               #if 0\n#if INSKIP\n#endif\n#endif\n\
               #if 1\n#elif ELIFX\n#endif\n\
               #ifdef Z1\n#elif Z2\n#endif\n\
               #define A B\n\
               #if A\n#endif\n";
    let lines = |src: &str| -> Vec<u32> {
        let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
        let _ = pp.process(src).expect("preprocessor failed");
        pp.sink
            .diagnostics()
            .iter()
            .filter(|d| d.code == UNDEF)
            .map(|d| d.loc.as_ref().unwrap().line)
            .collect()
    };
    assert_eq!(lines(src), Vec::<u32>::new());
    let asked = format!("#pragma GCC diagnostic warning \"-Wundef\"\n{src}");
    assert_eq!(lines(&asked), vec![2, 12, 12, 15, 17, 27, 30]);
}

/// The `__<T>_WIDTH__` predefines, each the width of the target's type
/// for `T`: gcc 16 on linux-x64 (also -m32) and linux-aarch64, Apple clang
/// 21's on macos-aarch64 (which omits the SCHAR and LONG_LONG rows), and on
/// Windows the widths of badc's own LLP64 types.
#[test]
fn width_predefines_follow_the_targets_types() {
    use crate::{CodeModel, ElfClass};
    let probe = concat!(
        "w __SCHAR_WIDTH__ __SHRT_WIDTH__ __INT_WIDTH__ __LONG_WIDTH__ __LONG_LONG_WIDTH__ ",
        "__INTMAX_WIDTH__ __INTPTR_WIDTH__ __PTRDIFF_WIDTH__ __SIZE_WIDTH__ ",
        "__INT_LEAST8_WIDTH__ __INT_LEAST16_WIDTH__ __INT_LEAST32_WIDTH__ __INT_LEAST64_WIDTH__ ",
        "__INT_FAST8_WIDTH__ __INT_FAST16_WIDTH__ __INT_FAST32_WIDTH__ __INT_FAST64_WIDTH__ ",
        "__SIG_ATOMIC_WIDTH__ __WCHAR_WIDTH__ __WINT_WIDTH__\n",
    );
    let lp64 = "w 8 16 32 64 64 64 64 64 64 8 16 32 64 8 64 64 64 32 32 32";
    for (target, want) in [
        (Target::LinuxX64, lp64),
        (Target::LinuxAarch64, lp64),
        (
            Target::MacOSAarch64,
            "w 8 16 32 64 64 64 64 64 64 8 16 32 64 8 16 32 64 32 32 32",
        ),
        (
            Target::WindowsX64,
            "w 8 16 32 32 64 64 64 64 64 8 16 32 64 8 32 32 64 32 16 16",
        ),
    ] {
        let mut pp = Preprocessor::new(target.id_str(), target, "0.1.0");
        let out = pp.process(probe).expect("preprocessor failed");
        assert!(out.contains(want), "{target:?}: {out}");
    }
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.set_unit_model(ElfClass::Elf32, CodeModel::Small, false);
    let out = pp.process(probe).expect("preprocessor failed");
    let ilp32 = "w 8 16 32 32 64 64 32 32 32 8 16 32 64 8 32 32 64 32 32 32";
    assert!(out.contains(ilp32), "ILP32: {out}");
}

/// The i386 SysV ABI keeps the x87 `long double` in 12 bytes; x86-64 keeps
/// 16.
#[test]
fn i386_long_double_takes_twelve_bytes() {
    use crate::{CodeModel, ElfClass};
    let probe = "ld __SIZEOF_LONG_DOUBLE__ .\n";
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    assert!(pp.process(probe).unwrap().contains("ld 16 ."));
    let mut pp = Preprocessor::new(Target::LinuxX64.id_str(), Target::LinuxX64, "0.1.0");
    pp.set_unit_model(ElfClass::Elf32, CodeModel::Small, false);
    let out = pp.process(probe).expect("preprocessor failed");
    assert!(out.contains("ld 12 ."), "-m32: {out}");
}

/// A scratch directory holding `files`, removed when the guard drops.
struct EmbedDir(std::path::PathBuf);

impl EmbedDir {
    fn new(tag: &str, files: &[(&str, &[u8])]) -> Self {
        let dir = std::env::temp_dir().join(format!("badc_embed_{tag}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, bytes) in files {
            std::fs::write(dir.join(name), bytes).unwrap();
        }
        EmbedDir(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }
}

impl Drop for EmbedDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn embed_pp() -> Preprocessor {
    Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0")
}

/// C23 6.10.4: the directive becomes the resource's bytes as integer
/// literals; `limit` and gnu's / clang's `offset` select them, `prefix` and
/// `suffix` frame a non-empty list, `if_empty` replaces an empty one, and
/// the clauses and a pp-token operand are macro-replaced.
#[test]
#[cfg(feature = "std")]
fn embed_lists_the_selected_bytes_with_their_clauses() {
    let dir = EmbedDir::new(
        "clauses",
        &[("d.bin", b"ABC"), ("e.bin", b""), ("x.bin", &[0, 9, 255])],
    );
    let (d, e, x) = (dir.path("d.bin"), dir.path("e.bin"), dir.path("x.bin"));
    let lines = |src: String| -> Vec<String> {
        let out = embed_pp().process(&src).expect("preprocessor failed");
        let content = |l: &&str| !l.trim().is_empty() && !l.starts_with("# ");
        out.lines()
            .filter(content)
            .map(|l| l.trim().to_string())
            .collect()
    };
    assert_eq!(lines(format!("#embed \"{d}\"\n")), ["65,66,67"]);
    assert_eq!(lines(format!("#embed \"{x}\"\n")), ["0,9,255"]);
    assert_eq!(
        lines(format!(
            "#define P 7,\n#define L 2\n#embed \"{d}\" limit(L) prefix(P) suffix(,9)\n"
        )),
        ["7, 65,66 ,9"]
    );
    assert_eq!(
        lines(format!("#embed \"{d}\" gnu::offset(1) __limit__(1)\n")),
        ["66"]
    );
    assert_eq!(
        lines(format!("#embed \"{d}\" clang::offset(5)\n")),
        Vec::<String>::new()
    );
    assert_eq!(
        lines(format!("#embed \"{e}\" prefix(p) if_empty(none)\n")),
        ["none"]
    );
    assert_eq!(
        lines(format!("#define F \"{d}\"\n#embed F limit(1)\n")),
        ["65"]
    );
}

/// The directive line keeps one output line, and inside a macro's
/// argument list the bytes join the invocation.
#[test]
#[cfg(feature = "std")]
fn embed_keeps_the_line_count_and_joins_an_argument_list() {
    let dir = EmbedDir::new("lines", &[("d.bin", b"AB")]);
    let d = dir.path("d.bin");
    let src = format!("#define N(...) n(__VA_ARGS__)\nint a = N(\n#embed \"{d}\"\n);\nint b;\n");
    let out = embed_pp().process(&src).expect("preprocessor failed");
    let body: Vec<&str> = out.lines().skip_while(|l| !l.contains("int a")).collect();
    assert_eq!(body[0].trim(), "int a = n(65,66);", "{out}");
    assert_eq!(
        body.iter().position(|l| l.contains("int b")),
        Some(3),
        "{out}"
    );
}

/// `#embed "..."` searches the including file's directory, then the
/// `--embed-dir` directories; `#embed <...>` searches only the latter.
#[test]
#[cfg(feature = "std")]
fn embed_searches_the_including_directory_then_the_embed_dirs() {
    let dir = EmbedDir::new("search", &[("h.h", b"#embed \"d.bin\"\n"), ("d.bin", b"Z")]);
    let data = EmbedDir::new("search_data", &[("q.bin", b"Q")]);
    let mut pp = embed_pp();
    pp.add_search_path(dir.0.to_str().unwrap());
    let out = pp
        .process("#include \"h.h\"\n")
        .expect("preprocessor failed");
    assert!(out.lines().any(|l| l.trim() == "90"), "{out}");
    let angle = embed_pp()
        .process("#embed <q.bin>\n")
        .unwrap_err()
        .to_string();
    assert!(angle.contains("only --embed-dir"), "{angle}");
    let mut pp = embed_pp();
    pp.add_embed_path(data.0.to_str().unwrap());
    let out = pp
        .process("#embed <q.bin>\n#embed \"q.bin\"\n")
        .expect("preprocessor failed");
    assert_eq!(out.lines().filter(|l| l.trim() == "81").count(), 2, "{out}");
}

/// C23 6.10.1: `__has_embed` is `__STDC_EMBED_FOUND__`, `_EMPTY__` when
/// the parameters select no byte, and `_NOT_FOUND__` for a missing resource
/// or a parameter badc does not implement.
#[test]
#[cfg(feature = "std")]
fn has_embed_answers_found_empty_and_not_found() {
    let dir = EmbedDir::new("has", &[("d.bin", b"AB"), ("e.bin", b"")]);
    let (d, e) = (dir.path("d.bin"), dir.path("e.bin"));
    let cases = [
        (format!("\"{d}\""), "__STDC_EMBED_FOUND__"),
        (format!("\"{e}\""), "__STDC_EMBED_EMPTY__"),
        (format!("\"{d}\" limit(0)"), "__STDC_EMBED_EMPTY__"),
        (
            format!("\"{d}\" vendor::param(1)"),
            "__STDC_EMBED_NOT_FOUND__",
        ),
        (format!("\"{d}.missing\""), "__STDC_EMBED_NOT_FOUND__"),
    ];
    for (operand, want) in cases {
        let src =
            format!("#if defined(__has_embed) && __has_embed({operand}) == {want}\nyes\n#endif\n");
        let out = embed_pp().process(&src).expect("preprocessor failed");
        assert!(out.lines().any(|l| l.trim() == "yes"), "{operand}: {out}");
    }
}

/// A repeated parameter, one badc does not implement, and a missing
/// resource are errors.
#[test]
#[cfg(feature = "std")]
fn embed_rejects_what_it_cannot_honor() {
    let dir = EmbedDir::new("errors", &[("d.bin", b"A")]);
    let d = dir.path("d.bin");
    for (params, want) in [
        ("limit(1) limit(2)", "duplicate parameter `limit`"),
        (
            "vendor::param(1)",
            "unsupported #embed parameter `vendor::param`",
        ),
        ("limit", "`limit` takes a parenthesized operand"),
        ("limit(-1)", "negative"),
    ] {
        let err = embed_pp()
            .process(&format!("#embed \"{d}\" {params}\n"))
            .unwrap_err();
        assert!(err.to_string().contains(want), "{params}: {err}");
    }
    let err = embed_pp()
        .process("#embed \"no_such_resource.bin\"\n")
        .unwrap_err();
    assert!(err.to_string().contains("not found"), "{err}");
}

/// A non-directive in a group that is not skipped is an error; a skipped
/// one, `#ident` / `#sccs`, the null directive and an
/// assembler-with-cpp `#` comment are not.
#[test]
fn unknown_directive_is_an_error_where_it_is_not_skipped() {
    let err = embed_pp()
        .process("#frobnicate\nint x;\n")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("invalid preprocessing directive `#frobnicate`"),
        "{err}"
    );
    let err = embed_pp()
        .process("#define F(x) x\nint y = F(1\n#frobnicate\n);\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("`#frobnicate`"), "{err}");
    let out = embed_pp()
        .process("#if 0\n#frobnicate\n#endif\n#ident \"v1\"\n#sccs \"v2\"\n#\nint x;\n")
        .expect("preprocessor failed");
    assert!(out.contains("int x;"), "{out}");
    let mut asm = embed_pp();
    asm.set_asm_source(true);
    let out = asm
        .process("# a comment\nnop\n")
        .expect("preprocessor failed");
    assert!(out.contains("# a comment"), "{out}");
}

/// An `#include` operand that expands to no header name is an error: the
/// header it meant is not included.
#[test]
fn include_operand_expanding_to_no_header_name_is_an_error() {
    let err = embed_pp()
        .process("#define H 42\n#include H\n")
        .unwrap_err()
        .to_string();
    assert!(err.contains("not a `<header>`"), "{err}");
}

/// `__has_attribute` reports the GNU attributes the parser applies, from
/// the parser's own table: `dllimport` on the Windows targets
/// only, and neither the C23 `maybe_unused` nor the `__declspec`-only
/// `thread` and `align`.
#[test]
fn has_feature_reports_what_gcc_reports_for_what_badc_implements() {
    // gcc 16 and clang: `__has_feature` reports a C11 feature from C11 on
    // and `__has_extension` in every mode; both are operators `defined`
    // sees. Clang's nullability and C23 `c_attributes` are not badc's.
    let probe = "#if defined(__has_feature) && defined(__has_extension)\n\
                 ops\n#endif\n\
                 f __has_feature(c_alignas) __has_feature(__c_thread_local__) \
                 __has_feature(enumerator_attributes) \
                 __has_feature(attribute_deprecated_with_message)\n\
                 e __has_extension(c_alignas) __has_extension(c_static_assert)\n\
                 no __has_feature(nullability) __has_feature(c_attributes) \
                 __has_extension(gnu_asm) __has_feature(attribute_availability)\n";
    let lines = |std: &str| {
        let mut pp = Preprocessor::new("t.c", Target::LinuxX64, "0");
        pp.set_std(crate::c5::CStd::from_dialect(std).unwrap());
        let out = pp.process(probe).unwrap();
        out.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(String::from)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines("c17"), ["ops", "f 1 1 1 1", "e 1 1", "no 0 0 0 0"]);
    assert_eq!(lines("c23"), ["ops", "f 1 1 1 1", "e 1 1", "no 0 0 0 0"]);
    assert_eq!(lines("gnu89"), ["ops", "f 0 0 1 1", "e 1 1", "no 0 0 0 0"]);
    // gcc 16 on Darwin: the `availability` features badc implements.
    let probe = "__has_feature(attribute_unavailable_with_message) \
                 __has_feature(attribute_availability) \
                 __has_feature(attribute_availability_with_message) \
                 __has_feature(attribute_availability_with_replacement) \
                 __has_extension(attribute_availability_with_version_underscores) \
                 __has_feature(attribute_availability_with_strict)\n";
    let on = |target: Target| {
        let out = Preprocessor::new("t.c", target, "0")
            .process(probe)
            .unwrap();
        String::from(out.lines().last().unwrap_or_default().trim())
    };
    assert_eq!(on(Target::MacOSAarch64), "1 1 1 1 1 0");
    assert_eq!(on(Target::LinuxAarch64), "1 0 0 0 0 0");
}

/// `__has_c_attribute` (C23 6.10.1) in every mode, where gcc 16 and clang
/// define it: gcc's 202311 for a standard attribute the parser applies or
/// accepts, 0 for one it skips; `gnu::` as `__has_attribute`, without the
/// attributes only clang spells; `clang::` for those, as clang 23 has them.
#[test]
fn has_c_attribute_reports_what_the_parser_applies() {
    let probe = "#ifdef __has_c_attribute\nops\n#endif\n\
                 s __has_c_attribute(deprecated) __has_c_attribute(__fallthrough__) \
                 __has_c_attribute(_Noreturn) __has_c_attribute(nodiscard) \
                 __has_c_attribute(unsequenced)\n\
                 g __has_c_attribute(gnu::packed) __has_c_attribute(__gnu__::__packed__) \
                 __has_c_attribute(gnu::dllimport) __has_c_attribute(gnu::availability) \
                 __has_c_attribute(gnu::no_such)\n\
                 c __has_c_attribute(clang::availability) \
                 __has_c_attribute(clang::import_module) __has_c_attribute(clang::packed) \
                 __has_c_attribute(msvc::noinline)\n\
                 #if __has_c_attribute(gnu::packed) && !__has_c_attribute(bogus)\nif\n#endif\n";
    let lines = |target: Target, std: &str| {
        let mut pp = Preprocessor::new("t.c", target, "0");
        pp.set_std(crate::c5::CStd::from_dialect(std).unwrap());
        let out = pp.process(probe).unwrap();
        out.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let standard = "s 202311 202311 202311 0 0";
    for std in ["c17", "c23", "gnu89"] {
        let linux = ["ops", standard, "g 1 1 0 0 0", "c 1 0 0 0", "if"];
        assert_eq!(lines(Target::LinuxX64, std), linux, "{std}");
    }
    let windows = ["ops", standard, "g 1 1 1 0 0", "c 1 0 0 0", "if"];
    assert_eq!(lines(Target::WindowsAarch64, "c17"), windows);
    let wasm = ["ops", standard, "g 1 1 0 0 0", "c 1 1 0 0", "if"];
    assert_eq!(lines(Target::Wasm32Wasi, "c17"), wasm);
}

#[test]
fn has_attribute_reports_what_the_parser_applies() {
    let names = [
        "vector_size",
        "mode",
        "ms_abi",
        "sysv_abi",
        "selectany",
        "weak_import",
        "__packed__",
        "dllimport",
        "availability",
        "unavailable",
        "maybe_unused",
        "thread",
        "align",
        "no_such_attribute",
    ];
    let probe: String = names
        .iter()
        .map(|n| {
            format!(
                "#if __has_attribute({n})\nhas_{}\n#endif\n",
                n.trim_matches('_')
            )
        })
        .collect();
    for target in Target::ALL {
        let out = Preprocessor::new(target.id_str(), target, "0")
            .process(&probe)
            .unwrap();
        let has = |n: &str| out.lines().any(|l| l.trim() == format!("has_{n}"));
        for n in [
            "vector_size",
            "mode",
            "ms_abi",
            "sysv_abi",
            "selectany",
            "weak_import",
            "packed",
        ] {
            assert!(has(n), "{target:?}: {n}");
        }
        assert_eq!(has("dllimport"), target.is_pe(), "{target:?}");
        let mach_o = target.binary_format() == crate::badc_codegen::target::BinaryFormat::MachO;
        assert_eq!(has("availability"), mach_o, "{target:?}");
        assert!(has("unavailable"), "{target:?}");
        for n in ["maybe_unused", "thread", "align", "no_such_attribute"] {
            assert!(!has(n), "{target:?}: {n}");
        }
    }
}

/// A `<...>` header name is one token: its `//` and `/*` are characters of
/// the name in `#include`, `#include_next`, `#embed` and the `__has_include`
/// / `__has_embed` operands. Elsewhere `<` stays an
/// operator, and every scanner agrees with the reference composition.
#[test]
#[cfg(feature = "std")]
fn a_header_name_keeps_its_comment_delimiters() {
    let reference = |s: &str| strip_c_comments(&unfold_line_continuations(s));
    let kept = [
        "#include <.//b.h>\n",
        "  #  include_next <a/*b.h> // c\nint x;\n",
        "#embed <d//x.bin>\n",
        "#if __has_include(<a//b.h>) && __has_embed (<d/*x>)\n#endif\n",
        "#include \\\n<a//b.h>\n",
    ];
    for src in kept {
        let fused = unfold_and_strip(src);
        assert_eq!(fused, reference(src), "{src:?}");
        assert!(
            fused.contains("//") || fused.contains("/*"),
            "{src:?}: {fused:?}"
        );
        assert_eq!(strip_c_comments(src), strip_c_comments_ref(src), "{src:?}");
    }
    assert_eq!(
        unfold_and_strip("#include <a/*b.h> // c\n"),
        "#include <a/*b.h>  \n"
    );
    let plain = [
        "int f(int a){return a <b//c\n;}\n",
        "#define LT(a) a < b /* c */\n",
    ];
    for src in plain {
        assert_eq!(unfold_and_strip(src), reference(src), "{src:?}");
        assert!(!unfold_and_strip(src).contains("//"), "{src:?}");
    }
    let dir = EmbedDir::new("header_name", &[("b.h", b"int from_b;\n"), ("x.bin", b"Z")]);
    let mut pp = embed_pp();
    pp.add_search_path(dir.0.to_str().unwrap());
    pp.add_embed_path(dir.0.to_str().unwrap());
    let out = pp
        .process("#include <.//b.h>\n#if __has_include(<.//b.h>)\nyes\n#endif\n#embed <.//x.bin>\n")
        .expect("preprocessor failed");
    assert!(out.contains("int from_b;"), "{out}");
    assert!(out.lines().any(|l| l.trim() == "yes"), "{out}");
    assert!(out.lines().any(|l| l.trim() == "90"), "{out}");
}

/// `-mmacosx-version-min=` spells the deployment target as the SDK does:
/// `MMmmpp` from 10.10 on, `MMmp` before with the patch capped at 9.
#[test]
fn the_macos_deployment_target_is_spelled_as_clang_spells_it() {
    for (version, spelled) in [
        (None, "110000"),
        (Some(10 << 16 | 15 << 8), "101500"),
        (Some(12 << 16 | 3 << 8 | 1), "120301"),
        (Some(10 << 16 | 4 << 8 | 12), "1049"),
        (Some(11 << 16 | 15), "110015"),
    ] {
        let mut pp = Preprocessor::new("macos-aarch64", Target::MacOSAarch64, "0.1.0");
        pp.set_macos_min(version);
        for name in [
            "__ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__",
            "__ENVIRONMENT_OS_VERSION_MIN_REQUIRED__",
        ] {
            assert_eq!(
                pp.macros.get(name).map(String::as_str),
                Some(spelled),
                "{version:?}"
            );
        }
    }
}

fn supplied(pairs: &[(&str, &[u8])]) -> alloc::collections::BTreeMap<String, Vec<u8>> {
    (pairs.iter())
        .map(|(path, body)| (path.to_string(), body.to_vec()))
        .collect()
}

/// A supplied file resolves through the include search as one on disk
/// does: beside the including file, in a `-I` directory, by any spelling
/// of its path, which `#pragma once` takes as one file; `#embed` reads
/// its bytes.
#[test]
fn supplied_files_resolve_through_the_include_search() {
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.set_files(&supplied(&[
        ("lib/a.h", b"#include \"b.h\"\nint a;\n"),
        ("lib/b.h", b"#pragma once\nint b;\n"),
        ("inc/c.h", b"int c;\n"),
        ("data.bin", &[0, 255]),
    ]));
    pp.add_search_path("inc");
    let src = "#include \"lib/a.h\"\n#include \"./lib/../lib/b.h\"\n#include <c.h>\n#embed \"data.bin\"\n";
    let out = pp.process(src).expect("preprocessor failed");
    assert!(out.contains("int a;"), "{out}");
    assert_eq!(out.matches("int b;").count(), 1, "{out}");
    assert!(out.contains("int c;"), "{out}");
    assert!(out.contains("0,255"), "{out}");
}

/// A supplied file's path matches without regard to case on a Windows
/// target, whose filesystems do, and exactly elsewhere.
#[test]
fn supplied_files_match_case_where_the_target_does() {
    for (name, target, found) in [
        ("windows-x64", Target::WindowsX64, true),
        ("linux-x64", Target::LinuxX64, false),
    ] {
        let mut pp = Preprocessor::new(name, target, "0.1.0");
        pp.set_files(&supplied(&[("Inc/D.h", b"int d;\n")]));
        let out = pp.process("#include \"inc/d.h\"\n");
        assert_eq!(out.is_ok_and(|o| o.contains("int d;")), found, "{name}");
    }
}

/// Files given to `CompileOptions::with_files` reach the preprocessor.
#[test]
fn compile_options_supply_files() {
    let opts = crate::c5::compiler::CompileOptions::default()
        .with_files(supplied(&[("v.h", b"#define V 7\n")]));
    let src = String::from("#include \"v.h\"\nint x = V;\n");
    let out = crate::c5::compiler::Compiler::preprocess(src, Target::LinuxX64, opts).expect("-E");
    assert!(out.contains("int x = 7;"), "{out}");
}

/// As gcc and clang have it, a source need not be UTF-8: a byte that is not
/// is passed over in a comment and kept in a literal.
#[test]
fn a_source_in_another_encoding_keeps_the_bytes_of_its_literals() {
    let text = |bytes: &[u8]| super::source_text(bytes.to_vec());
    for (bytes, want) in [
        (&b"// caf\xe9 \"\nint a;"[..], "// caf? \"\nint a;"),
        (
            b"/* \xa9 ' */ char c = '\xe9';",
            "/* ? ' */ char c = '\\351';",
        ),
        (b"\"/* \xe9\" \"\\\"\xff\"", "\"/* \\351\" \"\\\"\\377\""),
        (b"\"\\\\\" /* \xe9 */", "\"\\\\\" /* ? */"),
        (b"1'000 /* \xe9 */ + x\xe9", "1'000 /* ? */ + x\u{fffd}"),
        (b"#error don't\n/* \xe9 */", "#error don't\n/* ? */"),
        ("\"\u{e9}\" \u{e9}".as_bytes(), "\"\u{e9}\" \u{e9}"),
        (b"\"\xc3\xa9\xe9\"", "\"\u{e9}\\351\""),
    ] {
        assert_eq!(text(bytes), want);
    }
    let mut pp = Preprocessor::new("linux-x64", Target::LinuxX64, "0.1.0");
    pp.set_files(&supplied(&[(
        "latin1.h",
        b"/* \xa9 */\n#define NAME \"caf\xe9\"\n",
    )]));
    let out = pp.process("#include \"latin1.h\"\nchar s[] = NAME;\n");
    assert!(out.expect("-E").contains("char s[] = \"caf\\351\";"));
}
