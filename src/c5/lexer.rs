use crate::c5::diag::Code;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::error::C5Error;
use super::ident::{self, Dollar};
use super::symbol::Symbol;
use super::token::{Tok, Token, Ty};

/// Member-alignment cap when no `#pragma pack(N)` is active: none.
/// A member's alignment is then whatever its type or an explicit
/// `__attribute__((aligned(N)))` asks for.
const DEFAULT_PACK: usize = usize::MAX;

/// Largest pack value that packs: 1, 2, 4, 8 and 16 are honored; a
/// larger request packs nothing, since no natural alignment exceeds 16,
/// and it must not clamp an explicit `aligned(N)` either.
const MAX_HONORED_PACK: usize = 16;

/// Clamp a user-supplied pack value. `0` means "default" (matching
/// `#pragma pack()` with no arg); anything above [`MAX_HONORED_PACK`]
/// packs nothing.
fn clamp_pack(n: usize) -> usize {
    if n == 0 || n > MAX_HONORED_PACK {
        DEFAULT_PACK
    } else {
        n
    }
}

/// One parsed `#pragma pack(...)` directive. The lexer scans the
/// directive inline and folds it into the pack state via
/// [`Lexer::apply_pack_directive`].
#[derive(Debug, Clone)]
enum PackDirective {
    /// `#pragma pack(N)` -- the value in effect becomes N.
    Set(usize),
    /// `#pragma pack()` -- the value in effect becomes the default.
    Reset,
    /// `#pragma pack(push[, id][, N])` -- save the value in effect under
    /// the label, then set N when one is given.
    Push(Option<alloc::string::String>, Option<usize>),
    /// `#pragma pack(pop[, id][, N])` -- restore the value the nearest
    /// push (with that label, when one is named) saved, then set N when
    /// one is given.
    Pop(Option<alloc::string::String>, Option<usize>),
}

/// One parsed `#pragma GCC visibility` directive, folded into
/// [`Lexer::visibility_stack`] by [`Lexer::apply_visibility_directive`].
#[derive(Debug, Clone, Copy)]
enum VisibilityDirective {
    /// `push(<vis>)`, `None` for `default`.
    Push(Option<crate::c5::program::SymVisibility>),
    /// `pop` -- drop one frame (no-op at the bottom).
    Pop,
}

/// Decode one UTF-8 code point from the front of `bytes`, returning
/// `(code_point, byte_length)`. A malformed lead or truncated sequence
/// falls back to the single byte interpreted as Latin-1, so the lexer
/// always advances.
pub(crate) fn decode_utf8(bytes: &[u8]) -> (u32, usize) {
    let b0 = bytes[0];
    let (mut cp, len) = if b0 & 0x80 == 0 {
        return (b0 as u32, 1);
    } else if b0 & 0xE0 == 0xC0 {
        ((b0 & 0x1F) as u32, 2)
    } else if b0 & 0xF0 == 0xE0 {
        ((b0 & 0x0F) as u32, 3)
    } else if b0 & 0xF8 == 0xF0 {
        ((b0 & 0x07) as u32, 4)
    } else {
        return (b0 as u32, 1);
    };
    let mut i = 1;
    while i < len && i < bytes.len() && bytes[i] & 0xC0 == 0x80 {
        cp = (cp << 6) | (bytes[i] & 0x3F) as u32;
        i += 1;
    }
    if i < len {
        // Truncated sequence: fall back to the lead byte.
        return (b0 as u32, 1);
    }
    (cp, len)
}

/// UTF-8 encoding of `cp` into `out` (Unicode 3.9 D92), returning the
/// byte count. `cp` must be a scalar value: `scan_ucn` has already
/// barred the surrogates and anything above U+10FFFF.
pub(crate) fn encode_utf8(cp: u32, out: &mut [u8; 4]) -> usize {
    match cp {
        0x0000..=0x007F => {
            out[0] = cp as u8;
            1
        }
        0x0080..=0x07FF => {
            out[0] = 0xC0 | (cp >> 6) as u8;
            out[1] = 0x80 | (cp & 0x3F) as u8;
            2
        }
        0x0800..=0xFFFF => {
            out[0] = 0xE0 | (cp >> 12) as u8;
            out[1] = 0x80 | ((cp >> 6) & 0x3F) as u8;
            out[2] = 0x80 | (cp & 0x3F) as u8;
            3
        }
        _ => {
            out[0] = 0xF0 | (cp >> 18) as u8;
            out[1] = 0x80 | ((cp >> 12) & 0x3F) as u8;
            out[2] = 0x80 | ((cp >> 6) & 0x3F) as u8;
            out[3] = 0x80 | (cp & 0x3F) as u8;
            4
        }
    }
}

/// Outcome of scanning a universal character name.
pub(crate) enum Ucn {
    Ok(u32),
    /// Fewer hex digits than C11 6.4.3p1 requires.
    Incomplete,
    /// Well-formed but naming a code point 6.4.3p2 bars.
    Invalid(u32),
}

/// Hex digit count a `\u` / `\U` name takes (C11 6.4.3p1).
pub(crate) fn ucn_digits(esc: u8) -> usize {
    if esc == b'u' { 4 } else { 8 }
}

/// Universal character name at `bytes[*pos..]`, whose `\u` / `\U`
/// introducer `esc` is already consumed; `*pos` advances past the
/// digits read. C11 6.4.3p2 bars a value below 00A0 other than 0024,
/// 0040 and 0060, the surrogate range D800..DFFF, and anything outside
/// the 10FFFF code space. The lexer and the `#if` evaluator share this
/// so a name means the same in both.
pub(crate) fn scan_ucn(bytes: &[u8], pos: &mut usize, esc: u8) -> Ucn {
    let digits = ucn_digits(esc);
    let mut acc: u32 = 0;
    let mut count = 0;
    while count < digits && *pos < bytes.len() {
        let Some(d) = (bytes[*pos] as char).to_digit(16) else {
            break;
        };
        acc = (acc << 4) | d;
        *pos += 1;
        count += 1;
    }
    if count != digits {
        return Ucn::Incomplete;
    }
    let permitted_low = matches!(acc, 0x24 | 0x40 | 0x60);
    if (acc < 0xA0 && !permitted_low) || (0xD800..=0xDFFF).contains(&acc) || acc > 0x10FFFF {
        return Ucn::Invalid(acc);
    }
    Ucn::Ok(acc)
}

/// Encoding prefix of a string literal or character constant
/// (C11 6.4.5p2, 6.4.4.4p2). `string_prefix_width` maps each to its
/// element width.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StrPrefix {
    None,
    Utf8,
    Wide,
    Char16,
    Char32,
}

/// What an initializer list holds after a `,` (C99 6.7.8p1).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InitEntry {
    Close,
    Designator,
    Value,
}

impl StrPrefix {
    fn spelling(self) -> &'static [u8] {
        match self {
            Self::None => b"",
            Self::Utf8 => b"u8",
            Self::Wide => b"L",
            Self::Char16 => b"u",
            Self::Char32 => b"U",
        }
    }
}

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

/// Parse a single `#`-prefix-stripped line as `pragma pack(...)`.
/// Returns the directive on a successful match, `None` for any
/// other shape (including malformed-pack and non-pack pragmas)
/// so the caller can fall back to "skip the line silently".
///
/// Accepts these shapes:
///   * `pragma pack(N)`                 -> [`PackDirective::Set`]
///   * `pragma pack()`                  -> [`PackDirective::Reset`]
///   * `pragma pack(push[, id][, N])`   -> [`PackDirective::Push`]
///   * `pragma pack(pop[, id][, N])`    -> [`PackDirective::Pop`]
///
/// The arg whitespace is liberal -- any combination of spaces /
/// tabs is accepted between tokens to match how cpp / msvc
/// tolerate user formatting.
fn parse_pragma_pack_line(body: &[u8]) -> Option<PackDirective> {
    let s = core::str::from_utf8(body).ok()?.trim();
    let rest = s.strip_prefix("pragma")?.trim_start();
    let rest = rest.strip_prefix("pack")?.trim_start();
    let after_open = rest.strip_prefix('(')?;
    let close = after_open.find(')')?;
    let inner = after_open[..close].trim();
    if inner.is_empty() {
        return Some(PackDirective::Reset);
    }
    let mut args = inner.split(',').map(str::trim);
    let head = args.next()?;
    if head != "push" && head != "pop" {
        return inner.parse::<usize>().ok().map(PackDirective::Set);
    }
    let mut id = None;
    let mut n = None;
    for arg in args {
        if let Ok(value) = arg.parse::<usize>() {
            if n.is_some() {
                return None;
            }
            n = Some(value);
        } else if id.is_none() && n.is_none() && is_pack_label(arg) {
            id = Some(alloc::string::String::from(arg));
        } else {
            return None;
        }
    }
    Some(if head == "push" {
        PackDirective::Push(id, n)
    } else {
        PackDirective::Pop(id, n)
    })
}

fn is_pack_label(arg: &str) -> bool {
    let mut chars = arg.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Parse a single `#`-prefix-stripped line as `pragma GCC visibility
/// push(<vis>)` or `pragma GCC visibility pop`, returning `None` for any
/// other shape so the caller falls back to skipping the line. The pragma
/// supplies the ELF visibility for declarations in its extent, which the
/// declaration paths sample the same way struct layout samples the pack
/// stack.
fn parse_pragma_visibility_line(body: &[u8]) -> Option<VisibilityDirective> {
    let s = core::str::from_utf8(body).ok()?.trim();
    let rest = s.strip_prefix("pragma")?.trim_start();
    let rest = rest.strip_prefix("GCC")?.trim_start();
    let rest = rest.strip_prefix("visibility")?.trim_start();
    if rest.starts_with("pop") {
        return Some(VisibilityDirective::Pop);
    }
    let rest = rest.strip_prefix("push")?.trim_start();
    let after_open = rest.strip_prefix('(')?;
    let close = after_open.find(')')?;
    let vis = after_open[..close].trim();
    crate::c5::program::SymVisibility::from_gcc_name(vis).map(VisibilityDirective::Push)
}

/// `pragma STDC FP_CONTRACT ON|OFF|DEFAULT` (C99 7.12.2) as the state it
/// sets, `None` for `DEFAULT`; `None` from the outer option for another line.
fn parse_pragma_fp_contract_line(body: &[u8]) -> Option<Option<bool>> {
    let s = core::str::from_utf8(body).ok()?.trim();
    let rest = s.strip_prefix("pragma")?.trim_start();
    let rest = rest.strip_prefix("STDC")?.trim_start();
    match rest.strip_prefix("FP_CONTRACT")?.trim() {
        "ON" => Some(Some(true)),
        "OFF" => Some(Some(false)),
        "DEFAULT" => Some(None),
        _ => None,
    }
}

/// `pragma STDC FENV_ACCESS ON|OFF|DEFAULT` (C17 7.6.1) as the state it
/// sets, off for `DEFAULT`; `None` for another line.
fn parse_pragma_fenv_access_line(body: &[u8]) -> Option<bool> {
    let s = core::str::from_utf8(body).ok()?.trim();
    let rest = s.strip_prefix("pragma")?.trim_start();
    let rest = rest.strip_prefix("STDC")?.trim_start();
    match rest.strip_prefix("FENV_ACCESS")?.trim() {
        "ON" => Some(true),
        "OFF" | "DEFAULT" => Some(false),
        _ => None,
    }
}

/// Where output text the preprocessor did not copy verbatim stands in its
/// source: from output offset `at`, the source line `line_delta` below the
/// one the output line counts and the 1-based `column`, which advances
/// with the text where `linear` -- source text -- and holds where not, for
/// a macro's replacement located at its expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ColumnPlace {
    pub at: u32,
    pub line_delta: u32,
    pub column: u32,
    pub linear: bool,
}

impl ColumnPlace {
    /// The place with its output offset moved by `by`.
    pub(crate) fn moved(self, by: i64) -> Self {
        ColumnPlace {
            at: (i64::from(self.at) + by) as u32,
            ..self
        }
    }
}

/// A run of consecutive lines between two preprocessor line markers:
/// the `lines` lines in `Lexer::src[start..end]` are numbered
/// `first_line`, `first_line + 1`, ... in `LineIndex::files[file_id]`.
struct LineRun {
    file_id: u32,
    first_line: u32,
    lines: u32,
    start: u32,
    end: u32,
    /// The lines' offsets, tabulated when the run first answers.
    starts: core::cell::OnceCell<Vec<u32>>,
}

impl LineRun {
    fn new(file_id: u32, first_line: u32, lines: u32, start: usize, end: usize) -> Self {
        Self {
            file_id,
            first_line,
            lines,
            start: start as u32,
            end: end as u32,
            starts: core::cell::OnceCell::new(),
        }
    }
}

/// Marker-aware view of the preprocessed buffer, mapping (file, line) to
/// the line's byte span in `Lexer::src`. One entry per line marker; a
/// run's line offsets are tabulated when it first answers, so the index
/// grows with the runs diagnostics point into rather than with the
/// buffer, and no question walks a run twice. The first run holding a
/// (file, line) pair answers it. Built once, on the first diagnostic
/// that echoes a source line; the source buffer never changes after
/// construction.
struct LineIndex {
    files: Vec<String>,
    runs: Vec<LineRun>,
    /// Each file's runs, in buffer order.
    by_file: Vec<Vec<u32>>,
}

impl LineIndex {
    /// Byte span of `line` in `files[file_id]`, or `None` when no run
    /// holds it.
    fn span_of(&self, src: &[u8], file_id: u32, line: u32) -> Option<(u32, u32)> {
        let run = (self.by_file.get(file_id as usize)?.iter())
            .map(|&r| &self.runs[r as usize])
            .find(|r| line.checked_sub(r.first_line).is_some_and(|k| k < r.lines))?;
        let text = &src[run.start as usize..run.end as usize];
        let starts = run.starts.get_or_init(|| {
            let after_newline = text
                .iter()
                .enumerate()
                .filter(|&(k, &b)| b == b'\n' && k + 1 < text.len());
            core::iter::once(run.start)
                .chain(after_newline.map(|(k, _)| run.start + k as u32 + 1))
                .collect()
        });
        // The line ends where the next one starts, so a lookup costs the
        // same however long the line is.
        let k = (line - run.first_line) as usize;
        let stop = match starts.get(k + 1) {
            Some(&next) => next - 1,
            None if text.last() == Some(&b'\n') => run.end - 1,
            None => run.end,
        };
        Some((starts[k], stop))
    }
}

#[cfg(test)]
thread_local! {
    /// Source-line lookups through the line index. Read by the test
    /// that a disabled warning locates nothing, so the claim is exact
    /// rather than timed.
    pub(crate) static LINE_LOOKUP: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

#[cfg(test)]
fn note_line_lookup() {
    LINE_LOOKUP.with(|c| c.set(c.get() + 1));
}

#[cfg(not(test))]
fn note_line_lookup() {}

/// Declares [`Lexer`] from its fields in two groups: `state`, what lexing
/// a token may change -- position, token attributes, the file a line marker
/// names, the pack, visibility, floating-point and segment pragmas -- and
/// `config`, what the caller sets once. [`LexerSnapshot`] carries every
/// `state` field, so a field added there is saved and restored without
/// being named again.
macro_rules! lexer {
    (
        state { $( $(#[$sa:meta])* $sv:vis $s:ident : $st:ty, )* }
        config { $( $(#[$ca:meta])* $cv:vis $c:ident : $ct:ty, )* }
    ) => {
        pub(crate) struct Lexer {
            $( $(#[$sa])* $sv $s: $st, )*
            $( $(#[$ca])* $cv $c: $ct, )*
        }

        /// The lexer's `state` fields, which a speculative scan restores.
        #[derive(Clone)]
        pub(crate) struct LexerSnapshot {
            $( $s: $st, )*
        }

        impl Lexer {
            /// Everything lexing may change, for [`Self::restore`]: the
            /// token's attributes type it (C99 6.4.4.1), and a pragma or a
            /// line marker the scan passed must not stay applied.
            pub fn snapshot(&self) -> LexerSnapshot {
                LexerSnapshot { $( $s: self.$s.clone(), )* }
            }

            /// Return to the state a [`Self::snapshot`] took.
            pub fn restore(&mut self, s: LexerSnapshot) {
                $( self.$s = s.$s; )*
            }
        }
    };
}

lexer! {
    state {
        pos: usize,
        /// Byte offset in `src` where the current token begins.
        tok_start: usize,
        pub line: usize,
        /// The end token was produced, and `line` is the input's last line.
        at_end: bool,
        /// Name of the file `self.line` is counting within. Updated
        /// when the lexer crosses a GNU-style line marker (`# N "file"
        /// [flags]`) or a C99 `#line N "file"` directive emitted by
        /// the preprocessor on `#include` entry/exit. Starts as
        /// `"<source>"` for the top-level translation unit and gets
        /// rewritten by the first marker the preprocessor emits.
        pub file: String,

        // Output of the most recent next() call.
        pub tk: Tok,
        pub ival: i64,
        pub curr_id_idx: usize,

        /// Integer-literal suffix shape from the most recent `Token::Num`
        /// produced by `next()`. C99 6.4.4.1 lists the canonical six
        /// suffix combinations; c5 collapses them to a (longness,
        /// unsigned) pair the expression parser consumes to type the
        /// literal. `int_suffix_long`: 0 = no L (default int), 1 = one
        /// L (`long`), 2 = two L (`long long`). `int_suffix_unsigned`:
        /// true if any `u`/`U` appeared in the suffix.
        pub int_suffix_long: u8,
        pub int_suffix_unsigned: bool,
        /// The bit width a Microsoft sized suffix (`i8`, `ui16`, `i32`, `i64`)
        /// gives the most recent `Token::Num`; 0 without one.
        pub int_suffix_width: u8,
        /// `true` when the most recent `Token::Num` was written in decimal.
        /// C99 6.4.4.1 lets a hexadecimal, octal, or binary constant take
        /// an unsigned type when no signed type at its rank fits, while a
        /// decimal constant with no `u` suffix stays signed.
        pub int_is_decimal: bool,

        /// `true` when the most recent `Token::FloatNum` carried an `f`/`F`
        /// suffix (C99 6.4.4.2p4: the constant has type `float`). `ival`
        /// then holds the value already rounded to single precision,
        /// re-widened to f64 bits.
        pub float_suffix_f32: bool,

        /// `true` when it carried an `l`/`L` suffix: the constant has type
        /// `long double`, its value in `ival` at binary64.
        pub float_suffix_long: bool,

        /// `true` when the most recent `'"'` string-literal token came from
        /// a wide (`L"..."`, `u"..."`, `U"..."`) literal. The element width is
        /// in `str_elem_bytes`; the initializer and expression parsers read
        /// this to size the element stride (C99 6.4.5 / C11 6.4.5).
        pub str_is_wide: bool,

        /// Byte width of one element of the most recent wide string literal:
        /// `wchar_bytes` for `L"..."`, 2 for `u"..."` (char16_t), 4 for
        /// `U"..."` (char32_t). Only meaningful when `str_is_wide` is set.
        pub str_elem_bytes: usize,

        /// Encoding prefix of the most recent wide string literal, which fixes
        /// its element type (C11 6.4.5p6). Only meaningful when `str_is_wide`
        /// is set.
        pub str_prefix: StrPrefix,

        /// Encoding prefix of the most recent `Token::Num` character
        /// constant. C11 6.4.4.4p2-p4 types each prefix separately -- `L'x'`
        /// is `wchar_t`, `u'x'` is `char16_t`, `U'x'` is `char32_t` -- so the
        /// width alone does not identify the type. Only meaningful when
        /// `num_is_char` is set. Reset per token in `next`; set in both
        /// character branches of the literal lexer.
        pub char_prefix: StrPrefix,

        /// `true` when the most recent `Token::Num` came from a character
        /// constant rather than an integer constant. C99 6.4.4.4p10 gives
        /// every character constant a fixed type, so the expression parser
        /// must not apply the value-driven rank selection of 6.4.4.1p5.
        /// Reset per token in `next`; set in both literal-lexer character
        /// branches.
        pub num_is_char: bool,

        /// `#pragma pack(N)` stack. Top of stack is the active pack value
        /// at the current source position; struct layout (`aggregate.rs`)
        /// reads it via [`Self::current_pack`] and clamps each field's
        /// natural alignment by it.
        ///
        /// State machine:
        ///   * `pragma pack(N)`         -- replace top of stack with N.
        ///   * `pragma pack()`          -- replace top with the default
        ///                                 (8 -- c5's existing layout cap).
        ///   * `pragma pack(push, N)`   -- push N.
        ///   * `pragma pack(pop)`       -- pop one frame; stack always
        ///                                 keeps at least the bottom default.
        ///
        /// Values are clamped to `[1, 8]` because c5's IR slots at 8
        /// and there's no use for stricter alignment than that. Updates
        /// happen inline as the lexer scans `#pragma pack(...)` lines
        /// (the preprocessor passes them through verbatim instead of
        /// stripping like other pragmas, since pack is position-
        /// dependent within the source and can't be batched up the way
        /// `#pragma binding(...)` is).
        pack: usize,
        /// The values `#pragma pack(push)` saved, each under its label,
        /// innermost last.
        pack_saved: Vec<(Option<alloc::string::String>, usize)>,
        /// Stack of `#pragma GCC visibility push(...)` frames; the top holds
        /// whether the visibility currently in effect is non-preemptible.
        /// Scanned inline like `pack`, and read by the declaration
        /// paths as the default for a declaration that carries no explicit
        /// `visibility` attribute.
        visibility_stack: Vec<Option<crate::c5::program::SymVisibility>>,
        /// Whether `#pragma STDC FP_CONTRACT` is on at the current position
        /// (C99 7.12.2): a product may be contracted with the add or subtract
        /// of the same expression that uses it. Scanned inline like `pack`.
        pub(crate) fp_contract: bool,
        /// Whether `#pragma STDC FENV_ACCESS` is on at the current position
        /// (C17 7.6.1): code may test the floating-point status flags or run
        /// under non-default control modes. Scanned inline like `pack`.
        pub(crate) fenv_access: bool,
        /// Set whenever `fenv_access` turns on; the compiler clears it to the
        /// current state at each function body, so it tells whether any of the
        /// body was translated with the pragma on.
        pub(crate) fenv_access_seen: bool,
        /// The sections MSVC's segment pragmas name here. Scanned inline like
        /// `pack`.
        pub(crate) segments: crate::c5::segment_pragma::Segments,
    }
    config {
        src: Vec<u8>,
        /// Lazily built (file, line) -> byte-span index for diagnostics.
        /// See [`LineIndex`].
        line_index: core::cell::OnceCell<LineIndex>,
        /// The offset of every newline of `src`, built on the first
        /// [`Self::position_at`], so a position costs the same on any line.
        newlines: core::cell::OnceCell<Vec<u32>>,
        /// The last run of adjacent string literals surveyed and found to
        /// carry no encoding prefix, as offsets into `src`: each of its
        /// parts is lexed as a token of its own and would survey the rest
        /// of the run again.
        narrow_run: (usize, usize),
        /// Whether the Microsoft sized integer suffixes are taken (the PE
        /// targets). Set from the target after construction.
        pub ms_int_suffixes: bool,

        /// Byte width of a `wchar_t` element. 4 on the Unix targets and 2 on
        /// Windows (UTF-16). The compiler sets it from the target after
        /// construction; wide string and character literals store this many
        /// bytes per element.
        pub wchar_bytes: usize,

        /// Whether `wchar_t` is signed for the target. Set from the target
        /// alongside `wchar_bytes`; the two together are the type, and the
        /// expression parser reads them to give `L'...'` its type
        /// (C11 6.4.4.4p2).
        pub wchar_signed: bool,

        /// Whether plain `char` is signed for the target (C99 6.2.5p15
        /// leaves it implementation-defined). Set from the target after
        /// construction, like `wchar_bytes`. A single-character constant is
        /// sign-extended when true so `'\x80'` is -128, matching a `char`
        /// lvalue load and a `switch` over `char`-valued case labels.
        pub char_signed: bool,
        /// The state `FP_CONTRACT DEFAULT` sets, from `-ffp-contract`.
        pub(crate) fp_contract_default: bool,
        /// The preprocessor's [`ColumnPlace`]s for the text, by offset.
        pub(crate) column_places: Vec<ColumnPlace>,
    }
}

/// Side index for `Vec<Symbol>` so identifier lookup stops being O(N).
///
/// Layout:
///    * `buckets[hash & mask]` -- head of the chain, `u32::MAX` when empty.
///    * `next[i]` -- previous symbol that landed in the same bucket (or `u32::MAX` to terminate).
///    * `hashes[i]` -- copy of `symbols[i].hash`. Keeps the chain walk in a tight 12-bytes-per-entry
///      stride so the big `Symbol` struct only gets touched on a hash hit.
///
/// Newer entries always land at the head of their bucket, so a chain
/// walk visits the most-recent declaration first -- same behavior the
/// old `.rev()` scan had, which is what shadowing relies on.
pub(crate) struct SymbolIndex {
    buckets: Vec<u32>,
    next: Vec<u32>,
    hashes: Vec<i64>,
    mask: u32,
}

impl SymbolIndex {
    pub fn new() -> Self {
        // 64 buckets is enough for the keyword seed plus a typical
        // small program; we double from there as needed.
        let cap = 64usize;
        Self {
            buckets: vec![u32::MAX; cap],
            next: Vec::new(),
            hashes: Vec::new(),
            mask: (cap - 1) as u32,
        }
    }

    /// Find the most recent live symbol whose `(hash, name)` matches.
    /// `token != 0` filters out any defensively-zeroed entries the way
    /// the old linear scan did; in practice no caller zeroes `token`
    /// today, but the check is cheap and keeps behavior identical.
    pub fn lookup(&self, symbols: &[Symbol], hash: i64, name: &[u8]) -> Option<usize> {
        self.find(symbols, hash, name, |s| s.token != 0 && !s.detached)
    }

    /// The most recent [`Symbol::detached`] slot of the name.
    pub fn lookup_detached(&self, symbols: &[Symbol], hash: i64, name: &[u8]) -> Option<usize> {
        self.find(symbols, hash, name, |s| s.detached)
    }

    fn find(
        &self,
        symbols: &[Symbol],
        hash: i64,
        name: &[u8],
        accept: impl Fn(&Symbol) -> bool,
    ) -> Option<usize> {
        let mut cur = self.buckets[(hash as u32 & self.mask) as usize];
        while cur != u32::MAX {
            let i = cur as usize;
            if self.hashes[i] == hash {
                let s = &symbols[i];
                if s.name.as_bytes() == name && accept(s) {
                    return Some(i);
                }
            }
            cur = self.next[i];
        }
        None
    }

    /// Record that `symbols.len() - 1` was just pushed with the given
    /// hash. Must be called immediately after every `symbols.push(...)`
    /// so the index stays in sync.
    pub fn record(&mut self, hash: i64) {
        let idx = self.hashes.len() as u32;
        // Grow when load factor crosses ~0.75. Doubling keeps the
        // amortised cost flat and the buckets array tiny.
        if (idx as usize + 1) * 4 > self.buckets.len() * 3 {
            self.grow();
        }
        let bucket = (hash as u32 & self.mask) as usize;
        let head = self.buckets[bucket];
        self.next.push(head);
        self.hashes.push(hash);
        self.buckets[bucket] = idx;
    }

    fn grow(&mut self) {
        let new_cap = self.buckets.len() * 2;
        let new_mask = (new_cap - 1) as u32;
        let mut new_buckets = vec![u32::MAX; new_cap];
        // Re-thread oldest-to-newest so the newest entry ends up at
        // the head of its new bucket -- preserves the LIFO property
        // shadowing relies on.
        for i in 0..self.hashes.len() {
            let bucket = (self.hashes[i] as u32 & new_mask) as usize;
            self.next[i] = new_buckets[bucket];
            new_buckets[bucket] = i as u32;
        }
        self.buckets = new_buckets;
        self.mask = new_mask;
    }
}

impl Default for SymbolIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Respell the C99 6.4.6p3 digraphs `<:` `:>` `<%` `%>` as the
/// punctuators they behave as, padded with a space so offsets hold.
/// Literals and comments keep their bytes. `%:` and `%:%:` spell `#` and
/// `##`, which are not tokens of translation phase 7, and stay.
fn respell_digraphs(src: &mut [u8]) {
    let mut i = 0;
    while i + 1 < src.len() {
        let swap = match [src[i], src[i + 1]] {
            [b'<', b':'] => b'[',
            [b':', b'>'] => b']',
            [b'<', b'%'] => b'{',
            [b'%', b'>'] => b'}',
            // Longer punctuators sharing a first byte (C99 6.4p4).
            [b'<', b'<' | b'='] | [b'%', b':' | b'='] => {
                i += 2;
                continue;
            }
            [q @ (b'"' | b'\''), _] => {
                i += 1;
                while i < src.len() && src[i] != q && src[i] != b'\n' {
                    i += if src[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                continue;
            }
            [b'/', b'/'] => {
                i += src[i..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .unwrap_or(src.len() - i);
                continue;
            }
            [b'/', b'*'] => {
                i += 2 + src[i + 2..]
                    .windows(2)
                    .position(|w| w == b"*/")
                    .map_or(src.len() - i - 2, |k| k + 2);
                continue;
            }
            _ => {
                i += 1;
                continue;
            }
        };
        src[i] = swap;
        src[i + 1] = b' ';
        i += 2;
    }
}

impl Lexer {
    pub fn new(source: String) -> Self {
        let mut src = source.into_bytes();
        respell_digraphs(&mut src);
        Self {
            src,
            line_index: core::cell::OnceCell::new(),
            newlines: core::cell::OnceCell::new(),
            narrow_run: (0, 0),
            pos: 0,
            tok_start: 0,
            line: 1,
            at_end: false,
            file: String::from("<source>"),
            tk: Tok::EOF,
            ival: 0,
            curr_id_idx: 0,
            int_suffix_long: 0,
            int_suffix_unsigned: false,
            int_suffix_width: 0,
            ms_int_suffixes: false,
            int_is_decimal: true,
            float_suffix_f32: false,
            float_suffix_long: false,
            str_is_wide: false,
            str_elem_bytes: 4,
            str_prefix: StrPrefix::None,
            char_prefix: StrPrefix::None,
            num_is_char: false,
            wchar_bytes: 4,
            wchar_signed: true,
            char_signed: true,
            // Bottom of the stack is the default pack -- c5 already
            // caps struct alignment at 8, and that's the implicit
            // upper bound here too. Real `#pragma pack(N)` updates
            // happen via `apply_pack_directive`.
            pack: DEFAULT_PACK,
            pack_saved: Vec::new(),
            visibility_stack: vec![None],
            fp_contract: true,
            fp_contract_default: true,
            fenv_access: false,
            fenv_access_seen: false,
            segments: Default::default(),
            column_places: Vec::new(),
        }
    }

    /// C99 6.10.3.2, 6.10.3.3: `#` and `##`, or `%:` and `%:%:`, at
    /// `tok_start` in program text, where no rule takes them.
    fn stray_hash(&self) -> C5Error {
        let rest = &self.src[self.tok_start..];
        let len = [&b"%:%:"[..], b"##", b"%:", b"#"]
            .iter()
            .find(|p| rest.starts_with(p))
            .map_or(1, |p| p.len());
        let spelling = String::from_utf8_lossy(&rest[..len]);
        C5Error::at(
            Code::INVALID_TOKEN,
            &self.file,
            self.line,
            format!("stray `{spelling}` in program: it operates only in a directive"),
        )
    }

    /// The visibility the `#pragma GCC visibility` extent at the current
    /// source position states (`Some(None)` for default); `None` outside any.
    pub fn visibility(&self) -> Option<Option<crate::c5::program::SymVisibility>> {
        (self.visibility_stack.len() > 1).then(|| *self.visibility_stack.last().unwrap())
    }

    /// Active `#pragma pack(N)` value at the current source
    /// position. `aggregate.rs` clamps each struct field's natural
    /// alignment by this when laying out a struct definition. The
    /// default 8 matches c5's pre-existing struct-layout behavior
    /// (no packing); any explicit `#pragma pack(N)` lowers it.
    pub fn current_pack(&self) -> usize {
        self.pack
    }

    /// The pack value a `#pragma pack` directive put in effect, `None`
    /// when none is.
    pub fn pragma_pack(&self) -> Option<usize> {
        Some(self.current_pack()).filter(|&p| p != DEFAULT_PACK)
    }

    /// Apply one parsed `#pragma pack(...)` directive to the stack.
    /// Called from the lexer when it encounters the directive
    /// inline (the preprocessor passes pack pragmas through as
    /// literal `#pragma pack(...)` lines rather than stripping them
    /// like other pragmas, because pack is source-position-
    /// dependent in a way the per-translation-unit `dylibs` /
    /// `bindings` accumulator can't capture).
    /// Tokenize a wide string (`L"..."`, `u"..."`, `U"..."`) or wide
    /// character (`L'...'`) literal. Caller has consumed the prefix;
    /// `self.pos` points at the opening quote. Characters are emitted
    /// into `data` as little-endian values `elem_bytes` wide, one per
    /// code point. The rest of the adjacent run -- further parts with
    /// this prefix and unprefixed parts -- is absorbed into the current
    /// token so the parser's narrow concatenation loop does not
    /// interleave a 1-byte gap, and an `elem_bytes`-wide `0` terminator
    /// is appended at the end.
    /// Parse the rest of a C99 6.4.4.2 hexadecimal floating
    /// constant. The integer hex digits occupy `[mant_start,
    /// self.pos)`; `self.pos` points at the `.` or the binary-
    /// exponent letter `p`/`P`. Consumes the optional fractional
    /// digits, the mandatory `p`/`P` [sign] decimal exponent, and an
    /// optional `f`/`F`/`l`/`L` suffix, returning the value as f64.
    fn lex_hex_float(&mut self, mant_start: usize) -> Result<f64, C5Error> {
        let hex_val = |b: u8| -> Option<u32> {
            match b {
                b'0'..=b'9' => Some((b - b'0') as u32),
                b'a'..=b'f' => Some((b - b'a' + 10) as u32),
                b'A'..=b'F' => Some((b - b'A' + 10) as u32),
                _ => None,
            }
        };
        let mut mant: f64 = 0.0;
        for &b in &self.src[mant_start..self.pos] {
            mant = mant * 16.0 + hex_val(b).unwrap_or(0) as f64;
        }
        if self.pos < self.src.len() && self.src[self.pos] == b'.' {
            self.pos += 1;
            let mut scale = 1.0_f64 / 16.0;
            while self.pos < self.src.len() {
                let Some(d) = hex_val(self.src[self.pos]) else {
                    break;
                };
                mant += d as f64 * scale;
                scale /= 16.0;
                self.pos += 1;
            }
        }
        if self.pos >= self.src.len() || (self.src[self.pos] != b'p' && self.src[self.pos] != b'P')
        {
            return Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                "hexadecimal floating constant requires a binary exponent (`p`)",
            ));
        }
        self.pos += 1;
        let exp_neg = if self.pos < self.src.len()
            && (self.src[self.pos] == b'+' || self.src[self.pos] == b'-')
        {
            let neg = self.src[self.pos] == b'-';
            self.pos += 1;
            neg
        } else {
            false
        };
        let exp_start = self.pos;
        let mut exp: i32 = 0;
        while self.pos < self.src.len() && self.src[self.pos].is_ascii_digit() {
            exp = exp
                .saturating_mul(10)
                .saturating_add((self.src[self.pos] - b'0') as i32);
            self.pos += 1;
        }
        if self.pos == exp_start {
            return Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                "binary exponent has no digits",
            ));
        }
        let mut exp = if exp_neg { -exp } else { exp };
        // C99 6.4.4.2p4: `f`/`F` types the constant `float`, `l`/`L`
        // `long double`. A float value is rounded to single precision
        // below.
        if self.pos < self.src.len() && matches!(self.src[self.pos], b'f' | b'F' | b'l' | b'L') {
            self.float_suffix_f32 = matches!(self.src[self.pos], b'f' | b'F');
            self.float_suffix_long = !self.float_suffix_f32;
            self.pos += 1;
        }
        // Scale by 2^exp through exact doubling / halving so the
        // result needs no std-only float intrinsics.
        while exp > 0 {
            mant *= 2.0;
            exp -= 1;
        }
        while exp < 0 {
            mant *= 0.5;
            exp += 1;
        }
        // An `f`-suffixed constant is a value of type float (C99
        // 6.4.4.2p4-5): round to single precision, kept as f64 bits.
        if self.float_suffix_f32 {
            mant = mant as f32 as f64;
        }
        Ok(mant)
    }

    /// Element width in bytes of a literal carrying `prefix`
    /// (C11 6.4.5p3).
    fn string_prefix_width(&self, prefix: StrPrefix) -> usize {
        match prefix {
            StrPrefix::None | StrPrefix::Utf8 => 1,
            StrPrefix::Wide => self.wchar_bytes,
            StrPrefix::Char16 => 2,
            StrPrefix::Char32 => 4,
        }
    }

    /// Encoding prefix at `pos` when `quote` directly follows it.
    /// `u8` applies to string literals only; C11 6.4.4.4p2 has no `u8`
    /// character constant (C23 added one).
    fn prefix_at(&self, pos: usize, quote: u8) -> StrPrefix {
        let at = |off: usize| self.src.get(pos + off).copied();
        match at(0) {
            Some(b'u') if at(1) == Some(b'8') => {
                if quote == b'"' && at(2) == Some(b'"') {
                    StrPrefix::Utf8
                } else {
                    StrPrefix::None
                }
            }
            Some(b'L') if at(1) == Some(quote) => StrPrefix::Wide,
            Some(b'u') if at(1) == Some(quote) => StrPrefix::Char16,
            Some(b'U') if at(1) == Some(quote) => StrPrefix::Char32,
            _ => StrPrefix::None,
        }
    }

    /// Encoding prefix shared by the run of adjacent string literals
    /// starting at `at`. C99 6.4.5p4 makes a run mixing unprefixed and
    /// prefixed parts one literal carrying that prefix; two different
    /// prefixes in one run have no defined result and are rejected. Scans
    /// without consuming: the parts are lexed afterwards at the width this
    /// resolves to. Returns the offset past the run as well.
    fn survey_string_run(&self, at: usize) -> Result<(StrPrefix, usize), C5Error> {
        let mut pos = at;
        let mut line = self.line;
        let mut found = StrPrefix::None;
        while pos < self.src.len() {
            let prefix = match self.src[pos] {
                b'"' => StrPrefix::None,
                b'L' | b'u' | b'U' => match self.prefix_at(pos, b'"') {
                    StrPrefix::None => break,
                    p => {
                        pos += p.spelling().len();
                        p
                    }
                },
                _ => break,
            };
            if prefix != StrPrefix::None {
                if found != StrPrefix::None && found != prefix {
                    return Err(C5Error::at(
                        Code::INVALID_TOKEN,
                        &self.file,
                        line,
                        "concatenated string literals have different encoding prefixes",
                    ));
                }
                found = prefix;
            }
            pos += 1; // opening quote
            loop {
                match self.src.get(pos) {
                    // Unterminated: the part lexer reports it.
                    None => return Ok((found, pos)),
                    Some(&b'\\') => pos += 2,
                    Some(&b'"') => {
                        pos += 1;
                        break;
                    }
                    Some(&b'\n') => {
                        line += 1;
                        pos += 1;
                    }
                    Some(_) => pos += 1,
                }
            }
            while matches!(self.src.get(pos), Some(b' ' | b'\t' | b'\r' | b'\n')) {
                if self.src[pos] == b'\n' {
                    line += 1;
                }
                pos += 1;
            }
        }
        Ok((found, pos))
    }

    /// Code point named by a universal character name whose `\u` / `\U`
    /// introducer has just been consumed.
    fn read_ucn(&mut self, esc: u8) -> Result<u32, C5Error> {
        let mut pos = self.pos;
        let scanned = scan_ucn(&self.src, &mut pos, esc);
        self.pos = pos;
        match scanned {
            Ucn::Ok(cp) => Ok(cp),
            Ucn::Incomplete => Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                format!(
                    "incomplete universal character name: \\{} takes {} hex digits",
                    esc as char,
                    ucn_digits(esc)
                ),
            )),
            Ucn::Invalid(acc) => Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                format!(
                    "\\{}{:0width$X} is not a valid universal character name",
                    esc as char,
                    acc,
                    width = ucn_digits(esc)
                ),
            )),
        }
    }

    /// C99 6.4.4.4p9: an octal or hexadecimal escape's value fits an
    /// `unsigned char`, or the unsigned type of a wide element of
    /// `elem_bytes` bytes.
    fn check_escape_range(&self, esc: u8, val: i64, elem_bytes: usize) -> Result<(), C5Error> {
        if (val as u64) >> (elem_bytes * 8).min(63) == 0 {
            return Ok(());
        }
        let kind = if esc == b'x' { "hex" } else { "octal" };
        Err(C5Error::at(
            Code::INVALID_TOKEN,
            &self.file,
            self.line,
            format!("{kind} escape sequence out of range"),
        ))
    }

    /// Fold one byte of a character constant into its value
    /// (C99 6.4.4.4p10).
    fn push_char_byte(&mut self, val: i64, count: &mut i64, acc: &mut i64) {
        *count += 1;
        *acc = (*acc << 8) | (val & 0xFF);
        // A single-character constant has the value of its char
        // interpreted as int. Sign-extend on signed-char targets so
        // `'\x80'` is -128, matching a `char` lvalue read.
        let v = if *count == 1 {
            if self.char_signed {
                val as i8 as i64
            } else {
                val & 0xFF
            }
        } else {
            *acc
        };
        // C99 6.4.4.4p10: the constant has type `int`, so the packed
        // bytes wrap into that width -- `'\xF0\x9F\x98\x80'` is negative.
        self.ival = v as i32 as i64;
    }

    fn lex_wide_literal(
        &mut self,
        data: &mut Vec<u8>,
        elem_bytes: usize,
        prefix: StrPrefix,
    ) -> Result<(), C5Error> {
        let quote = self.src[self.pos];
        self.pos += 1;
        // A `wchar_t` array requires `wchar_t` alignment (4 bytes on the
        // Unix targets, 2 on Windows). The host's vectorized wide-string
        // routines (glibc's `wcschr` / `wcslen`) read elements with
        // aligned loads and return wrong results on a misaligned literal,
        // so pad `.data` to a `wchar_t` boundary before interning.
        while !data.len().is_multiple_of(elem_bytes) {
            data.push(0);
        }
        let start_data = data.len() as i64;
        let mut char_value: i64 = 0;
        loop {
            while self.pos < self.src.len() && self.src[self.pos] != quote {
                // A wide literal's elements are Unicode code points
                // (C99 6.4.4.4 / 6.4.5): decode the UTF-8 source bytes
                // so `L'a'` is U+00E1 = 225, not the trailing byte of
                // its two-byte encoding. ASCII passes through unchanged.
                let mut val = if self.src[self.pos] < 0x80 {
                    let b = self.src[self.pos] as i64;
                    self.pos += 1;
                    b
                } else {
                    let (cp, len) = decode_utf8(&self.src[self.pos..]);
                    self.pos += len;
                    cp as i64
                };
                if val == b'\\' as i64 {
                    if self.pos >= self.src.len() {
                        return Err(C5Error::at(
                            Code::INVALID_TOKEN,
                            &self.file,
                            self.line,
                            "unterminated wide-literal escape",
                        ));
                    }
                    let esc = self.src[self.pos];
                    self.pos += 1;
                    match esc {
                        b'a' => val = 0x07,
                        b'b' => val = 0x08,
                        b't' => val = 0x09,
                        b'n' => val = 0x0A,
                        b'v' => val = 0x0B,
                        b'f' => val = 0x0C,
                        b'r' => val = 0x0D,
                        b'\\' => val = b'\\' as i64,
                        b'\'' => val = b'\'' as i64,
                        b'"' => val = b'"' as i64,
                        b'?' => val = b'?' as i64,
                        b'x' => {
                            let mut acc: i64 = 0;
                            let mut count = 0;
                            while self.pos < self.src.len() {
                                let h = self.src[self.pos];
                                let d = match h {
                                    b'0'..=b'9' => (h - b'0') as i64,
                                    b'a'..=b'f' => 10 + (h - b'a') as i64,
                                    b'A'..=b'F' => 10 + (h - b'A') as i64,
                                    _ => break,
                                };
                                acc = acc.saturating_mul(16).saturating_add(d);
                                self.pos += 1;
                                count += 1;
                            }
                            if count == 0 {
                                return Err(C5Error::at(
                                    Code::INVALID_TOKEN,
                                    &self.file,
                                    self.line,
                                    "\\x in wide literal needs at least one hex digit",
                                ));
                            }
                            self.check_escape_range(esc, acc, elem_bytes)?;
                            val = acc;
                        }
                        b'u' | b'U' => val = self.read_ucn(esc)? as i64,
                        b'0'..=b'7' => {
                            let mut acc: i64 = (esc - b'0') as i64;
                            let mut count = 1;
                            while count < 3 && self.pos < self.src.len() {
                                let o = self.src[self.pos];
                                if !(b'0'..=b'7').contains(&o) {
                                    break;
                                }
                                acc = (acc << 3) | (o - b'0') as i64;
                                self.pos += 1;
                                count += 1;
                            }
                            self.check_escape_range(esc, acc, elem_bytes)?;
                            val = acc;
                        }
                        _ => val = esc as i64,
                    }
                }
                if quote == b'"' {
                    // A wide string stores one code point per element at
                    // the target's `wchar_t` width (4 bytes on Unix, 2 on
                    // Windows / UTF-16). A UTF-16 element cannot hold a
                    // code point above U+FFFF; C99 6.4.5 requires the
                    // surrogate-pair encoding (Unicode 3.9 D91).
                    if elem_bytes == 2 && (0x10000..=0x10FFFF).contains(&val) {
                        let v = val - 0x10000;
                        let hi = 0xD800 + (v >> 10);
                        let lo = 0xDC00 + (v & 0x3FF);
                        data.push(hi as u8);
                        data.push((hi >> 8) as u8);
                        data.push(lo as u8);
                        data.push((lo >> 8) as u8);
                    } else {
                        for k in 0..elem_bytes {
                            data.push((val >> (k * 8)) as u8);
                        }
                    }
                } else {
                    char_value = val;
                }
            }
            if self.pos >= self.src.len() {
                return Err(C5Error::at(
                    Code::INVALID_TOKEN,
                    &self.file,
                    self.line,
                    "unterminated wide literal",
                ));
            }
            self.pos += 1; // consume closing quote
            if quote != b'"' {
                self.ival = char_value;
                self.tk = Tok(Token::Num as i64);
                self.num_is_char = true;
                self.char_prefix = prefix;
                return Ok(());
            }
            // Absorb the rest of the run so the wide terminator below
            // isn't split by the parser's narrow concatenation loop. An
            // unprefixed part joins at this run's element width (C99
            // 6.4.5p4); the survey at the run's start has already
            // rejected a differently-prefixed part.
            let saved_pos = self.pos;
            let saved_line = self.line;
            while self.pos < self.src.len() {
                let ch = self.src[self.pos];
                if ch == b' ' || ch == b'\t' || ch == b'\r' {
                    self.pos += 1;
                } else if ch == b'\n' {
                    self.line += 1;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos < self.src.len() && self.src[self.pos] == b'"' {
                self.pos += 1;
                continue;
            }
            let spelling = prefix.spelling();
            if self.src[self.pos..].starts_with(spelling)
                && self.src.get(self.pos + spelling.len()) == Some(&b'"')
            {
                self.pos += spelling.len() + 1;
                continue;
            }
            self.pos = saved_pos;
            self.line = saved_line;
            // `wchar_t`-width NUL terminator.
            for _ in 0..elem_bytes {
                data.push(0);
            }
            self.ival = start_data;
            self.tk = Tok('"' as i64);
            self.str_is_wide = true;
            self.str_elem_bytes = elem_bytes;
            self.str_prefix = prefix;
            return Ok(());
        }
    }

    /// String literal or character constant at `char` element width.
    /// C11 6.4.5p3 makes a `u8` literal UTF-8 with element type `char`,
    /// the same encoding an unprefixed one carries here, so both take
    /// this path. On entry `self.pos` is just past the opening `quote`.
    fn lex_narrow_literal(&mut self, data: &mut Vec<u8>, quote: u8) -> Result<(), C5Error> {
        let start_data = data.len() as i64;
        // C99 6.4.4.4p10: a character constant containing more than one
        // character has an implementation-defined value; the common
        // convention packs the bytes with the first character in the
        // most significant position. A single-character constant keeps
        // its exact value.
        let mut char_acc: i64 = 0;
        let mut char_count: i64 = 0;
        while self.pos < self.src.len() && self.src[self.pos] != quote {
            let mut val = self.src[self.pos] as i64;
            self.pos += 1;
            if val == b'\\' as i64 {
                if self.pos >= self.src.len() {
                    return Err(C5Error::at(
                        Code::INVALID_TOKEN,
                        &self.file,
                        self.line,
                        "unterminated escape sequence",
                    ));
                }
                let esc = self.src[self.pos];
                self.pos += 1;
                match esc {
                    b'a' => val = 0x07,
                    b'b' => val = 0x08,
                    b't' => val = 0x09,
                    b'n' => val = 0x0A,
                    b'v' => val = 0x0B,
                    b'f' => val = 0x0C,
                    b'r' => val = 0x0D,
                    b'\\' => val = b'\\' as i64,
                    b'\'' => val = b'\'' as i64,
                    b'"' => val = b'"' as i64,
                    b'?' => val = b'?' as i64,
                    // A universal character name contributes the UTF-8
                    // encoding of its code point, which is more than one
                    // byte above U+007F.
                    b'u' | b'U' => {
                        let cp = self.read_ucn(esc)?;
                        let mut enc = [0u8; 4];
                        let n = encode_utf8(cp, &mut enc);
                        for &b in &enc[..n] {
                            if quote == b'"' {
                                data.push(b);
                            } else {
                                self.push_char_byte(b as i64, &mut char_count, &mut char_acc);
                            }
                        }
                        continue;
                    }
                    // \xHH -- hex escape, as many hex digits as follow
                    // (C99 6.4.4.4p7).
                    b'x' => {
                        let mut acc: i64 = 0;
                        let mut count = 0;
                        while self.pos < self.src.len() {
                            let Some(d) = (self.src[self.pos] as char).to_digit(16) else {
                                break;
                            };
                            acc = acc.saturating_mul(16).saturating_add(d as i64);
                            self.pos += 1;
                            count += 1;
                        }
                        if count == 0 {
                            return Err(C5Error::at(
                                Code::INVALID_TOKEN,
                                &self.file,
                                self.line,
                                "\\x escape needs at least one hex digit",
                            ));
                        }
                        self.check_escape_range(esc, acc, 1)?;
                        val = acc;
                    }
                    // \NNN -- octal escape, 1..3 digits. Includes plain
                    // `\0` which is just the 1-digit case.
                    b'0'..=b'7' => {
                        let mut acc: i64 = (esc - b'0') as i64;
                        let mut count = 1;
                        while count < 3 && self.pos < self.src.len() {
                            let o = self.src[self.pos];
                            if !(b'0'..=b'7').contains(&o) {
                                break;
                            }
                            acc = (acc << 3) | (o - b'0') as i64;
                            self.pos += 1;
                            count += 1;
                        }
                        self.check_escape_range(esc, acc, 1)?;
                        val = acc;
                    }
                    // Unknown escape -- C says undefined. Pass the literal
                    // char through so legacy fixtures work.
                    _ => val = esc as i64,
                }
            }
            if quote == b'"' {
                data.push(val as u8);
            } else {
                self.push_char_byte(val, &mut char_count, &mut char_acc);
            }
        }
        self.pos += 1;
        if quote == b'"' {
            // NB: no NUL terminator pushed here. Adjacent string
            // literals (`"a" "b"`) concatenate in C, so the parser is
            // the right place to add the single trailing NUL once all
            // the parts have been read.
            self.ival = start_data;
            self.tk = Tok('"' as i64);
            self.str_is_wide = false;
        } else {
            self.tk = Tok(Token::Num as i64);
            self.num_is_char = true;
        }
        Ok(())
    }

    fn apply_pack_directive(&mut self, dir: PackDirective) {
        match dir {
            PackDirective::Set(n) => self.pack = clamp_pack(n),
            PackDirective::Reset => self.pack = DEFAULT_PACK,
            PackDirective::Push(id, n) => {
                self.pack_saved.push((id, self.pack));
                if let Some(n) = n {
                    self.pack = clamp_pack(n);
                }
            }
            PackDirective::Pop(id, n) => {
                // A pop without a matching push restores nothing, and the
                // compilation continues.
                let at = match &id {
                    Some(id) => self
                        .pack_saved
                        .iter()
                        .rposition(|(label, _)| label.as_deref() == Some(id.as_str())),
                    None => self.pack_saved.len().checked_sub(1),
                };
                if let Some(at) = at {
                    self.pack = self.pack_saved[at].1;
                    self.pack_saved.truncate(at);
                }
                if let Some(n) = n {
                    self.pack = clamp_pack(n);
                }
            }
        }
    }

    fn apply_visibility_directive(&mut self, dir: VisibilityDirective) {
        match dir {
            VisibilityDirective::Push(vis) => self.visibility_stack.push(vis),
            VisibilityDirective::Pop => {
                // Keep the bottom frame so `visibility()` always
                // has an answer; popping past it is a user error.
                if self.visibility_stack.len() > 1 {
                    self.visibility_stack.pop();
                }
            }
        }
    }

    /// Where the current token begins, for [`Self::text_from`].
    pub fn tok_start(&self) -> usize {
        self.tok_start
    }

    /// The current token's line and 1-based column.
    pub fn position(&self) -> (u32, u32) {
        self.position_at(self.tok_start)
    }

    /// The 1-based line and column in the source of byte offset `at`, at
    /// or before the current token: the output's own, or where
    /// [`Self::column_places`] places text the preprocessor rewrote.
    pub fn position_at(&self, at: usize) -> (u32, u32) {
        let at = at.min(self.tok_start).min(self.src.len());
        let end = self.tok_start.min(self.src.len());
        let newlines = self.newlines.get_or_init(|| {
            let all = self.src.iter().enumerate().filter(|&(_, &c)| c == b'\n');
            all.map(|(k, _)| k as u32).collect()
        });
        let before = |o: usize| newlines.partition_point(|&n| (n as usize) < o);
        let below = (before(end) - before(at)) as u32;
        let line_start = before(at)
            .checked_sub(1)
            .map_or(0, |k| newlines[k] as usize + 1);
        let line = (self.line as u32).saturating_sub(below);
        let k = self.column_places.partition_point(|p| p.at as usize <= at);
        match k.checked_sub(1).map(|k| self.column_places[k]) {
            Some(p) if p.at as usize >= line_start => {
                let column = match p.linear {
                    true => p.column + (at - p.at as usize) as u32,
                    false => p.column,
                };
                (line + p.line_delta, column)
            }
            _ => (line, (at - line_start + 1) as u32),
        }
    }

    /// The source text from offset `start` up to the current token,
    /// without the white space before that token.
    pub fn text_from(&self, start: usize) -> &str {
        let end = self.tok_start.max(start).min(self.src.len());
        let text = core::str::from_utf8(&self.src[start.min(end)..end]).unwrap_or("");
        text.trim_end()
    }

    /// Return true if the next non-whitespace byte (after the current position) equals `b`.
    /// Used by the compiler to detect `name:` label syntax without consuming the colon.
    pub fn peek_after_whitespace(&self, b: u8) -> bool {
        let mut p = self.pos;
        while p < self.src.len() && self.src[p].is_ascii_whitespace() {
            p += 1;
        }
        p < self.src.len() && self.src[p] == b
    }

    /// True if the next non-whitespace byte is the start of an
    /// identifier. Used by the parse_declarator
    /// nested-paren disambiguator to recognize the redundant-
    /// paren shape `(name[N])` -- the inner declarator is a
    /// regular identifier rather than `*name` or `(*...)`.
    pub fn peek_after_whitespace_starts_ident(&self) -> bool {
        let mut p = self.pos;
        while p < self.src.len() && self.src[p].is_ascii_whitespace() {
            p += 1;
        }
        ident::ident_len(&self.src, p, Dollar::Ident) > 0
    }

    /// Whether the bytes after the current `__attribute__` token spell
    /// `((fallthrough));` (or `__fallthrough__`): the GNU attribute
    /// statement, a null statement rather than a declaration.
    pub fn peek_fallthrough_statement(&self) -> bool {
        let mut p = self.pos;
        let mut eat = |want: &[u8]| {
            while p < self.src.len() && self.src[p].is_ascii_whitespace() {
                p += 1;
            }
            let hit = self.src[p..].starts_with(want);
            p += if hit { want.len() } else { 0 };
            hit
        };
        eat(b"(")
            && eat(b"(")
            && (eat(b"fallthrough") || eat(b"__fallthrough__"))
            && eat(b")")
            && eat(b")")
            && eat(b";")
    }

    /// Whether a `?` appears at the current grouping depth before the
    /// end of the expression region the cursor is in: a depth-0 `,`,
    /// `;`, `:`, or closing bracket ends the region. `depth` accounts
    /// for the already-lexed current token (1 when it opens a group).
    /// String and character literals are skipped. A byte scan, so a
    /// speculative conditional-expression parse (with its data and
    /// relocation staging) runs only when a conditional can be present.
    pub fn scan_ahead_for_cond(&self, mut depth: i64) -> bool {
        let mut p = self.pos;
        while p < self.src.len() {
            match self.src[p] {
                b'?' if depth == 0 => return true,
                b',' | b';' | b':' if depth == 0 => return false,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                }
                q @ (b'"' | b'\'') => {
                    p += 1;
                    while p < self.src.len() && self.src[p] != q {
                        if self.src[p] == b'\\' {
                            p += 1;
                        }
                        p += 1;
                    }
                }
                _ => {}
            }
            p += 1;
        }
        false
    }

    /// True if the next non-whitespace byte is the start of a
    /// numeric literal -- digit or a `.` immediately followed by
    /// a digit (the `.5` form). Used by the constant-initializer
    /// parser to recognize `-LITERAL` (where the next token will
    /// be Num or FloatNum) without consuming the `-` until it
    /// knows what shape follows. Avoids a snapshot/restore round
    /// trip through the lexer state.
    pub fn peek_after_whitespace_starts_digit(&self) -> bool {
        let mut p = self.pos;
        while p < self.src.len() && self.src[p].is_ascii_whitespace() {
            p += 1;
        }
        if p >= self.src.len() {
            return false;
        }
        if self.src[p].is_ascii_digit() {
            return true;
        }
        self.src[p] == b'.' && p + 1 < self.src.len() && self.src[p + 1].is_ascii_digit()
    }

    /// The entry after the current position, which follows a `,` of an
    /// initializer list: its `}`, a designator (`[`, or `.` and a member
    /// name), or a value.
    pub fn peek_initializer_entry(&self) -> InitEntry {
        let p = self.skip_trivia(self.pos);
        match self.src.get(p) {
            Some(b'}') => InitEntry::Close,
            Some(b'[') => InitEntry::Designator,
            Some(b'.')
                if ident::ident_len(&self.src, self.skip_trivia(p + 1), Dollar::Ident) > 0 =>
            {
                InitEntry::Designator
            }
            _ => InitEntry::Value,
        }
    }

    /// The offset of the first byte at or after `p` that is not white
    /// space, a comment or a `#` line (a line marker or a pragma).
    fn skip_trivia(&self, mut p: usize) -> usize {
        let src = &self.src;
        loop {
            while p < src.len() && src[p].is_ascii_whitespace() {
                p += 1;
            }
            let rest = &src[p.min(src.len())..];
            if rest.starts_with(b"/*") {
                p = rest[2..]
                    .windows(2)
                    .position(|w| w == b"*/")
                    .map_or(src.len(), |k| p + k + 4);
            } else if rest.starts_with(b"//") || rest.first() == Some(&b'#') {
                p = rest
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(src.len(), |k| p + k);
            } else {
                return p;
            }
        }
    }

    /// Count top-level comma-separated items in a brace list, starting
    /// just past the outer `{`: no more elements than items initialize an
    /// array (C99 6.7.8p20). Returns the item count (0 for an empty
    /// `{ }`). Trailing commas do not inflate the count.
    pub fn count_top_level_items_in_array(&self) -> usize {
        let bytes = &self.src;
        let mut p = self.pos;
        let mut depth: i32 = 1;
        let mut items: usize = 0;
        // True once the current top-level item has seen content; a
        // trailing comma before `}` leaves it false, so no phantom item.
        let mut cur_has_content = false;
        while p < bytes.len() && depth > 0 {
            let c = bytes[p];
            if c == b'/' && p + 1 < bytes.len() && bytes[p + 1] == b'*' {
                p += 2;
                while p + 1 < bytes.len() && !(bytes[p] == b'*' && bytes[p + 1] == b'/') {
                    p += 1;
                }
                p = (p + 2).min(bytes.len());
                continue;
            }
            if c == b'/' && p + 1 < bytes.len() && bytes[p + 1] == b'/' {
                while p < bytes.len() && bytes[p] != b'\n' {
                    p += 1;
                }
                continue;
            }
            if c == b'"' || c == b'\'' {
                let q = c;
                p += 1;
                while p < bytes.len() && bytes[p] != q {
                    if bytes[p] == b'\\' && p + 1 < bytes.len() {
                        p += 2;
                    } else {
                        p += 1;
                    }
                }
                if p < bytes.len() {
                    p += 1;
                }
                cur_has_content = true;
                continue;
            }
            if c == b'{' || c == b'[' || c == b'(' {
                depth += 1;
                cur_has_content = true;
                p += 1;
                continue;
            }
            if c == b'}' || c == b']' || c == b')' {
                depth -= 1;
                p += 1;
                continue;
            }
            if c == b',' && depth == 1 {
                if cur_has_content {
                    items += 1;
                    cur_has_content = false;
                }
                p += 1;
                continue;
            }
            if !c.is_ascii_whitespace() {
                cur_has_content = true;
            }
            p += 1;
        }
        if cur_has_content {
            items += 1;
        }
        items
    }

    /// Consume the C99 6.4.4.1 integer suffix (`u`/`U` and one or two
    /// `l`/`L` in any combination) and record it in the suffix fields
    /// the expression parser types the literal from, then set `ival` to
    /// `val`. Shared by every integer base so no base drops the suffix.
    ///
    /// Where `ms_int_suffixes` holds, `[u]i8`, `[u]i16`, `[u]i32` and
    /// `[u]i64` in place of the `l`s fix the width (MSVC's sized
    /// suffixes): the value
    /// must fit the width's bits and is read at the signedness the `u`
    /// gives, so `0x80000000i32` is negative.
    fn lex_int_suffix(&mut self, val: i64) -> Result<(), C5Error> {
        let mut l_count: u8 = 0;
        let mut u_seen = false;
        while self.pos < self.src.len() && matches!(self.src[self.pos], b'u' | b'U' | b'l' | b'L') {
            match self.src[self.pos] {
                b'l' | b'L' => l_count = l_count.saturating_add(1),
                _ => u_seen = true,
            }
            self.pos += 1;
        }
        self.int_suffix_long = l_count.min(2);
        self.int_suffix_unsigned = u_seen;
        self.ival = val;
        let Some((width, len)) = self.ms_int_width(self.pos).filter(|_| l_count == 0) else {
            return Ok(());
        };
        let bits = u32::from(width);
        if bits < 64 && (val as u64) >> bits != 0 {
            let suffix = String::from_utf8_lossy(&self.src[self.pos..self.pos + len]);
            return Err(C5Error::at(
                Code::INVALID_TOKEN,
                &self.file,
                self.line,
                format!("integer constant does not fit the {bits} bits of its `{suffix}` suffix"),
            ));
        }
        self.pos += len;
        self.int_suffix_width = width;
        if !u_seen && bits < 64 {
            self.ival = (val << (64 - bits)) >> (64 - bits);
        }
        Ok(())
    }

    /// [`ms_sized_suffix`] at `at`, where the target takes the suffixes.
    fn ms_int_width(&self, at: usize) -> Option<(u8, usize)> {
        self.ms_int_suffixes
            .then(|| ms_sized_suffix(&self.src[at..]))
            .flatten()
    }

    /// Finalize a numeric constant: a digit/suffix run must not be
    /// immediately followed by an identifier character. `1_000`,
    /// `0x1_0000`, `1.0q` are invalid preprocessing numbers (C99 6.4.8)
    /// and require a diagnostic rather than splitting into a number plus
    /// a stray identifier (which the parser would silently misread as a
    /// new declarator, compiling to a truncated value).
    fn end_number(&self) -> Result<(), C5Error> {
        if self.pos < self.src.len() {
            let c = self.src[self.pos];
            let len = ident::char_len(&self.src, self.pos, Dollar::Ident);
            if len > 0 && !c.is_ascii_digit() {
                let shown = String::from_utf8_lossy(&self.src[self.pos..self.pos + len]);
                return Err(C5Error::at(
                    Code::INVALID_TOKEN,
                    &self.file,
                    self.line,
                    format!("invalid numeric constant: unexpected `{shown}` after the number"),
                ));
            }
        }
        Ok(())
    }

    /// The byte span of source line `target` in `file`, recovered by
    /// walking the `#line` markers the preprocessor embedded in the buffer
    /// so the original (file, line) numbering is honored. `None` when no
    /// such line is found.
    fn line_span(&self, file: &str, target: usize) -> Option<(u32, u32)> {
        note_line_lookup();
        // Split the buffer into marker-delimited runs on first use. A
        // diagnostic may be constructed speculatively on a trial-parse
        // path that its caller discards, so this lookup must not
        // re-scan the buffer per call.
        let index = self.line_index.get_or_init(|| {
            let src = &self.src;
            let n = src.len();
            let mut files: Vec<String> = alloc::vec![String::from("<source>")];
            let mut runs: Vec<LineRun> = Vec::new();
            let mut file_id: u32 = 0;
            let mut first_line: u32 = 1;
            let mut start = 0usize;
            let mut lines: u32 = 0;
            let mut i = 0usize;
            while i < n {
                let j = match src[i..].iter().position(|&b| b == b'\n') {
                    Some(k) => i + k,
                    None => n,
                };
                if src[i] == b'#'
                    && let Some(marker) = parse_line_marker(&src[i + 1..j])
                {
                    if i > start {
                        runs.push(LineRun::new(file_id, first_line, lines, start, i));
                    }
                    lines = 0;
                    first_line = marker.line as u32;
                    if let Some(f) = marker.file {
                        file_id = match files.iter().position(|x| *x == f) {
                            Some(id) => id as u32,
                            None => {
                                files.push(f);
                                (files.len() - 1) as u32
                            }
                        };
                    }
                    start = j + 1;
                } else {
                    lines += 1;
                }
                i = j + 1;
            }
            if start < n {
                runs.push(LineRun::new(file_id, first_line, lines, start, n));
            }
            let mut by_file = alloc::vec![Vec::new(); files.len()];
            for (r, run) in runs.iter().enumerate() {
                by_file[run.file_id as usize].push(r as u32);
            }
            LineIndex {
                files,
                runs,
                by_file,
            }
        });
        let file_id = index.files.iter().position(|f| f == file)? as u32;
        index.span_of(&self.src, file_id, u32::try_from(target).ok()?)
    }

    /// The text of source line `target`, trailing whitespace trimmed.
    /// Used to echo the line a diagnostic points at, even when the
    /// parser has read ahead of it (an unused-parameter warning fires
    /// at the closing brace but names the parameter's declaration line).
    pub(crate) fn line_text_by_number(&self, file: &str, target: usize) -> Option<&str> {
        let (start, end) = self.line_span(file, target)?;
        core::str::from_utf8(&self.src[start as usize..end as usize])
            .ok()
            .map(|s| s.trim_end())
    }

    /// The byte offset of source line `target` in the preprocessed
    /// translation unit, which is the position the diagnostic pragmas
    /// resolve on.
    pub(crate) fn line_offset(&self, file: &str, target: usize) -> Option<u32> {
        self.line_span(file, target).map(|(start, _)| start)
    }

    /// Entries the line index holds, 0 when no diagnostic built it.
    #[cfg(test)]
    pub(crate) fn line_index_entries(&self) -> usize {
        self.line_index.get().map_or(0, |i| i.runs.len())
    }

    /// Runs of the line index whose line offsets are tabulated.
    #[cfg(test)]
    pub(crate) fn line_tables(&self) -> usize {
        self.line_index.get().map_or(0, |i| {
            i.runs.iter().filter(|r| r.starts.get().is_some()).count()
        })
    }

    /// Advance to the next token. Identifiers are interned into `symbols`
    /// (with `index` kept in sync); string literals are appended to `data`
    /// and `ival` is set to their start address.
    pub fn next(
        &mut self,
        symbols: &mut Vec<Symbol>,
        index: &mut SymbolIndex,
        data: &mut Vec<u8>,
    ) -> Result<(), C5Error> {
        // Reset the integer-literal suffix fields so a previous
        // `Num` token's suffix does not leak into the next token's
        // type tracking. The integer-literal lex paths set these
        // explicitly before returning a `Token::Num`.
        self.int_suffix_long = 0;
        self.int_suffix_unsigned = false;
        self.int_suffix_width = 0;
        self.int_is_decimal = true;
        self.float_suffix_f32 = false;
        self.float_suffix_long = false;
        self.num_is_char = false;
        self.char_prefix = StrPrefix::None;
        loop {
            if self.pos >= self.src.len() {
                // The final newline ends the last line and opens no other.
                if !self.at_end && self.src.last() == Some(&b'\n') {
                    self.line = self.line.saturating_sub(1);
                }
                self.at_end = true;
                self.tk = Tok::EOF;
                return Ok(());
            }

            let c = self.src[self.pos] as char;
            self.tok_start = self.pos;
            self.pos += 1;

            if c == '\n' {
                self.line += 1;
            } else if c == '#' {
                // The preprocessor writes the lines below at column 0 and
                // indents program text that would start there; any other
                // `#` is an operator outside a directive.
                if self.pos > 1 && self.src[self.pos - 2] != b'\n' {
                    return Err(self.stray_hash());
                }
                // Three `#`-line shapes survive into the lexer:
                //   * GNU line markers `# N "file" [flags]` --
                //     emitted by the preprocessor at every
                //     `#include` boundary so the lexer can
                //     attribute later tokens to the right
                //     `(file, line)` pair. The body parses to
                //     `LineMarker` and the lexer updates state.
                //   * `#pragma pack(...)` and `#pragma GCC visibility
                //     ...` -- the preprocessor passes these through
                //     verbatim (they're source-position-dependent,
                //     unlike the binding / dylib / export pragmas the
                //     preprocessor batches). Parse the args and fold
                //     into the pack state / `visibility_stack`.
                //   * Any other `#` line -- (shebangs,
                //     unrecognized pragmas, stray `#`s the
                //     preprocessor didn't consume). Skip to EOL.
                let line_start = self.pos;
                let mut line_end = line_start;
                while line_end < self.src.len() && self.src[line_end] as char != '\n' {
                    line_end += 1;
                }
                let body = &self.src[line_start..line_end];
                if let Some(marker) = parse_line_marker(body) {
                    // Set self.line one short of the target so the
                    // trailing `\n` (which the outer loop consumes
                    // on its next pass) bumps it to exactly N.
                    self.line = marker.line.saturating_sub(1);
                    if let Some(file) = marker.file {
                        self.file = file;
                    }
                } else if let Some(dir) = parse_pragma_pack_line(body) {
                    self.apply_pack_directive(dir);
                } else if let Some(dir) = parse_pragma_visibility_line(body) {
                    self.apply_visibility_directive(dir);
                } else if let Some(state) = parse_pragma_fp_contract_line(body) {
                    self.fp_contract = state.unwrap_or(self.fp_contract_default);
                } else if let Some(state) = parse_pragma_fenv_access_line(body) {
                    self.fenv_access = state;
                    self.fenv_access_seen |= state;
                } else if let Ok(line) = core::str::from_utf8(body) {
                    self.segments.apply_line(line);
                }
                self.pos = line_end;
            } else if c.is_ascii_alphabetic()
                || c == '_'
                || c == '$'
                || ((c == '\\' || c as u32 >= 0x80)
                    && ident::ident_len(&self.src, self.pos - 1, Dollar::Ident) > 0)
            {
                let start = self.pos - 1;
                let mut hash: i64 = c as i64;
                // A universal character name or a UTF-8 character sends the
                // spelling through the 6.4.2.1p3 check and the name key.
                let mut extended = !(c.is_ascii_alphabetic() || c == '_' || c == '$');
                if extended {
                    self.pos = start + ident::char_len(&self.src, start, Dollar::Ident);
                }
                while self.pos < self.src.len() {
                    let nc = self.src[self.pos];
                    if nc.is_ascii_alphanumeric() || nc == b'_' || nc == b'$' {
                        hash = hash.wrapping_mul(147).wrapping_add(nc as i64);
                        self.pos += 1;
                        continue;
                    }
                    match ident::char_len(&self.src, self.pos, Dollar::Ident) {
                        0 => break,
                        len => {
                            extended = true;
                            self.pos += len;
                        }
                    }
                }
                // C11 6.4.5p2 encoding prefix: `L`, `u`, `U` or `u8`
                // directly before a quote starts a literal rather than an
                // identifier. `u8` is narrow (element type `char`), the
                // others carry a wider element.
                let quote = self.src.get(self.pos).copied().unwrap_or(0);
                let prefix = match quote {
                    b'"' | b'\'' => self.prefix_at(start, quote),
                    _ => StrPrefix::None,
                };
                if prefix != StrPrefix::None && self.pos - start == prefix.spelling().len() {
                    if quote == b'"' {
                        self.survey_string_run(start)?;
                    }
                    let elem_bytes = self.string_prefix_width(prefix);
                    if elem_bytes > 1 {
                        return self.lex_wide_literal(data, elem_bytes, prefix);
                    }
                    self.pos += 1; // opening quote
                    return self.lex_narrow_literal(data, quote);
                }
                let name_slice = &self.src[start..self.pos];
                self.curr_id_idx = if extended {
                    let spelling = core::str::from_utf8(name_slice).unwrap_or_default();
                    if let Some(text) = ident::ident_error(spelling) {
                        return Err(C5Error::at(
                            Code::INVALID_TOKEN,
                            &self.file,
                            self.line,
                            text,
                        ));
                    }
                    let name = ident::key(spelling);
                    resolve_symbol(symbols, index, name.as_bytes(), hash_name(name.as_bytes()))
                } else {
                    resolve_symbol(symbols, index, name_slice, hash)
                };
                // `__extension__` is a no-op annotation; skip it so it
                // never reaches the parser, whatever it prefixes.
                if symbols[self.curr_id_idx].token == Token::Extension as i64 {
                    continue;
                }
                self.tk = Tok(symbols[self.curr_id_idx].token);
                if self.tk == Token::TypeQual
                    && symbols[self.curr_id_idx].name == "_Atomic"
                    && self.peek_after_whitespace(b'(')
                {
                    self.tk = Tok(Token::Atomic as i64);
                }
                return Ok(());
            } else if c.is_ascii_digit() {
                let int_start = self.pos - 1;
                let mut val = (c as u8 - b'0') as i64;
                // Octal: a leading `0` followed by an octal digit
                // means the literal is base-8 (C99 6.4.4.1: `0644`
                // is `420`). `0` followed by `x`/`X` is hex; that
                // branch is below. A bare `0` keeps `val == 0`.
                if val == 0
                    && self.pos < self.src.len()
                    && (b'0'..=b'7').contains(&self.src[self.pos])
                {
                    // Accumulate via wrapping_mul / wrapping_add so a
                    // full 64-bit octal pattern (the spelling of
                    // ULLONG_MAX) does not trip debug-build overflow
                    // detection; the type picker types it per C99
                    // 6.4.4.1 from the wrapped bit pattern.
                    while self.pos < self.src.len() && (b'0'..=b'7').contains(&self.src[self.pos]) {
                        let digit = (self.src[self.pos] - b'0') as i64;
                        val = val.wrapping_mul(8).wrapping_add(digit);
                        self.pos += 1;
                    }
                    self.lex_int_suffix(val)?;
                    self.tk = Tok(Token::Num as i64);
                    self.int_is_decimal = false;
                    return self.end_number();
                }
                if val == 0
                    && self.pos < self.src.len()
                    && (self.src[self.pos] as char == 'b' || self.src[self.pos] as char == 'B')
                {
                    let mark = self.pos;
                    self.pos += 1;
                    // C23 / GNU C extension: `0b`/`0B` prefixes a binary
                    // integer literal. Accumulate via wrapping_mul so a
                    // 64-bit pattern (`0b1...64...`) doesn't trip
                    // debug-build overflow detection.
                    let mut consumed = 0;
                    while self.pos < self.src.len() {
                        let nc = self.src[self.pos];
                        let digit = match nc {
                            b'0' => 0i64,
                            b'1' => 1i64,
                            _ => break,
                        };
                        val = val.wrapping_mul(2).wrapping_add(digit);
                        self.pos += 1;
                        consumed += 1;
                    }
                    if consumed == 0 {
                        return Err(C5Error::at(
                            Code::INVALID_TOKEN,
                            &self.file,
                            self.line,
                            format!(
                                "binary literal `0{}` has no digits",
                                char::from(self.src[mark])
                            ),
                        ));
                    }
                    self.lex_int_suffix(val)?;
                    self.tk = Tok(Token::Num as i64);
                    self.int_is_decimal = false;
                    return self.end_number();
                }
                if val == 0
                    && self.pos < self.src.len()
                    && (self.src[self.pos] as char == 'x' || self.src[self.pos] as char == 'X')
                {
                    self.pos += 1;
                    let hex_body_start = self.pos;
                    // Accumulate via wrapping_mul / wrapping_add so a
                    // hex literal that fills the full 64-bit range
                    // (e.g. `0xFFFFFFFFFFFFFFFEul`) doesn't trip
                    // debug-build overflow detection. The value is
                    // stored as i64 but interpreted bit-for-bit;
                    // wrap-on-overflow is the right shape for
                    // "build a 64-bit pattern digit-by-digit."
                    while self.pos < self.src.len() {
                        let nc = self.src[self.pos] as char;
                        let digit = if nc.is_ascii_digit() {
                            (nc as u8 - b'0') as i64
                        } else if ('a'..='f').contains(&nc) {
                            (nc as u8 - b'a' + 10) as i64
                        } else if ('A'..='F').contains(&nc) {
                            (nc as u8 - b'A' + 10) as i64
                        } else {
                            break;
                        };
                        val = val.wrapping_mul(16).wrapping_add(digit);
                        self.pos += 1;
                    }
                    // C99 6.4.4.2 hex floating constant: the integer
                    // hex digits are followed by a `.` and/or the
                    // mandatory binary-exponent part `p`/`P`. Detect
                    // either marker here; a plain `0x...` with neither
                    // stays an integer constant. A `.` that begins `..`
                    // is the ellipsis token, not a fractional part
                    // (`case 0x10...0x20:` after macro expansion), so a
                    // hex integer immediately followed by `...` stays an
                    // integer -- a hex float's `.` never precedes a `.`.
                    let next_is_dot = self.pos < self.src.len()
                        && self.src[self.pos] == b'.'
                        && !(self.pos + 1 < self.src.len() && self.src[self.pos + 1] == b'.');
                    let next_is_bexp = self.pos < self.src.len()
                        && (self.src[self.pos] == b'p' || self.src[self.pos] == b'P');
                    if next_is_dot || next_is_bexp {
                        let f = self.lex_hex_float(hex_body_start)?;
                        self.ival = f.to_bits() as i64;
                        self.tk = Tok(Token::FloatNum as i64);
                        return self.end_number();
                    }
                    // C99 6.4.4.1: at least one hex digit must follow
                    // `0x`/`0X`. Checked after the hex-float branch so a
                    // digit-less integer part of a hex float (`0x.5p0`)
                    // stays valid.
                    if self.pos == hex_body_start {
                        return Err(C5Error::at(
                            Code::INVALID_TOKEN,
                            &self.file,
                            self.line,
                            "hex literal `0x` has no digits",
                        ));
                    }
                    self.lex_int_suffix(val)?;
                    self.tk = Tok(Token::Num as i64);
                    self.int_is_decimal = false;
                    return self.end_number();
                }

                while self.pos < self.src.len() {
                    let nc = self.src[self.pos] as char;
                    if !nc.is_ascii_digit() {
                        break;
                    }
                    // Decimal-literal accumulator: wrap around at i64
                    // overflow rather than panicking under debug
                    // builds. C99 says any integer constant outside
                    // the representable range has implementation-
                    // defined behavior; it folds to the wrapped value
                    // at the chosen type's width.
                    val = (val as u64)
                        .wrapping_mul(10)
                        .wrapping_add((nc as u8 - b'0') as u64) as i64;
                    self.pos += 1;
                }

                // Decimal integer suffix: u/U/l/L in any combination
                // (1u, 1L, 1ULL, 1lu, ...). When any suffix letter is
                // present, the literal is unambiguously an integer --
                // no float-suffix `f`/`F` can follow because the
                // standard doesn't allow it on integer literals.
                if self.pos < self.src.len()
                    && (matches!(self.src[self.pos], b'u' | b'U' | b'l' | b'L')
                        || self.ms_int_width(self.pos).is_some())
                {
                    self.lex_int_suffix(val)?;
                    self.tk = Tok(Token::Num as i64);
                    return self.end_number();
                }

                // Float literal: integer body followed by a `.`,
                // `e`/`E` exponent, or an `f`/`F` suffix turns the
                // whole `[int_start..self.pos]` slice into an `f64`.
                // We don't accept a `.` mid-decimal as a separator
                // for anything else (no `1.foo` field access in c5),
                // so the test is unambiguous.
                let next_is_dot = self.pos < self.src.len() && self.src[self.pos] == b'.';
                let next_is_exp = self.pos < self.src.len()
                    && (self.src[self.pos] == b'e' || self.src[self.pos] == b'E');
                let next_is_fsuffix = self.pos < self.src.len()
                    && (self.src[self.pos] == b'f' || self.src[self.pos] == b'F');
                if next_is_dot || next_is_exp || next_is_fsuffix {
                    if next_is_dot {
                        self.pos += 1;
                        while self.pos < self.src.len()
                            && (self.src[self.pos] as char).is_ascii_digit()
                        {
                            self.pos += 1;
                        }
                    }
                    if self.pos < self.src.len()
                        && (self.src[self.pos] == b'e' || self.src[self.pos] == b'E')
                    {
                        self.pos += 1;
                        if self.pos < self.src.len()
                            && (self.src[self.pos] == b'+' || self.src[self.pos] == b'-')
                        {
                            self.pos += 1;
                        }
                        while self.pos < self.src.len()
                            && (self.src[self.pos] as char).is_ascii_digit()
                        {
                            self.pos += 1;
                        }
                    }
                    let body_end = self.pos;
                    if self.pos < self.src.len()
                        && matches!(self.src[self.pos], b'f' | b'F' | b'l' | b'L')
                    {
                        // Floating-point suffix per C99 6.4.4.2p4:
                        // `f`/`F` types the constant `float`, `l`/`L`
                        // `long double`.
                        self.float_suffix_f32 = matches!(self.src[self.pos], b'f' | b'F');
                        self.float_suffix_long = !self.float_suffix_f32;
                        self.pos += 1;
                    }
                    let lit =
                        core::str::from_utf8(&self.src[int_start..body_end]).map_err(|e| {
                            C5Error::at(
                                Code::INVALID_TOKEN,
                                &self.file,
                                self.line,
                                format!("float literal not valid utf-8: {e}"),
                            )
                        })?;
                    let mut f: f64 = lit.parse().map_err(|e| {
                        C5Error::at(
                            Code::INVALID_TOKEN,
                            &self.file,
                            self.line,
                            format!("malformed float literal `{lit}`: {e}"),
                        )
                    })?;
                    // An `f`-suffixed constant is a value of type float
                    // (C99 6.4.4.2p5): round to single precision, kept
                    // as f64 bits.
                    if self.float_suffix_f32 {
                        f = f as f32 as f64;
                    }
                    self.ival = f.to_bits() as i64;
                    self.tk = Tok(Token::FloatNum as i64);
                    return self.end_number();
                }

                self.ival = val;
                self.tk = Tok(Token::Num as i64);
                return self.end_number();
            } else if c == '/' {
                if self.pos < self.src.len() && self.src[self.pos] as char == '/' {
                    self.pos += 1;
                    while self.pos < self.src.len() && self.src[self.pos] as char != '\n' {
                        self.pos += 1;
                    }
                } else if self.pos < self.src.len() && self.src[self.pos] as char == '*' {
                    // C-style `/* ... */` block comment. Track newlines
                    // so `self.line` stays accurate -- error messages
                    // and `__LINE__` upstream depend on it.
                    self.pos += 1;
                    while self.pos + 1 < self.src.len() {
                        if self.src[self.pos] == b'*' && self.src[self.pos + 1] == b'/' {
                            self.pos += 2;
                            break;
                        }
                        if self.src[self.pos] == b'\n' {
                            self.line += 1;
                        }
                        self.pos += 1;
                    }
                } else if self.pos < self.src.len() && self.src[self.pos] as char == '=' {
                    self.pos += 1;
                    self.tk = Tok(Token::AssignOp as i64);
                    self.ival = Token::DivOp as i64;
                    return Ok(());
                } else {
                    self.tk = Tok(Token::DivOp as i64);
                    return Ok(());
                }
            } else if c == '\'' || c == '"' {
                // C99 6.4.5p4: a run whose first part is unprefixed is
                // still one literal carrying a later part's prefix.
                if c == '"' {
                    let at = self.pos - 1;
                    let prefix = if (self.narrow_run.0..self.narrow_run.1).contains(&at) {
                        StrPrefix::None
                    } else {
                        let (prefix, end) = self.survey_string_run(at)?;
                        if prefix == StrPrefix::None {
                            self.narrow_run = (at, end);
                        }
                        prefix
                    };
                    let elem_bytes = self.string_prefix_width(prefix);
                    if elem_bytes > 1 {
                        self.pos -= 1;
                        return self.lex_wide_literal(data, elem_bytes, prefix);
                    }
                }
                return self.lex_narrow_literal(data, c as u8);
            } else {
                let next_char = if self.pos < self.src.len() {
                    self.src[self.pos] as char
                } else {
                    '\0'
                };
                match c {
                    '=' => {
                        if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::EqOp as i64);
                        } else {
                            self.tk = Tok(Token::Assign as i64);
                        }
                    }
                    '+' => {
                        if next_char == '+' {
                            self.pos += 1;
                            self.tk = Tok(Token::Inc as i64);
                        } else if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::AssignOp as i64);
                            self.ival = Token::AddOp as i64;
                        } else {
                            self.tk = Tok(Token::AddOp as i64);
                        }
                    }
                    '-' => {
                        if next_char == '-' {
                            self.pos += 1;
                            self.tk = Tok(Token::Dec as i64);
                        } else if next_char == '>' {
                            self.pos += 1;
                            self.tk = Tok(Token::Arrow as i64);
                        } else if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::AssignOp as i64);
                            self.ival = Token::SubOp as i64;
                        } else {
                            self.tk = Tok(Token::SubOp as i64);
                        }
                    }
                    '!' => {
                        if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::NeOp as i64);
                        } else {
                            // Standalone `!` (logical NOT). Falling
                            // through to tk=0 here used to silently
                            // signal EOF, breaking any expression like
                            // `!x` -- the parser would then complain
                            // about an unexpected eof.
                            self.tk = Tok('!' as i64);
                        }
                    }
                    '<' => {
                        if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::LeOp as i64);
                        } else if next_char == '<' {
                            // `<<` then optional `=` -- `<<=` is a
                            // compound shift-assign; `<<` alone is
                            // the shift operator.
                            self.pos += 1;
                            if self.pos < self.src.len() && self.src[self.pos] == b'=' {
                                self.pos += 1;
                                self.tk = Tok(Token::AssignOp as i64);
                                self.ival = Token::ShlOp as i64;
                            } else {
                                self.tk = Tok(Token::ShlOp as i64);
                            }
                        } else {
                            self.tk = Tok(Token::LtOp as i64);
                        }
                    }
                    '>' => {
                        if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::GeOp as i64);
                        } else if next_char == '>' {
                            self.pos += 1;
                            if self.pos < self.src.len() && self.src[self.pos] == b'=' {
                                self.pos += 1;
                                self.tk = Tok(Token::AssignOp as i64);
                                self.ival = Token::ShrOp as i64;
                            } else {
                                self.tk = Tok(Token::ShrOp as i64);
                            }
                        } else {
                            self.tk = Tok(Token::GtOp as i64);
                        }
                    }
                    '|' => {
                        if next_char == '|' {
                            self.pos += 1;
                            self.tk = Tok(Token::Lor as i64);
                        } else if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::AssignOp as i64);
                            self.ival = Token::OrOp as i64;
                        } else {
                            self.tk = Tok(Token::OrOp as i64);
                        }
                    }
                    '&' => {
                        if next_char == '&' {
                            self.pos += 1;
                            self.tk = Tok(Token::Lan as i64);
                        } else if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::AssignOp as i64);
                            self.ival = Token::AndOp as i64;
                        } else {
                            self.tk = Tok(Token::AndOp as i64);
                        }
                    }
                    '^' => {
                        if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::AssignOp as i64);
                            self.ival = Token::XorOp as i64;
                        } else {
                            self.tk = Tok(Token::XorOp as i64);
                        }
                    }
                    '%' => {
                        if next_char == ':' {
                            return Err(self.stray_hash());
                        }
                        if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::AssignOp as i64);
                            self.ival = Token::ModOp as i64;
                        } else {
                            self.tk = Tok(Token::ModOp as i64);
                        }
                    }
                    '*' => {
                        if next_char == '=' {
                            self.pos += 1;
                            self.tk = Tok(Token::AssignOp as i64);
                            self.ival = Token::MulOp as i64;
                        } else {
                            self.tk = Tok(Token::MulOp as i64);
                        }
                    }
                    '[' => self.tk = Tok(Token::Brak as i64),
                    '?' => self.tk = Tok(Token::Cond as i64),
                    '.' => {
                        // Three consecutive dots -> variadic ellipsis;
                        // `.<digit>` is a C99 6.4.4.2 fractional
                        // floating-constant with an empty integer
                        // part (`.5` == `0.5`); a bare `.` is the
                        // struct-value field-access operator.
                        if self.pos + 1 < self.src.len()
                            && self.src[self.pos] == b'.'
                            && self.src[self.pos + 1] == b'.'
                        {
                            self.pos += 2;
                            self.tk = Tok(Token::Ellipsis as i64);
                        } else if self.pos < self.src.len()
                            && (self.src[self.pos] as char).is_ascii_digit()
                        {
                            // Float-literal start: rewind one byte so
                            // `int_start` (set below) covers the leading
                            // `.`, then consume the digit run +
                            // optional exponent + optional suffix the
                            // same way the digit-led path does.
                            let int_start = self.pos - 1;
                            while self.pos < self.src.len()
                                && (self.src[self.pos] as char).is_ascii_digit()
                            {
                                self.pos += 1;
                            }
                            if self.pos < self.src.len()
                                && (self.src[self.pos] == b'e' || self.src[self.pos] == b'E')
                            {
                                self.pos += 1;
                                if self.pos < self.src.len()
                                    && (self.src[self.pos] == b'+' || self.src[self.pos] == b'-')
                                {
                                    self.pos += 1;
                                }
                                while self.pos < self.src.len()
                                    && (self.src[self.pos] as char).is_ascii_digit()
                                {
                                    self.pos += 1;
                                }
                            }
                            let body_end = self.pos;
                            if self.pos < self.src.len()
                                && matches!(self.src[self.pos], b'f' | b'F' | b'l' | b'L')
                            {
                                // Floating-point suffix per C99
                                // 6.4.4.2p4: `f`/`F` types the constant
                                // `float`, `l`/`L` `long double`.
                                self.float_suffix_f32 = matches!(self.src[self.pos], b'f' | b'F');
                                self.float_suffix_long = !self.float_suffix_f32;
                                self.pos += 1;
                            }
                            let lit = core::str::from_utf8(&self.src[int_start..body_end])
                                .map_err(|e| {
                                    C5Error::at(
                                        Code::INVALID_TOKEN,
                                        &self.file,
                                        self.line,
                                        format!("float literal not valid utf-8: {e}"),
                                    )
                                })?;
                            let mut f: f64 = lit.parse().map_err(|e| {
                                C5Error::at(
                                    Code::INVALID_TOKEN,
                                    &self.file,
                                    self.line,
                                    format!("malformed float literal `{lit}`: {e}"),
                                )
                            })?;
                            // An `f`-suffixed constant is a value of
                            // type float (C99 6.4.4.2p5): round to
                            // single precision, kept as f64 bits.
                            if self.float_suffix_f32 {
                                f = f as f32 as f64;
                            }
                            self.ival = f.to_bits() as i64;
                            self.tk = Tok(Token::FloatNum as i64);
                        } else {
                            self.tk = Tok(Token::Dot as i64);
                        }
                    }
                    _ => {
                        if "!~;{}()],:".contains(c) {
                            self.tk = Tok(c as i64);
                        } else if matches!(c, ' ' | '\t' | '\r' | '\x0B' | '\x0C' | '\0') {
                            // C99 6.4p3 white-space characters separate
                            // tokens and are otherwise ignored. A NUL is
                            // ignored too.
                            continue;
                        } else if c as u32 == 0xEF
                            && self.src.get(self.pos) == Some(&0xBB)
                            && self.src.get(self.pos + 1) == Some(&0xBF)
                        {
                            // UTF-8 byte-order mark; accepted and
                            // skipped.
                            self.pos += 2;
                            continue;
                        } else {
                            // Any other byte cannot start a
                            // preprocessing token (C99 6.4); dropping
                            // it would let the parse re-synchronize
                            // into a different program.
                            let (cp, len) = decode_utf8(&self.src[self.pos - 1..]);
                            let shown = if c.is_ascii_graphic() {
                                format!("`{c}`")
                            } else if len > 1 {
                                let ch = char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER);
                                format!("`{ch}` (U+{cp:04X})")
                            } else {
                                format!("byte 0x{:02X}", c as u32)
                            };
                            return Err(C5Error::at(
                                Code::INVALID_TOKEN,
                                &self.file,
                                self.line,
                                format!("unrecognized character {shown} in source"),
                            ));
                        }
                    }
                }
                return Ok(());
            }
        }
    }
}

pub(crate) fn hash_name(name: &[u8]) -> i64 {
    let mut h: i64 = 0;
    for &b in name {
        h = h.wrapping_mul(147).wrapping_add(b as i64);
    }
    h
}

pub(crate) fn find_symbol(symbols: &[Symbol], index: &SymbolIndex, name: &str) -> Option<usize> {
    let bytes = name.as_bytes();
    index.lookup(symbols, hash_name(bytes), bytes)
}

pub(crate) fn resolve_symbol(
    symbols: &mut Vec<Symbol>,
    index: &mut SymbolIndex,
    name: &[u8],
    hash: i64,
) -> usize {
    if let Some(i) = index.lookup(symbols, hash, name) {
        return i;
    }
    symbols.push(Symbol {
        name: String::from_utf8_lossy(name).to_string(),
        token: Token::Id as i64,
        ..Default::default()
    });
    index.record(hash);
    symbols.len() - 1
}

fn add_keyword(symbols: &mut Vec<Symbol>, index: &mut SymbolIndex, name: &str, token: i64) {
    let hash = hash_name(name.as_bytes());
    symbols.push(Symbol {
        name: name.to_string(),
        token,
        ..Default::default()
    });
    index.record(hash);
}

/// The Microsoft keywords the PE targets take: `__ptr32` makes the pointer
/// it follows 32 bits wide; `__ptr64` (a pointer is 64 bits there already),
/// `__w64` (a portability marker), `__sptr` / `__uptr` (how a 32-bit
/// pointer extends) and `__unaligned` (an access that may be misaligned,
/// which both PE targets' loads and stores allow) qualify without effect;
/// `__builtin_alignof` is `_Alignof`; and `__try`, `__except`, `__finally`
/// and `__leave` are the structured exception handling statements.
/// TODO: `_Alignof` of an `__unaligned` type, which clang reports as 1.
pub(crate) fn init_ms_keywords(symbols: &mut Vec<Symbol>, index: &mut SymbolIndex) {
    for (name, token) in [
        ("__try", Token::SehTry),
        ("__except", Token::SehExcept),
        ("__finally", Token::SehFinally),
        ("__leave", Token::SehLeave),
    ] {
        add_keyword(symbols, index, name, token as i64);
    }
    for name in [
        "__ptr32",
        "__ptr64",
        "__w64",
        "__sptr",
        "__uptr",
        "__unaligned",
    ] {
        add_keyword(symbols, index, name, Token::TypeQual as i64);
    }
    add_keyword(symbols, index, "__builtin_alignof", Token::Alignof as i64);
}

/// C23 6.4.1's `bool`, `true` and `false`: `bool` spells `_Bool`, and the
/// other two are its constants 1 and 0 (C23 6.4.4.6), bound as named
/// constants the way an enumeration constant is.
pub(crate) fn init_c23_keywords(symbols: &mut Vec<Symbol>, index: &mut SymbolIndex) {
    add_keyword(symbols, index, "bool", Token::IntMod as i64);
    add_keyword(symbols, index, "constexpr", Token::Constexpr as i64);
    for (name, val) in [("true", 1), ("false", 0)] {
        symbols.push(Symbol {
            name: name.to_string(),
            token: Token::Id as i64,
            class: Token::Num as i64,
            type_: Ty::Bool as i64,
            val,
            ..Default::default()
        });
        index.record(hash_name(name.as_bytes()));
    }
}

/// Reserved words that map to a non-`Id` token. Library function
/// names used to be listed here so the lexer's pre-seeded set could
/// upgrade them to `Token::Sys` later; the
/// `#pragma binding(...)`-driven seeding now picks each binding's
/// `local_name` up dynamically, so the only Id-class entry left is the
/// ceremonial `main`.
const KEYWORDS: &[(&str, Token)] = &[
    ("char", Token::Char),
    ("else", Token::Else),
    ("enum", Token::Enum),
    ("for", Token::For),
    ("if", Token::If),
    ("int", Token::Int),
    ("return", Token::Return),
    ("sizeof", Token::Sizeof),
    ("_Alignof", Token::Alignof),
    ("__alignof__", Token::Alignof),
    ("__alignof", Token::Alignof),
    ("typeof", Token::Typeof),
    ("__typeof__", Token::Typeof),
    ("__typeof", Token::Typeof),
    ("typeof_unqual", Token::Typeof),
    ("__typeof_unqual__", Token::Typeof),
    ("__typeof_unqual", Token::Typeof),
    ("__auto_type", Token::AutoType),
    ("__attribute__", Token::Attribute),
    ("__attribute", Token::Attribute),
    ("__declspec", Token::Attribute),
    // MSVC inline spellings. `__inline` / `_inline` are hints (the C99
    // keyword); `__forceinline` is a mandatory request tracked distinctly so
    // the inliner can diagnose a request it cannot honor.
    ("__forceinline", Token::ForceInline),
    ("__inline", Token::Inline),
    ("_inline", Token::Inline),
    // C11 6.7.5 alignment specifier. badc caps aggregate alignment at 8
    // (the IR's slot width), so an over-alignment is advisory and the
    // specifier is parsed and discarded like the equivalent
    // `__attribute__((aligned(N)))`. The `alignas` spelling reaches this
    // through `<stdalign.h>`; it is not lexed as a keyword so a C11
    // program may still use it as an identifier.
    ("_Alignas", Token::Attribute),
    ("while", Token::While),
    ("do", Token::Do),
    ("break", Token::Break),
    ("continue", Token::Continue),
    ("goto", Token::Goto),
    ("switch", Token::Switch),
    ("case", Token::Case),
    ("default", Token::Default),
    ("struct", Token::Struct),
    ("float", Token::Float),
    ("double", Token::Double),
    ("_Thread_local", Token::ThreadLocal),
    // GNU C spelling of the C11 thread-local storage class,
    // equivalent to `_Thread_local` for storage-duration purposes.
    ("__thread", Token::ThreadLocal),
    ("extern", Token::Extern),
    ("static", Token::Static),
    ("void", Token::Void),
    // C11 6.7.10 `_Static_assert` and its C23 alias
    // `static_assert`. Both spellings map to the same parser
    // path -- the parser checks the constant-expression argument
    // and surfaces the string-literal as a compile error when
    // the expression is zero.
    ("_Static_assert", Token::StaticAssert),
    ("static_assert", Token::StaticAssert),
    ("_Generic", Token::Generic),
    (
        "__builtin_types_compatible_p",
        Token::BuiltinTypesCompatible,
    ),
    ("__builtin_offsetof", Token::BuiltinOffsetof),
    // Type qualifiers -- consumed everywhere a type qualifier
    // may appear. `_Atomic` followed by `(` is instead the type
    // specifier of C11 6.7.2.4.
    ("_Atomic", Token::TypeQual),
    ("const", Token::TypeQual),
    ("__const", Token::TypeQual),
    ("__const__", Token::TypeQual),
    ("volatile", Token::TypeQual),
    ("__volatile", Token::TypeQual),
    ("__volatile__", Token::TypeQual),
    ("restrict", Token::TypeQual),
    ("__restrict", Token::TypeQual),
    ("__restrict__", Token::TypeQual),
    // x86 named-address-space qualifiers: an access through such a type
    // rides a `%gs:` / `%fs:` segment override (GNU C named address spaces).
    ("__seg_gs", Token::TypeQual),
    ("__seg_fs", Token::TypeQual),
    // MSVC calling-convention decorations. Each badc target has a
    // single calling convention, so these carry no information and are
    // consumed as no-op qualifiers wherever a declarator decoration may
    // appear (`RET __stdcall f(args)`, `RET (__stdcall *fp)(args)`).
    ("__cdecl", Token::TypeQual),
    ("__stdcall", Token::TypeQual),
    ("__fastcall", Token::TypeQual),
    ("__thiscall", Token::TypeQual),
    ("__vectorcall", Token::TypeQual),
    ("_cdecl", Token::TypeQual),
    ("_stdcall", Token::TypeQual),
    ("_fastcall", Token::TypeQual),
    // Integer-type modifiers. `signed`, `unsigned`, and `long` are
    // split off: `signed` changes the meaning of a `char` base
    // (signed-char arrays hold negative values that must load
    // sign-extended); `unsigned` flips the type-tag flag that
    // routes compares through the unsigned ops; `long` selects the
    // 64-bit `Ty::Long` storage class (otherwise an `int`
    // declaration yields a 32-bit slot).
    ("signed", Token::Signed),
    ("__signed", Token::Signed),
    ("__signed__", Token::Signed),
    ("__extension__", Token::Extension),
    ("__label__", Token::LocalLabel),
    ("unsigned", Token::Unsigned),
    ("short", Token::Short),
    ("long", Token::Long),
    ("_Bool", Token::IntMod),
    // C99 6.7.4 `inline` -- the inliner reads the flag set on the
    // function symbol when this keyword leads its decl-specs.
    ("inline", Token::Inline),
    ("__inline", Token::Inline),
    ("__inline__", Token::Inline),
    // Other function specifiers -- accepted, no effect.
    ("register", Token::FuncSpec),
    ("auto", Token::FuncSpec),
    // C11 _Noreturn (6.7.4): the function never returns to its
    // caller. Recorded on the function symbol so the reachability
    // analysis treats a call to it as not reaching its continuation.
    // `noreturn` is the <stdnoreturn.h> macro spelling, recognized
    // under the same token so source using the keyword without the
    // header still parses.
    ("asm", Token::Asm),
    ("__asm__", Token::Asm),
    ("__asm", Token::Asm),
    ("_Noreturn", Token::Noreturn),
    ("noreturn", Token::Noreturn),
    // typedef -- drives the parser's type-alias registration.
    ("typedef", Token::Typedef),
    // union -- like struct, but all members share offset 0 and
    // the size is max(member). Same identifier namespace.
    ("union", Token::Union),
    ("main", Token::Id),
];

// `LIB_OPS` used to live here -- a static (name, Op) table the
// lexer used to upgrade pre-seeded `Token::Id`s into `Token::Sys`.
// The set is gone now: each `#pragma binding(<dylib>::<name>, ...)`
// the preprocessor parses out of the included headers becomes a
// `Token::Sys` symbol with `val` set to its index in the flattened
// binding table. See [`init_symbols`].

/// Kind of a predefined identifier -- used by `--list-symbols` and any
/// future tooling that wants to enumerate the badc prelude.
///
/// Constants like `PROT_READ` used to live here too, but they were
/// The width and length of the Microsoft sized integer suffix (`i8`,
/// `I16`, `i32`, `i64`) opening `bytes`.
pub(crate) fn ms_sized_suffix(bytes: &[u8]) -> Option<(u8, usize)> {
    if !matches!(bytes.first(), Some(b'i' | b'I')) {
        return None;
    }
    let digits = bytes[1..].iter().take_while(|b| b.is_ascii_digit()).count();
    let width = match &bytes[1..1 + digits] {
        b"8" => 8,
        b"16" => 16,
        b"32" => 32,
        b"64" => 64,
        _ => return None,
    };
    Some((width, 1 + digits))
}

/// moved into `headers/badc-{target}.h` and now reach the compiler
/// through the preprocessor's `#define` table instead. The
/// `Constant` variant is retained because it's part of the public
/// `PredefinedKind` enum -- removing it would be a breaking API
/// change -- but `init_symbols` no longer emits any `Constant`
/// entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredefinedKind {
    Keyword,
    /// Compiler intrinsic: a libc-shaped function (`printf`, `malloc`,
    /// ...) the compiler knows how to lower directly to a call into
    /// whatever the target system exposes (libSystem on macOS,
    /// libc.so.6 on Linux, msvcrt.dll on Windows). Not a real
    /// intrinsic in the kernel-trap sense -- the older `Syscall`
    /// spelling was misleading.
    Intrinsic,
    Constant,
}

#[derive(Debug, Clone, Copy)]
pub struct PredefinedSymbol {
    pub name: &'static str,
    pub kind: PredefinedKind,
    /// For keywords this is the token discriminant, for intrinsics the
    /// op discriminant, and for constants the actual integer value.
    pub value: i64,
}

/// Flatten the keyword listing for the `--list-symbols` CLI flag.
///
/// Header-bound function names (`printf`, `malloc`, ...) are no
/// longer fixed; they enter the symbol table via
/// `#pragma binding(...)` once per program. Listing them here
/// would be misleading -- the set depends on which headers the
/// source `#include`s -- so we only show real keywords.
pub fn predefined_symbols() -> Vec<PredefinedSymbol> {
    let mut out = Vec::with_capacity(KEYWORDS.len());
    for (name, tok) in KEYWORDS {
        if *tok as i64 == Token::Id as i64 {
            continue;
        }
        out.push(PredefinedSymbol {
            name,
            kind: PredefinedKind::Keyword,
            value: *tok as i64,
        });
    }
    out
}

/// Seed the symbol table with C keywords plus one entry per
/// `#pragma binding(...)` the preprocessor parsed out of the
/// included headers.
///
/// Each binding's name carries its flat index across all `bindings`
/// in declaration order as `binding_slot`, and stays undeclared until
/// a function declaration makes it a `Token::Sys` symbol. A call then
/// builds an `Inst::CallExt` with that binding index, and the codegen
/// / VM resolve it against the same flattened list at emit / run time.
///
/// A name that's bound twice (two `#pragma binding`s with the
/// same `local_name`) gets the *first* index; later bindings are
/// silently dropped at the symbol-table level but cause every
/// external call to route to the first dylib regardless of which
/// header the user thought was authoritative. `#pragma once` deduplication makes
/// repeated identical bindings the common case; mismatched bindings
/// from different dylibs (e.g. `msvcrt::pow` then `ucrtbase::pow`)
/// are returned so the caller can report them.
pub(crate) fn init_symbols(
    symbols: &mut Vec<Symbol>,
    index: &mut SymbolIndex,
    dylibs: &[super::preprocessor::DylibSpec],
) -> Vec<ShadowedBinding> {
    let mut shadowed = Vec::new();
    for (name, tok) in KEYWORDS {
        add_keyword(symbols, index, name, *tok as i64);
    }

    let mut binding_idx: i64 = 0;
    for spec in dylibs {
        for binding in &spec.bindings {
            let name = binding.local_name.as_str();
            if binding.is_data {
                // A data binding (e.g. environ) names a data object
                // referenced through its `extern` declaration, not a
                // callable symbol; the COPY relocation binds it. Consume
                // a binding index so the flat binding table stays
                // aligned with `spec.bindings`.
                binding_idx += 1;
                continue;
            }
            if find_symbol(symbols, index, name).is_none() {
                let hash = hash_name(name.as_bytes());
                symbols.push(Symbol {
                    name: name.to_string(),
                    token: Token::Id as i64,
                    binding_slot: Some(binding_idx),
                    ..Default::default()
                });
                index.record(hash);
            } else {
                let winner = lookup_binding_dylib(dylibs, name);
                if winner != Some(spec.name.as_str()) {
                    // Skip the warning when the shadowed
                    // binding resolves to the same dynamic
                    // symbol. Two headers declaring the same
                    // libc / libdl shim against the same
                    // `real_symbol` are equivalent in effect;
                    // the dylib-name divergence is bookkeeping
                    // and surfacing it produces no actionable
                    // signal for the user.
                    let winner_real = winner.and_then(|w| {
                        dylibs.iter().find(|s| s.name.as_str() == w).and_then(|s| {
                            s.bindings
                                .iter()
                                .find(|b| b.local_name == name)
                                .map(|b| b.real_symbol.as_str())
                        })
                    });
                    if winner_real != Some(binding.real_symbol.as_str()) {
                        shadowed.push(ShadowedBinding {
                            local_name: name.to_string(),
                            kept_dylib: winner.unwrap_or("<unknown>").to_string(),
                            dylib: spec.name.clone(),
                            real_symbol: binding.real_symbol.clone(),
                        });
                    }
                }
            }
            binding_idx += 1;
        }
    }

    // `main` must be registered so the compiler's later lookup
    // sees it. This is an internal invariant of `init_symbols`;
    // a violation here is a build-time bug, so a debug_assert is
    // sufficient and release builds don't pay the lookup cost.
    debug_assert!(
        find_symbol(symbols, index, "main").is_some(),
        "init_symbols must register `main`"
    );
    shadowed
}

/// A `#pragma binding` an earlier binding already claimed: the local
/// name, the dylib whose binding the symbol table kept, and the dylib
/// and symbol the dropped binding named.
pub(crate) struct ShadowedBinding {
    pub local_name: String,
    pub kept_dylib: String,
    pub dylib: String,
    pub real_symbol: String,
}

/// First dylib whose bindings list contains `local_name`, or `None`
/// if no binding registered it. Walks `dylibs` in the same order as
/// `init_symbols`, so the result names the dylib whose binding the
/// symbol table actually retained.
fn lookup_binding_dylib<'a>(
    dylibs: &'a [super::preprocessor::DylibSpec],
    local_name: &str,
) -> Option<&'a str> {
    for spec in dylibs {
        if spec.bindings.iter().any(|b| b.local_name == local_name) {
            return Some(spec.name.as_str());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lex a single source-text string through `Lexer::next` and
    /// return the bytes the lexer pushed into `data`. Used to pin
    /// the escape-sequence behavior of string literals.
    fn lex_string_literal(src: &str) -> Vec<u8> {
        lex_string_literal_w(src, 4)
    }

    fn lex_string_literal_w(src: &str, wchar_bytes: usize) -> Vec<u8> {
        let mut lex = Lexer::new(src.to_string());
        lex.wchar_bytes = wchar_bytes;
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut index = SymbolIndex::new();
        let mut data: Vec<u8> = Vec::new();
        lex.next(&mut symbols, &mut index, &mut data).unwrap();
        assert_eq!(
            lex.tk, '"' as i64,
            "expected a string token, got {}",
            lex.tk
        );
        data
    }

    fn lex_char_literal(src: &str) -> i64 {
        let mut lex = Lexer::new(src.to_string());
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut index = SymbolIndex::new();
        let mut data: Vec<u8> = Vec::new();
        lex.next(&mut symbols, &mut index, &mut data).unwrap();
        assert_eq!(lex.tk, Token::Num as i64);
        lex.ival
    }

    // C99 6.4p4: each digraph is the longest punctuator at its offset, and
    // literals and comments hold the bytes as they are.
    #[test]
    fn digraphs_respell_as_the_punctuators_they_behave_as() {
        let lex = Lexer::new(
            "a<:1:> <%x%> %:>  <<: <=% %=> \"<:\" '%>' /* <% */ // :>\n<::>".to_string(),
        );
        assert_eq!(
            core::str::from_utf8(&lex.src).unwrap(),
            "a[ 1]  { x}  %:>  <<: <=% %=> \"<:\" '%>' /* <% */ // :>\n[ ] "
        );
    }

    /// Drive the lexer over `src` until EOF or the first error.
    fn lex_all(src: &str) -> Result<(), C5Error> {
        let mut lex = Lexer::new(src.to_string());
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut index = SymbolIndex::new();
        let mut data: Vec<u8> = Vec::new();
        loop {
            lex.next(&mut symbols, &mut index, &mut data)?;
            if lex.tk == Tok::EOF {
                return Ok(());
            }
        }
    }

    // The preprocessor's own `#` lines open their line; a `#` anywhere
    // else is program text.
    #[test]
    fn a_hash_line_opens_its_line() {
        lex_all("#pragma pack(1)\nint x;\n# 7 \"f.c\"\nint y;\n").expect("column 0");
        for src in ["int x; #pragma pack(1)\n", "  # 7 \"f.c\"\n"] {
            let err = lex_all(src).expect_err(src);
            assert!(format!("{err}").contains("stray `#`"), "{src}: {err}");
        }
    }

    #[test]
    fn unrecognized_bytes_are_lex_errors() {
        // A byte that cannot start a preprocessing token (C99 6.4) must
        // be diagnosed, not dropped -- `*@p` re-synchronizing as `*p`
        // compiles a different program.
        for (src, shown) in [
            ("int b = *@p;", "`@`"),
            ("int a = `3`;", "``"),
            ("int a @ b;", "`@`"),
            ("int caf\u{d7};", "`\u{d7}` (U+00D7)"),
            ("int a\\u00d7;", "`\\u00d7` is not valid in an identifier"),
            (
                "int \\u0663;",
                "`\\u0663` is not valid at the start of an identifier",
            ),
            ("int a = 1\u{e9};", "unexpected `\u{e9}` after the number"),
        ] {
            let err = lex_all(src).expect_err(src);
            assert!(format!("{err}").contains(shown), "{src}: {err}");
        }
        // White-space characters and a leading UTF-8 BOM are not errors,
        // and literals keep their bytes.
        lex_all("\u{feff}int x;\x0C int \x0B y;").unwrap();
        lex_all("const char *s = \"caf\u{e9} $ @\";").unwrap();
    }

    #[test]
    fn simple_escapes_decode_to_their_byte() {
        assert_eq!(lex_string_literal(r#""\n""#), vec![b'\n']);
        assert_eq!(lex_string_literal(r#""\r""#), vec![b'\r']);
        assert_eq!(lex_string_literal(r#""\t""#), vec![b'\t']);
        assert_eq!(lex_string_literal(r#""\v""#), vec![0x0B]);
        assert_eq!(lex_string_literal(r#""\f""#), vec![0x0C]);
        assert_eq!(lex_string_literal(r#""\a""#), vec![0x07]);
        assert_eq!(lex_string_literal(r#""\b""#), vec![0x08]);
        assert_eq!(lex_string_literal(r#""\\""#), vec![b'\\']);
        assert_eq!(lex_string_literal(r#""\"""#), vec![b'"']);
        assert_eq!(lex_string_literal(r#""\?""#), vec![b'?']);
    }

    #[test]
    fn hex_escape_takes_one_or_two_digits() {
        assert_eq!(lex_string_literal(r#""\x41""#), vec![0x41]); // 'A'
        assert_eq!(lex_string_literal(r#""\x1F""#), vec![0x1F]);
        // No-trailing-digit cutoff -- `g` is not hex.
        assert_eq!(lex_string_literal(r#""\x4g""#), vec![0x04, b'g']);
    }

    #[test]
    fn octal_escape_takes_up_to_three_digits() {
        assert_eq!(lex_string_literal(r#""\0""#), vec![0]);
        assert_eq!(lex_string_literal(r#""\012""#), vec![0o12]); // == \n
        assert_eq!(lex_string_literal(r#""\101""#), vec![0o101]); // 'A'
        // Octal stops at the first non-octal digit.
        assert_eq!(lex_string_literal(r#""\18""#), vec![0o1, b'8']);
    }

    #[test]
    fn escape_value_fits_the_element() {
        // C99 6.4.4.4p9: an octal or hex escape is in the range of
        // `unsigned char`, or of the unsigned wide element type.
        assert_eq!(lex_string_literal(r#""\xff\377""#), vec![0xFF, 0xFF]);
        assert_eq!(lex_string_literal(r#""\x000000000041""#), vec![0x41]);
        assert_eq!(
            lex_string_literal_w(r#"u"\xffff""#, 4),
            vec![0xFF, 0xFF, 0, 0]
        );
        for (src, kind) in [
            (r#""\x100""#, "hex"),
            (r#""\x80a""#, "hex"),
            (r#""\777""#, "octal"),
            (r#"'\x100'"#, "hex"),
            (r#"u8"\x100""#, "hex"),
            (r#"u"\x10000""#, "hex"),
            (r#"U"\x100000000""#, "hex"),
            (r#"L'\x100000000'"#, "hex"),
            (r#""\x10000000000000000000000""#, "hex"),
        ] {
            let err = lex_all(src).expect_err(src).to_string();
            assert!(
                err.contains(&format!("{kind} escape sequence out of range")),
                "{src}: {err}"
            );
        }
    }

    #[test]
    fn char_literal_uses_the_same_escape_path() {
        assert_eq!(lex_char_literal(r#"'\n'"#), b'\n' as i64);
        assert_eq!(lex_char_literal(r#"'\x7f'"#), 0x7F);
        assert_eq!(lex_char_literal(r#"'\0'"#), 0);
    }

    #[test]
    fn char_constant_high_bit_sign_extends_on_signed_char() {
        // C99 6.4.4.4p10: a single-character constant has the value of
        // its char as int; on a signed-char target the high bit
        // sign-extends (so it equals a `char` lvalue holding the byte).
        // `lex_char_literal` constructs a default Lexer (char_signed).
        assert_eq!(lex_char_literal(r#"'\x80'"#), -128);
        assert_eq!(lex_char_literal(r#"'\xff'"#), -1);
        assert_eq!(lex_char_literal(r#"'A'"#), 0x41);

        // An unsigned-char target keeps the byte value.
        let mut lex = Lexer::new(r#"'\x80'"#.to_string());
        lex.char_signed = false;
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut index = SymbolIndex::new();
        let mut data: Vec<u8> = Vec::new();
        lex.next(&mut symbols, &mut index, &mut data).unwrap();
        assert_eq!(lex.ival, 128);
    }

    #[test]
    fn multi_character_constant_narrows_to_int() {
        // C99 6.4.4.4p10 gives every character constant type `int`, so the
        // packed bytes wrap into that width rather than widening the
        // constant. Each byte is masked on the way in, so the values do not
        // depend on the target's plain-char signedness; they are gcc 16's.
        assert_eq!(lex_char_literal(r#"'ab'"#), 24930);
        assert_eq!(lex_char_literal(r#"'abc'"#), 6382179);
        assert_eq!(lex_char_literal(r#"'abcd'"#), 1633837924);
        assert_eq!(lex_char_literal(r#"'\xF0\x9F\x98\x80'"#), -257976192);
        assert_eq!(lex_char_literal(r#"'\x7F\xFF\xFF\xFF'"#), 2147483647);
        assert_eq!(lex_char_literal(r#"'\x80\x00\x00\x00'"#), -2147483648);
        // Fewer than four bytes cannot reach the sign bit.
        assert_eq!(lex_char_literal(r#"'\xF0\x9F'"#), 61599);
        assert_eq!(lex_char_literal(r#"'\xF0\x9F\x98'"#), 15769496);
    }

    #[test]
    fn a_character_constant_is_marked_as_one() {
        // The type of 6.4.4.4p10 is fixed, not value-driven, so the
        // expression parser needs the token's origin: an integer constant
        // spelled with the same value takes the ranks of 6.4.4.1p5.
        let mut lex = Lexer::new(r#"'a' 97"#.to_string());
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut index = SymbolIndex::new();
        let mut data: Vec<u8> = Vec::new();
        lex.next(&mut symbols, &mut index, &mut data).unwrap();
        assert!(lex.num_is_char);
        assert!(lex.char_prefix == StrPrefix::None);
        lex.next(&mut symbols, &mut index, &mut data).unwrap();
        assert!(!lex.num_is_char);
    }

    #[test]
    fn a_character_constant_records_its_encoding_prefix() {
        // C11 6.4.4.4p2-p4 type each prefix separately, so the width
        // alone cannot stand in for which one was written.
        let mut lex = Lexer::new(r#"'a' L'a' u'a' U'a'"#.to_string());
        let mut symbols: Vec<Symbol> = Vec::new();
        let mut index = SymbolIndex::new();
        let mut data: Vec<u8> = Vec::new();
        for want in [
            StrPrefix::None,
            StrPrefix::Wide,
            StrPrefix::Char16,
            StrPrefix::Char32,
        ] {
            lex.next(&mut symbols, &mut index, &mut data).unwrap();
            assert!(lex.num_is_char);
            assert!(lex.char_prefix == want, "prefix mismatch");
            assert_eq!(lex.ival, 'a' as i64);
        }
    }

    #[test]
    fn unknown_escape_passes_through_the_letter() {
        // An unknown escape emits the literal char.
        assert_eq!(lex_string_literal(r#""\q""#), vec![b'q']);
    }

    #[test]
    fn wide_string_literal_emits_four_bytes_per_char() {
        // `L"AB"` -- `wchar_t` is `int`, so each code point is a 4-byte
        // LE value (0x41 0 0 0, 0x42 0 0 0) plus a 4-byte nul.
        assert_eq!(
            lex_string_literal(r#"L"AB""#),
            vec![0x41, 0, 0, 0, 0x42, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn wide_string_literal_emits_two_bytes_per_char_on_windows() {
        // With a 2-byte `wchar_t` (Windows / UTF-16) `L"AB"` stores two
        // bytes per code point (0x41 0, 0x42 0) plus a 2-byte nul.
        assert_eq!(
            lex_string_literal_w(r#"L"AB""#, 2),
            vec![0x41, 0, 0x42, 0, 0, 0]
        );
    }

    #[test]
    fn wide_string_astral_point_encodes_utf16_surrogate_pair_on_windows() {
        // U+1F600 with a 2-byte wchar_t -> D83D DE00 (LE) + 2-byte nul.
        assert_eq!(
            lex_string_literal_w("L\"\u{1F600}\"", 2),
            vec![0x3D, 0xD8, 0x00, 0xDE, 0, 0]
        );
        // A 4-byte wchar_t keeps the single UTF-32 element (no surrogates).
        assert_eq!(
            lex_string_literal("L\"\u{1F600}\""),
            vec![0x00, 0xF6, 0x01, 0x00, 0, 0, 0, 0]
        );
    }

    #[test]
    fn hex_prefix_without_digits_is_an_error() {
        // C99 6.4.4.1: `0x`/`0X` must be followed by at least one digit.
        for src in ["0x", "0X", "0xg", "int x = 0x;"] {
            let mut lex = Lexer::new(src.to_string());
            let mut symbols: Vec<Symbol> = Vec::new();
            let mut index = SymbolIndex::new();
            let mut data: Vec<u8> = Vec::new();
            let mut saw_err = false;
            loop {
                if lex.next(&mut symbols, &mut index, &mut data).is_err() {
                    saw_err = true;
                    break;
                }
                if lex.tk == 0 {
                    break;
                }
            }
            assert!(saw_err, "expected error for {src:?}");
        }
    }

    #[test]
    fn wide_string_literal_absorbs_adjacent_wide_chunks() {
        // The lexer concatenates adjacent `L"..."` literals into one
        // token so the 4-byte terminator lands at the end of the merged
        // payload, not between chunks.
        assert_eq!(
            lex_string_literal(r#"L"A" L"B""#),
            vec![0x41, 0, 0, 0, 0x42, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn string_run_absorbs_unprefixed_parts_at_the_run_width() {
        // C99 6.4.5p4: an unprefixed part of a run joins at the run's
        // element width, at either end and in the middle.
        assert_eq!(
            lex_string_literal(r#"L"A" "B""#),
            vec![0x41, 0, 0, 0, 0x42, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            lex_string_literal(r#""A" L"B""#),
            vec![0x41, 0, 0, 0, 0x42, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            lex_string_literal(r#""A" u"B" "C""#),
            vec![0x41, 0, 0x42, 0, 0x43, 0, 0, 0]
        );
        // An all-unprefixed run stays narrow: the lexer leaves the parts
        // for the parser's concatenation loop and adds no terminator.
        assert_eq!(lex_string_literal(r#""A" "B""#), vec![0x41]);
    }

    #[test]
    fn string_run_rejects_two_encoding_prefixes() {
        // C99 6.4.5p5 leaves the mixed case undefined, and it is rejected.
        // Every ordered pair of two different prefixes, plus a run of three
        // where the unprefixed part sits between them.
        for src in [
            r#"char *s = L"a" u"b";"#,
            r#"char *s = L"a" U"b";"#,
            r#"char *s = u"a" L"b";"#,
            r#"char *s = u"a" U"b";"#,
            r#"char *s = U"a" L"b";"#,
            r#"char *s = U"a" u"b";"#,
            r#"char *s = L"a" "b" u"c";"#,
            r#"char *s = "a" u"b" U"c";"#,
            r#"char *s = L"a" L"b" U"c";"#,
        ] {
            let err = lex_all(src).expect_err("expected a lex error for {src:?}");
            assert!(
                alloc::format!("{err}").contains("different encoding prefixes"),
                "{src:?} reported {err}"
            );
        }
    }

    #[test]
    fn string_run_accepts_one_encoding_prefix() {
        for src in [
            r#"char *s = "a" "b";"#,
            r#"char *s = L"a" L"b";"#,
            r#"char *s = u"a" u"b";"#,
            r#"char *s = U"a" U"b";"#,
            r#"char *s = L"a" "b";"#,
            r#"char *s = "a" L"b";"#,
            r#"char *s = "a" "b" U"c";"#,
            r#"char *s = u"a" "b" u"c";"#,
            // A character constant is not part of a string run.
            r#"char c = 'a'; char *s = u"b";"#,
        ] {
            lex_all(src).unwrap_or_else(|e| panic!("{src:?} rejected: {e}"));
        }
    }

    #[test]
    fn an_escape_at_end_of_source_is_an_error_not_a_panic() {
        // A literal whose last byte is `\` leaves no escape character to
        // read; the narrow path must diagnose it, as the wide path does.
        for src in ["char *s = \"\\", "char c = '\\", "char *s = u8\"a\\"] {
            let err = lex_all(src).expect_err("expected a lex error");
            assert!(
                alloc::format!("{err}").contains("unterminated"),
                "{src:?} reported {err}"
            );
        }
    }

    #[test]
    fn utf8_prefix_lexes_a_narrow_literal() {
        // C11 6.4.5p3 gives `u8` element type `char`, so the parts stay
        // narrow and the parser concatenates them: the lexer stages the
        // first part's bytes only and adds no terminator.
        assert_eq!(lex_string_literal(r#"u8"AB""#), vec![0x41, 0x42]);
        assert_eq!(lex_string_literal(r#"u8"A" u8"B""#), vec![0x41]);
        // Without a quote after it, `u8` is an ordinary identifier.
        lex_all("int u8 = 1; int b = u8;").expect("u8 is a valid identifier");
        lex_all(r#"int u8x = 1; char *s = "a";"#).expect("u8x is an identifier");
        // A character constant is not a string-run part, so a prefixed
        // one after a string does not widen the run.
        assert_eq!(lex_string_literal(r#""a" L'b'"#), vec![0x61]);
        assert_eq!(lex_string_literal(r#""a" u8"b" U'c'"#), vec![0x61]);
    }

    #[test]
    fn utf8_prefix_joins_a_narrow_run_and_bars_a_wider_one() {
        // C11 6.4.5p5: `u8` pairs with itself and with an unprefixed
        // part; every other pairing has no defined result and is rejected.
        for src in [
            r#"char *s = u8"a" u8"b";"#,
            r#"char *s = u8"a" "b";"#,
            r#"char *s = "a" u8"b";"#,
            r#"char *s = u8"a" "b" u8"c";"#,
        ] {
            lex_all(src).unwrap_or_else(|e| panic!("{src:?} rejected: {e}"));
        }
        for src in [
            r#"char *s = u8"a" L"b";"#,
            r#"char *s = u8"a" u"b";"#,
            r#"char *s = u8"a" U"b";"#,
            r#"char *s = L"a" u8"b";"#,
            r#"char *s = u"a" u8"b";"#,
            r#"char *s = U"a" u8"b";"#,
            r#"char *s = u8"a" "b" u"c";"#,
        ] {
            let err = lex_all(src).expect_err("expected a lex error");
            assert!(
                alloc::format!("{err}").contains("different encoding prefixes"),
                "{src:?} reported {err}"
            );
        }
    }

    #[test]
    fn narrow_literal_encodes_a_universal_character_name_as_utf8() {
        // C11 6.4.5: a narrow or `u8` literal is UTF-8, so a universal
        // character name contributes its encoding rather than one
        // truncated element.
        for src in [r#""\u00E9""#, r#"u8"\u00e9""#] {
            assert_eq!(lex_string_literal(src), vec![0xC3, 0xA9], "{src}");
        }
        for src in [r#""\U0001F600""#, r#"u8"\U0001f600""#] {
            assert_eq!(
                lex_string_literal(src),
                vec![0xF0, 0x9F, 0x98, 0x80],
                "{src}"
            );
        }
        // The three code points 6.4.3p2 permits below U+00A0, the first
        // two-byte one, and the code space limit.
        assert_eq!(
            lex_string_literal(r#""\u0024\u0040\u0060""#),
            vec![0x24, 0x40, 0x60]
        );
        assert_eq!(lex_string_literal(r#""\u00A0""#), vec![0xC2, 0xA0]);
        assert_eq!(
            lex_string_literal(r#""\U0010FFFF""#),
            vec![0xF4, 0x8F, 0xBF, 0xBF]
        );
        // A raw multibyte source character encodes the same way, and a
        // `u8` run's unprefixed part joins at the same width.
        assert_eq!(lex_string_literal("u8\"\u{00E9}\""), vec![0xC3, 0xA9]);
        assert_eq!(lex_string_literal(r#"u8"a" "\u00A0""#), vec![0x61]);
    }

    #[test]
    fn wide_literal_takes_a_universal_character_name_as_one_code_point() {
        assert_eq!(
            lex_string_literal(r#"L"\u00E9""#),
            vec![0xE9, 0, 0, 0, 0, 0, 0, 0]
        );
        // C11 6.4.5: a code point above U+FFFF needs the surrogate pair
        // encoding at a two-byte element width.
        assert_eq!(
            lex_string_literal(r#"u"\U0001F600""#),
            vec![0x3D, 0xD8, 0x00, 0xDE, 0, 0]
        );
        assert_eq!(
            lex_string_literal(r#"U"\U0001F600""#),
            vec![0x00, 0xF6, 0x01, 0x00, 0, 0, 0, 0]
        );
        assert_eq!(lex_char_literal(r#"L'\u00E9'"#), 0xE9);
    }

    #[test]
    fn narrow_character_constant_packs_a_universal_character_name() {
        // C99 6.4.4.4p10: the UTF-8 bytes of a code point above U+007F
        // pack as a multi-character constant, first byte most
        // significant; the values are gcc's.
        assert_eq!(lex_char_literal(r#"'\u00E9'"#), 0xC3A9);
        assert_eq!(lex_char_literal(r#"'\u0024'"#), 0x24);
    }

    #[test]
    fn invalid_universal_character_names_are_rejected() {
        // C11 6.4.3p2 bars a value below 00A0 outside {0024, 0040,
        // 0060}, the surrogate range D800..DFFF, and anything past the
        // code space; p1 fixes the digit count.
        const BAD: &str = "not a valid universal character name";
        const SHORT: &str = "incomplete universal character name";
        for (src, want) in [
            (r#"char *s = "\uD800";"#, BAD),
            (r#"char *s = "\uDFFF";"#, BAD),
            (r#"char *s = "\U0000D800";"#, BAD),
            (r#"char *s = "\u0041";"#, BAD),
            (r#"char *s = "\u0000";"#, BAD),
            (r#"char *s = "\u009F";"#, BAD),
            (r#"char *s = "\U00110000";"#, BAD),
            (r#"char *s = u8"\uD800";"#, BAD),
            (r#"char *s = (char *)L"\uD800";"#, BAD),
            (r#"char *s = (char *)U"\U00110000";"#, BAD),
            (r#"char c = '\uD800';"#, BAD),
            (r#"char *s = "\u12";"#, SHORT),
            (r#"char *s = "\U0001F60";"#, SHORT),
            (r#"char *s = (char *)L"\u12";"#, SHORT),
        ] {
            let err = lex_all(src).expect_err("expected a lex error");
            assert!(
                alloc::format!("{err}").contains(want),
                "{src:?} reported {err}"
            );
        }
    }

    #[test]
    fn wide_string_literal_honors_escapes() {
        // `\n` -> 0x0A, `\\` -> 0x5C, `\x41` -> 0x41.
        assert_eq!(
            lex_string_literal(r#"L"\n\\""#),
            vec![0x0A, 0, 0, 0, 0x5C, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            lex_string_literal(r#"L"\x41""#),
            vec![0x41, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn wide_char_literal_decodes_utf8_code_point() {
        // `L'a'` (U+00E1, UTF-8 0xC3 0xA1) is the code point 225, not
        // the trailing byte of its encoding.
        assert_eq!(lex_char_literal("L'\u{00e1}'"), 0x00E1);
        assert_eq!(lex_char_literal("L'A'"), 0x41);
    }
}
