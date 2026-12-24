//! GNU line markers and `#line` directives (C99 6.10.4), which the
//! preprocessor, the lexer and the assembler read.

/// One parsed GNU-style line marker (`# N "file" [flags]`) or
/// C99 `#line N "file"` directive. The `#` prefix is already
/// stripped by the lexer's `#`-line handler, so we see the
/// body bytes only.
#[derive(Debug)]
pub(crate) struct LineMarker {
    /// 1-based line number to attribute to the *next* source
    /// line. The lexer subtracts 1 (so the trailing `\n` of the
    /// marker bumps the counter to exactly this value).
    pub(crate) line: usize,
    /// Filename, if the marker carries one. `None` for bare
    /// `#line N` (C99 6.10.4 says: keep the existing file).
    pub(crate) file: Option<alloc::string::String>,
    /// GNU flag 2 follows the file name: the text returns to a file
    /// after an inclusion.
    pub(crate) returning: bool,
}

/// Parse a `#`-prefix-stripped line as a GNU line marker
/// (` N "file" [flags]` -- one or more spaces between fields)
/// or a C99 `#line` directive (`line N "file"`). Returns the
/// marker on a successful match, `None` for any other shape.
///
/// Recognizes:
///   * `#line N`               -> `LineMarker { line: N, file: None }`
///   * `#line N "file"`        -> `LineMarker { line: N, file: Some("file") }`
///   * `# N "file"`            -> same (GNU shape, no `line` keyword)
///   * `# N "file" 1 2 3 4`    -> same; of the trailing flags only 2
///     (`returning`) is recorded
///
/// The filename is the string literal's value ([`decode_string_body`]).
/// Anything malformed (missing digits, unterminated quote) returns
/// `None` and falls through to the historical `#`-line skip.
pub(crate) fn parse_line_marker(body: &[u8]) -> Option<LineMarker> {
    let mut i = 0;
    while i < body.len() && (body[i] == b' ' || body[i] == b'\t') {
        i += 1;
    }
    // Optional `line` keyword (C99 #line). GNU markers go
    // straight to the digit.
    if body[i..].starts_with(b"line") {
        i += 4;
        while i < body.len() && (body[i] == b' ' || body[i] == b'\t') {
            i += 1;
        }
    }
    // Line number.
    let digit_start = i;
    while i < body.len() && body[i].is_ascii_digit() {
        i += 1;
    }
    if i == digit_start {
        return None;
    }
    let line_str = core::str::from_utf8(&body[digit_start..i]).ok()?;
    let line: usize = line_str.parse().ok()?;
    while i < body.len() && (body[i] == b' ' || body[i] == b'\t') {
        i += 1;
    }
    // Optional `"file"` part.
    let file = if i < body.len() && body[i] == b'"' {
        i += 1;
        let start = i;
        while i < body.len() && body[i] != b'"' {
            i += if body[i] == b'\\' { 2 } else { 1 };
        }
        // Unterminated string -- bail rather than partially update.
        if i >= body.len() {
            return None;
        }
        Some(decode_string_body(&body[start..i]))
    } else {
        None
    };
    // The flags (1 enter, 2 return, 3 system header, 4 extern "C")
    // follow the closing quote.
    let returning = file.is_some()
        && body[i + 1..]
            .split(|b| b.is_ascii_whitespace())
            .any(|f| f == b"2");
    Some(LineMarker {
        line,
        file,
        returning,
    })
}

/// The value of a narrow string literal's body (C99 6.4.5, escapes as
/// 6.4.4.4 and universal character names as 6.4.3 give them), read as
/// UTF-8: a line marker's or `#line`'s file name, whose non-ASCII bytes
/// gcc writes as octal escapes. An unknown escape stands for its character.
pub(crate) fn decode_string_body(body: &[u8]) -> alloc::string::String {
    let mut out = alloc::vec::Vec::with_capacity(body.len());
    let mut i = 0;
    let digits = |from: usize, max: usize, radix: u32| {
        let n = (body[from..].iter().take(max))
            .take_while(|b| (**b as char).is_digit(radix))
            .count();
        let v = (body[from..from + n].iter()).fold(0u32, |v, b| {
            v.wrapping_mul(radix) + (*b as char).to_digit(radix).unwrap_or(0)
        });
        (v, n)
    };
    while i < body.len() {
        if body[i] != b'\\' || i + 1 == body.len() {
            out.push(body[i]);
            i += 1;
            continue;
        }
        let esc = body[i + 1];
        i += 2;
        match esc {
            b'0'..=b'7' => {
                let (v, n) = digits(i - 1, 3, 8);
                out.push(v as u8);
                i += n - 1;
            }
            b'x' => {
                let (v, n) = digits(i, usize::MAX, 16);
                out.push(if n == 0 { b'x' } else { v as u8 });
                i += n;
            }
            b'u' | b'U' => {
                let (v, n) = digits(i, if esc == b'u' { 4 } else { 8 }, 16);
                let ch = char::from_u32(v).unwrap_or(char::REPLACEMENT_CHARACTER);
                out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                i += n;
            }
            _ => out.push(match esc {
                b'a' => 7,
                b'b' => 8,
                b'f' => 12,
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                b'v' => 11,
                other => other,
            }),
        }
    }
    alloc::string::String::from_utf8_lossy(&out).into_owned()
}
