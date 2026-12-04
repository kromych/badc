//! Byte spans and line/column maps for C3 source files.

use alloc::vec::Vec;

/// Half-open byte span `[start, end)` within a single source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub const DUMMY: Span = Span { start: 0, end: 0 };

    pub const fn new(start: u32, end: u32) -> Self {
        Self { start, end }
    }

    pub const fn merge(self, other: Span) -> Span {
        let start = if self.start < other.start {
            self.start
        } else {
            other.start
        };
        let end = if self.end > other.end {
            self.end
        } else {
            other.end
        };
        Span { start, end }
    }
}

/// 1-based line and column number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCol {
    pub line: u32,
    pub col: u32,
}

/// Precomputed line-start byte offsets for fast offset -> line/column lookup.
#[derive(Debug, Clone)]
pub struct LineMap {
    starts: Vec<u32>,
}

impl LineMap {
    pub fn new(source: &str) -> Self {
        let mut starts = alloc::vec![0u32];
        for (i, b) in source.bytes().enumerate() {
            if b == b'\n' {
                starts.push((i + 1) as u32);
            }
        }
        Self { starts }
    }

    pub fn line_col(&self, offset: u32) -> LineCol {
        let idx = match self.starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start = self.starts[idx];
        LineCol {
            line: (idx + 1) as u32,
            col: offset.saturating_sub(line_start) + 1,
        }
    }

    pub fn line_slice<'a>(&self, source: &'a str, line: u32) -> &'a str {
        let idx = line.saturating_sub(1) as usize;
        if idx >= self.starts.len() {
            return "";
        }
        let mut start = (self.starts[idx] as usize).min(source.len());
        while start > 0 && !source.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = self
            .starts
            .get(idx + 1)
            .map(|&n| n as usize)
            .unwrap_or(source.len())
            .min(source.len());
        while end > start && !source.is_char_boundary(end) {
            end -= 1;
        }
        source[start..end].trim_end_matches(['\r', '\n'])
    }
}
