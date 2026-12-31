use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::diag::{Code, Level};

use super::*;

fn lex_kinds(src: &str, dialect: Dialect) -> Vec<TokenKind> {
    let out = lex(src, dialect);
    assert!(
        out.errors.is_empty(),
        "unexpected lex errors: {:?}",
        out.errors
    );
    out.tokens.into_iter().map(|t| t.kind).collect()
}

fn parse_ok(src: &str) -> CompilationUnit {
    parse(src).unwrap_or_else(|errs| panic!("expected ok parse, got errors: {errs:?}"))
}

fn parse_pim_ok(src: &str) -> CompilationUnit {
    parse_with_options(src, ParseOptions::pim())
        .unwrap_or_else(|errs| panic!("expected ok PIM parse, got errors: {errs:?}"))
}

fn parse_expr_dump(expr_src: &str) -> String {
    let src = format!("MODULE T; CONST X = {expr_src}; END T.");
    let unit = parse_ok(&src);
    let dumped = dump_ast(&unit);
    let line = dumped
        .lines()
        .find(|l| l.trim_start().starts_with("(const X "))
        .expect("const X line");
    let trimmed = line.trim();
    String::from(&trimmed["(const X ".len()..trimmed.len() - 1])
}

#[test]
fn lex_keywords_pim_vs_iso() {
    let pim_words = "AND ARRAY BEGIN BY CASE CONST DEFINITION DIV DO ELSE ELSIF END \
        EXIT EXPORT FOR FROM IF IMPLEMENTATION IMPORT IN LOOP MOD MODULE NOT OF OR \
        POINTER PROCEDURE QUALIFIED RECORD REPEAT RETURN SET THEN TO TYPE UNTIL VAR WHILE WITH";
    let pim_kinds = lex_kinds(pim_words, Dialect::Pim);
    assert_eq!(pim_kinds.len(), 41);
    assert!(!pim_kinds.contains(&TokenKind::Ident));
    assert_eq!(pim_kinds.last(), Some(&TokenKind::Eof));

    let iso_only = "EXCEPT FINALLY FORWARD PACKEDSET REM RETRY";
    let as_iso = lex_kinds(iso_only, Dialect::Iso);
    assert_eq!(
        as_iso,
        alloc::vec![
            TokenKind::Except,
            TokenKind::Finally,
            TokenKind::Forward,
            TokenKind::PackedSet,
            TokenKind::Rem,
            TokenKind::Retry,
            TokenKind::Eof,
        ]
    );
    let as_pim = lex_kinds(iso_only, Dialect::Pim);
    assert_eq!(
        as_pim,
        alloc::vec![
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lex_case_sensitivity_and_underscores() {
    assert_eq!(
        lex_kinds("MODULE module Module _lead a_b_1", Dialect::Iso),
        alloc::vec![
            TokenKind::Module,
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Ident,
            TokenKind::Eof,
        ]
    );
    // GNU Modula-2 reads underscores in PIM identifiers too.
    assert_eq!(
        lex_kinds("a_b_c __LINE__", Dialect::Pim),
        alloc::vec![TokenKind::Ident, TokenKind::Ident, TokenKind::Eof]
    );
}

#[test]
fn lex_numbers_chars_and_subrange() {
    use crate::badc_codegen::softfloat::{F128, Format};
    let real = |s| TokenKind::RealLit(F128::from_decimal(s, Format::F128).unwrap());
    let src = "0 42 18446744073709551615 0B 10B 377B 0H 0FFH 0BH 0CH 10BH 10CH 0C 12C 377C \
               0.0 1. 1.E5 1.E+5 1.E-5 2.5 1..10";
    let kinds = lex_kinds(src, Dialect::Iso);
    assert_eq!(
        kinds,
        alloc::vec![
            TokenKind::IntLit {
                value: 0,
                radix: IntRadix::Decimal
            },
            TokenKind::IntLit {
                value: 42,
                radix: IntRadix::Decimal
            },
            TokenKind::IntLit {
                value: u64::MAX as u128,
                radix: IntRadix::Decimal
            },
            TokenKind::IntLit {
                value: 0,
                radix: IntRadix::Octal
            },
            TokenKind::IntLit {
                value: 8,
                radix: IntRadix::Octal
            },
            TokenKind::IntLit {
                value: 255,
                radix: IntRadix::Octal
            },
            TokenKind::IntLit {
                value: 0,
                radix: IntRadix::Hex
            },
            TokenKind::IntLit {
                value: 0xFF,
                radix: IntRadix::Hex
            },
            TokenKind::IntLit {
                value: 0x0B,
                radix: IntRadix::Hex
            },
            TokenKind::IntLit {
                value: 0x0C,
                radix: IntRadix::Hex
            },
            TokenKind::IntLit {
                value: 0x10B,
                radix: IntRadix::Hex
            },
            TokenKind::IntLit {
                value: 0x10C,
                radix: IntRadix::Hex
            },
            TokenKind::CharLit(0),
            TokenKind::CharLit(10),
            TokenKind::CharLit(255),
            real("0.0"),
            real("1.0"),
            real("1e5"),
            real("1e5"),
            real("1e-5"),
            real("2.5"),
            TokenKind::IntLit {
                value: 1,
                radix: IntRadix::Decimal
            },
            TokenKind::DotDot,
            TokenKind::IntLit {
                value: 10,
                radix: IntRadix::Decimal
            },
            TokenKind::Eof,
        ]
    );
}

#[test]
fn gm2_binary_literals_keep_hex_digits_and_diagnose_bad_input() {
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        assert_eq!(
            lex_kinds("0A 101A 01AH 010B", dialect),
            alloc::vec![
                TokenKind::IntLit {
                    value: 0,
                    radix: IntRadix::Binary
                },
                TokenKind::IntLit {
                    value: 5,
                    radix: IntRadix::Binary
                },
                TokenKind::IntLit {
                    value: 26,
                    radix: IntRadix::Hex
                },
                TokenKind::IntLit {
                    value: 8,
                    radix: IntRadix::Octal
                },
                TokenKind::Eof,
            ]
        );
        let bad = lex("102A", dialect);
        assert_eq!(bad.errors.len(), 1);
        assert!(bad.errors[0].message.contains("invalid digit in binary"));
        let huge = lex(&format!("{}A", "1".repeat(129)), dialect);
        assert_eq!(huge.errors.len(), 1);
        assert!(
            huge.errors[0]
                .message
                .contains("binary integer literal out of range")
        );
        let src = "MODULE M; CONST n = 0101A; END M.";
        let unit = parse_with_options(
            src,
            ParseOptions {
                dialect,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(dump_ast(&unit).contains("(const n 101A)"));
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        assert!(!lex("0101A", dialect).errors.is_empty());
    }
}

#[test]
fn lex_strings_no_escapes() {
    let src = r#"MODULE S; CONST A = ""; B = ''; C = 'a"b'; D = "a'b"; E = '\n\\'; END S."#;
    let unit = parse_ok(src);
    let UnitKind::Program(m) = &unit.kind else {
        panic!("expected program");
    };
    let expected = ["", "", "a\"b", "a'b", "\\n\\\\"];
    assert_eq!(m.block.decls.len(), expected.len());
    for (&did, exp) in m.block.decls.iter().zip(expected) {
        let DeclKind::Const(c) = &unit.decl(did).kind else {
            panic!("expected const");
        };
        let ExprKind::String { value, .. } = &unit.expr(c.value).kind else {
            panic!("expected string");
        };
        assert_eq!(value, exp.as_bytes());
    }
}

#[test]
fn lex_nested_comments_and_pragmas() {
    let src = "(**) (***) (* outer (* inner 'don't (* 3 *) *) still *) \
               <* ALIGN = 8 *> <**> <***> MODULE (* mid *) M; END M.";
    let out = lex(src, Dialect::Iso);
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!(out.pragmas.len(), 3);
    assert_eq!(out.pragmas[0].text, " ALIGN = 8 ");
    assert_eq!(out.pragmas[1].text, "");
    assert_eq!(out.pragmas[2].text, "*");
    let kinds: Vec<_> = out.tokens.iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds,
        alloc::vec![
            TokenKind::Module,
            TokenKind::Ident,
            TokenKind::Semicolon,
            TokenKind::End,
            TokenKind::Ident,
            TokenKind::Dot,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lex_alternative_tokens() {
    assert_eq!(
        lex_kinds("& ~ <> ! @ (: :) (! !)", Dialect::Iso),
        alloc::vec![
            TokenKind::And,
            TokenKind::Not,
            TokenKind::Ne,
            TokenKind::Bar,
            TokenKind::Caret,
            TokenKind::LBracket,
            TokenKind::RBracket,
            TokenKind::LBrace,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
    assert_eq!(
        lex_kinds("& ~ <>", Dialect::Pim),
        alloc::vec![
            TokenKind::And,
            TokenKind::Not,
            TokenKind::Ne,
            TokenKind::Eof
        ]
    );
    let pim_alt = lex("! @", Dialect::Pim);
    assert_eq!(pim_alt.errors.len(), 2);
    assert!(pim_alt.errors.iter().all(|e| e.kind == ErrorKind::Dialect));
}

#[test]
fn lex_error_cases() {
    for bad in [
        "\"unterminated\n",
        "'eof",
        "(* unterminated (* nested *)",
        "(*)",
        "<* unterminated",
        "8B",
        "9C",
        "0AB",
        "0AC",
        "0FF",
        "12A",
        "1.0e5",
        "1.0E+",
        "1.0E99999",
        "999999999999999999999999999999999999999999",
        "$",
    ] {
        let out = lex(bad, Dialect::Iso);
        assert!(
            !out.errors.is_empty(),
            "expected lex error for input `{bad}`"
        );
    }
}

#[test]
fn parse_minimal_units() {
    let u1 = parse_ok("MODULE Empty; END Empty.");
    assert!(matches!(u1.kind, UnitKind::Program(_)));
    assert_eq!(u1.module_name().name, "Empty");

    let u2 = parse_ok("DEFINITION MODULE EmptyDef; END EmptyDef.");
    assert!(matches!(u2.kind, UnitKind::Definition(_)));
    assert_eq!(u2.module_name().name, "EmptyDef");

    let u3 = parse_ok("IMPLEMENTATION MODULE EmptyImpl; END EmptyImpl.");
    assert!(matches!(u3.kind, UnitKind::Implementation(_)));
    assert_eq!(u3.module_name().name, "EmptyImpl");
}

#[test]
fn parse_definition_module_opaque_and_pim2_export() {
    let def_iso = "
DEFINITION MODULE Dict;
IMPORT KeyMod;
FROM Alloc IMPORT Pool;

CONST MaxEntries = 1024;

TYPE
  Table;
  Entry = RECORD
    key: KeyMod.Key;
    val: INTEGER;
  END;

VAR
  DefaultPool: Pool;

PROCEDURE Create(VAR t: Table; p: Pool): BOOLEAN;
PROCEDURE Lookup(t: Table; k: ARRAY OF CHAR): INTEGER;
PROCEDURE Reset;
END Dict.
";
    let unit = parse_ok(def_iso);
    let UnitKind::Definition(d) = &unit.kind else {
        panic!("expected definition module");
    };
    assert_eq!(d.imports.len(), 2);
    assert!(d.imports[0].from.is_none());
    assert_eq!(d.imports[1].from.as_ref().unwrap().name, "Alloc");
    assert_eq!(d.decls.len(), 7);
    let DeclKind::Type(opaque) = &unit.decl(d.decls[1]).kind else {
        panic!("expected type decl");
    };
    assert_eq!(opaque.name.name, "Table");
    assert!(opaque.ty.is_none());

    let def_pim2 = "
DEFINITION MODULE Legacy;
EXPORT QUALIFIED Foo, Bar;
TYPE Foo;
PROCEDURE Bar;
END Legacy.
";
    let pim_unit = parse_pim_ok(def_pim2);
    let UnitKind::Definition(pm) = &pim_unit.kind else {
        panic!("expected definition module");
    };
    let exp = pm.export.as_ref().expect("PIM2 export");
    assert!(exp.qualified);
    assert_eq!(exp.names.len(), 2);

    let iso_err = parse(def_pim2).unwrap_err();
    assert!(iso_err.iter().any(|e| e.kind == ErrorKind::Dialect));
}

#[test]
fn parse_opaque_type_rejected_in_implementation() {
    let errs = parse("IMPLEMENTATION MODULE M; TYPE Opaque; END M.").unwrap_err();
    assert!(!errs.is_empty());
}

#[test]
fn parse_expression_precedence() {
    assert_eq!(parse_expr_dump("a + b * c"), "(+ a (* b c))");
    assert_eq!(parse_expr_dump("a - b - c"), "(- (- a b) c)");
    assert_eq!(parse_expr_dump("a OR b AND c"), "(OR a (AND b c))");
    assert_eq!(parse_expr_dump("NOT a AND b"), "(AND (NOT a) b)");
    assert_eq!(parse_expr_dump("NOT NOT a"), "(NOT (NOT a))");
    assert_eq!(parse_expr_dump("-a + b"), "(+ (- a) b)");
    assert_eq!(parse_expr_dump("-a * b"), "(- (* a b))");
    assert_eq!(parse_expr_dump("+a - b"), "(- (+ a) b)");
    assert_eq!(
        parse_expr_dump("a DIV b MOD c REM d"),
        "(REM (MOD (DIV a b) c) d)"
    );
    assert_eq!(
        parse_expr_dump("(a < b) AND (c <= d)"),
        "(AND (paren (< a b)) (paren (<= c d)))"
    );
    assert_eq!(parse_expr_dump("x IN {1, 3..5}"), "(IN x (ctor {1, 3..5}))");
    assert_eq!(parse_expr_dump("f(x, (x))"), "(call f x (paren x))");

    assert!(parse("MODULE T; CONST X = a < b < c; END T.").is_err());
    assert!(parse("MODULE T; CONST X = a < b AND c < d; END T.").is_err());
    assert!(parse("MODULE T; CONST X = a * -b; END T.").is_err());
    assert!(parse("MODULE T; CONST X = --a; END T.").is_err());
}

#[test]
fn parse_constructors_and_dialects() {
    assert_eq!(parse_expr_dump("{}"), "(ctor {})");
    assert_eq!(
        parse_expr_dump("M.Flags{M.R, M.W..M.X}"),
        "(ctor M.Flags {M.R, M.W..M.X})"
    );
    assert_eq!(parse_expr_dump("Arr{0 BY 16}"), "(ctor Arr {0 BY 16})");
    assert_eq!(
        parse_expr_dump("Mat{Row{0 BY 4} BY 4}"),
        "(ctor Mat {(ctor Row {0 BY 4}) BY 4})"
    );
    assert_eq!(parse_expr_dump("(! 1, 2..4 !)"), "(ctor {1, 2..4})");

    let pim_by = parse_with_options(
        "MODULE T; CONST A = Arr{0 BY 4}; END T.",
        ParseOptions::pim(),
    )
    .unwrap_err();
    assert!(pim_by.iter().any(|e| e.kind == ErrorKind::Dialect));

    let bad_ctor = parse("MODULE T; CONST X = a[0]{1}; END T.").unwrap_err();
    assert!(
        bad_ctor
            .iter()
            .any(|e| e.message.contains("qualified identifier"))
    );
}

#[test]
fn parse_all_types_and_variants() {
    let src = "
MODULE Types;
TYPE
  Color = (Red, Green, Blue);
  Byte = [0..255];
  SmallCard = CARDINAL[0..99];
  QualSub = M.Color[M.Red..M.Blue];
  Grid = ARRAY [0..3], Color OF REAL;
  FlagSet = SET OF Color;
  PackedFlags = PACKEDSET OF [0..7];
  NodePtr = POINTER TO Node;
  Callback = PROCEDURE(INTEGER, VAR ARRAY OF ARRAY OF CHAR): BOOLEAN;
  BareProc = PROCEDURE;
  Node = RECORD
    id: INTEGER;;
    CASE tag: Color OF
      | Red: r: REAL;
      | | Green, Blue:
          CASE : BOOLEAN OF
            TRUE: x, y: INTEGER;
            | FALSE: z: CHAR;
          END;
      |
    ELSE
      raw: CARDINAL;
    END;
  END;
  EmptyRec = RECORD END;
END Types.
";
    let unit = parse_ok(src);
    let dumped = dump_ast(&unit);
    assert!(dumped.contains("(packedset (subrange 0..7))"));
    assert!(dumped.contains("ARRAY OF ARRAY OF CHAR"));
    assert!(dumped.contains("(record)"));

    let pim2_variant = "
MODULE V;
TYPE R = RECORD CASE Tag OF 1: a: INTEGER | 2: b: REAL END END;
END V.
";
    parse_pim_ok(pim2_variant);
    let iso_err = parse(pim2_variant).unwrap_err();
    assert!(iso_err.iter().any(|e| e.kind == ErrorKind::Dialect));
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        let options = ParseOptions {
            dialect,
            ..ParseOptions::iso()
        };
        let unit = parse_with_options(
            "MODULE V;
             TYPE R = RECORD CASE CARDINAL OF | 0: a: INTEGER ELSE END END;
             VAR r: R;
             END V.",
            options,
        )
        .expect("GNU dialects allow an unnamed tag without a colon");
        let program = analyze_unit(&unit).expect("valid variant");
        let types = &program.types;
        assert_eq!(
            types.get(program.globals[0].ty).size,
            types.get(types.ty_integer).size
        );
    }

    let pim_multi_open = "
MODULE P;
PROCEDURE F(a: ARRAY OF ARRAY OF CHAR);
BEGIN END F;
END P.
";
    let errs = parse_with_options(pim_multi_open, ParseOptions::pim()).unwrap_err();
    assert!(errs.iter().any(|e| e.kind == ErrorKind::Dialect));
}

#[test]
fn parse_all_statements_and_iso_exceptions() {
    let src = "
IMPLEMENTATION MODULE Control [7];
FROM Sys IMPORT Log;

VAR
  port [0FF00H], status [0FF04H]: CARDINAL;
  i, sum: INTEGER;

PROCEDURE Helper(VAR x: INTEGER): INTEGER; FORWARD;

PROCEDURE Run;
  MODULE Local [3];
    IMPORT Log;
    EXPORT QUALIFIED Tick;
    PROCEDURE Tick;
    BEGIN
      Log
    END Tick;
  BEGIN
    Tick()
  FINALLY
    Log()
  END Local;
BEGIN
  ;
  IF i < 0 THEN
    i := -i;
  ELSIF i = 0 THEN
    RETURN
  ELSE
    i := i + 1
  END;

  CASE i OF
    | -10..-1: sum := 0
    | 0, 1: sum := 1;
    | | 2..9: sum := Helper(i)
    |
  ELSE
    sum := -1
  END;

  WHILE i > 0 DO
    DEC(i)
  END;

  REPEAT
    INC(sum);
  UNTIL sum >= 10;

  LOOP
    IF sum > 20 THEN EXIT END;
    INC(sum)
  END;

  FOR i := 10 TO 1 BY -1 DO
    sum := sum + i
  END;

  WITH rec.arr[i, 0]^ DO
    val := sum
  END;

  Local.Tick;
  RETURN
EXCEPT
  RETRY
END Run;

PROCEDURE Helper(VAR x: INTEGER): INTEGER;
BEGIN
  RETURN x * 2
END Helper;

BEGIN
  Run
EXCEPT
  Log
FINALLY
  port := 0
EXCEPT
  status := 1
END Control.
";
    let unit = parse_ok(src);
    let dumped = dump_ast(&unit);
    assert!(dumped.contains("(implementation-module Control [prio 7]"));
    assert!(dumped.contains("(proc Helper (VAR x: INTEGER) -> INTEGER forward)"));
    assert!(dumped.contains("(local-module Local [prio 3]"));
    assert!(dumped.contains("(export-qualified Tick)"));
    assert!(dumped.contains("(retry)"));
    assert!(dumped.contains("(finally"));
    assert!(dumped.contains("(except"));
}

#[test]
fn parse_finally_only_module_and_pim_retry_call() {
    let iso_fin = "MODULE Cleanup; FINALLY CloseAll END Cleanup.";
    let u = parse_ok(iso_fin);
    let UnitKind::Program(m) = &u.kind else {
        panic!("expected program");
    };
    assert!(m.block.init.is_none());
    assert!(m.block.finally.is_some());

    let pim_retry = "MODULE P; PROCEDURE RETRY; BEGIN END RETRY; BEGIN RETRY END P.";
    let pu = parse_pim_ok(pim_retry);
    let dumped = dump_ast(&pu);
    assert!(dumped.contains("(call RETRY)"));
    assert!(!dumped.contains("(retry)"));
}

#[test]
fn parse_iso_alternative_delimiters_in_program() {
    let src = "
MODULE IsoAlt;
VAR
  a: ARRAY (: 0..9 :) OF INTEGER;
  p: POINTER TO INTEGER;
  s: BITSET;
BEGIN
  a(: 0 :) := 1;
  p@ := a(: 0 :);
  s := (! 0, 2..4 !);
  CASE p@ OF
    1: p@ := 2
    ! 2: p@ := 3
  END;
  IF (p@ <> 0) & ~(0 IN s) THEN
    p@ := 0
  END
END IsoAlt.
";
    let unit = parse_ok(src);
    assert_eq!(unit.module_name().name, "IsoAlt");
}

#[test]
fn parse_errors_recovery_and_badc_diagnostics() {
    let bad_name = "MODULE Foo;\nBEGIN\n  x := 1\nEND Bar.\n";
    let out = parse_recovering(bad_name, ParseOptions::iso());
    assert_eq!(out.errors.len(), 1);
    assert!(
        out.errors[0]
            .message
            .contains("does not match module 'Foo'")
    );
    let diag = out.errors[0].to_diagnostic("foo.mod", bad_name, &out.line_map);
    assert_eq!(diag.code, Code::SYNTAX);
    assert_eq!(diag.level, Level::Error);
    assert_eq!(diag.loc.as_ref().unwrap().line, 4);
    assert_eq!(diag.source_line.as_deref(), Some("END Bar."));

    let c5_err = to_c5_error(&out.errors, "foo.mod", bad_name, &out.line_map);
    let rendered = format!("{c5_err}");
    assert!(rendered.contains("foo.mod:4: error:"));
    assert!(rendered.contains("[B2020]"));

    let trailing = "MODULE M; END M. EXTRA";
    assert!(parse(trailing).is_err());

    let proc_finally = "MODULE M; PROCEDURE P; BEGIN FINALLY END P; END M.";
    let pf_errs = parse(proc_finally).unwrap_err();
    assert!(pf_errs.iter().any(|e| e.message.contains("FINALLY")));

    let multi_err = "
MODULE Broken;
VAR
  a: ;
  b: INTEGER;
BEGIN
  x := ;
  y := 1;
  z := *;
  w := 2
END Broken.
";
    let out = parse_recovering(multi_err, ParseOptions::iso());
    assert!(
        out.errors.len() >= 3,
        "expected error recovery to report multiple errors, got {:?}",
        out.errors
    );
    let unit = out.unit.expect("partial unit recovered");
    let UnitKind::Program(m) = &unit.kind else {
        panic!("expected program");
    };
    assert!(m.block.init.as_ref().unwrap().normal.len() >= 2);
}

#[test]
fn parse_deep_nesting_hits_limit_without_overflow() {
    let mut deep_expr = String::from("MODULE D; CONST X = ");
    for _ in 0..400 {
        deep_expr.push('(');
    }
    deep_expr.push('1');
    for _ in 0..400 {
        deep_expr.push(')');
    }
    deep_expr.push_str("; END D.");
    let errs =
        parse_with_options(&deep_expr, ParseOptions::iso().with_max_nesting_depth(64)).unwrap_err();
    assert!(errs.iter().any(|e| e.kind == ErrorKind::Limit));
    assert_eq!(errs[0].kind.diag_code(), Code::LIMIT);

    let mut deep_variant = String::from("MODULE D; TYPE R = RECORD ");
    for _ in 0..100 {
        deep_variant.push_str("CASE : T OF 1: ");
    }
    deep_variant.push_str("x: INTEGER ");
    for _ in 0..100 {
        deep_variant.push_str("END ");
    }
    deep_variant.push_str("END; END D.");
    let v_errs = parse_with_options(
        &deep_variant,
        ParseOptions::iso().with_max_nesting_depth(32),
    )
    .unwrap_err();
    assert!(v_errs.iter().any(|e| e.kind == ErrorKind::Limit));
}

#[test]
fn parse_realistic_quicksort_module() {
    let src = "
(* QuickSort in Modula-2 *)
MODULE QuickSort;
FROM InOut IMPORT WriteInt, WriteLn;

CONST
  N = 100;

TYPE
  Index = [0..N - 1];
  IntArray = ARRAY Index OF INTEGER;

VAR
  data: IntArray;
  k: INTEGER;

PROCEDURE Sort(VAR a: ARRAY OF INTEGER; lo, hi: INTEGER);
  VAR
    i, j, pivot, tmp: INTEGER;
BEGIN
  i := lo;
  j := hi;
  pivot := a[(lo + hi) DIV 2];
  REPEAT
    WHILE a[i] < pivot DO INC(i) END;
    WHILE pivot < a[j] DO DEC(j) END;
    IF i <= j THEN
      tmp := a[i];
      a[i] := a[j];
      a[j] := tmp;
      INC(i);
      DEC(j)
    END
  UNTIL i > j;
  IF lo < j THEN Sort(a, lo, j) END;
  IF i < hi THEN Sort(a, i, hi) END
END Sort;

BEGIN
  FOR k := 0 TO N - 1 DO
    data[k] := N - k
  END;
  Sort(data, 0, N - 1);
  FOR k := 0 TO N - 1 DO
    WriteInt(data[k], 6);
    WriteLn
  END
END QuickSort.
";
    let unit = parse_ok(src);
    let UnitKind::Program(m) = &unit.kind else {
        panic!("expected program");
    };
    assert_eq!(m.name.name, "QuickSort");
    assert_eq!(m.imports.len(), 1);
    assert_eq!(m.block.decls.len(), 6);
    assert_eq!(m.block.init.as_ref().unwrap().normal.len(), 3);
}

#[test]
fn span_line_map_crlf_and_lf() {
    let src = "MODULE A;\r\nBEGIN\r\n  x := 1\r\nEND A.\r\n";
    let lm = LineMap::new(src);
    assert_eq!(lm.line_count(), 5);
    assert_eq!(lm.line_text(src, 1), Some("MODULE A;"));
    assert_eq!(lm.line_text(src, 2), Some("BEGIN"));
    assert_eq!(lm.line_text(src, 3), Some("  x := 1"));
    assert_eq!(lm.line_text(src, 4), Some("END A."));
    let off = src.find("x :=").unwrap() as u32;
    assert_eq!(lm.line_col(src, off), LineCol { line: 3, col: 3 });
}

#[test]
fn lex_utf8_comments_strings_pragmas_and_errors() {
    let src =
        "(* caf\u{00e9} *) <* note: na\u{00ef}ve *> MODULE U; CONST S = \"h\u{00e9}llo\"; END U.";
    let unit = parse_ok(src);
    assert_eq!(unit.pragmas.len(), 1);
    assert_eq!(unit.pragmas[0].text, " note: na\u{00ef}ve ");
    let UnitKind::Program(m) = &unit.kind else {
        panic!("expected program");
    };
    let DeclKind::Const(c) = &unit.decl(m.block.decls[0]).kind else {
        panic!("expected const");
    };
    let ExprKind::String { value, .. } = &unit.expr(c.value).kind else {
        panic!("expected string");
    };
    assert_eq!(value, "h\u{00e9}llo".as_bytes());

    let bad = "MODULE U; \u{00a7} END U.";
    let out = lex(bad, Dialect::Iso);
    assert_eq!(out.errors.len(), 1);
    assert_eq!(out.errors[0].kind, ErrorKind::Lex);
}

#[test]
fn parse_nested_anonymous_constructors_and_empty_sections() {
    let src = "
MODULE Mat;
CONST
TYPE
VAR
CONST
  A = Matrix{{1, 2}, {3, 4}};
  B = Matrix{{0 BY 4} BY 4};
END Mat.
";
    let unit = parse_ok(src);
    let dumped = dump_ast(&unit);
    assert!(dumped.contains("(const A (ctor Matrix {(ctor {1, 2}), (ctor {3, 4})}))"));
    assert!(dumped.contains("(const B (ctor Matrix {(ctor {0 BY 4}) BY 4}))"));
}

#[test]
fn parse_invalid_signatures_and_variant_recovery() {
    assert!(parse("MODULE M; PROCEDURE P(a: INTEGER;); BEGIN END P; END M.").is_err());
    assert!(parse("MODULE M; PROCEDURE P: INTEGER; BEGIN END P; END M.").is_err());
    assert!(parse("MODULE M; TYPE P = PROCEDURE(INTEGER,); END M.").is_err());
    assert!(parse("MODULE M; TYPE P = PROCEDURE: INTEGER; END M.").is_err());
    let mismatch = parse("MODULE M; PROCEDURE Foo; BEGIN END Bar; END M.").unwrap_err();
    assert!(
        mismatch
            .iter()
            .any(|e| e.message.contains("does not match procedure 'Foo'"))
    );

    let bad_variant = "
MODULE R;
TYPE T = RECORD
  CASE k: Kind OF
    + : a: INTEGER; b: REAL
    | 2: c: CHAR
  END
END;
END R.
";
    let out = parse_recovering(bad_variant, ParseOptions::iso());
    assert!(!out.errors.is_empty());
    let unit = out.unit.expect("recovered unit");
    let dumped = dump_ast(&unit);
    assert!(dumped.contains("(arm (2) (c: CHAR))"));
}

#[test]
fn ast_spans_stop_before_delimiters() {
    let src = "MODULE S; BEGIN IF a THEN x := 1 ELSIF b THEN y := 2 END END S.";
    let unit = parse_ok(src);
    let UnitKind::Program(m) = &unit.kind else {
        panic!("expected program");
    };
    let init = m.block.init.as_ref().unwrap();
    assert_eq!(
        init.span.slice(src),
        "BEGIN IF a THEN x := 1 ELSIF b THEN y := 2 END"
    );
    let StmtKind::If { elsifs, .. } = &unit.stmt(init.normal[0]).kind else {
        panic!("expected if");
    };
    assert_eq!(elsifs[0].span.slice(src), "ELSIF b THEN y := 2");
}

#[test]
fn lex_conditional_pragmas() {
    // Active/inactive IF/ELSIF/ELSE/END, nested conditionals, +FLAG/-FLAG,
    // DEFINE/SET, DEFINED(...), and skipping invalid syntax in false branches.
    let src = r#"
<* +FEAT_A *>
<* DEFINE VER = "99" *>
MODULE CondDemo;
CONST
<* IF VER = "99" AND FEAT_A THEN *>
  A = 10;
<* ELSE *>
  @@@ invalid tokens ignored inside skipped branch
  <* IF TRUE THEN *>
    B = 999;
  <* END *>
<* END *>
<* -FEAT_A *>
<* IF FEAT_A THEN *>
  C = 1;
<* ELSIF DEFINED(VER) & (VER # "98") & BADC THEN *>
  C = 20;
<* ELSE *>
  C = 30;
<* END *>
<* IF UNDEF_VER = "99" THEN *>
  D = 1;
<* ELSE *>
  D = 30;
<* END *>
END CondDemo.
"#;
    let unit = parse_ok(src);
    let UnitKind::Program(m) = &unit.kind else {
        panic!("expected program");
    };
    assert_eq!(m.block.decls.len(), 3);
    let names: Vec<&str> = m
        .block
        .decls
        .iter()
        .map(|&d| match &unit.decl(d).kind {
            DeclKind::Const(c) => c.name.name.as_str(),
            _ => panic!("expected const"),
        })
        .collect();
    assert_eq!(names, alloc::vec!["A", "C", "D"]);

    // lex_with_defines overrides conditional branch selection.
    let def_src =
        "MODULE M; CONST <* IF TARGET = 'custom' THEN *> X = 1; <* ELSE *> Y = 2; <* END *> END M.";
    let out = lex_with_defines(
        def_src,
        Dialect::Iso,
        &[(
            alloc::string::String::from("TARGET"),
            alloc::string::String::from("custom"),
        )],
    );
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    let idents: Vec<&str> = out
        .tokens
        .iter()
        .filter(|t| t.kind == TokenKind::Ident)
        .map(|t| t.span.slice(def_src))
        .collect();
    assert_eq!(idents, alloc::vec!["M", "X", "M"]);

    // Unterminated <* IF *> and stray <* END *> report clean lex errors.
    let bad1 = lex("MODULE M; <* IF TRUE THEN *> END M.", Dialect::Iso);
    assert!(!bad1.errors.is_empty());
    let bad2 = lex("MODULE M; <* END *> END M.", Dialect::Iso);
    assert!(!bad2.errors.is_empty());
}

#[test]
fn parse_tagged_c_binding_headers() {
    // Numeric language tag `[2]`, read-only VAR/param `-`, `SEQ x: BYTE` variadic,
    // and procedural type language tag + `SEQ` variadic.
    let posix_def = r#"
<*+ CSTDLIB *>
<*+ M2EXTENSIONS *>
DEFINITION MODULE [2] stdio;
FROM SYSTEM IMPORT ADDRESS, BYTE, int, size_t;

TYPE
  FILE = RECORD END;
  PrintFn = PROCEDURE ["C"] (ADDRESS, ARRAY OF CHAR; SEQ BYTE): int;
  Callback = PROCEDURE [WinDef.CALLBACK] (ADDRESS, CARDINAL): INTEGER;

VAR
  stdin-, stdout-: POINTER TO FILE;
  errno-: int;

PROCEDURE [2] strlen(s-: ARRAY OF CHAR): size_t;
PROCEDURE ["C"] fprintf(VAR f: FILE; fmt-: ARRAY OF CHAR; SEQ x: BYTE): int;
PROCEDURE [WinDef.CALLBACK] WndProc(hWnd-, lParam-: ADDRESS): INTEGER;
PROCEDURE NotVariadic(SEQ: INTEGER; flag-: BOOLEAN): INTEGER;
END stdio.
"#;
    let unit = parse_ok(posix_def);
    let UnitKind::Definition(dm) = &unit.kind else {
        panic!("expected definition module");
    };
    assert_eq!(dm.name.name, "stdio");
    let mut variadic_flags = alloc::vec::Vec::new();
    for &d in &dm.decls {
        if let DeclKind::Proc(p) = &unit.decl(d).kind {
            variadic_flags.push((p.heading.name.name.as_str(), p.heading.is_variadic));
        }
    }
    assert_eq!(
        variadic_flags,
        alloc::vec![
            ("strlen", false),
            ("fprintf", true),
            ("WndProc", false),
            ("NotVariadic", false),
        ]
    );

    // String language tags on DEFINITION MODULE and IMPLEMENTATION MODULE.
    let win_def = r#"
DEFINITION MODULE ["StdCall"] WinMini;
IMPORT SYSTEM;
TYPE DWORD = SYSTEM.CARD32;
PROCEDURE ["StdCall"] GetLastError(): DWORD;
END WinMini.
"#;
    let win_unit = parse_ok(win_def);
    assert!(matches!(win_unit.kind, UnitKind::Definition(_)));

    let impl_tagged = r#"
IMPLEMENTATION MODULE ["C"] BridgeImpl;
PROCEDURE ["C"] Helper(x-: INTEGER): INTEGER;
BEGIN
  RETURN x + 1
END Helper;
END BridgeImpl.
"#;
    let impl_unit = parse_ok(impl_tagged);
    assert!(matches!(impl_unit.kind, UnitKind::Implementation(_)));
}

#[test]
fn parse_and_lex_limits_and_malformed_input() {
    // Deeply nested pragma expression must hit depth limit instead of overflowing the stack.
    let mut deep_pragma = String::from("MODULE M; <* IF ");
    for _ in 0..96 {
        deep_pragma.push('(');
    }
    deep_pragma.push_str("TRUE");
    for _ in 0..96 {
        deep_pragma.push(')');
    }
    deep_pragma.push_str(" THEN *> END M.");
    let lexed = lex(&deep_pragma, Dialect::Iso);
    assert!(lexed.errors.iter().any(|e| e.kind == ErrorKind::Limit));

    // Character literal > 255 must be rejected.
    let bad_chr = lex("MODULE M; CONST C = 400C; END M.", Dialect::Iso);
    assert!(bad_chr.errors.iter().any(|e| e.kind == ErrorKind::Lex));

    // Quoted `*>` inside a pragma string must not terminate the pragma early.
    let quoted_end =
        r#"MODULE M; <* DEFINE S = "*>" *> <* IF S = "*>" THEN *> CONST OK = 1; <* END *> END M."#;
    let unit = parse_ok(quoted_end);
    let UnitKind::Program(m) = &unit.kind else {
        panic!("expected program");
    };
    assert_eq!(m.block.decls.len(), 1);

    // `EXPORT UNQUALIFIED;` exports the identifier named `UNQUALIFIED`.
    let export_ident =
        "MODULE M; MODULE L; EXPORT UNQUALIFIED; CONST UNQUALIFIED = 1; END L; END M.";
    let u2 = parse_ok(export_ident);
    assert!(matches!(u2.kind, UnitKind::Program(_)));

    // `DEFINITION MODULE FOR Foo;` without a string literal is a syntax error.
    let bad_for = parse("DEFINITION MODULE FOR Foo; END Foo.");
    assert!(bad_for.is_err());

    // Span::slice on a mid-UTF-8 byte boundary must never panic.
    let utf8_src = "(* caf\u{00e9} *)";
    let bad_span = super::span::Span::new(4, 7);
    let _ = bad_span.slice(utf8_src);
}

#[test]
fn sema_cyclic_types_dag_layout_and_const_eval_safety() {
    use super::sema::analyze_unit;

    // Cyclic pointer and procedure types must not stack-overflow type equivalence.
    let cyclic_src = "
MODULE Cyc;
TYPE
  A = POINTER TO B;
  B = POINTER TO A;
  F = PROCEDURE(F);
VAR
  a: A;
  b: B;
  f: F;
BEGIN
  IF a = a THEN END;
  IF b = b THEN END;
  IF f = f THEN END
END Cyc.
";
    let u = parse_ok(cyclic_src);
    assert!(analyze_unit(&u).is_ok());

    // 32-level diamond record DAG must finish immediately via layout memoization.
    let mut dag = String::from("MODULE Dag; TYPE R0 = RECORD END;\n");
    for i in 1..=32 {
        use core::fmt::Write;
        let _ = writeln!(dag, "  R{i} = RECORD a, b: R{} END;", i - 1);
    }
    dag.push_str("VAR top: R32; BEGIN END Dag.");
    let dag_u = parse_ok(&dag);
    assert!(analyze_unit(&dag_u).is_ok());

    // Constant evaluation overflow and huge array/constructor bounds must return errors.
    for bad in [
        "MODULE M; CONST A = MIN(LONGINT) * 9223372036854775808 * 2; X = A DIV (-1); END M.",
        "MODULE M; CONST A = MIN(LONGINT) * 9223372036854775808 * 2; X = -A; END M.",
        "MODULE M; CONST A = MIN(LONGINT) * 9223372036854775808 * 2; X = ABS(A); END M.",
        "MODULE M; CONST X = 0FFFFFFFFFFFFFFFFH * 0FFFFFFFFFFFFFFFFH * 2; END M.",
        "MODULE M; TYPE A = ARRAY [0..4000000000000000000] OF LONGINT; VAR a: A; END M.",
        "MODULE M; TYPE A = ARRAY [0..10000000] OF LONGINT; CONST C = A{10000001 BY 0}; END M.",
        "MODULE M; PROCEDURE P(VAR x: LONGINT); BEGIN x := 1 END P; VAR s: SHORTINT; BEGIN P(s) END M.",
        "MODULE M; VAR a: POINTER TO INTEGER; b: POINTER TO REAL; BEGIN IF a = b THEN END END M.",
        "MODULE M; TYPE S1 = SET OF [0..7]; S2 = SET OF [0..15]; VAR a: S1; b: S2; BEGIN a := a + b END M.",
        "MODULE M; PROCEDURE Outer; PROCEDURE Inner; FORWARD; BEGIN END Outer; BEGIN END M.",
        "MODULE M; CONST X = TRUNC(1.0E30); END M.",
    ] {
        let u = parse_ok(bad);
        assert!(
            analyze_unit(&u).is_err(),
            "expected semantic error for: {bad}"
        );
    }

    // ParseOptions forwards defines and undefines to conditional pragmas.
    let def_src = "
MODULE DefOpts;
CONST
<* IF FLAG & (VER = 2) & ~DEFINED(BADC) THEN *>
  V = 42;
<* ELSE *>
  V = 0;
<* END *>
BEGIN
END DefOpts.
";
    let u_def = parse_with_options(
        def_src,
        ParseOptions::iso()
            .with_define("FLAG", "1")
            .with_define("VER", "2")
            .with_undefine("BADC"),
    )
    .expect("parse with defines and undefines");
    let UnitKind::Program(m) = &u_def.kind else {
        panic!("expected program");
    };
    assert_eq!(m.block.decls.len(), 1);
    let DeclKind::Const(cd) = &u_def.decl(m.block.decls[0]).kind else {
        panic!("expected const");
    };
    assert_eq!(cd.name.name, "V");
    assert!(matches!(
        u_def.expr(cd.value).kind,
        ExprKind::Int { value: 42, .. }
    ));
}

#[test]
fn parse_win32_dialect_extensions() {
    // Lowercase hex literals, trailing [EXPORT, OSCall] attributes, FUNC call
    // discard, contextual BOR/BAND/BXOR/BNOT (while still allowing them as
    // variable names), VAR [NIL], POINTER TO ARRAY OF T, and ARRAY OF T {...}.
    let src = "
DEFINITION MODULE [\"StdCall\"] WinApi;
FROM SYSTEM IMPORT BOOL32, ADDRESS, CARD16;
TYPE
  PCSTR = POINTER TO CHAR;
  WndProc = PROCEDURE(ADDRESS, CARDINAL): INTEGER [OSCall];
CONST
  VK_RETURN = 0Dh;
  CTL_LAST  = 04ffh;
  MASK_ALL  = 0FFFFFFFFh;
  WIDE_NAME = ARRAY OF CARD16 {ORD('O'), ORD('K'), 0};
  NAME_LEN  = LEN('Hello');
PROCEDURE Msg(caption: PCSTR; VAR [NIL] outFlag: CARDINAL; flags: CARDINAL): BOOL32;
END WinApi.
";
    let u_def = parse_ok(src);
    let dumped_def = dump_ast(&u_def);
    assert!(dumped_def.contains("DH"));
    assert!(dumped_def.contains("4FFH"));
    assert!(dumped_def.contains("FFFFFFFFH"));
    assert!(dumped_def.contains("ARRAY OF CARD16"));

    let prog = "
MODULE SbpAndXds;
FROM SYSTEM IMPORT FUNC, FILL, ADR;
TYPE
  CharBuf = POINTER TO ARRAY OF CHAR;
PROCEDURE Callback(x: INTEGER): INTEGER [EXPORT, OSCall];
VAR BOR: INTEGER;
BEGIN
  BOR := (x BAND 0fh) BOR 10h BXOR 03h;
  IF BNOT 0 # 0 THEN
    FUNC Callback(BOR);
    SYSTEM.FUNC Callback(BOR);
  END;
  RETURN BOR;
END Callback;
VAR
  p: CharBuf;
BEGIN
  NEW(p, 16);
  FILL(ADR(p^), CHR(0), 16);
  DISPOSE(p);
END SbpAndXds.
";
    let u_prog = parse_ok(prog);
    let dumped_prog = dump_ast(&u_prog);
    assert!(dumped_prog.contains("(func-call Callback BOR)"));
    assert!(dumped_prog.contains("(BAND x FH)"));
    assert!(dumped_prog.contains("(BOR (paren (BAND x FH)) 10H)"));
    assert!(dumped_prog.contains("(BXOR (BOR (paren (BAND x FH)) 10H) 3H)"));
    assert!(dumped_prog.contains("(BNOT 0)"));
}

/// An operator chain is built in a loop, so the nesting limit does not bound
/// its height: one longer than a walk of its tree has stack for is refused
/// with a diagnostic, and one well under it is analyzed.
#[test]
fn a_long_operator_chain_is_refused_not_walked() {
    use super::sema::analyze_unit;
    let most = crate::depth::expr_depth_limit() as usize;
    let module =
        |rhs: String| format!("MODULE P;\nVAR x: INTEGER; b: BOOLEAN;\nBEGIN\n  {rhs}\nEND P.\n");
    for (lhs, term, op) in [("x", "x", " + "), ("x", "x", " * "), ("b", "b", " OR ")] {
        let long = module(format!("{lhs} := {}", alloc::vec![term; most + 2].join(op)));
        let errs = parse(&long).expect_err("the chain is past the limit");
        assert!(
            errs.iter()
                .any(|e| e.kind == ErrorKind::Limit && e.message.contains("levels of operands")),
            "{op}: {errs:?}"
        );
        // The shared depth limit allows a level 16 KiB of stack: a 200-level
        // walk runs on a thread of 200 times that, as the driver sizes its own.
        let short = module(format!("{lhs} := {}", alloc::vec![term; 200].join(op)));
        let walk = std::thread::Builder::new().stack_size(200 * 16 * 1024);
        let ok = walk.spawn(move || analyze_unit(&parse_ok(&short)).is_ok());
        assert!(ok.expect("spawn").join().expect("join"), "{op}");
    }
}

/// `VAL` takes a scalar type and value (ISO 10514-1), and a type transfer
/// between an array or record and another type needs equal sizes.
#[test]
fn val_and_a_type_transfer_to_a_record_are_checked() {
    use super::sema::analyze_unit;
    for src in [
        "MODULE V; TYPE R = RECORD f: INTEGER END; VAR r: R; BEGIN r := VAL(R, 1) END V.",
        "MODULE V; TYPE R = RECORD f, g: INTEGER END; VAR r: R; BEGIN r := R(1) END V.",
    ] {
        assert!(analyze_unit(&parse_ok(src)).is_err(), "{src}");
    }
}

/// A relation in a conditional-compilation pragma does not chain, so a run
/// of them is read without recursing once per operator.
#[test]
fn a_run_of_pragma_relations_does_not_recurse() {
    let cond = alloc::vec!["1"; 200_000].join(" = ");
    let src = format!("<* IF {cond} THEN *>\nMODULE P; BEGIN END P.\n<* END *>\n");
    assert!(parse(&src).is_ok());
}

/// A standard procedure's value operand is checked against its class (ISO
/// 10514-1, the standard functions and procedures), and the diagnostic
/// points at the operand.
#[test]
fn standard_procedure_operands_are_checked() {
    use super::sema::analyze_unit;
    let module = |stmt: &str| {
        format!(
            "MODULE P;\nVAR x: REAL; i: INTEGER; c: CHAR; b: BOOLEAN;\n  r: RECORD f: INTEGER END;\nBEGIN\n  {stmt}\nEND P.\n"
        )
    };
    for (stmt, operand, msg) in [
        (
            "i := ORD(x)",
            "x",
            "ORD takes an ordinal value or a one-word set",
        ),
        (
            "i := ORD(r)",
            "r",
            "ORD takes an ordinal value or a one-word set",
        ),
        ("b := ODD(x)", "x", "ODD takes a whole number"),
        ("i := TRUNC(i)", "i", "TRUNC takes a real number"),
        ("x := FLOAT(c)", "c", "FLOAT takes a whole or real number"),
        ("c := CHR(x)", "x", "CHR takes a whole number"),
        ("c := CAP(i)", "i", "CAP takes a character"),
        ("INC(x)", "x", "INC takes an ordinal or address variable"),
        ("DEC(r)", "r", "DEC takes an ordinal or address variable"),
        ("INC(i, x)", "x", "INC takes a whole number"),
    ] {
        let src = module(stmt);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(stmt);
        let at = src.find(stmt).unwrap() + stmt.rfind(operand).unwrap();
        assert!(
            errs.iter()
                .any(|e| e.message == msg && e.span.start as usize == at),
            "{stmt}: {errs:?}"
        );
    }
    let valid = module(
        "i := ORD(c); b := ODD(i); i := TRUNC(x); x := FLOAT(i); c := CHR(65);\n  c := CAP(c); INC(i, 2); DEC(c); i := ORD(\"a\"); i := INT(x)",
    );
    assert!(analyze_unit(&parse_ok(&valid)).is_ok());
}

/// A set constructor's elements are of the set's base type, a CASE label of
/// the selector's type, and no value labels two CASE branches (ISO
/// 10514-1, set constructors and case statements).
#[test]
fn set_elements_and_case_labels_are_checked() {
    use super::sema::analyze_unit;
    let module = |body: &str| {
        format!(
            "MODULE P;\nTYPE Color = (red, green, blue); CS = SET OF Color;\nVAR s: CS; x: REAL; c: CHAR; i: INTEGER;\nBEGIN\n  {body}\nEND P.\n"
        )
    };
    for (body, at, msg) in [
        (
            "s := CS{1, 2}",
            "1",
            "a set element is not of the set's base type",
        ),
        (
            "s := CS{red, x}",
            "x",
            "a set element is not of the set's base type",
        ),
        (
            "CASE c OF 1: i := 1 END",
            "1:",
            "a CASE label is not of the selector's type",
        ),
        (
            "CASE i OF 1: i := 1 | 0..2: i := 2 END",
            "0..2",
            "a CASE label repeats a value of an earlier label",
        ),
        (
            "CASE i OF 1, 3: i := 1 | 3: i := 2 END",
            "3:",
            "a CASE label repeats a value of an earlier label",
        ),
    ] {
        let src = module(body);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(body);
        let pos = src.find(body).unwrap() + body.rfind(at).unwrap();
        assert!(
            errs.iter()
                .any(|e| e.message == msg && e.span.start as usize == pos),
            "{body}: {errs:?}"
        );
    }
    let valid = module(
        "s := CS{red, blue}; CASE c OF 'a'..'z': i := 1 | 'A': i := 2 END;\n  CASE i OF 0..2: i := 1 | 3, 5: i := 2 END",
    );
    assert!(analyze_unit(&parse_ok(&valid)).is_ok());
}

/// A whole-number constant is checked against the range of the type it
/// takes, in an assignment, a comparison and a constant expression, so it
/// is diagnosed rather than wrapped. One assigned to a subrange excluding
/// it but inside the host type draws a warning instead.
#[test]
fn a_constant_outside_its_type_is_diagnosed() {
    use super::sema::analyze_unit;
    let module = |decls: &str, body: &str| {
        format!(
            "MODULE P;\n{decls}\nVAR c: CARDINAL; i: INTEGER; a: [10..20];\nBEGIN\n  {body}\nEND P.\n"
        )
    };
    for (decls, body, at, msg) in [
        (
            "",
            "c := 4294967296",
            "4294967296",
            "the constant 4294967296 is outside the type's range 0..4294967295",
        ),
        (
            "",
            "i := 3000000000",
            "3000000000",
            "the constant 3000000000 is outside the type's range -2147483648..2147483647",
        ),
        (
            "",
            "IF i <= 9223372036854775808 THEN END",
            "9223372036854775808",
            "the constant 9223372036854775808 is outside the type's range -2147483648..2147483647",
        ),
        (
            "TYPE S = [10..20]; CONST s = VAL(S, 8);",
            "",
            "VAL(S, 8)",
            "the constant 8 is outside the type's range 10..20",
        ),
        (
            "CONST b = MAX(LONGCARD) + 1;",
            "",
            "MAX",
            "the constant 18446744073709551616 is outside the type's range 0..18446744073709551615",
        ),
    ] {
        let src = module(decls, body);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(body);
        let pos = src.find(at).unwrap();
        assert!(
            errs.iter()
                .any(|e| e.message == msg && e.span.start as usize == pos),
            "{decls}{body}: {errs:?}"
        );
    }
    let valid = module(
        "CONST m = MAX(CARDINAL);",
        "c := m; i := -2147483648; a := 20",
    );
    assert!(analyze_unit(&parse_ok(&valid)).is_ok());
    let src = module("", "a := 8");
    let typed = analyze_unit(&parse_ok(&src)).unwrap_or_else(|e| panic!("{e:?}"));
    let w = &typed.warnings[0];
    assert_eq!(w.span.start as usize, src.find("8").unwrap());
    assert!(
        w.message
            .starts_with("the constant 8 is outside the subrange 10..20")
    );
}

/// Declarations resolve in dependency order whatever their textual order:
/// a chain of 20,000 constants and of 2,000 types, each naming the one
/// declared after it, resolves in one pass, and a cycle stays unresolved.
#[test]
fn declarations_resolve_in_dependency_order() {
    use super::sema::analyze_unit;
    let n = 20_000;
    let mut src = String::from("MODULE P;\nCONST\n");
    for i in 0..n {
        src.push_str(&format!("  c{i} = c{} + 1;\n", i + 1));
    }
    src.push_str(&format!("  c{n} = 0;\nTYPE\n"));
    for i in 0..2_000 {
        src.push_str(&format!("  T{i} = T{};\n", i + 1));
    }
    src.push_str("  T2000 = INTEGER;\nVAR x: T0;\nBEGIN\n  x := c0\nEND P.\n");
    let typed = analyze_unit(&parse_ok(&src)).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(typed.globals.len(), 1);
    let cycle = "MODULE Q;\nCONST a = b + 1; b = a + 1;\nBEGIN\nEND Q.\n";
    assert!(analyze_unit(&parse_ok(cycle)).is_err());
}

#[test]
fn local_module_imports_enumerators_from_a_later_sibling() {
    let src = "MODULE T;
        MODULE A; IMPORT red, blue; CONST distance = ORD(blue) - ORD(red); END A;
        MODULE B; EXPORT Color; TYPE Color = (red, blue); END B;
    END T.";
    sema::analyze_unit(&parse_ok(src)).expect("members of exported Color");
}

#[test]
fn local_modules_keep_exports_in_their_enclosing_scope() {
    for (decls, diagnostic) in [
        (
            "MODULE A; IMPORT x; END A;
             MODULE B; EXPORT QUALIFIED x; CONST x = 1; END B;",
            "unknown import 'x'",
        ),
        (
            "MODULE A; IMPORT red; END A;
             MODULE B; EXPORT QUALIFIED Color; TYPE Color = (red, blue); END B;",
            "unknown import 'red'",
        ),
        (
            "MODULE A; IMPORT red; END A;
             MODULE B; EXPORT x; TYPE Color = (red, blue); CONST x = 1; END B;",
            "unknown import 'red'",
        ),
        (
            "MODULE A; IMPORT x; END A;
             MODULE B; EXPORT x; CONST x = 1; END B;
             MODULE C; EXPORT x; CONST x = 2; END C;",
            "duplicate declaration of 'x'",
        ),
        (
            "PROCEDURE Left;
               MODULE Private; EXPORT QUALIFIED x; CONST x = 1; END Private;
             END Left;
             PROCEDURE Right;
               MODULE A; FROM Private IMPORT x; END A;
             END Right;",
            "unknown module 'Private'",
        ),
        (
            "MODULE A; IMPORT y; EXPORT x; CONST x = 1; END A;
             MODULE B; IMPORT x; EXPORT y; CONST y = 2; END B;",
            "unknown import",
        ),
    ] {
        let src = format!("MODULE T; {decls} END T.");
        let errors = sema::analyze_unit(&parse_ok(&src)).expect_err("invalid import or export");
        assert!(
            errors.iter().any(|e| e.message.contains(diagnostic)),
            "{errors:?}"
        );
    }
}

/// `<* *>` is a pragma in the PIM dialect too, so a PIM definition module
/// with a procedure attribute parses.
#[test]
fn a_pim_pragma_is_read_as_a_pragma() {
    let out = lex("PROCEDURE abort <* noreturn *> ;", Dialect::Pim);
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!(out.pragmas.len(), 1);
    assert_eq!(
        lex_kinds("PROCEDURE abort <* noreturn *> ;", Dialect::Pim),
        alloc::vec![
            TokenKind::Procedure,
            TokenKind::Ident,
            TokenKind::Semicolon,
            TokenKind::Eof
        ]
    );
    let _ = parse_pim_ok("DEFINITION MODULE L;\nPROCEDURE abort <* noreturn *> ;\nEND L.\n");
}

/// What a definition module imports is visible in its implementation
/// module, which may then name it without importing it again.
#[test]
fn a_definition_modules_imports_are_visible_in_its_implementation() {
    use super::sema::analyze_modules;
    let def = parse_ok(
        "DEFINITION MODULE B;\nFROM SYSTEM IMPORT ADDRESS;\nPROCEDURE P(a: ADDRESS): ADDRESS;\nEND B.\n",
    );
    let imp = parse_ok(
        "IMPLEMENTATION MODULE B;\nPROCEDURE P(a: ADDRESS): ADDRESS;\nBEGIN\n  RETURN a\nEND P;\nEND B.\n",
    );
    let main = parse_ok("MODULE M;\nIMPORT B;\nBEGIN\nEND M.\n");
    if let Err(errs) = analyze_modules(&[&def], &[&imp], &main) {
        panic!("{errs:?}");
    }
}

/// Operands of an arithmetic or relational operator are expression
/// compatible (ISO 10514-1, 6.4.1): two distinct whole number types, such
/// as INTEGER and CARDINAL, do not mix without a conversion.
#[test]
fn distinct_whole_number_types_do_not_mix() {
    use super::sema::analyze_unit;
    let module = |body: &str| {
        format!(
            "MODULE P;\nVAR c: CARDINAL; i: INTEGER; l: LONGINT; s: [0..9];\nBEGIN\n  {body}\nEND P.\n"
        )
    };
    for (body, at) in [
        ("i := i + c", "i + c"),
        ("IF i < c THEN END", "i < c"),
        ("l := l * i", "l * i"),
        ("c := c DIV l", "c DIV l"),
    ] {
        let src = module(body);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(body);
        let pos = src.find(at).unwrap();
        assert!(
            errs.iter()
                .any(|e| e.message == "incompatible binary operand types"
                    && e.span.start as usize == pos),
            "{body}: {errs:?}"
        );
    }
    let valid = module(
        "i := i + 1; c := c * 2 + s; l := l + VAL(LONGINT, i); i := VAL(INTEGER, c) - i; IF c > s THEN END; IF -3 + 2 = c THEN END; IF -1 < c THEN END; c := 7 - 2 * 3",
    );
    assert!(analyze_unit(&parse_ok(&valid)).is_ok());
}

/// REAL and LONGREAL are distinct real number types, so their operands are
/// not expression compatible (ISO 10514-1, 6.4.1), in a constant expression
/// as elsewhere; a real literal is compatible with both.
#[test]
fn real_and_longreal_do_not_mix() {
    use super::sema::analyze_unit;
    let module = |decl: &str, body: &str| {
        format!("MODULE P;\n{decl}VAR r: REAL; l: LONGREAL;\nBEGIN\n  {body}\nEND P.\n")
    };
    for (decl, body, at, msg) in [
        ("", "l := r + l", "r + l", "incompatible real operand types"),
        (
            "",
            "IF l > r THEN END",
            "l > r",
            "incompatible real operand types",
        ),
        (
            "CONST c = FLOAT(1) * LFLOAT(2);\n",
            "l := c",
            "FLOAT(1) * LFLOAT(2)",
            "incompatible real operand types",
        ),
    ] {
        let src = module(decl, body);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(body);
        let pos = src.find(at).unwrap();
        assert!(
            errs.iter()
                .any(|e| e.message == msg && e.span.start as usize == pos),
            "{body}: {errs:?}"
        );
    }
    let valid = module(
        "CONST k = 0.5; c = LFLOAT(1) + k;\n",
        "l := l + LFLOAT(r) + k + c; r := r * 2.0 + FLOAT(1); IF l > 1.0 THEN END",
    );
    assert!(analyze_unit(&parse_ok(&valid)).is_ok());
}

/// A UTF-8 byte order mark at the start of a source is skipped, and spans
/// after it keep their byte offsets in the source.
#[test]
fn a_byte_order_mark_is_skipped() {
    let src = "\u{feff}MODULE P;\nVAR x: INTEGER;\nBEGIN\n  x := y\nEND P.\n";
    let out = lex(src, Dialect::Iso);
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!(out.tokens[0].kind, TokenKind::Module);
    assert_eq!(out.tokens[0].span.start, 3);
    let errs = super::sema::analyze_unit(&parse_ok(src)).expect_err("undeclared y");
    let pos = src.find("y\n").unwrap() as u32;
    assert!(errs.iter().any(|e| e.span.start == pos), "{errs:?}");
}

/// Every bundled library module, with the modules it imports, parses and
/// analyzes when a program imports it.
#[test]
fn every_bundled_module_analyzes() {
    for &name in STDLIB_MODULE_NAMES {
        let main = parse_ok(&format!("MODULE T; IMPORT {name}; END T."));
        let (defs, impls) = resolve_stdlib_modules(&[], &[], &main)
            .unwrap_or_else(|errs| panic!("{name}: {errs:?}"));
        let defs: Vec<&CompilationUnit> = defs.iter().collect();
        let impls: Vec<&CompilationUnit> = impls.iter().collect();
        analyze_modules(&defs, &impls, &main).unwrap_or_else(|errs| panic!("{name}: {errs:?}"));
    }
}

#[test]
fn gm2_iso_requires_exhaustive_variant_records() {
    let check = |dialect, branches: &str| {
        let src = format!(
            "MODULE V; TYPE E = (red, green, blue); Digit = [0..9];
             R = RECORD CASE {branches} END END; END V."
        );
        let opts = ParseOptions {
            dialect,
            ..ParseOptions::iso()
        };
        analyze_unit(&parse_with_options(&src, opts).expect(branches))
    };
    for (branches, missing) in [
        ("t: E OF green..blue: i: INTEGER", 0),
        (": Digit OF 0..3: n: INTEGER | 5..9: c: CHAR", 4),
        ("t: CARDINAL OF 0..2: c: CHAR", 3),
        ("t: BOOLEAN OF FALSE: i: INTEGER", 1),
    ] {
        let errors = check(Dialect::Gm2Iso, branches).expect_err(branches);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0]
                .message
                .contains(&format!("tag value {missing} and no ELSE")),
            "{errors:?}"
        );
        check(Dialect::Gm2Pim, branches).expect("GNU PIM permits partial variants");
    }
    for branches in [
        "t: E OF green, blue: i: INTEGER | red: c: CHAR",
        ": Digit OF 5..9: i: INTEGER | 0..4: c: CHAR",
        "t: LONGCARD OF 0..MAX(LONGCARD): n: INTEGER",
        "t: CARDINAL OF 0..2: n: INTEGER ELSE",
        "t: BOOLEAN OF FALSE: i: INTEGER ELSE c: CHAR",
    ] {
        check(Dialect::Gm2Iso, branches).expect(branches);
    }
}

#[test]
fn gm2_real_properties_follow_the_target_format() {
    for (target, real, places, min, max, iec559) in [
        (Target::LinuxX64, "SHORTREAL", 6, -125, 128, "TRUE"),
        (Target::LinuxX64, "REAL", 15, -1021, 1024, "TRUE"),
        (Target::LinuxX64, "LONGREAL", 18, -16381, 16384, "FALSE"),
        (Target::LinuxAarch64, "LONGREAL", 33, -16381, 16384, "FALSE"),
        (Target::MacOSAarch64, "LONGREAL", 15, -1021, 1024, "TRUE"),
        (Target::WindowsX64, "LONGREAL", 15, -1021, 1024, "TRUE"),
        (Target::WindowsAarch64, "LONGREAL", 15, -1021, 1024, "TRUE"),
    ] {
        let source = format!(
            "MODULE Machine;
             TYPE R = {real};
             CONST
               base = __ATTRIBUTE__ __BUILTIN__ (( <R, radix> ));
               digits = __ATTRIBUTE__ __BUILTIN__ (( <R, places> ));
               low = __ATTRIBUTE__ __BUILTIN__ (( <R, expoMin> ));
               high = __ATTRIBUTE__ __BUILTIN__ (( <R, expoMax> ));
               large = __ATTRIBUTE__ __BUILTIN__ (( <R, large> ));
               small = __ATTRIBUTE__ __BUILTIN__ (( <R, small> ));
               ieee = __ATTRIBUTE__ __BUILTIN__ (( <R, IEC559> ));
               nModes = __ATTRIBUTE__ __BUILTIN__ (( <R, nModes> ));
               ok = (base = 2) AND (digits = {places}) AND (low = {min})
                    AND (high = {max}) AND (large = MAX(R)) AND (small * large > 3.0)
                    AND (small * large < 4.0) AND (ieee = {iec559}) AND (nModes = 1);
             TYPE Modes = SET OF [0..nModes-1];
             VAR check: ARRAY [0..ORD(ok)] OF CHAR;
             END Machine."
        );
        for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
            let opts = ParseOptions {
                dialect,
                ..ParseOptions::iso()
            };
            let unit = parse_with_options(&source, opts).expect("properties");
            let p = analyze_modules_for_target(&[], &[], Some(&unit), target).expect("fold");
            assert_eq!(p.types.get(p.globals[0].ty).size, 2, "{target:?} {real}");
        }
    }
}

#[test]
fn gm2_real_property_requires_a_real_type_and_a_known_property() {
    let source = |pair: &str| {
        format!("MODULE M; CONST c = __ATTRIBUTE__ __BUILTIN__ (( <{pair}> )); END M.")
    };
    for dialect in [Dialect::Iso, Dialect::Pim] {
        let opts = ParseOptions {
            dialect,
            ..ParseOptions::iso()
        };
        assert!(parse_with_options(&source("REAL, radix"), opts).is_err());
    }
    let opts = ParseOptions {
        dialect: Dialect::Gm2Iso,
        ..ParseOptions::iso()
    };
    for (pair, error) in [
        ("INTEGER, radix", "requires a real type"),
        ("REAL, missing", "unknown floating-point property"),
    ] {
        let unit = parse_with_options(&source(pair), opts.clone()).unwrap();
        let errs = analyze_unit(&unit).expect_err("bad property");
        assert!(errs[0].message.contains(error), "{errs:?}");
    }
    assert!(parse_with_options(&source("REAL radix"), opts).is_err());
}

/// ISO/IEC 10514-1 definition modules export all they declare and take no
/// EXPORT list; GNU Modula-2 also reads PIM's EXPORT QUALIFIED in them.
#[test]
fn gm2_iso_reads_export_qualified_in_a_definition_module() {
    let src = "DEFINITION MODULE D; EXPORT QUALIFIED P, T; TYPE T = INTEGER; \
               PROCEDURE P; END D.";
    assert!(parse_with_options(src, ParseOptions::iso()).is_err());
    let gm2 = ParseOptions {
        dialect: Dialect::Gm2Iso,
        ..ParseOptions::iso()
    };
    let unit = parse_with_options(src, gm2).expect("gm2-iso reads EXPORT QUALIFIED");
    let UnitKind::Definition(dm) = &unit.kind else {
        panic!("a definition module");
    };
    assert!(dm.export.is_some());
}

/// GNU Modula-2 reserves ASM and VOLATILE; ISO 10514-1 and PIM do not, so
/// a program of those dialects may name a variable so.
#[test]
fn asm_and_volatile_are_reserved_under_gm2_only() {
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        let kinds = lex_kinds("ASM VOLATILE", dialect);
        assert_eq!(kinds, [TokenKind::Asm, TokenKind::Volatile, TokenKind::Eof]);
    }
    let src = "MODULE M; VAR ASM, VOLATILE: INTEGER; BEGIN ASM := 1; VOLATILE := ASM END M.";
    for dialect in [Dialect::Iso, Dialect::Pim] {
        let kinds = lex_kinds("ASM VOLATILE", dialect);
        assert_eq!(kinds, [TokenKind::Ident, TokenKind::Ident, TokenKind::Eof]);
        let opts = CompileOptions::default().with_dialect(dialect);
        assert!(compile_with_options(src, opts).is_ok(), "{dialect:?}");
    }
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Iso);
    assert!(compile_with_options(src, opts).is_err());
}

/// The ASM statement reads the gm2 manual's grammar: a template alone is a
/// basic asm, and each `:` opens the outputs, the inputs and the clobbers.
#[test]
fn gm2_asm_statement_reads_its_operand_lists() {
    let gm2 = ParseOptions {
        dialect: Dialect::Gm2Iso,
        ..ParseOptions::iso()
    };
    let src = r#"MODULE M; VAR x, y: INTEGER; BEGIN
        ASM("nop");
        ASM VOLATILE("add %[o], %1" : [o] "+r" (x) : "r" (y + 1) : "cc", "memory");
        ASM("" : : : "memory")
    END M."#;
    let unit = parse_with_options(src, gm2.clone()).expect("parses");
    let dumped = dump_ast(&unit);
    assert!(dumped.contains("(asm \"nop\")"), "{dumped}");
    assert!(
        dumped.contains(
            "(asm volatile \"add %[o], %1\" (outputs ([o] \"+r\" x)) (inputs (\"r\" (+ y 1))) \
             (clobbers \"cc\" \"memory\"))"
        ),
        "{dumped}"
    );
    assert!(
        dumped.contains("(asm \"\" (outputs) (inputs) (clobbers \"memory\"))"),
        "{dumped}"
    );
    for bad in [
        r#"ASM(x)"#,
        r#"ASM("t" : "=r" x)"#,
        r#"ASM("t" : =r (x))"#,
        r#"ASM("t" : : : rax)"#,
        r#"ASM("t" : : : "a" : "b")"#,
        r#"ASM VOLATILE "t""#,
    ] {
        let src = alloc::format!("MODULE M; VAR x: INTEGER; BEGIN {bad} END M.");
        assert!(parse_with_options(&src, gm2.clone()).is_err(), "{bad}");
    }
}

/// An ASM statement is held to the rules C's asm statement follows, for the
/// target it is compiled for.
#[cfg(feature = "inline-asm")]
#[test]
fn gm2_asm_statement_errors_follow_cs_operand_rules() {
    use crate::badc_codegen::Target;
    let decls = "CONST K = 3; TYPE R = RECORD a, b: INTEGER END; \
                 VAR x, y: LONGCARD; i: INTEGER; r: R;";
    let check = |target: Target, stmt: &str| -> Result<(), String> {
        let src = alloc::format!("MODULE M; {decls} BEGIN {stmt} END M.");
        let opts = CompileOptions::for_target(target).with_dialect(Dialect::Gm2Iso);
        compile_with_options(&src, opts).map(|_| ()).map_err(|e| {
            e.iter()
                .map(|e| e.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        })
    };
    let x64 = Target::LinuxX64;
    let a64 = Target::LinuxAarch64;
    for (target, stmt, error) in [
        (x64, r#"ASM("t" : "=Z" (x))"#, "unsupported constraint `=Z`"),
        (
            x64,
            r#"ASM("t" : "=r" (x) : "1" (y))"#,
            "names no output: the last is 0",
        ),
        (
            x64,
            r#"ASM("t" : "=r" (x + 1))"#,
            "an output must be a variable designator",
        ),
        (
            x64,
            r#"ASM("t" : "=r" ((x)))"#,
            "an output must be a variable designator",
        ),
        (
            x64,
            r#"ASM("t" : : "m" (x + 1))"#,
            "a memory operand must be a variable designator",
        ),
        (
            x64,
            r#"ASM("t" : "=r" (r))"#,
            "an array or a record takes a memory constraint",
        ),
        (
            x64,
            r#"ASM("t" : : "x" (i))"#,
            "an `x` operand is a vector of 16, 32, or 64 bytes",
        ),
        (
            x64,
            r#"ASM("t" : : "I" (40))"#,
            "value 40 out of range for constraint `I`",
        ),
        (
            x64,
            r#"ASM("t" : : "I" (i))"#,
            "constraint `I` requires an integer constant",
        ),
        (
            x64,
            r#"ASM("t" : : : "bogus")"#,
            "unknown register name `bogus`",
        ),
        (
            x64,
            r#"ASM("t" : [a] "=r" (x) : [a] "r" (y))"#,
            "duplicate operand name `a`",
        ),
        (
            x64,
            r#"ASM("%[b]" : [a] "=r" (x))"#,
            "`%[b]` names no operand",
        ),
        (
            x64,
            r#"ASM("t" : "=a" (x), "=a" (y))"#,
            "two outputs bound to one fixed register",
        ),
        (
            a64,
            r#"ASM("t" : "=@ccz" (i))"#,
            "unsupported constraint `=@ccz`",
        ),
        (
            a64,
            r#"ASM("t" : : : "rax")"#,
            "unknown register name `rax`",
        ),
        (
            a64,
            r#"ASM("t" : : "w" (r))"#,
            "an array or a record takes a memory constraint",
        ),
    ] {
        let got = check(target, stmt).expect_err(stmt);
        assert!(got.contains(error), "{stmt}: {got}");
    }
    assert!(check(x64, r#"ASM("t" : "=r" (K))"#).is_err());
    for (target, stmt) in [
        (x64, r#"ASM("t" : "=@ccz" (i) : "I" (K) : "rax")"#),
        (x64, r#"ASM("t" : : "m" (r), "x" (1.5))"#),
        (
            a64,
            r#"ASM("t" : "+r" (x) : "I" (4095), "w" (2.5) : "x9", "memory")"#,
        ),
    ] {
        check(target, stmt).unwrap_or_else(|e| panic!("{stmt}: {e}"));
    }
}

/// The conditional-compilation pragmas see the target through the
/// equations XDS sets for it; `-D` and `-U` override them, and a parse with
/// no target names none.
#[test]
fn pragmas_name_the_target_through_xds_equations() {
    use crate::badc_codegen::Target;
    let selected = |options: ParseOptions, cond: &str| -> bool {
        let src =
            alloc::format!("MODULE M; <* IF {cond} THEN *> VAR yes: INTEGER; <* END *> END M.");
        let unit = parse_with_options(&src, options).expect("parses");
        dump_ast(&unit).contains("yes")
    };
    for (target, cpu, os, family, env) in [
        (Target::LinuxX64, "X86_64", "LINUX", "UNIX", "linux-x64"),
        (
            Target::LinuxAarch64,
            "AARCH64",
            "LINUX",
            "UNIX",
            "linux-aarch64",
        ),
        (
            Target::MacOSAarch64,
            "AARCH64",
            "MACOS",
            "UNIX",
            "macos-aarch64",
        ),
        (
            Target::WindowsX64,
            "X86_64",
            "WINNT",
            "WIN32",
            "windows-x64",
        ),
        (
            Target::WindowsAarch64,
            "AARCH64",
            "WINNT",
            "WIN32",
            "windows-arm64",
        ),
    ] {
        let opts = ParseOptions::iso().with_target(target);
        let cond = alloc::format!(
            "(TARGET_CPU = \"{cpu}\") AND (TARGET_OS = \"{os}\") AND \
             (TARGET_FAMILY = \"{family}\") AND (ENV_TARGET = \"{env}\") AND NOT TARGET_BIGENDIAN"
        );
        assert!(selected(opts.clone(), &cond), "{target:?}");
        let other = if cpu == "X86_64" { "AARCH64" } else { "X86_64" };
        let redefined = opts.clone().with_define("TARGET_CPU", other);
        assert!(selected(
            redefined,
            &alloc::format!("TARGET_CPU = \"{other}\"")
        ));
        let undefined = ParseOptions {
            undefines: alloc::vec![String::from("TARGET_OS")],
            ..opts
        };
        assert!(!selected(undefined, "DEFINED(TARGET_OS)"), "{target:?}");
        assert_eq!(
            CompileOptions::for_target(target).parse.target,
            Some(target)
        );
    }
    assert!(!selected(
        ParseOptions::iso(),
        "DEFINED(TARGET_CPU) OR DEFINED(ENV_TARGET)"
    ));
}

/// An actual smaller than one element of an `ARRAY OF WORD` formal is refused,
/// for a variable and a value parameter alike.
#[test]
fn an_actual_smaller_than_a_word_is_refused_for_array_of_word() {
    use super::sema::analyze_unit;
    let msg = "an argument of 1 byte(s) is smaller than the open array's element of 8 bytes";
    for (formal, arg) in [("VAR x: ARRAY OF WORD", "r.b"), ("x: ARRAY OF WORD", "r.b")] {
        let src = format!(
            "MODULE W; FROM SYSTEM IMPORT WORD; TYPE R = RECORD a, b: CHAR END; VAR r: R;
PROCEDURE F({formal}); END F;
BEGIN F({arg}) END W."
        );
        let errs = analyze_unit(&parse_ok(&src)).expect_err(formal);
        assert!(
            errs.iter().any(|e| e.message == msg),
            "{formal} {arg}: {errs:?}"
        );
    }
}

/// A string constant longer than one character is no scalar value: VAL,
/// a type transfer of another size, and an assignment to WORD refuse it.
#[test]
fn a_longer_string_is_refused_where_a_scalar_is_expected() {
    use super::sema::analyze_unit;
    for (stmt, msg) in [
        (
            "c := VAL(CARDINAL, 'ab')",
            "VAL takes no array, record or string",
        ),
        (
            "c := CARDINAL('ab')",
            "a type transfer to or from an array, record or string needs equal sizes",
        ),
        (
            "w := 'ab'",
            "expression type is not assignment-compatible with target type",
        ),
    ] {
        let src = format!(
            "MODULE S; FROM SYSTEM IMPORT WORD; VAR c: CARDINAL; w: WORD;\nBEGIN {stmt} END S."
        );
        let errs = analyze_unit(&parse_ok(&src)).expect_err(stmt);
        assert!(errs.iter().any(|e| e.message == msg), "{stmt}: {errs:?}");
    }
}

/// A constant expression is checked by the run-time rules and then folded:
/// a value outside its type, a division by zero and a real overflow are
/// errors where the run time traps, and an operation the run time refuses
/// is refused.
#[test]
fn a_constant_is_checked_and_folded_as_at_run_time() {
    use super::sema::analyze_unit;
    let module = |decl: &str| {
        format!(
            "MODULE K; FROM SYSTEM IMPORT CAST;\nTYPE Color = (red, green, blue); CS = SET OF Color;\n  R = RECORD a, b: SHORTCARD END;\nCONST {decl};\nEND K.\n"
        )
    };
    for (decl, msg) in [
        (
            "k = -MIN(INTEGER)",
            "the constant 2147483648 is outside the type's range -2147483648..2147483647",
        ),
        (
            "k = ABS(MIN(SHORTINT))",
            "the constant 128 is outside the type's range -128..127",
        ),
        (
            "k = VAL(CARDINAL, -1)",
            "the constant -1 is outside the type's range 0..4294967295",
        ),
        (
            "k = CHR(300)",
            "the constant 300 is outside the type's range 0..255",
        ),
        (
            "k = VAL(BOOLEAN, 2)",
            "the constant 2 is outside the type's range 0..1",
        ),
        (
            "k = VAL(Color, 7)",
            "the constant 7 is outside the type's range 0..2",
        ),
        (
            "k = INT(MAX(LONGCARD))",
            "the constant 18446744073709551615 is outside the type's range -2147483648..2147483647",
        ),
        (
            "k = MAX(LONGCARD) * MAX(LONGCARD)",
            "integer overflow in constant expression",
        ),
        (
            "k = R{300, 1}",
            "the constant 300 is outside the type's range 0..255",
        ),
        ("k = MIN(INTEGER) DIV 0", "division by zero in constant"),
        ("k = 1.0 / 0.0", "division by zero in constant"),
        ("k = 1.0E308 * 10.0", "real overflow in constant expression"),
        (
            "k = MAX(REAL) * 2.0",
            "real overflow in constant expression",
        ),
        (
            "k = VAL(SHORTREAL, MAX(LONGREAL))",
            "real overflow in constant expression",
        ),
        (
            "k = CMPLX(1.0, 1.0) / CMPLX(0.0, 0.0)",
            "division by zero in constant",
        ),
        (
            "k = TRUNC(1.0E10)",
            "the constant 10000000000 is outside the type's range -2147483648..2147483647",
        ),
        ("k = green + blue", "incompatible binary operand types"),
        ("k = 101C + 102C", "incompatible binary operand types"),
        ("k = 'abc' < 'abd'", "incompatible binary operand types"),
        ("k = CS{1}", "a set element is not of the set's base type"),
        ("k = CS{red} + BITSET{5}", "incompatible SET operand types"),
    ] {
        let src = module(decl);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(decl);
        assert!(errs.iter().any(|e| e.message == msg), "{decl}: {errs:?}");
    }
    for decl in [
        "k = FLOAT(2.5)",
        "k = LFLOAT(FLOAT(3))",
        "k = INT('A')",
        "k = INT(TRUE)",
        "k = ORD(BITSET{1})",
        "k = VAL(INTEGER, 'A')",
        "k = VAL(LONGCARD, 18446744073709551615)",
        "k = VAL(CHAR, VAL(REAL, 65.5))",
        "k = CAST(BITSET, VAL(REAL, 1.0))",
        "k = MAX(LONGCARD) - 1 + 1",
    ] {
        let src = module(decl);
        assert!(analyze_unit(&parse_ok(&src)).is_ok(), "{decl}");
    }
}

#[test]
fn for_control_variables_belong_to_the_enclosing_block() {
    for dialect in [Dialect::Iso, Dialect::Pim, Dialect::Gm2Iso, Dialect::Gm2Pim] {
        let check = |decl: &str| {
            let src = format!("MODULE M; {decl} END M.");
            let opts = ParseOptions {
                dialect,
                ..ParseOptions::iso()
            };
            analyze_unit(&parse_with_options(&src, opts).expect(decl))
        };
        let global = "VAR i: INTEGER; PROCEDURE P; BEGIN FOR i := 1 TO 2 DO END END P;";
        assert_eq!(check(global).is_ok(), dialect.gm2(), "{dialect:?}");
        for decl in [
            "PROCEDURE P(VAR i: INTEGER); BEGIN FOR i := 1 TO 2 DO END END P;",
            "PROCEDURE P; VAR i: INTEGER; PROCEDURE Q; BEGIN FOR i := 1 TO 2 DO END END Q; END P;",
            "VAR r: RECORD i: INTEGER END; BEGIN WITH r DO FOR i := 1 TO 2 DO END END",
        ] {
            let errs = check(decl).expect_err(decl);
            assert_eq!(errs.len(), 1, "{dialect:?} {decl}: {errs:?}");
            assert!(
                errs[0]
                    .message
                    .contains("FOR control variable must be local")
            );
        }
        for decl in [
            "VAR i: INTEGER; BEGIN FOR i := 1 TO 2 DO END",
            "PROCEDURE P(i: INTEGER); BEGIN FOR i := 1 TO 2 DO END END P;",
            "VAR i: INTEGER; PROCEDURE P; VAR i: INTEGER; BEGIN FOR i := 1 TO 2 DO END END P;",
        ] {
            check(decl).expect(decl);
        }
    }
}

/// Subrange bounds, CASE labels, FOR steps, array bounds, LEN dimensions
/// and repetition counts are constant expressions checked and folded as
/// CONST declarations are; a subrange's bounds are of one ordinal type,
/// of its host type when one is named and within its range (PIM4 6.3).
#[test]
fn every_constant_site_checks_and_folds_as_a_declaration() {
    use super::sema::analyze_unit;
    let module = |decl: &str| {
        format!(
            "MODULE K;\nTYPE Color = (red, green, blue); Hen = (hen, chick, rooster);\nVAR i: INTEGER; c: CHAR;\n{}{decl};\nEND K.\n",
            if decl.starts_with("PROCEDURE") {
                ""
            } else {
                "TYPE "
            }
        )
    };
    for (decl, msg) in [
        (
            "T = CARDINAL[-5..5]",
            "the constant -5 is outside the type's range 0..4294967295",
        ),
        (
            "T = BOOLEAN[0..5]",
            "the bounds of a subrange are not of its host type",
        ),
        (
            "T = [green..rooster]; VAR t: T;\nPROCEDURE P; BEGIN t := MAX(T); i := ORD(t) END P",
            "the bounds of a subrange are not of one type",
        ),
        (
            "T = [MIN(INTEGER)..MAX(CARDINAL)]",
            "the bounds of a subrange are not of one type",
        ),
        ("T = REAL[1..2]", "a subrange's host type is not ordinal"),
        ("T = [1..2.0]", "expected ordinal constant expression"),
        (
            "T = [CHR(300)..'z']",
            "the constant 300 is outside the type's range 0..255",
        ),
        (
            "T = ARRAY [10..1] OF CHAR",
            "subrange lower bound 10 exceeds upper bound 1",
        ),
        (
            "T = ARRAY [0..MAX(INTEGER) + 1] OF CHAR",
            "the constant 2147483648 is outside the type's range -2147483648..2147483647",
        ),
        (
            "PROCEDURE P; BEGIN CASE i OF MAX(INTEGER) + 1: END END P",
            "the constant 2147483648 is outside the type's range -2147483648..2147483647",
        ),
        (
            "PROCEDURE P; BEGIN CASE c OF 'ab': END END P",
            "a CASE label is not of the selector's type",
        ),
        (
            "PROCEDURE P; VAR i: INTEGER; BEGIN FOR i := 1 TO 2 BY 1 DIV 0 DO END END P",
            "division by zero in constant",
        ),
        (
            "PROCEDURE P; VAR i: INTEGER; BEGIN FOR i := 1 TO 2 BY 1.0 DO END END P",
            "a FOR step is not a whole-number constant",
        ),
        (
            "PROCEDURE P; VAR c: CHAR; BEGIN FOR c := 'a' TO 'z' BY 'b' DO END END P",
            "a FOR step is not a whole-number constant",
        ),
    ] {
        let src = module(decl);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(decl);
        assert_eq!(errs.len(), 1, "{decl}: {errs:?}");
        assert_eq!(errs[0].message, msg, "{decl}");
    }
    for decl in [
        "T = [-5..5]",
        "T = CARDINAL[1..10]",
        "T = [FALSE..TRUE]",
        "T = Color[green..blue]",
        "T = ['a'..CHR(ORD('a') + 25)]",
        "T = ARRAY [0..2 * 3 - 1] OF Color",
        "PROCEDURE P; BEGIN CASE i OF 2 + 2, 3 * 3: END END P",
        "PROCEDURE P; VAR i: INTEGER; BEGIN FOR i := 10 TO 1 BY -(2 * 2) DO END END P",
    ] {
        let src = module(decl);
        assert!(analyze_unit(&parse_ok(&src)).is_ok(), "{decl}");
    }
}

/// A whole-number literal operand of ABS stays a literal, as ABS keeps
/// its operand's type; one of BNOT or MAKEADR takes the expected type as in
/// an assignment, and one of CAST or a type transfer takes the target type
/// when it holds the value, else the narrowest standard type that does.
#[test]
fn a_literal_operand_takes_the_type_its_context_expects() {
    use super::sema::analyze_unit;
    let module = |body: &str| {
        format!(
            "MODULE K; FROM SYSTEM IMPORT CAST, MAKEADR, ADDRESS;\nVAR l: LONGINT; c: CARDINAL; a: ADDRESS;\nBEGIN\n  {body}\nEND K.\n"
        )
    };
    for body in [
        "l := ABS(-3000000000)",
        "l := BNOT 3000000000",
        "c := BNOT 0",
        "l := CAST(LONGINT, 18446744073709551615)",
        "c := CAST(CARDINAL, -1)",
        "l := LONGINT(3000000000)",
        "a := MAKEADR(0FFFFFFFFFFH)",
    ] {
        let src = module(body);
        assert!(analyze_unit(&parse_ok(&src)).is_ok(), "{body}");
    }
    let src = module("c := BNOT 5000000000");
    let errs = analyze_unit(&parse_ok(&src)).expect_err("BNOT");
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "the constant 5000000000 is outside the type's range 0..4294967295"
    );
}

/// Types are equal by name, procedure types by their parameter lists; a
/// VAR parameter takes an actual of its own type; a SYSTEM storage type
/// takes a value of its size (PIM4 9.1, 10.1 and 12).
#[test]
fn compatibility_is_by_name_and_storage_types_by_size() {
    use super::sema::analyze_unit;
    let module = |body: &str| {
        format!(
            "MODULE K; FROM SYSTEM IMPORT WORD, BYTE, ADDRESS;\nTYPE A = ARRAY [0..3] OF INTEGER; D = [0..9];\n  P = POINTER TO INTEGER; Q = POINTER TO INTEGER;\nVAR a: A; a2: ARRAY [0..3] OF INTEGER; p: P; q: Q; ad: ADDRESS;\n  w: WORD; b: BYTE; i: INTEGER; l: LONGINT; d: D; c: CARDINAL; ok: BOOLEAN;\nPROCEDURE SetC(VAR x: CARDINAL); BEGIN x := 100 END SetC;\nPROCEDURE SetW(VAR x: WORD); BEGIN END SetW;\nPROCEDURE SetA(VAR x: ADDRESS); BEGIN END SetA;\nBEGIN\n  {body}\nEND K.\n"
        )
    };
    for (body, msg) in [
        (
            "a := a2",
            "expression type is not assignment-compatible with target type",
        ),
        (
            "p := q",
            "expression type is not assignment-compatible with target type",
        ),
        ("ok := p = q", "incompatible binary operand types"),
        ("SetC(d)", "VAR argument type does not match parameter type"),
        ("SetW(i)", "VAR argument type does not match parameter type"),
        (
            "w := i",
            "expression type is not assignment-compatible with target type",
        ),
        (
            "ok := w",
            "expression type is not assignment-compatible with target type",
        ),
        (
            "b := w",
            "expression type is not assignment-compatible with target type",
        ),
    ] {
        let src = module(body);
        let errs = analyze_unit(&parse_ok(&src)).expect_err(body);
        assert_eq!(errs.len(), 1, "{body}: {errs:?}");
        assert_eq!(errs[0].message, msg, "{body}");
    }
    for body in [
        "a := a; p := NIL; ok := p = NIL; ad := p; p := ad; ok := ad = q",
        "SetC(c); SetW(l); SetW(ad); SetA(p)",
        "w := l; l := w; w := ad; w := 5; b := 'x'; c := d; d := c",
    ] {
        let src = module(body);
        assert!(analyze_unit(&parse_ok(&src)).is_ok(), "{body}");
    }
}

/// A warning's level is its catalog code's default, and an analyzed
/// program's warnings reach `Program::warnings` in the file and on the line
/// of the unit their span names.
#[test]
fn sema_warnings_become_program_diagnostics() {
    let span = Span {
        start: 0,
        end: 1,
        unit: 3,
    };
    let warning = ParseError::new(ErrorKind::RangeException, span, "w");
    let d = warning.to_diagnostic("w.mod", "", &LineMap::new(""));
    assert_eq!((d.code, d.level), (Code::RANGE_EXCEPTION, Level::Warning));
    let error = ParseError::new(ErrorKind::Semantic, span, "e");
    let d = error.to_diagnostic("e.mod", "", &LineMap::new(""));
    assert_eq!(d.level, Level::Error);

    let src = "MODULE W;\nVAR x: INTEGER;\nBEGIN\n  x := 1\nEND W.\n";
    let opts = ParseOptions {
        unit: 3,
        ..ParseOptions::default()
    };
    let unit = parse_with_options(src, opts).expect("parse");
    let mut typed = analyze_unit(&unit).expect("analyze");
    assert!(typed.warnings.is_empty());
    let at = src.find("x :=").unwrap() as u32;
    let span = Span {
        start: at,
        end: at + 1,
        unit: 3,
    };
    typed
        .warnings
        .push(ParseError::new(ErrorKind::RangeException, span, "w"));
    let names = [(3, String::from("w.mod"))];
    let diags = warning_diagnostics(&typed, &[&unit], &names);
    let loc = diags[0].loc.as_ref().expect("located");
    assert_eq!((loc.file.as_str(), loc.line), ("w.mod", 4));
    assert_eq!(
        (diags[0].level, diags[0].text.as_str()),
        (Level::Warning, "w")
    );
}

#[test]
fn gm2_declaration_attributes_follow_their_declarations() {
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        let check = |decl: &str| {
            let src = format!("MODULE M; {decl} END M.");
            parse_with_options(
                &src,
                ParseOptions {
                    dialect,
                    ..ParseOptions::iso()
                },
            )
        };
        for decl in [
            "VAR a: INTEGER; <* noreturn *> VAR b: INTEGER;",
            "PROCEDURE P <* unused *>; END P;",
            "PROCEDURE P(x: INTEGER <* noreturn *>); END P;",
            "PROCEDURE P(x: INTEGER <* unused(2) *>); END P;",
            "TYPE R = RECORD x: INTEGER <* noreturn *> END;",
            "TYPE T = INTEGER <* noreturn *>;",
            "VAR v: CHAR <* unused *>;",
            "VAR x: INTEGER; BEGIN x := 1; <* unused *>",
        ] {
            let errs = check(decl).expect_err(decl);
            assert_eq!(errs[0].kind, ErrorKind::Syntax, "{decl}: {errs:?}");
        }
        for decl in [
            "PROCEDURE P <* noreturn *>; BEGIN HALT END P;",
            "PROCEDURE P(x: INTEGER <* unused *>): INTEGER <* noreturn *>; BEGIN HALT END P;",
            "TYPE R = RECORD x: INTEGER <* unused *> END;",
            "<* IF FALSE THEN *> <* noreturn *> <* END *>",
        ] {
            check(decl).expect(decl);
        }
    }
}

#[test]
fn unused_record_fields_cannot_be_selected_even_through_with() {
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        let check = |body: &str| {
            let src = format!(
                "MODULE M;
                 TYPE R = RECORD a, b: CHAR <* unused, bytealignment (8) *>;
                                  c: CHAR; d: CHAR <* unused *> END;
                 VAR r: R; p: POINTER TO R;
                 BEGIN {body} END M."
            );
            let opts = ParseOptions {
                dialect,
                ..ParseOptions::iso()
            };
            analyze_unit(&parse_with_options(&src, opts).expect(body))
        };
        let errs = check("r.a := r.b; WITH r DO c := d END; p^.d := r.c; HALT(SIZE(r.a))")
            .expect_err("unused");
        assert_eq!(errs.len(), 5, "{dialect:?} {errs:?}");
        for (err, name) in errs.iter().zip(["a", "b", "d", "d", "a"]) {
            assert_eq!(
                err.message,
                format!("record field '{name}' was declared as unused by a pragma")
            );
            assert_eq!(err.span.end - err.span.start, 1);
        }
        check("r.c := 'x'; WITH r DO c := p^.c END").expect("unmarked fields");
    }
}

#[test]
fn constants_bind_variable_and_procedure_names_before_folding() {
    for (decl, at) in [
        (
            "FROM SYSTEM IMPORT ADR; VAR z: INTEGER; CONST pz = ADR(z);",
            "ADR(z)",
        ),
        (
            "TYPE T = ARRAY [0..1] OF PROC; PROCEDURE P0; END P0; PROCEDURE P1; END P1; CONST hook = P1; table = T{P0, P1};",
            "P0",
        ),
        (
            "TYPE T = RECORD f: PROC END; PROCEDURE P; END P; CONST alias = P; handler = T{alias};",
            "alias",
        ),
        (
            "FROM SYSTEM IMPORT ADR; PROCEDURE P; VAR x: INTEGER; CONST p = ADR(x); END P;",
            "ADR(x)",
        ),
    ] {
        let src = format!("MODULE M; {decl} END M.");
        let errs = analyze_unit(&parse_ok(&src)).expect_err(decl);
        assert_eq!(errs.len(), 1, "{decl}: {errs:?}");
        assert_eq!(errs[0].kind, ErrorKind::Semantic);
        assert!(
            errs[0]
                .message
                .contains("address is not a compile-time constant")
        );
        assert_eq!(errs[0].span.slice(&src), at);
    }
    for decl in [
        "PROCEDURE P; END P; CONST alias = P; BEGIN alias",
        "CONST n = width + 1; width = SIZE(x); VAR x: INTEGER; a: ARRAY [0..n] OF CHAR;",
    ] {
        let src = format!("MODULE M; {decl} END M.");
        analyze_unit(&parse_ok(&src)).expect(decl);
    }
    let unit = parse_ok("MODULE M; FROM SYSTEM IMPORT ADR; CONST p = ADR(missing); END M.");
    assert!(
        analyze_unit(&unit).expect_err("missing")[0]
            .message
            .contains("undeclared identifier")
    );
}

#[test]
fn gm2_keeps_an_implicitly_imported_enumerator_visible() {
    let check = |dialect: Dialect, decl: &str| {
        let opts = ParseOptions {
            dialect,
            ..ParseOptions::iso()
        };
        let def = parse_with_options(
            "DEFINITION MODULE E; TYPE S = (padding, valid, invalid); END E.",
            opts.clone(),
        )
        .expect("definition");
        let src = format!("MODULE M; {decl} END M.");
        let main = parse_with_options(&src, opts).expect(decl);
        analyze_modules(&[&def], &[], &main)
    };
    let import = "FROM E IMPORT S; TYPE X = (noException, invalid, outofrange);";
    let valid =
        format!("{import} VAR s: S; a: ARRAY [0..ORD(invalid)] OF CHAR; BEGIN s := invalid");
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        let program = check(dialect, &valid).expect("the imported binding prevails");
        assert_eq!(program.warnings.len(), 1);
        let warning = &program.warnings[0];
        assert_eq!(warning.kind.diag_code(), Code::SHADOWED_BINDING);
        assert!(warning.message.contains("'invalid' is unreachable"));
        assert_eq!(program.types.get(program.globals[1].ty).size, 3);
        let invalid = format!("{import} VAR x: X; BEGIN x := invalid");
        assert!(
            check(dialect, &invalid)
                .expect_err("wrong type")
                .iter()
                .any(|e| e.kind == ErrorKind::Type)
        );
        for bad in [
            "FROM E IMPORT S; VAR invalid: INTEGER;",
            "FROM E IMPORT invalid; TYPE X = (noException, invalid);",
            "TYPE S = (padding, valid, invalid); X = (noException, invalid);",
        ] {
            let errs = check(dialect, bad).expect_err(bad);
            assert!(
                errs.iter()
                    .any(|e| e.message.contains("duplicate declaration")),
                "{bad} {errs:?}"
            );
        }
    }
    for dialect in [Dialect::Iso, Dialect::Pim] {
        let errs = check(dialect, &valid).expect_err("duplicate enumerator");
        assert!(errs[0].message.contains("duplicate declaration"));
    }
}

/// Unnamed tags select a layout without reserving storage. The C ABI
/// treats each variant part as a union, even inside an arm of another.
#[test]
fn nested_variant_tags_occupy_storage_only_when_named() {
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim, Dialect::Iso, Dialect::Pim] {
        for (outer, inner, a, b, size) in [
            ("", "", 0, 1, 2),
            ("", "inner", 0, 2, 3),
            ("outer", "", 1, 2, 3),
            ("outer", "inner", 1, 3, 4),
        ] {
            let src = format!(
                "MODULE M;
                TYPE R = RECORD
                    CASE {outer}: BOOLEAN OF
                        TRUE: a: CHAR;
                              CASE {inner}: BOOLEAN OF TRUE: b: CHAR | FALSE: n: CHAR END
                      | FALSE: i: CHAR
                    END
                END;
                VAR r: R;
                END M."
            );
            let opts = ParseOptions {
                dialect,
                ..ParseOptions::iso()
            };
            let unit = parse_with_options(&src, opts).expect("record");
            for target in [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64] {
                let p = analyze_modules_for_target(&[], &[], Some(&unit), target).expect("layout");
                let ty = p.types.get(p.globals[0].ty);
                let M2TypeKind::Record { fields, .. } = &ty.kind else {
                    panic!("record")
                };
                let offset = |s: &str| fields.iter().find(|f| f.name == s).expect(s).offset;
                assert_eq!(
                    (offset("a"), offset("i"), offset("b"), offset("n"), ty.size),
                    (a, a, b, b, size),
                    "{dialect:?} {target:?} {src}"
                );
            }
        }
    }
}
