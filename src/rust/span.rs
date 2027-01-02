//! Source positions.
//!
//! All texts of a compilation share one position space: each text starts behind the end of the
//! one before it, so a position alone tells its text. No text contains position 0.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::ops::Deref;

use ra_ap_rustc_lexer::is_id_continue;

use super::diag::{Phase, RustError};
use super::expansions::Expansions;
use super::lexer::normalized;
use super::parser::has_std;
use super::token::{Token, TokenKind};
use super::{LibrarySources, LibraryText, arch_items};
use crate::badc_codegen::target::Target;
use crate::hash::HashSet;

/// The place of some code, and the edition of that code. What a macro makes is at the place of
/// the invocation and has the edition of the macro, and it can use unstable items of the library
/// if the macro has the attribute `allow_internal_unstable`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct Span {
    start: u32,
    /// The length, `ALLOWS_UNSTABLE`, and the edition in the bits from `EDITION_SHIFT` on.
    rest: u32,
}

impl core::fmt::Debug for Span {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}..{}", self.start(), self.end())
    }
}

const EDITION_SHIFT: u32 = 30;
const ALLOWS_UNSTABLE: u32 = 1 << (EDITION_SHIFT - 1);
const MAX_LEN: u32 = ALLOWS_UNSTABLE - 1;

impl Span {
    pub const DUMMY: Span = Span { start: 0, rest: 0 };

    /// A place of code in the latest edition.
    pub fn new(start: usize, end: usize) -> Self {
        let start = start.min(u32::MAX as usize) as u32;
        let end = end.min(u32::MAX as usize) as u32;
        Self::DUMMY.with(start, end)
    }

    /// The place from `start` to `end`, with the edition of `self`.
    pub(crate) fn with(self, start: u32, end: u32) -> Self {
        let marks = self.rest & !MAX_LEN;
        let len = end.saturating_sub(start).min(MAX_LEN);
        Self {
            start,
            rest: marks | len,
        }
    }

    pub fn start(self) -> u32 {
        self.start
    }

    pub fn end(self) -> u32 {
        self.start + (self.rest & MAX_LEN)
    }

    /// The number of bytes.
    pub fn size(self) -> usize {
        (self.rest & MAX_LEN) as usize
    }

    pub fn edition(self) -> Edition {
        Edition::ALL[3 - (self.rest >> EDITION_SHIFT) as usize]
    }

    /// The same place of code in `edition`.
    pub fn in_edition(self, edition: Edition) -> Self {
        let number = Edition::ALL.len() as u32 - 1 - edition as u32;
        Self {
            rest: self.rest & (MAX_LEN | ALLOWS_UNSTABLE) | number << EDITION_SHIFT,
            ..self
        }
    }

    /// `ALLOWS_UNSTABLE` and the edition as a number.
    pub(super) fn marks(self) -> u8 {
        (self.rest >> ALLOWS_UNSTABLE.trailing_zeros()) as u8
    }

    /// The same place with the `marks` of another.
    pub(super) fn with_marks(self, marks: u8) -> Self {
        let marks = u32::from(marks) << ALLOWS_UNSTABLE.trailing_zeros();
        Self {
            rest: self.rest & MAX_LEN | marks,
            ..self
        }
    }

    pub fn allows_unstable(self) -> bool {
        self.rest & ALLOWS_UNSTABLE != 0
    }

    /// The same place of code that a macro makes, which can use the features `allowed`.
    // TODO: an item that needs another feature is an error.
    pub fn allowing(self, allowed: &[String]) -> Self {
        let mark = if allowed.is_empty() {
            0
        } else {
            ALLOWS_UNSTABLE
        };
        Self {
            rest: self.rest & !ALLOWS_UNSTABLE | mark,
            ..self
        }
    }

    /// Whether some text belongs to both.
    pub fn overlaps(self, other: Span) -> bool {
        self.start() < other.end() && other.start() < self.end()
    }

    /// The places of both, with the edition of the first.
    pub fn merge(self, other: Span) -> Span {
        if self == Span::DUMMY {
            return other;
        }
        if other == Span::DUMMY {
            return self;
        }
        self.with(self.start().min(other.start()), self.end().max(other.end()))
    }

    /// The last `len` bytes.
    pub fn end_of(self, len: usize) -> Span {
        let start = self.end().saturating_sub(len as u32);
        self.with(start.max(self.start()), self.end())
    }

    /// Whether `other` is a part.
    fn contains(self, other: Span) -> bool {
        self.start() <= other.start() && other.end() <= self.end()
    }

    /// What comes behind the part `other`, or all if it is no part.
    pub fn behind(self, other: Span) -> Span {
        match self.contains(other) {
            true => self.with(other.end(), self.end()),
            false => self,
        }
    }

    /// The place of the part from `start` to `end`, both counted from the start of this one.
    pub fn part(self, start: usize, end: usize) -> Span {
        let start = self.start() + start as u32;
        self.with(start, start.max(self.start() + end as u32))
    }

    /// The place in `source` of a pair of offsets in its text.
    pub(super) fn placed(self, source: &Source) -> Span {
        let (start, end) = (self.start() + source.start, self.end() + source.start);
        self.with(start, end).in_edition(source.edition)
    }
}

/// A place in a text, counted from 1; the column counts characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LineCol {
    pub line: u32,
    pub col: u32,
}

/// The part of a compilation that a text belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The bundled library.
    Library,
    /// A crate that the compiled one uses.
    Extern,
    /// The compiled crate.
    Own,
}

/// The edition of the language that a crate is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Edition {
    E2015,
    E2018,
    E2021,
    #[default]
    E2024,
}

impl Edition {
    pub const ALL: [Self; 4] = [Self::E2015, Self::E2018, Self::E2021, Self::E2024];

    pub fn named(year: &str) -> Option<Self> {
        Some(match year {
            "2015" => Self::E2015,
            "2018" => Self::E2018,
            "2021" => Self::E2021,
            "2024" => Self::E2024,
            _ => return None,
        })
    }
}

impl core::fmt::Display for Edition {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::E2015 => "2015",
            Self::E2018 => "2018",
            Self::E2021 => "2021",
            Self::E2024 => "2024",
        })
    }
}

/// What is known about a text from the crate that it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrateText {
    pub origin: Origin,
    pub edition: Edition,
}

impl From<Origin> for CrateText {
    fn from(origin: Origin) -> Self {
        let edition = Edition::default();
        Self { origin, edition }
    }
}

/// A text, which the threads of a compilation share.
#[derive(Debug)]
pub struct SourceText {
    pub name: String,
    pub text: Arc<str>,
    pub origin: Origin,
    pub edition: Edition,
    /// The offsets at which lines start.
    lines: Vec<u32>,
    /// The names of the files that the text consists of, and the offsets at which they start.
    files: Arc<[(String, u32)]>,
}

impl SourceText {
    pub fn new(
        name: impl Into<String>,
        text: impl Into<Arc<str>>,
        of: impl Into<CrateText>,
    ) -> Arc<Self> {
        let (name, mut text) = (name.into(), text.into());
        if let Some(normalized) = normalized(&text) {
            text = normalized.into();
        }
        let files = Arc::from([(name.clone(), 0)]);
        Self::of_files(name, text, files, of.into())
    }

    /// A text that consists of `files`.
    fn of_files(
        name: String,
        text: Arc<str>,
        files: Arc<[(String, u32)]>,
        CrateText { origin, edition }: CrateText,
    ) -> Arc<Self> {
        let ends = text.bytes().enumerate().filter(|(_, b)| *b == b'\n');
        let starts = ends.map(|(i, _)| i as u32 + 1);
        Arc::new(Self {
            lines: core::iter::once(0).chain(starts).collect(),
            name,
            text,
            origin,
            edition,
            files,
        })
    }
}

/// A text and its place in the position space.
#[derive(Debug)]
pub struct Source {
    of: Arc<SourceText>,
    /// The position of the first byte.
    pub start: u32,
}

impl Source {
    pub(super) fn shared(&self) -> Arc<SourceText> {
        Arc::clone(&self.of)
    }
}

impl Deref for Source {
    type Target = SourceText;

    fn deref(&self) -> &SourceText {
        &self.of
    }
}

/// A place in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub at: LineCol,
}

impl Source {
    /// Whether an identifier that begins with `__` is private to the library in this text.
    pub fn hides_names(&self) -> bool {
        self.origin == Origin::Library && !self.is_arch()
    }

    fn is_arch(&self) -> bool {
        [SourceMap::AARCH64, SourceMap::X86_64].contains(&&*self.name)
    }

    fn end(&self) -> u32 {
        self.start + self.text.len() as u32
    }

    /// The number of the file with `pos` among those of the text, and that of the lines before
    /// it.
    fn file_of(&self, pos: u32) -> (usize, u32) {
        let offset = pos.saturating_sub(self.start);
        let behind = self.files.partition_point(|file| file.1 <= offset);
        let number = behind.saturating_sub(1);
        let start = self.files[number].1;
        (
            number,
            self.lines.partition_point(|&line| line < start) as u32,
        )
    }

    /// The place of `pos` in its file.
    pub fn place(&self, pos: u32) -> Place {
        let ((number, before), at) = (self.file_of(pos), self.line_col(pos));
        let at = LineCol {
            line: at.line - before,
            ..at
        };
        let file = self.files[number].0.clone();
        Place { file, at }
    }

    /// The number of the line that contains `pos`.
    pub fn line_of(&self, pos: u32) -> u32 {
        let offset = pos.saturating_sub(self.start);
        self.lines.partition_point(|&start| start <= offset) as u32
    }

    /// The text between the start of the line and the character at `pos`, which can be any of its
    /// bytes.
    fn before(&self, pos: u32) -> &str {
        let start = self.lines[self.line_of(pos) as usize - 1] as usize;
        let end = pos.saturating_sub(self.start) as usize;
        &self.text[start..self.text.floor_char_boundary(end)]
    }

    pub fn line_col(&self, pos: u32) -> LineCol {
        LineCol {
            line: self.line_of(pos),
            col: self.before(pos).chars().count() as u32 + 1,
        }
    }

    /// The column of `pos` on a terminal, which `core::panic::Location` reports.
    pub fn display_col(&self, pos: u32) -> u32 {
        self.before(pos).chars().map(char_width).sum::<u32>() + 1
    }

    /// The text of a line, counted from 1, without its end.
    pub fn line(&self, line: u32) -> &str {
        let line = line as usize;
        let start = self.lines[line - 1] as usize;
        let end = self
            .lines
            .get(line)
            .map_or(self.text.len(), |&n| n as usize);
        self.text[start..end].trim_end_matches(['\n', '\r'])
    }
}

/// The number of columns that a character takes; a tab counts as four.
fn char_width(c: char) -> u32 {
    match c {
        '\t' => 4,
        ' '..='\u{2ff}' => 1,
        // Combining marks, joiners, and variation selectors.
        '\u{300}'..='\u{36f}'
        | '\u{483}'..='\u{489}'
        | '\u{591}'..='\u{5bd}'
        | '\u{610}'..='\u{61a}'
        | '\u{64b}'..='\u{65f}'
        | '\u{1ab0}'..='\u{1aff}'
        | '\u{1dc0}'..='\u{1dff}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2060}'..='\u{2064}'
        | '\u{20d0}'..='\u{20f0}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{fe20}'..='\u{fe2f}'
        | '\u{feff}'
        | '\u{e0100}'..='\u{e01ef}' => 0,
        // East Asian wide characters and pictographs.
        '\u{1100}'..='\u{115f}'
        | '\u{231a}'..='\u{231b}'
        | '\u{23e9}'..='\u{23ec}'
        | '\u{2e80}'..='\u{303e}'
        | '\u{3041}'..='\u{a4cf}'
        | '\u{a960}'..='\u{a97f}'
        | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe6f}'
        | '\u{ff01}'..='\u{ff60}'
        | '\u{ffe0}'..='\u{ffe6}'
        | '\u{17000}'..='\u{18cff}'
        | '\u{1b000}'..='\u{1b2ff}'
        | '\u{1f300}'..='\u{1f64f}'
        | '\u{1f680}'..='\u{1f6ff}'
        | '\u{1f900}'..='\u{1f9ff}'
        | '\u{1fa70}'..='\u{1faff}'
        | '\u{20000}'..='\u{3fffd}' => 2,
        _ => 1,
    }
}

/// Texts in the order of their positions.
#[derive(Debug, Clone, Default)]
pub struct Texts(Vec<Arc<Source>>);

impl Texts {
    /// The text at a position and its number.
    pub fn find(&self, pos: u32) -> Option<(usize, &Arc<Source>)> {
        let index = self.0.partition_point(|s| s.start <= pos).checked_sub(1)?;
        Some((index, &self.0[index]))
    }

    pub fn all(&self) -> &[Arc<Source>] {
        &self.0
    }

    /// The names of all files.
    pub fn files(&self) -> Vec<String> {
        let files = self.0.iter().flat_map(|s| s.files.iter());
        files.map(|file| file.0.clone()).collect()
    }

    /// The number of the file with `pos` among all files, and the place in it.
    pub fn file(&self, pos: u32) -> Option<(usize, LineCol)> {
        let (index, source) = self.find(pos)?;
        let before: usize = self.0[..index].iter().map(|s| s.files.len()).sum();
        let ((number, lines), at) = (source.file_of(pos), source.line_col(pos));
        let line = at.line - lines;
        Some((before + number, LineCol { line, ..at }))
    }

    /// The part of the compilation that has `span`; what the compiler makes counts as the
    /// compiled crate.
    pub fn origin(&self, span: Span) -> Origin {
        let found = self.find(span.start());
        found.map_or(Origin::Own, |(_, s)| s.origin)
    }

    /// The place of the character at which `span` starts, as `Location` has it.
    pub fn location(&self, span: Span) -> Option<Place> {
        let (_, source) = self.find(span.start())?;
        let mut place = source.place(span.start());
        place.at.col = source.display_col(span.start());
        Some(place)
    }
}

/// The texts of a compilation.
#[derive(Debug, Default)]
pub struct SourceMap {
    texts: RefCell<Texts>,
    /// The module of `core::arch` for the target, whether the program names it, and the names in
    /// the program that can be from there.
    arch: RefCell<Option<LibraryText>>,
    names_arch: Cell<bool>,
    arch_names: RefCell<HashSet<String>>,
    /// Whether the module is there with all of its items.
    has_all_arch: Cell<bool>,
    /// The expansions of all texts.
    pub expansions: Expansions,
    /// Whether a body that was left out has an item, which nobody has seen. All bodies have to
    /// be parsed with their crates then.
    pub has_hidden_items: Cell<bool>,
}

impl SourceMap {
    /// The names of the texts of the bundled library.
    pub const MACROS: &'static str = "<macros>";
    pub const CORE: &'static str = "<core>";
    /// The modules of `core::arch`, in which names that begin with `__` are public.
    pub const AARCH64: &'static str = "<aarch64>";
    pub const X86_64: &'static str = "<x86_64>";
    pub const STD: &'static str = "<std>";

    /// Adds the texts of the library that `target` has. There is no `std` without a system
    /// that it knows.
    pub fn add_library(&self, library: &LibrarySources, target: Target) -> Result<(), RustError> {
        let texts = [
            (Self::MACROS, &library.macros),
            (Self::CORE, &library.core),
            (Self::STD, &library.std),
        ];
        *self.arch.borrow_mut() = match target {
            _ if target.is_aarch64() => Some(library.aarch64.clone()),
            _ if target.is_x86_64() => Some(library.x86_64.clone()),
            _ => None,
        };
        let has_std = has_std(target);
        for (name, library) in texts.into_iter().filter(|t| has_std || t.0 != Self::STD) {
            let (text, files) = (Arc::clone(&library.text), Arc::clone(&library.files));
            let of = Origin::Library.into();
            self.add_text(SourceText::of_files(name.into(), text, files, of))?;
        }
        Ok(())
    }

    pub fn add(
        &self,
        name: impl Into<String>,
        text: impl Into<Arc<str>>,
        of: impl Into<CrateText>,
    ) -> Result<Arc<Source>, RustError> {
        self.add_text(SourceText::new(name, text, of))
    }

    pub fn add_text(&self, of: Arc<SourceText>) -> Result<Arc<Source>, RustError> {
        let Texts(sources) = &mut *self.texts.borrow_mut();
        let start = sources.last().map_or(1, |s| s.end() as usize + 1);
        if u32::try_from(start + of.text.len() + 1).is_err() {
            let name = &of.name;
            let message = alloc::format!("the sources up to `{name}` have more than 4 GiB");
            return Err(RustError::new(Phase::Lex, Span::DUMMY, message));
        }
        let start = start as u32;
        let source = Arc::new(Source { of, start });
        sources.push(Arc::clone(&source));
        Ok(source)
    }

    /// The texts so far.
    pub fn texts(&self) -> Texts {
        self.texts.borrow().clone()
    }

    /// The text at a position and its number.
    pub fn find(&self, pos: u32) -> Option<(usize, Arc<Source>)> {
        let texts = self.texts.borrow();
        texts.find(pos).map(|(i, source)| (i, Arc::clone(source)))
    }

    /// The text with a name of its own, such as that of a library text.
    pub fn named(&self, name: &str) -> Option<Arc<Source>> {
        self.texts
            .borrow()
            .0
            .iter()
            .find(|s| s.name == name)
            .cloned()
    }

    /// Notes the names in `tokens`, which are of a program, of `core::arch` and its items.
    pub fn note(&self, tokens: &[Token]) {
        for token in tokens {
            if let TokenKind::Ident(name) = &token.kind {
                self.note_name(name);
            }
        }
    }

    pub fn note_name(&self, name: &str) {
        if matches!(name, "aarch64" | "x86" | "x86_64") {
            self.names_arch.set(true);
        } else if arch_items::can_leave_out(name) && !self.arch_names.borrow().contains(name) {
            self.arch_names.borrow_mut().insert(name.into());
        }
    }

    /// The part of the module `name` of `core::arch` that the program needs.
    pub fn add_arch(&self, name: &str) -> Result<Option<Arc<Source>>, RustError> {
        let arch = self.arch.borrow();
        let Some(library) = arch.as_ref().filter(|_| self.names_arch.get()) else {
            return Ok(None);
        };
        let text = match self.has_all_arch.get() {
            true => Arc::clone(&library.text),
            false => arch_items::needed(&library.text, &self.arch_names.borrow()).into(),
        };
        let (name, files) = (alloc::format!("<{name}>"), Arc::clone(&library.files));
        let text = SourceText::of_files(name, text, files, Origin::Library.into());
        self.add_text(text).map(Some)
    }

    /// Has the module of `core::arch` with all of its items, whatever the program names.
    pub fn want_all_arch(&self) {
        self.names_arch.set(true);
        self.has_all_arch.set(true);
    }

    /// Adds the text of the whole module `name` of `core::arch` if the program names it. The
    /// result is where it starts.
    pub fn add_whole_arch(&self, name: &str) -> Result<Option<u32>, RustError> {
        self.has_all_arch.set(true);
        Ok(self.add_arch(name)?.map(|source| source.start))
    }

    /// Where the text of `core::arch` starts, if it is there.
    pub fn arch_start(&self) -> Option<u32> {
        let texts = self.texts.borrow();
        let arch = texts.0.iter().find(|s| s.is_arch());
        arch.map(|source| source.start)
    }

    pub fn count(&self) -> usize {
        self.texts.borrow().0.len()
    }

    /// The text with the number `i`.
    pub(super) fn nth(&self, i: usize) -> Arc<Source> {
        Arc::clone(&self.texts.borrow().0[i])
    }

    /// Removes the texts behind the first `count` ones.
    pub(super) fn truncate(&self, count: usize) {
        self.texts.borrow_mut().0.truncate(count);
    }

    /// Whether something names `core::arch`, and the names that can be from there, as noted since
    /// the last call.
    pub(super) fn take_arch(&self) -> (bool, Vec<String>) {
        let mut names: Vec<String> = self.arch_names.take().into_iter().collect();
        names.sort_unstable();
        (self.names_arch.take(), names)
    }

    /// Notes what `take_arch` has given.
    pub(super) fn want_arch(&self, is_named: bool, names: Vec<String>) {
        self.names_arch.set(self.names_arch.get() || is_named);
        self.arch_names.borrow_mut().extend(names);
    }

    /// The names of all files.
    pub fn files(&self) -> Vec<String> {
        self.texts.borrow().files()
    }

    /// The number of the file with `pos` among all files, and the place in it.
    pub fn file(&self, pos: u32) -> Option<(usize, LineCol)> {
        self.texts.borrow().file(pos)
    }

    /// The part of the compilation that has `span`; what the compiler makes counts as the
    /// compiled crate.
    pub fn origin(&self, span: Span) -> Origin {
        self.texts.borrow().origin(span)
    }

    /// The place of `part`, which starts at the byte `offset` of the value of the string literal
    /// at `span`; `span` if an escape sequence comes before it.
    pub fn in_literal(&self, span: Span, offset: usize, part: &str) -> Span {
        let Some((_, source)) = self.find(span.start()) else {
            return span;
        };
        let at = (span.start() - source.start) as usize;
        let literal = source.text.get(at..).unwrap_or_default();
        let is_open = |c: char| matches!(c, 'r' | '#');
        let quote = literal.find(|c| !is_open(c)).unwrap_or(0);
        let (start, end) = (quote + 1 + offset, quote + 1 + offset + part.len());
        let before = literal.get(quote + 1..start).unwrap_or("\\");
        let has_escape = quote == 0 && before.contains('\\');
        if !literal[quote..].starts_with('"') || has_escape || literal.get(start..end) != Some(part)
        {
            return span;
        }
        span.part(start, end)
    }

    /// The place of the name before a list of generic arguments with the first one at `first`.
    pub fn name_of_args(&self, first: Span) -> Span {
        self.name_before(first).unwrap_or(first)
    }

    /// The place of the operator between two operands of the expression at `whole`, or `whole` if
    /// they are not written side by side.
    pub fn operator(&self, whole: Span, lhs: Span, rhs: Span) -> Span {
        let operator = || {
            let is_whole = whole.contains(lhs) && lhs.end() <= rhs.start() && whole.contains(rhs);
            let (_, source) = self.find(lhs.start()).filter(|_| is_whole)?;
            let at = |pos: u32| (pos - source.start) as usize;
            let text = source.text.get(at(lhs.end())..at(rhs.start()))?;
            let is_outside = |c: char| c.is_whitespace() || matches!(c, '(' | ')');
            let rest = text.trim_start_matches(is_outside);
            let len = rest.find(is_outside).unwrap_or(rest.len());
            let start = lhs.end() + (text.len() - rest.len()) as u32;
            (len > 0).then(|| whole.with(start, start + len as u32))
        };
        operator().unwrap_or(whole)
    }

    /// The place of the `<` before the generic argument `first`.
    pub fn angle_before(&self, first: Span) -> Span {
        let angle = self.find(first.start()).and_then(|(_, source)| {
            let text = &source.text[..(first.start() - source.start) as usize];
            let text = text.trim_end().strip_suffix('<')?;
            let at = source.start + text.len() as u32;
            Some(first.with(at, at + 1))
        });
        angle.unwrap_or(first)
    }

    /// The place of the last of the `count` names in the path of the trait in
    /// `<Type as path>::item`, which is at `whole`.
    pub fn trait_after(&self, ty: Span, whole: Span, count: usize) -> Span {
        let path = self.find(ty.end()).and_then(|(_, source)| {
            let at = |pos: u32| (pos - source.start) as usize;
            let text = source.text.get(at(ty.end())..at(whole.end()))?;
            let path = text.trim_start().strip_prefix("as")?.trim_start();
            let start = whole.end() - path.len() as u32;
            Some(whole.with(start, whole.end()))
        });
        path.map_or(whole, |path| self.segment(path, count.saturating_sub(1)))
    }

    /// The place of the name before the generic argument `first`.
    fn name_before(&self, first: Span) -> Option<Span> {
        self.name_at_end_of(first, |text| {
            let text = text.trim_end().trim_end_matches('<').trim_end();
            Some(text.trim_end_matches("::").trim_end())
        })
    }

    /// The place of the name of the field whose value or pattern is at `value`, which is the
    /// name if there is no other.
    pub fn name_of_field(&self, value: Span) -> Span {
        fn name(text: &str) -> Option<&str> {
            Some(text.trim_end().strip_suffix(':')?.trim_end())
        }
        self.name_at_end_of(value, name).unwrap_or(value)
    }

    /// The place of the name that ends the part `of` the text before `next`.
    fn name_at_end_of(&self, next: Span, of: impl Fn(&str) -> Option<&str>) -> Option<Span> {
        let (_, source) = self.find(next.start())?;
        let text = of(&source.text[..(next.start() - source.start) as usize])?;
        let start = text.trim_end_matches(is_id_continue).len();
        let place = |offset: usize| source.start + offset as u32;
        (start < text.len()).then(|| next.with(place(start), place(text.len())))
    }

    /// The place of the segment `index` of the path at `span`, or `span` if the path is not
    /// written there as a whole.
    // TODO: keep the places of segments in the syntax tree.
    pub fn segment(&self, span: Span, index: usize) -> Span {
        let Some((_, source)) = self.find(span.start()) else {
            return span;
        };
        let at = |pos: u32| (pos - source.start) as usize;
        let Some(text) = source.text.get(at(span.start())..at(span.end())) else {
            return span;
        };
        let (mut depth, mut seen, mut start) = (0u32, 0, 0);
        let bytes = text.as_bytes();
        for i in 0..bytes.len() {
            match bytes[i] {
                b'<' | b'(' => depth += 1,
                b'>' if i > 0 && bytes[i - 1] != b'-' => depth = depth.saturating_sub(1),
                b')' => depth = depth.saturating_sub(1),
                b':' if depth == 0 && i > start && bytes[i - 1] == b':' && seen < index => {
                    (seen, start) = (seen + 1, i + 1);
                }
                _ => {}
            }
        }
        let segment = text[start..].trim_start();
        let is_part = |c: char| is_id_continue(c) || c == '#';
        let len = segment.find(|c| !is_part(c)).unwrap_or(segment.len());
        if seen < index || len == 0 {
            return span;
        }
        let start = (span.end() - span.start()) as usize - segment.len();
        span.part(start, start + len)
    }

    /// The place that `core::panic::Location` reports for `span`.
    pub fn location(&self, span: Span) -> Option<Place> {
        self.texts.borrow().location(span)
    }

    /// Whether the text at `span` begins with `c`.
    pub fn begins_with(&self, span: Span, c: char) -> bool {
        self.find(span.start()).is_some_and(|(_, source)| {
            let at = (span.start() - source.start) as usize;
            source.text[at..].starts_with(c)
        })
    }

    /// The line in which `span` starts.
    pub fn line(&self, span: Span) -> Option<String> {
        let (_, source) = self.find(span.start())?;
        let at = (span.start() - source.start) as usize;
        let start = source.text[..at].rfind('\n').map_or(0, |i| i + 1);
        source.text[start..].lines().next().map(String::from)
    }

    /// `name:line:column` of the start of `span`.
    pub fn place(&self, span: Span) -> Option<String> {
        let (_, source) = self.find(span.start())?;
        let Place { file, at } = source.place(span.start());
        Some(alloc::format!("{file}:{}:{}", at.line, at.col))
    }
}

#[cfg(test)]
mod tests {
    use super::{LineCol, Origin, SourceMap, SourceText, Span};

    #[test]
    fn a_position_tells_its_text_and_line() {
        let map = SourceMap::default();
        let a = map.add("a", "x\n\r\nlast", Origin::Extern).unwrap();
        let empty = map.add("empty", "", Origin::Extern).unwrap();
        let b = map.add("b", "one\r\ntwo\n", Origin::Own).unwrap();
        assert_eq!((&*a.text, &*b.text), ("x\n\nlast", "one\ntwo\n"));
        assert_eq!((a.start, empty.start, b.start), (1, 9, 10));
        let name = |pos| map.find(pos).map(|(_, s)| s.name.clone());
        assert_eq!(name(0), None);
        assert_eq!(name(8).as_deref(), Some("a"));
        assert_eq!(name(9).as_deref(), Some("empty"));
        assert_eq!(name(10).as_deref(), Some("b"));
        assert_eq!(a.line_col(4), LineCol { line: 3, col: 1 });
        assert_eq!((a.line(1), a.line(2), a.line(3)), ("x", "", "last"));
        assert_eq!((b.line(1), b.line(2), b.line(3)), ("one", "two", ""));
        assert_eq!(empty.line_col(9), LineCol { line: 1, col: 1 });
        let wide = map
            .add("wide", "\t\u{e9}\u{65e5}\u{200b}x", Origin::Own)
            .unwrap();
        let x = wide.start + 9;
        assert_eq!((wide.line_col(x).col, wide.display_col(x)), (5, 8));
        assert_eq!(map.place(Span::new(14, 15)).as_deref(), Some("b:2:1"));
        assert_eq!(map.origin(Span::DUMMY), Origin::Own);
        assert_eq!(map.origin(a_span(a.start)), Origin::Extern);
    }

    #[test]
    fn a_text_of_files_has_their_names_and_lines() {
        let map = SourceMap::default();
        map.add("a", "x", Origin::Extern).unwrap();
        let files = [("b", 0), ("c", 3), ("d", 7)].map(|(name, at)| (name.into(), at));
        let (name, text) = ("both".into(), "1\n2\n1\n2\n1".into());
        let text = SourceText::of_files(name, text, files.into(), Origin::Library.into());
        let start = map.add_text(text).unwrap().start;
        map.add("e", "one\ntwo", Origin::Own).unwrap();
        assert_eq!(map.files(), ["a", "b", "c", "d", "e"]);
        let place = |pos| map.place(a_span(pos)).unwrap();
        assert_eq!([place(start), place(start + 2)], ["b:1:1", "b:2:1"]);
        assert_eq!([place(start + 4), place(start + 6)], ["c:1:1", "c:2:1"]);
        assert_eq!(place(start + 8), "d:1:1");
        assert_eq!(map.file(start + 6), Some((2, LineCol { line: 2, col: 1 })));
        assert_eq!(map.file(start + 14), Some((4, LineCol { line: 2, col: 1 })));
    }

    fn a_span(start: u32) -> Span {
        Span::new(start as usize, start as usize)
    }
}
