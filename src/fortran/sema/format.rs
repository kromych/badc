//! The format specification grammar (F2018 13.2, 13.3) the format engine
//! `libc/lib/fortran_fmt.c` parses at run time, checked at compile time for a
//! FORMAT statement and a constant format.

use alloc::format;
use alloc::vec::Vec;

use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::span::Span;

/// Defined derived-type input/output (F2018 12.6.4.8), which DT edit descriptors call for.
const DT_UNSUPPORTED: &str =
    "DT edit descriptor: defined derived-type input/output is not supported";

/// The diagnostic for an invalid format specification `spec` at `span`.
pub(crate) fn format_diagnostic(spec: &str, span: Span) -> Option<FortranError> {
    format_error(spec).map(|why| {
        let msg = if why == DT_UNSUPPORTED {
            why.into()
        } else {
            format!("invalid format: {why}")
        };
        FortranError::new(Phase::Sema, span, msg)
    })
}

/// Why `spec`, a format specification from its opening parenthesis, is invalid.
pub(crate) fn format_error(spec: &str) -> Option<&'static str> {
    Scan::new(spec, false).format().err()
}

/// The diagnostic for the format specification `spec` of an input statement at `span`:
/// a data edit descriptor's width is not zero on input (F2018 13.7.2.1 p1).
pub(crate) fn input_format_diagnostic(spec: &str, span: Span) -> Option<FortranError> {
    let why = Scan::new(spec, true).format().err()?;
    Some(FortranError::new(
        Phase::Sema,
        span,
        format!("invalid format: {why}"),
    ))
}

type Check = Result<(), &'static str>;

const P_COMMA: &str = "a P edit descriptor is not followed by a comma";

struct Scan<'a> {
    s: &'a [u8],
    i: usize,
    /// Data edit descriptors seen so far.
    data_seen: usize,
    /// For each open group, `data_seen` at its start if it is an unlimited format item.
    groups: Vec<Option<usize>>,
    /// The format is one of an input statement.
    input: bool,
    /// What precedes: 0 for '(', b',', b'P' for a scale factor, or b'I' for another item.
    prev: u8,
}

impl<'a> Scan<'a> {
    fn new(spec: &'a str, input: bool) -> Self {
        let (s, groups) = (spec.as_bytes(), Vec::new());
        Scan {
            s,
            i: 0,
            data_seen: 0,
            groups,
            input,
            prev: 0,
        }
    }

    /// The next byte that is not a blank, in upper case; 0 at the end.
    fn peek(&mut self) -> u8 {
        while matches!(self.s.get(self.i), Some(b' ' | b'\t')) {
            self.i += 1;
        }
        self.s.get(self.i).map_or(0, u8::to_ascii_uppercase)
    }

    fn eat(&mut self, c: u8) -> bool {
        let hit = self.peek() == c;
        self.i += usize::from(hit);
        hit
    }

    /// A number in the format, at most `i32::MAX` as in gfortran.
    fn number(&mut self) -> Result<Option<u32>, &'static str> {
        let mut v: Option<u32> = None;
        while self.peek().is_ascii_digit() {
            let n = u64::from(v.unwrap_or(0)) * 10 + u64::from(self.s[self.i] - b'0');
            if n > i32::MAX as u64 {
                return Err("a number in the format exceeds 2147483647");
            }
            v = Some(n as u32);
            self.i += 1;
        }
        Ok(v)
    }

    fn format(&mut self) -> Check {
        if !self.eat(b'(') {
            return Err("a format specification begins with '('");
        }
        let mut depth = 1;
        while depth > 0 {
            match self.peek() {
                0 => return Err("the format specification has no closing ')'"),
                // F2018 R1303: a comma separates two format items.
                b',' if matches!(self.prev, 0 | b',') => {
                    return Err("a comma does not follow a format item");
                }
                b',' => (self.i, self.prev) = (self.i + 1, b','),
                b')' if self.prev == b',' => {
                    return Err("a comma is not followed by a format item");
                }
                b')' => {
                    (self.i, self.prev) = (self.i + 1, b'I');
                    depth -= 1;
                    if depth > 0 && self.groups.pop().flatten() == Some(self.data_seen) {
                        return Err("an unlimited format item has no data edit descriptor");
                    }
                }
                b'\'' | b'"' if self.prev == b'P' => return Err(P_COMMA),
                q @ (b'\'' | b'"') => {
                    self.literal(q)?;
                    self.prev = b'I';
                }
                _ => self.item(&mut depth)?,
            }
        }
        Ok(())
    }

    fn literal(&mut self, q: u8) -> Check {
        self.i += 1;
        loop {
            match self.s.get(self.i) {
                None => return Err("a character string edit descriptor is not closed"),
                Some(&c) if c == q && self.s.get(self.i + 1) == Some(&q) => self.i += 2,
                Some(&c) => {
                    self.i += 1;
                    if c == q {
                        return Ok(());
                    }
                }
            }
        }
    }

    fn item(&mut self, depth: &mut usize) -> Check {
        let sign = matches!(self.peek(), b'+' | b'-');
        self.i += usize::from(sign);
        let n = self.number()?;
        if sign && n.is_none() {
            return Err("a sign is not followed by a scale factor");
        }
        let kind = self.peek();
        if kind == 0 {
            return Err("the format specification has no closing ')'");
        }
        self.i += 1;
        // C1302: the comma after a P edit descriptor is left out only before F, E, EN, ES,
        // EX, D, or G, a slash without a repeat count, and a colon.
        let p_ok = b"FEDG:".contains(&kind) || (kind == b'/' && n.is_none());
        if self.prev == b'P' && !p_ok {
            return Err(P_COMMA);
        }
        self.prev = match kind {
            b'P' => b'P',
            b'(' | b'*' => 0,
            _ => b'I',
        };
        if kind == b'P' {
            return n.map(|_| ()).ok_or("P has no scale factor");
        }
        if sign || n == Some(0) {
            return Err("a repeat count is not positive");
        }
        let unlimited = kind == b'*';
        if unlimited && (n.is_some() || !self.eat(b'(')) {
            return Err("'*' does not begin an unlimited format item");
        }
        if kind == b'H'
            && let Some(n) = n
        {
            self.i += n as usize;
            return (self.i <= self.s.len())
                .then_some(())
                .ok_or("an H edit descriptor runs past the format");
        }
        let c2 = self.peek();
        match kind {
            b'(' | b'*' if *depth == 64 => return Err("groups are nested too deeply"),
            b'(' | b'*' => {
                *depth += 1;
                self.groups.push(unlimited.then_some(self.data_seen));
            }
            b'/' | b'X' => {}
            _ if n.is_some() => return self.data(kind, c2),
            b':' | b'$' => {}
            b'T' => {
                self.i += usize::from(matches!(c2, b'L' | b'R'));
                match self.number()? {
                    Some(0) => return Err("a T, TL, or TR position is not positive"),
                    None => return Err("a T edit descriptor has no position"),
                    _ => {}
                }
            }
            b'S' => self.i += usize::from(matches!(c2, b'P' | b'S')),
            b'R' if b"NUDZCP".contains(&c2) && c2 != 0 => self.i += 1,
            b'R' => return Err("unknown rounding mode"),
            b'B' if matches!(c2, b'N' | b'Z') => self.i += 1,
            b'D' if matches!(c2, b'P' | b'C') => self.i += 1,
            _ => return self.data(kind, c2),
        }
        Ok(())
    }

    /// The data edit descriptor `c`, consumed, with `c2` after it.
    fn data(&mut self, c: u8, c2: u8) -> Check {
        self.data_seen += 1;
        if c == b'D' && c2 == b'T' {
            return Err(DT_UNSUPPORTED);
        }
        let exp = c == b'E' && matches!(c2, b'N' | b'S' | b'X');
        self.i += usize::from(exp);
        let at = self.i;
        if self.input && b"IBOZFDEG".contains(&c) && self.number()? == Some(0) {
            return Err("a data edit descriptor has a zero width on input");
        }
        self.i = at;
        match c {
            b'I' | b'B' | b'O' | b'Z' => {
                let (w, m) = self.widths(false, false, false)?;
                match m {
                    Some(m) if w > 0 && m > w => Err("the minimum digits exceed the width"),
                    _ => Ok(()),
                }
            }
            b'F' | b'D' => self.widths(true, false, false).map(|_| ()),
            b'E' | b'G' => self.widths(true, true, c == b'G').map(|_| ()),
            b'L' => self.number().map(|_| ()),
            b'A' => match self.number()? {
                Some(0) => Err("A0 is not a width"),
                _ => Ok(()),
            },
            _ => Err("unknown edit descriptor"),
        }
    }

    /// `w[.d[Ee]]`: `.d` required with `need_d` but in G0, `Ee` allowed with `allow_e`.
    fn widths(
        &mut self,
        need_d: bool,
        allow_e: bool,
        g: bool,
    ) -> Result<(u32, Option<u32>), &'static str> {
        let w = self.number()?.ok_or("an edit descriptor has no width")?;
        if !self.eat(b'.') {
            return if need_d && !(g && w == 0) {
                Err("an edit descriptor has no digit count")
            } else {
                Ok((w, None))
            };
        }
        let d = self
            .number()?
            .ok_or("'.' is not followed by a digit count")?;
        // G0.d edits a real value as E or F editing with d digits (13.7.2.3.3 p5); C1308.
        if g && w == 0 && d == 0 {
            return Err("the digit count of G0.d is not positive");
        }
        if allow_e && self.eat(b'E') {
            if g && w == 0 {
                return Err("G0.d takes no exponent width");
            }
            if !matches!(self.number()?, Some(1..)) {
                return Err("an exponent width is not positive");
            }
        }
        Ok((w, Some(d)))
    }
}
