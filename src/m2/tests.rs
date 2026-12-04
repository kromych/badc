use alloc::vec::Vec;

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
