use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::diag::{Code, Level};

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
    let pim = lex("foo_bar", Dialect::Pim);
    assert_eq!(pim.errors.len(), 1);
    assert_eq!(pim.errors[0].kind, ErrorKind::Dialect);
}

#[test]
fn lex_numbers_chars_and_subrange() {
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
            TokenKind::RealLit(0.0),
            TokenKind::RealLit(1.0),
            TokenKind::RealLit(1e5),
            TokenKind::RealLit(1e5),
            TokenKind::RealLit(1e-5),
            TokenKind::RealLit(2.5),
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
        assert_eq!(value, exp);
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
    assert_eq!(value, "h\u{00e9}llo");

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
fn parse_and_lex_adversarial_edge_cases() {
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
fn parse_stony_brook_and_xds_win32_extensions() {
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
