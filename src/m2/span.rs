use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    /// The compilation unit the offsets index, as its parse was told.
    pub unit: u32,
}

impl Span {
    pub const fn new(start: u32, end: u32) -> Self {
        Self {
            start,
            end,
            unit: 0,
        }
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
        Span {
            start,
            end,
            unit: self.unit,
        }
    }

    pub const fn len(self) -> u32 {
        self.end.saturating_sub(self.start)
    }

    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }

    /// The text the span covers in `source`, empty when those bytes are not UTF-8.
    pub fn text(self, source: &[u8]) -> &str {
        let s = (self.start as usize).min(source.len());
        let e = (self.end as usize).min(source.len()).max(s);
        core::str::from_utf8(&source[s..e]).unwrap_or("")
    }

    pub fn slice(self, source: &str) -> &str {
        let mut s = (self.start as usize).min(source.len());
        while s > 0 && !source.is_char_boundary(s) {
            s -= 1;
        }
        let mut e = (self.end as usize).min(source.len()).max(s);
        while e < source.len() && !source.is_char_boundary(e) {
            e += 1;
        }
        &source[s..e]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LineCol {
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMap {
    line_starts: Vec<u32>,
}

impl LineMap {
    pub fn new(source: &(impl AsRef<[u8]> + ?Sized)) -> Self {
        let mut line_starts = Vec::new();
        line_starts.push(0);
        for (i, &b) in source.as_ref().iter().enumerate() {
            if b == b'\n' && i < u32::MAX as usize {
                line_starts.push((i + 1) as u32);
            }
        }
        Self { line_starts }
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    pub fn line_of(&self, offset: u32) -> u32 {
        self.line_starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1) as u32
            + 1
    }

    pub fn line_col_bytes(&self, offset: u32) -> LineCol {
        let idx = self
            .line_starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1);
        let line_start = self.line_starts[idx];
        LineCol {
            line: idx as u32 + 1,
            col: offset.saturating_sub(line_start) + 1,
        }
    }

    pub fn line_col(&self, source: &str, offset: u32) -> LineCol {
        let mut clamped = (offset as usize).min(source.len());
        let idx = self
            .line_starts
            .partition_point(|&start| (start as usize) <= clamped)
            .saturating_sub(1);
        let line_start = self.line_starts[idx] as usize;
        while clamped > line_start && !source.is_char_boundary(clamped) {
            clamped -= 1;
        }
        let col = source[line_start..clamped].chars().count() as u32 + 1;
        LineCol {
            line: idx as u32 + 1,
            col,
        }
    }

    pub fn line_text<'a>(&self, source: &'a str, line: u32) -> Option<&'a str> {
        let idx = line.checked_sub(1)? as usize;
        let start = *self.line_starts.get(idx)? as usize;
        let end = self
            .line_starts
            .get(idx + 1)
            .map(|&n| n as usize)
            .unwrap_or(source.len());
        let mut slice = &source[start..end];
        if let Some(stripped) = slice.strip_suffix('\n') {
            slice = stripped;
        }
        if let Some(stripped) = slice.strip_suffix('\r') {
            slice = stripped;
        }
        Some(slice)
    }
}
