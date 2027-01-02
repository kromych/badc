//! Source byte spans and line/column lookup tables for the Zig frontend.

use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

/// The name in `span`, that of a literal `.name`.
pub(crate) fn literal_name_span(span: Span) -> Span {
    Span {
        start: (span.start + 1).min(span.end),
        end: span.end,
    }
}

/// Where the access `span` to the member named at `name_at` is reported: at
/// the `.` of `base.name`, and at the whole of `@field(base, name)`.
pub(crate) fn member_span(span: Span, name_at: Span) -> Span {
    match name_at.end == span.end {
        true => Span {
            start: name_at.start.saturating_sub(1),
            end: name_at.end,
        },
        false => span,
    }
}

impl Span {
    pub const DUMMY: Span = Span { start: 0, end: 0 };

    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start: start.min(u32::MAX as usize) as u32,
            end: end.min(u32::MAX as usize) as u32,
        }
    }

    pub fn merge(self, other: Span) -> Span {
        if self == Span::DUMMY {
            return other;
        }
        if other == Span::DUMMY {
            return self;
        }
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCol {
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Clone, Default)]
pub struct LineMap {
    starts: Vec<u32>,
}

impl LineMap {
    pub fn new(source: &str) -> Self {
        let mut starts = Vec::new();
        starts.push(0);
        for (i, b) in source.bytes().enumerate() {
            if b == b'\n' {
                starts.push((i + 1) as u32);
            }
        }
        Self { starts }
    }

    pub fn line_col(&self, offset: u32) -> LineCol {
        if self.starts.is_empty() {
            return LineCol { line: 1, col: 1 };
        }
        let idx = match self.starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        LineCol {
            line: (idx + 1) as u32,
            col: offset.saturating_sub(self.starts[idx]) + 1,
        }
    }

    pub fn line_slice<'a>(&self, source: &'a str, line_1based: u32) -> &'a str {
        let idx = line_1based.saturating_sub(1) as usize;
        if idx >= self.starts.len() {
            return "";
        }
        let start = self.starts[idx] as usize;
        let end = if idx + 1 < self.starts.len() {
            (self.starts[idx + 1] as usize).saturating_sub(1)
        } else {
            source.len()
        };
        let s = source.get(start..end.min(source.len())).unwrap_or("");
        s.strip_suffix('\r').unwrap_or(s)
    }
}
