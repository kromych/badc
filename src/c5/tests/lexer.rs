//! Token-stream tests that exercise `Lexer::next` in isolation.

use super::{LexHarness, Tok, Token};

#[test]
fn empty_source_yields_eof() {
    let mut h = LexHarness::new("");
    assert_eq!(h.next(), Tok::EOF);
}

#[test]
fn whitespace_only_yields_eof() {
    let mut h = LexHarness::new("   \t\n   ");
    assert_eq!(h.next(), Tok::EOF);
}

#[test]
fn integer_literal() {
    let mut h = LexHarness::new("42");
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 42);
    assert_eq!(h.next(), Tok::EOF);
}

#[test]
fn hex_literal_lower_and_upper() {
    let mut h = LexHarness::new("0xff 0xABCD");
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 0xff);
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 0xABCD);
}

// C99 6.4.4.1: every integer base carries the same u/U/l/L suffix;
// octal and binary literals must record it like decimal and hex do.
#[test]
fn integer_suffix_recorded_for_every_base() {
    let cases: &[(&str, i64, u8, bool)] = &[
        ("010u", 8, 0, true),
        ("0777UL", 511, 1, true),
        ("01ll", 1, 2, false),
        ("0b101u", 5, 0, true),
        ("0b1LL", 1, 2, false),
        ("0xFFull", 255, 2, true),
        ("42lu", 42, 1, true),
        ("7", 7, 0, false),
    ];
    for &(src, val, l_count, unsigned) in cases {
        let mut h = LexHarness::new(src);
        assert_eq!(h.next(), Token::Num, "{src}");
        assert_eq!(h.ival(), val, "{src}");
        assert_eq!(h.int_suffix(), (l_count, unsigned), "{src}");
        assert_eq!(h.next(), Tok::EOF, "{src}");
    }
}

// C99 6.4.2.1: both spellings of a character intern as one symbol.
#[test]
fn extended_identifier_spellings_intern_as_one_symbol() {
    let mut h = LexHarness::new("caf\u{e9} caf\\u00e9 caf\\U000000E9 cafe \\u03b1\u{3b2}");
    let names: Vec<String> = (0..5)
        .map(|_| {
            assert_eq!(h.next(), Token::Id);
            h.name().to_string()
        })
        .collect();
    assert_eq!(
        names,
        [
            "caf\u{e9}",
            "caf\u{e9}",
            "caf\u{e9}",
            "cafe",
            "\u{3b1}\u{3b2}"
        ]
    );
    assert_eq!(
        h.symbols.iter().filter(|s| s.name == "caf\u{e9}").count(),
        1
    );
    assert_eq!(h.next(), Tok::EOF);
}

#[test]
fn keywords_resolve_to_their_tokens() {
    let mut h = LexHarness::new("int char if else while return sizeof");
    let expected = [
        Token::Int,
        Token::Char,
        Token::If,
        Token::Else,
        Token::While,
        Token::Return,
        Token::Sizeof,
    ];
    for tok in expected {
        assert_eq!(h.next(), tok);
    }
    assert_eq!(h.next(), Tok::EOF);
}

#[test]
fn identifier_interned_in_symbol_table() {
    let mut h = LexHarness::new("foo bar foo");
    assert_eq!(h.next(), Token::Id);
    assert_eq!(h.name(), "foo");
    let foo_idx = h.symbols.len() - 1;

    assert_eq!(h.next(), Token::Id);
    assert_eq!(h.name(), "bar");
    assert_ne!(h.symbols.len() - 1, foo_idx);

    // The second `foo` reuses the existing symbol.
    let prev_len = h.symbols.len();
    assert_eq!(h.next(), Token::Id);
    assert_eq!(h.name(), "foo");
    assert_eq!(h.symbols.len(), prev_len);
}

#[test]
fn string_literal_lands_in_data_segment() {
    // The lexer alone leaves the trailing NUL off so adjacent string
    // literals can concatenate; the parser adds it back. So in raw
    // lexer output we only see the bytes themselves.
    let mut h = LexHarness::new(r#""abc""#);
    assert_eq!(h.next(), '"');
    let addr = h.ival() as usize;
    assert_eq!(&h.data[addr..addr + 3], b"abc");
}

#[test]
fn string_literal_escape_sequences() {
    // Lexer alone -- no trailing NUL (parser adds it).
    let mut h = LexHarness::new(r#""a\nb""#);
    assert_eq!(h.next(), '"');
    let addr = h.ival() as usize;
    assert_eq!(&h.data[addr..addr + 3], b"a\nb");
}

#[test]
fn char_literal_returns_num_token() {
    let mut h = LexHarness::new("'A'");
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 'A' as i64);
}

#[test]
fn char_literal_newline_escape() {
    let mut h = LexHarness::new(r"'\n'");
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), '\n' as i64);
}

#[test]
fn standalone_bang_is_not_eof() {
    // Regression: `!` used to be lexed as `tk=0` (EOF) when not followed
    // by `=`, which broke unary NOT and made `!1` look like an empty
    // expression to the parser.
    let mut h = LexHarness::new("!1");
    assert_eq!(h.next(), '!');
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 1);
}

#[test]
fn compound_operators_disambiguated() {
    let mut h = LexHarness::new("== != <= >= && || << >> ++ --");
    let expected = [
        Token::EqOp,
        Token::NeOp,
        Token::LeOp,
        Token::GeOp,
        Token::Lan,
        Token::Lor,
        Token::ShlOp,
        Token::ShrOp,
        Token::Inc,
        Token::Dec,
    ];
    for tok in expected {
        assert_eq!(h.next(), tok);
    }
}

#[test]
fn single_char_operators() {
    let mut h = LexHarness::new("+ - * / % = < > & | ^");
    let expected = [
        Token::AddOp,
        Token::SubOp,
        Token::MulOp,
        Token::DivOp,
        Token::ModOp,
        Token::Assign,
        Token::LtOp,
        Token::GtOp,
        Token::AndOp,
        Token::OrOp,
        Token::XorOp,
    ];
    for tok in expected {
        assert_eq!(h.next(), tok);
    }
}

#[test]
fn punctuation_tokens_are_their_byte_values() {
    // `[` is special-cased to Token::Brak; everything in this set comes
    // back as its raw byte value.
    let mut h = LexHarness::new("(){};,:]");
    for c in "(){};,:]".chars() {
        assert_eq!(h.next(), c);
    }
}

#[test]
fn open_bracket_maps_to_brak_token() {
    let mut h = LexHarness::new("[");
    assert_eq!(h.next(), Token::Brak);
}

#[test]
fn line_comments_are_skipped() {
    let mut h = LexHarness::new("1 // ignored\n 2");
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 1);
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 2);
}

#[test]
fn preprocessor_lines_are_skipped() {
    let mut h = LexHarness::new("#include <stdio.h>\n42");
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 42);
}

#[test]
fn shebang_line_is_skipped_and_line_counter_advances() {
    // The first character of a shebang is `#`, which the lexer treats
    // the same as a `#include` directive -- gobble to end-of-line. The
    // following newline still bumps the line counter so error messages
    // point at the right line in the user's source.
    let mut h = LexHarness::new("#!/usr/bin/env badc\n42");
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.ival(), 42);
    assert_eq!(h.line(), 2);
}

#[test]
fn line_counter_advances_with_newlines() {
    let mut h = LexHarness::new("1\n\n2\n3");
    assert_eq!(h.line(), 1);
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.line(), 1);
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.line(), 3);
    assert_eq!(h.next(), Token::Num);
    assert_eq!(h.line(), 4);
}

#[test]
fn binding_names_seed_their_binding_slot_when_dylibs_provided() {
    // `init_symbols` walks the dylibs the preprocessor parsed and seeds
    // each binding's `local_name` undeclared, with `binding_slot` set to
    // the binding's flat index; a function declaration of the name makes
    // it the `Token::Sys` symbol a call lowers to `Inst::CallExt` with.
    use crate::badc_codegen::program::{Binding, DylibSpec};
    use crate::c5::lexer::{Lexer, SymbolIndex, init_symbols};

    let dylibs = vec![DylibSpec {
        name: "libc".into(),
        path: "libc.so.6".into(),
        bindings: vec![Binding {
            is_variadic: false,
            prototyped: false,
            fixed_args: 1,
            return_type_tag: None,
            param_types: Vec::new(),
            local_name: "malloc".into(),
            real_symbol: "malloc".into(),
            is_data: false,
        }],
        own_header: false,
    }];
    let mut symbols = Vec::new();
    let mut symbol_index = SymbolIndex::new();
    init_symbols(&mut symbols, &mut symbol_index, &dylibs);

    let mut lex = Lexer::new("malloc".to_string());
    let mut data = Vec::new();
    lex.next(&mut symbols, &mut symbol_index, &mut data)
        .expect("lex");
    assert_eq!(lex.tk, Token::Id);

    let sym = symbols
        .iter()
        .find(|s| s.name == "malloc")
        .expect("malloc should be seeded from the dylibs list");
    assert_eq!(sym.class, 0, "a binding alone declares nothing");
    assert_eq!(sym.binding_slot, Some(0), "first binding gets flat-index 0");
}

#[test]
fn line_text_by_number_honors_line_markers() {
    // The diagnostic echo resolves (file, line) through the `#line`
    // markers the preprocessor embeds; the first occurrence of a
    // (file, line) pair wins when an include re-enters a file. The
    // lookup is indexed (a trial-parse diagnostic must not re-scan
    // the buffer), so the semantics are locked here.
    use crate::c5::lexer::Lexer;
    let src = "# 1 \"a.h\"\nint alpha;\nint beta;\n# 7 \"b.h\"\nint gamma;\n# 2 \"a.h\"\nint alpha_again;\n";
    let mut lex = Lexer::new(src.into());
    lex.file = "a.h".into();
    assert_eq!(lex.line_text_by_number(&lex.file, 2), Some("int beta;"));
    // First occurrence wins: a.h line 2 was already indexed above.
    assert_eq!(lex.line_text_by_number(&lex.file, 1), Some("int alpha;"));
    lex.file = "b.h".into();
    assert_eq!(lex.line_text_by_number(&lex.file, 7), Some("int gamma;"));
    assert_eq!(lex.line_text_by_number(&lex.file, 99), None);
    // One entry per marker, not per line.
    assert_eq!(lex.line_index_entries(), 3);
}

/// A line marker's file name is a narrow string literal's value, read as
/// UTF-8: raw UTF-8 bytes, gcc's octal escapes for them, a hexadecimal
/// escape, a universal character name and the simple escapes all spell
/// the name they encode (C99 6.4.4.4, 6.4.3).
#[test]
fn a_line_marker_names_the_file_its_literal_spells() {
    use crate::badc_codegen::line_marker::parse_line_marker;
    for (marker, file) in [
        (" 1 \"caf\u{e9}.c\"", "caf\u{e9}.c"),
        (" 1 \"caf\\303\\251.c\"", "caf\u{e9}.c"),
        (" 1 \"caf\\xc3\\xa9.c\"", "caf\u{e9}.c"),
        (" 1 \"caf\\u00e9.c\"", "caf\u{e9}.c"),
        (" 1 \"a\\\\b \\\"c\\\".c\" 2", "a\\b \"c\".c"),
        ("line 3 \"x\\ty.c\"", "x\ty.c"),
    ] {
        let m = parse_line_marker(marker.as_bytes()).unwrap_or_else(|| panic!("{marker}"));
        assert_eq!(m.file.as_deref(), Some(file), "{marker}");
    }
    assert!(parse_line_marker(b" 1 \"open\\\"").is_none());
}

/// A line's text ends where the next line of its run starts, at the
/// run's last newline, or at the buffer's end: the lookup reads no part
/// of the line to find its end.
#[test]
fn a_line_lookup_ends_each_line_at_the_next_one() {
    use crate::c5::lexer::Lexer;
    let long = "x".repeat(100_000);
    let src = format!("# 1 \"a.c\"\n{long};\nint b;\n# 9 \"h.h\"\nint h;\n# 3 \"a.c\"\nint c;");
    let mut lex = Lexer::new(src);
    lex.file = "a.c".into();
    let first = format!("{long};");
    assert_eq!(lex.line_text_by_number("a.c", 1), Some(first.as_str()));
    assert_eq!(lex.line_text_by_number("a.c", 2), Some("int b;"));
    assert_eq!(lex.line_text_by_number("h.h", 9), Some("int h;"));
    assert_eq!(lex.line_text_by_number("a.c", 3), Some("int c;"));
    assert_eq!(lex.line_text_by_number("a.c", 4), None);
}

#[test]
fn line_index_is_sized_by_markers_and_the_runs_it_answers_from() {
    // A preprocessed unit can run to hundreds of thousands of lines:
    // the index holds an entry per marker and tabulates a run's lines
    // once, when the run first answers, however many lines are asked.
    use crate::c5::lexer::Lexer;
    let mut src = String::from("# 1 \"big.h\"\n");
    for i in 1..=20000 {
        src.push_str(&format!("int v{i};\n"));
    }
    src.push_str("# 1 \"main.c\"\nint last;\n");
    let mut lex = Lexer::new(src);
    lex.file = "main.c".into();
    assert_eq!(lex.line_text_by_number(&lex.file, 1), Some("int last;"));
    assert_eq!((lex.line_index_entries(), lex.line_tables()), (2, 1));
    lex.file = "big.h".into();
    for i in (1..=20000).rev().step_by(97) {
        assert_eq!(
            lex.line_text_by_number(&lex.file, i),
            Some(format!("int v{i};").as_str())
        );
    }
    assert_eq!(lex.line_text_by_number(&lex.file, 20001), None);
    assert_eq!((lex.line_index_entries(), lex.line_tables()), (2, 2));
}

#[test]
fn describe_names_every_token() {
    // The ids are contiguous from `Num`, so this covers every variant and
    // checks a newly added one without listing it. A raw id in a
    // diagnostic is an internal number the reader cannot act on.
    for raw in (Token::Num as i64)..=(Token::LocalLabel as i64) {
        let text = crate::c5::token::describe(Tok(raw));
        assert!(
            !text.starts_with("token id"),
            "token {raw} has no spelling in describe()"
        );
    }
}
