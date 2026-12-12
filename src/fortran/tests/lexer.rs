//! Source form, lexing, and preprocessing.

use super::*;

#[test]
fn lex_free_and_fixed_forms() {
    let free = r#"
        ! comment
        x = 1.0_8 + &
            2.5d-1
        h = 5HHELLO
        b = Z'FF'
        l = 1.EQ.2 .AND. 1.0.LT.2.0
    "#;
    let stmts = lex(free, SourceForm::Free).expect("free lex ok");
    assert_eq!(stmts.len(), 4);
    assert!(
        stmts[1]
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::StringLit { value, .. } if value == "HELLO"))
    );
    assert!(
        stmts[2]
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::BozLit { radix: 16, digits } if digits.eq_ignore_ascii_case("FF")))
    );

    let fixed = concat!(
        "C     Fixed-form comment\n",
        "   10 X = 1.0 +\n",
        "     &    2.0\n",
        "      END\n"
    );
    let fstmts = lex(fixed, SourceForm::Fixed { line_length: 72 }).expect("fixed lex ok");
    assert_eq!(fstmts.len(), 2);
    assert_eq!(fstmts[0].label, Some(10));
}

#[test]
fn preprocess_cpp_and_fortran_include() {
    let mut includes = BTreeMap::new();
    includes.insert(
        String::from("consts.inc"),
        String::from("integer, parameter :: K = 21\n"),
    );
    let mut defines = BTreeMap::new();
    defines.insert(String::from("DOUBLE_IT"), String::from("1"));
    let src = r#"
        program p
          include 'consts.inc'
#ifdef DOUBLE_IT
          integer :: ans = K * 2
#else
          integer :: ans = K
#endif
          stop ans
        end program p
    "#;
    let opts = PreprocessOptions {
        enable_cpp: true,
        defines,
        include_files: includes,
        form: SourceForm::Free,
    };
    let out = preprocess(src, &opts).expect("pp ok");
    assert!(out.contains("K = 21"));
    assert!(out.contains("K * 2"));
    assert!(!out.contains("ans = K\n"));
}

#[test]
#[cfg(feature = "std")]
fn cpp_block_comments_removed_and_concatenation_kept() {
    // C `/* ... */` comments are removed in cpp-preprocessed source and `//` stays.
    let cpp_src = "/* header\n   comment */\n#define VAL 40 /* inline */\nprogram p_cpp\n  character(len=2) :: s\n  s = 'a' // 'b'\n  if (s /= 'ab') stop 1\n  stop VAL + 23\nend program p_cpp\n";
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let expanded = preprocess(cpp_src, &pp_opts).expect("cpp preprocess");
    assert_eq!(run_all(&expanded), 63);
}

#[test]
fn cpp_self_referential_and_mutually_recursive_macros_terminate() {
    let self_rec = "#define A A + 1\n#define X Y\n#define Y X\ninteger :: v = A\n";
    let pp = preprocess(
        self_rec,
        &PreprocessOptions {
            enable_cpp: true,
            ..PreprocessOptions::default()
        },
    )
    .expect("recursive macros must terminate without overflow");
    assert!(pp.contains("A + 1"));
}

#[test]
fn cpp_skips_fixed_form_comment_lines() {
    let fixed_cpp = "#define FOO 999\nC FOO comment\n      integer :: k\n      k = FOO\n";
    let pp_fixed = preprocess(
        fixed_cpp,
        &PreprocessOptions {
            enable_cpp: true,
            form: SourceForm::Fixed { line_length: 72 },
            ..PreprocessOptions::default()
        },
    )
    .expect("fixed-form preprocess");
    assert!(pp_fixed.contains("C FOO comment"));
    assert!(pp_fixed.contains("k = 999"));
}

#[test]
fn lex_non_ascii_utf8_in_comments_and_literals() {
    let utf8_src = "program u\n  ! caf\u{00E9} comment\n  character(len=5) :: s = 'caf\u{00E9}'\nend program u\n";
    let stmts = lex(utf8_src, SourceForm::Free).expect("utf-8 lex");
    assert!(stmts.iter().any(|s| {
        s.tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StringLit { .. }))
    }));
}

#[test]
fn lex_rejects_oversized_hollerith_count_and_stray_period() {
    // Errors are returned without a hang or an allocation of the Hollerith count.
    assert!(
        lex(
            "      x = 999999999999Habc\n",
            SourceForm::Fixed { line_length: 72 }
        )
        .is_err()
    );
    assert!(lex("x = .\n", SourceForm::Free).is_err());
}

#[test]
#[cfg(feature = "std")]
fn cpp_keeps_concatenation_exponents_and_quotes_in_macro_arguments() {
    // Fortran `//` and exponents survive expansion, macro arguments nest, doubled quotes
    // stay in arguments, and `#if` evaluates bitwise operators, comments, and function-like macros.
    let pp_src = r#"
#define E 999
#define SQR(x) ((x) * (x))
#define CAT(a, b) a // b /* block comment in macro */
#define PICK(a, b) a
#define ADD2(x, y) ((x) + (y))
#if (ADD2(1, 2) << 2) == 12 && (~0 & 3) == 3 && (5 ^ 3) == 6 /* comment */ // line
program pp_check
  implicit none
  real(8) :: r
  character(len=5) :: s
  character(len=3) :: q
  integer :: n, a_1h, b
  r = 1.0E-5
  s = CAT('ab', 'cde')
  q = PICK('x''y', 'z')
  n = SQR(SQR(3))
  a_1h = 7; b = 8
  if (abs(r - 1.0d-5) > 1.0d-12) stop 1
  if (s /= 'abcde') stop 2
  if (q /= "x'y") stop 3
  if (n /= 81) stop 4
  if (a_1h + b /= 15) stop 5
  stop 55
end program pp_check
#else
program pp_check
  stop 99
end program pp_check
#endif
"#;
    let pp_opts = CompileOptions {
        enable_cpp: true,
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(pp_src, &pp_opts), 55);
}

#[test]
fn cpp_strips_byte_order_mark_and_accepts_integer_suffixes() {
    let pp_src = "\u{FEFF}#if 1L + 0x10 == 17ULL\ninteger, parameter :: ok = 1\n#else\ninteger, parameter :: ok = 0\n#endif\n";
    let pp = preprocess(pp_src, &PreprocessOptions::default()).expect("pp ok");
    assert!(pp.contains("ok = 1"), "unexpected pp:\n{pp}");
    assert!(!pp.starts_with('\u{FEFF}'));
}

#[test]
#[cfg(feature = "std")]
fn fixed_form_cpp_continuation_string_and_include() {
    // A column-6 `!` continuation, a continued string that keeps macro names unexpanded,
    // and INCLUDE with columns 1-6 blank.
    let mut files = BTreeMap::new();
    files.insert(String::from("inc_val.fi"), String::from("      IV = 77\n"));
    let fixed_src = concat!(
        "#define FOO 99\n",
        "      PROGRAM PPFIX\n",
        "      INTEGER IV, X\n",
        "      CHARACTER*80 S\n",
        "      INCLUDE 'inc_val.fi'\n",
        "      X = 1 +\n",
        "     !    FOO\n",
        "      S = 'A ' // 'FOO\n",
        "     & FOO'\n",
        "      IF (IV .NE. 77) STOP 1\n",
        "      IF (X .NE. 100) STOP 2\n",
        "      IF (S(1:5) .NE. 'A FOO' .OR. TRIM(ADJUSTL(S(6:))) .NE. 'FOO') STOP 3\n",
        "      STOP 82\n",
        "      END\n",
    );
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        defines: BTreeMap::new(),
        include_files: files,
        form: SourceForm::Fixed { line_length: 72 },
    };
    let pp = preprocess(fixed_src, &pp_opts).expect("preprocess fixed-form");
    assert!(
        !pp.contains("99'"),
        "macro expanded inside continued string:\n{pp}"
    );
    assert_eq!(run_fixed(&pp), 82);
}

#[test]
#[cfg(feature = "std")]
fn free_form_cpp_leaves_continued_string_unexpanded() {
    let free_pp_src = concat!(
        "#define BAR 777\n",
        "program free_cpp\n",
        "  character(len=10) :: s\n",
        "  s = 'BAR&\n",
        "      & BAR'\n",
        "  if (s /= 'BAR BAR   ') stop 1\n",
        "  stop 85\n",
        "end program free_cpp\n",
    );
    let free_pp = preprocess(
        free_pp_src,
        &PreprocessOptions {
            enable_cpp: true,
            defines: BTreeMap::new(),
            include_files: BTreeMap::new(),
            form: SourceForm::Free,
        },
    )
    .expect("preprocess free-form");
    assert_eq!(run_all(&free_pp), 85);
}

#[test]
fn cpp_unterminated_conditional_reports_source_span() {
    let bad_pp = "integer :: a\n#ifdef FOO\ninteger :: x\n";
    let pp_errs = preprocess(
        bad_pp,
        &PreprocessOptions {
            enable_cpp: true,
            ..PreprocessOptions::default()
        },
    )
    .unwrap_err();
    assert!(
        pp_errs[0].span.start > 0 && pp_errs[0].span.end > pp_errs[0].span.start,
        "expected real source span on unterminated #ifdef, got {:?}",
        pp_errs[0].span
    );
}

#[test]
fn fixed_form_truncates_past_column_72_before_macro_expansion() {
    let fixed_macro_src = concat!(
        "#define VAL 42\n",
        "      PROGRAM P\n",
        "      INTEGER K\n",
        "      K = VAL                                                           VAL_IN_COL73\n",
        "      IF (K .NE. 42) STOP 1\n",
        "      STOP 15\n",
        "      END\n",
    );
    let pp_fixed = preprocess(
        fixed_macro_src,
        &PreprocessOptions {
            enable_cpp: true,
            form: SourceForm::Fixed { line_length: 72 },
            ..PreprocessOptions::default()
        },
    )
    .expect("fixed preprocess");
    assert!(!pp_fixed.contains("VAL_IN_COL73"));
}

#[test]
fn include_names_follow_backslash_continuation() {
    let cont_inc = "#include \\\n  \"hdr.inc\"\n";
    let incs = crate::fortran::preprocess::collect_include_names(cont_inc, SourceForm::Free, true);
    assert_eq!(incs, alloc::vec![alloc::string::String::from("hdr.inc")]);
}

#[test]
#[cfg(feature = "std")]
fn fixed_form_cpp_after_unmatched_quote_in_comment_and_tab_continuation() {
    // An indented `!` comment with an unmatched quote, a blank line past column 72, and a DEC
    // tab continuation do not stop `#define` expansion on later lines.
    let fixed_src = concat!(
        "#define TAG 17\n",
        "      program cpp_fix\n",
        "      integer :: x, s\n",
        "      s = 0\n",
        "      ! 'unclosed quote in indented comment\n",
        "                                                                        'col73\n",
        "      x = 1\n",
        "\t1 + TAG\n",
        "      do 10 concurrent (i = 1:4)\n",
        "        s = s + i\n",
        "   10 continue\n",
        "      if (x /= 18 .or. s /= 10) stop 1\n",
        "      stop 61\n",
        "      end program cpp_fix\n",
    );
    let mut fixed_opts = CompileOptions::default().with_form(SourceForm::Fixed { line_length: 72 });
    fixed_opts.enable_cpp = true;
    assert_eq!(run_all_opts(fixed_src, &fixed_opts), 61);
}

#[test]
fn cpp_exponential_macro_expansion_hits_size_limit() {
    let blowup = concat!(
        "#define D(x) x x x x\n",
        "#define E(x) D(D(D(D(x))))\n",
        "#define F(x) E(E(E(x)))\n",
        "integer :: F(a)\n",
    );
    let pp_err = preprocess(
        blowup,
        &PreprocessOptions {
            enable_cpp: true,
            ..Default::default()
        },
    )
    .expect_err("exponential macro expansion must fail with size limit error");
    assert!(
        pp_err.iter().any(|d| d.phase == Phase::Preprocess),
        "expected Phase::Preprocess diagnostic, got {pp_err:?}"
    );
}

#[test]
fn cpp_if_expression_token_overflow_rejected() {
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let tok_overflow = concat!(
        "#define A0 1+1\n",
        "#define A1 A0+A0\n",
        "#define A2 A1+A1\n",
        "#define A3 A2+A2\n",
        "#define A4 A3+A3\n",
        "#define A5 A4+A4\n",
        "#define A6 A5+A5\n",
        "#define A7 A6+A6\n",
        "#define A8 A7+A7\n",
        "#define A9 A8+A8\n",
        "#define A10 A9+A9\n",
        "#define A11 A10+A10\n",
        "#define A12 A11+A11\n",
        "#define A13 A12+A12\n",
        "#define A14 A13+A13\n",
        "#if (A14) == 0\n",
        "integer :: x\n",
        "#endif\n",
    );
    let err = preprocess(tok_overflow, &pp_opts)
        .expect_err("#if token overflow must fail instead of evaluating to 0");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));
}

#[test]
fn cpp_zero_output_macro_bomb_hits_step_limit() {
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let zero_exp = concat!(
        "#define F0()\n",
        "#define F1() F0() F0()\n",
        "#define F2() F1() F1()\n",
        "#define F3() F2() F2()\n",
        "#define F4() F3() F3()\n",
        "#define F5() F4() F4()\n",
        "#define F6() F5() F5()\n",
        "#define F7() F6() F6()\n",
        "#define F8() F7() F7()\n",
        "#define F9() F8() F8()\n",
        "#define F10() F9() F9()\n",
        "#define F11() F10() F10()\n",
        "#define F12() F11() F11()\n",
        "#define F13() F12() F12()\n",
        "#define F14() F13() F13()\n",
        "#define F15() F14() F14()\n",
        "#define F16() F15() F15()\n",
        "#define F17() F16() F16()\n",
        "#define F18() F17() F17()\n",
        "F18()\n",
    );
    let err = preprocess(zero_exp, &pp_opts).expect_err("zero-output macro bomb must hit step cap");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));
}

#[test]
fn cpp_unused_macro_arguments_not_expanded() {
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let mut drop_src = String::from(concat!(
        "#define A0 xxxxxxxxxxxxxxxx\n",
        "#define A1 A0 A0 A0 A0\n",
        "#define A2 A1 A1 A1 A1\n",
        "#define A3 A2 A2 A2 A2\n",
        "#define A4 A3 A3 A3 A3\n",
        "#define A5 A4 A4 A4 A4\n",
        "#define DROP(a) 1\n",
        "integer :: v = DROP(",
    ));
    for i in 0..400 {
        if i > 0 {
            drop_src.push(',');
        }
        drop_src.push_str("A5");
    }
    drop_src.push_str(")\n");
    let dropped = preprocess(&drop_src, &pp_opts)
        .expect("unused excess macro args must not be expanded or OOM");
    assert_eq!(dropped.trim(), "integer :: v = 1");
}

#[test]
fn cpp_expanded_argument_budget_enforced() {
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let mut drop_used = String::from(concat!(
        "#define B0 xxxxxxxxxxxxxxxx\n",
        "#define B1 B0 B0 B0 B0\n",
        "#define B2 B1 B1 B1 B1\n",
        "#define B3 B2 B2 B2 B2\n",
        "#define B4 B3 B3 B3 B3\n",
        "#define B5 B4 B4 B4 B4\n",
        "#define B6 B5 B5 B5 B5\n",
        "#define KEEP(",
    ));
    for i in 0..80 {
        if i > 0 {
            drop_used.push(',');
        }
        drop_used.push_str(&alloc::format!("p{i}"));
    }
    drop_used.push_str(") 1\ninteger :: v = KEEP(");
    for i in 0..80 {
        if i > 0 {
            drop_used.push(',');
        }
        drop_used.push_str("B6");
    }
    drop_used.push_str(")\n");
    let err = preprocess(&drop_used, &pp_opts)
        .expect_err("cumulative expanded macro args exceeding budget must fail");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));
}

#[test]
fn self_including_file_fails_fast() {
    let mut inc_map = BTreeMap::new();
    inc_map.insert(
        String::from("a.inc"),
        String::from("include 'a.inc'\ninclude 'a.inc'\n"),
    );
    let inc_err = preprocess(
        "include 'a.inc'\n",
        &PreprocessOptions {
            enable_cpp: false,
            include_files: inc_map,
            ..Default::default()
        },
    )
    .expect_err("exponential INCLUDE bomb must fail fast");
    assert!(inc_err.iter().any(|d| d.phase == Phase::Preprocess));
}

#[test]
fn cpp_output_size_limit_across_lines() {
    let mut multi_oom = String::from(concat!(
        "#define M0 xxxxxxxxxxxxxxxx\n",
        "#define M1 M0 M0 M0 M0\n",
        "#define M2 M1 M1 M1 M1\n",
        "#define M3 M2 M2 M2 M2\n",
        "#define M4 M3 M3 M3 M3\n",
        "#define M5 M4 M4 M4 M4\n",
        "#define M6 M5 M5 M5 M5\n",
        "#define M7 M6 M6 M6 M6\n",
    ));
    for _ in 0..120 {
        multi_oom.push_str("integer :: v = M7\n");
    }
    let oom_err = preprocess(
        &multi_oom,
        &PreprocessOptions {
            enable_cpp: true,
            ..Default::default()
        },
    )
    .expect_err("multi-line macro output exceeding TU cap must fail");
    assert!(oom_err.iter().any(|d| d.phase == Phase::Preprocess));
}

#[test]
#[cfg(feature = "std")]
fn cpp_if_with_empty_macros_octal_and_unsigned_literals() {
    let cpp_if_src = concat!(
        "#define PREFIX\n",
        "#define NOOP\n",
        "program p\n",
        "#if PREFIX (1 == 1) && (1 + NOOP 2 == 3) && (010 == 8) && (0xFFFFFFFFFFFFFFFFU != 0)\n",
        "  integer, parameter :: ok = 91\n",
        "#else\n",
        "  integer, parameter :: ok = 0\n",
        "#endif\n",
        "  stop ok\n",
        "end program p\n",
    );
    let cpp_opts = CompileOptions {
        enable_cpp: true,
        ..Default::default()
    };
    assert_eq!(run_all_opts(cpp_if_src, &cpp_opts), 91);
}

#[test]
fn include_bomb_in_false_conditional_hits_byte_limit() {
    let mut bomb_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let mut leaf = String::from("#if 0\n");
    for _ in 0..4096 {
        leaf.push_str("x\n");
    }
    leaf.push_str("#endif\n");
    bomb_opts.include_files.insert(String::from("b0.h"), leaf);
    for lv in 1..=9 {
        let prev = alloc::format!("b{}.h", lv - 1);
        let body = alloc::format!(
            "#include \"{prev}\"\n#include \"{prev}\"\n#include \"{prev}\"\n#include \"{prev}\"\n"
        );
        bomb_opts
            .include_files
            .insert(alloc::format!("b{lv}.h"), body);
    }
    let err = preprocess("#include \"b9.h\"\n", &bomb_opts)
        .expect_err("#if 0 include bomb must enforce byte cap");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));
}

#[test]
fn fixed_form_include_after_spaces_and_tab() {
    let mut tab_inc_opts = PreprocessOptions {
        form: SourceForm::Fixed { line_length: 72 },
        ..Default::default()
    };
    tab_inc_opts.include_files.insert(
        String::from("inc_tab.fi"),
        String::from("      INTEGER :: KTAB\n      KTAB = 7\n"),
    );
    let tab_inc_out = preprocess("  \tINCLUDE 'inc_tab.fi'\n", &tab_inc_opts)
        .expect("fixed-form spaces+tab INCLUDE must expand");
    assert!(tab_inc_out.contains("KTAB = 7"));
}

#[test]
fn fixed_form_type_star_length_and_do_label_not_hollerith() {
    let fixed_src = concat!(
        "      PROGRAM TYPESTAR\n",
        "      REAL*8HEIGHT\n",
        "      INTEGER*4H\n",
        "      CHARACTER*4HELP\n",
        "      INTEGER S, X\n",
        "      HEIGHT = 2.5D0\n",
        "      H = 3\n",
        "      HELP = 'ABCD'\n",
        "      S = 0\n",
        "      OUTER: DO 10 H = 1, 2\n",
        "        S = S + H\n",
        "   10 CONTINUE\n",
        "      X = 1; DO 20 H = 1, 3\n",
        "        S = S + H\n",
        "   20 CONTINUE\n",
        "      IF (HEIGHT .NE. 2.5D0 .OR. HELP .NE. 'ABCD') STOP 1\n",
        "      IF (S .NE. 9) STOP 2\n",
        "      STOP 101\n",
        "      END\n",
    );
    let fixed_stmts = lex(fixed_src, SourceForm::Fixed { line_length: 72 })
        .expect("fixed-form type*k and labeled DO must not mis-lex Hollerith");
    assert!(
        fixed_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Ident(s) if s == "height"))),
        "REAL*8HEIGHT must lex HEIGHT as identifier"
    );
    assert!(
        fixed_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Ident(s) if s == "help"))),
        "CHARACTER*4HELP must lex HELP as identifier"
    );
    let fixed_no_hollerith = concat!(
        "      PROGRAM DOLABEL\n",
        "      INTEGER X, H\n",
        "      X = 0\n",
        "      OUTER: DO 10H = 1, 2\n",
        "        X = X + 1\n",
        "   10 CONTINUE\n",
        "      END\n",
    );
    let f2_stmts = lex(fixed_no_hollerith, SourceForm::Fixed { line_length: 72 })
        .expect("labeled DO 10H must not lex 10H as Hollerith");
    assert!(
        !f2_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StringLit { .. }))),
        "labeled DO 10H must not produce StringLit Hollerith token"
    );
    let fixed_semi_do = "      X = 1; DO 10H = 1, 2\n";
    let f3_stmts = lex(fixed_semi_do, SourceForm::Fixed { line_length: 72 })
        .expect("semicolon-separated DO 10H must not lex 10H as Hollerith");
    assert!(
        !f3_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StringLit { .. }))),
        "semicolon-separated DO 10H must not produce StringLit Hollerith token"
    );
}
