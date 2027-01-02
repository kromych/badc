//! The parsed form of the bundled library, as bytes that a release has in its binary or that lie
//! in a cache. Reading them takes the place of lexing and parsing the texts of the library and of
//! expanding its macros. The body of a function is read only when something asks for it.
//!
//! The bytes are those of one compiler for one configuration, see [`Key`]. They hold the items in
//! the order of the texts, each type of the syntax tree by its fields (`tree`), and numbers in
//! the LEB128 format. A position has the number of its text in the upper half.
//!
//! Another crate has two such images (`crates`): what others can know of its macros (`names`),
//! and its items.

#[macro_use]
mod fields;
mod crates;
mod names;
mod tree;

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::OnceCell;

pub use crates::{CrateImage, Crates, Mark};
use names::{Marks, Numbers};

use super::ast::{BlockId, Item, Part, ThinVec};
use super::diag::RustError;
use super::expansions::ExpansionId;
use super::macro_names::MacroImports;
use super::parser::Deferred;
use super::span::{Edition, SourceMap, Span};
use crate::badc_codegen::target::Target;
use crate::hash::HashMap;

/// What the parsed form of the library depends on besides its texts and the compiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub target: Target,
    /// Whether it checks its own arithmetic and assertions.
    pub checks: bool,
    /// Whether a panic unwinds.
    pub unwinds: bool,
}

impl Key {
    /// The name of the file with the image.
    pub fn file_name(self) -> String {
        let checks = if self.checks { "checks" } else { "plain" };
        let panics = if self.unwinds { "unwind" } else { "abort" };
        alloc::format!("{}-rust-{checks}-{panics}.img", self.target.id_str())
    }

    fn number(self) -> u32 {
        check_sum(self.file_name().as_bytes()) as u32
    }
}

/// The parsed library.
pub(super) struct Library {
    /// The items of `core` with `alloc`, and those of `std`, all of which are one crate.
    pub core: Vec<Item>,
    pub std: Vec<Item>,
    /// Those of the module of `core::arch` for the target, if they are not in their place.
    pub arch: Vec<Item>,
    pub imports: MacroImports,
}

const MAGIC: [u8; 8] = *b"badcrs\x03\n";

/// The sections of an image, whose lengths are at its start behind `MAGIC` and the check sum.
#[derive(Clone, Copy)]
enum Section {
    /// Where each string ends among them.
    StringEnds,
    Strings,
    /// The numbers of the head, and for each expansion that of the one that it is in.
    Expansions,
    Bodies,
    Items,
    /// The items of `core::arch`.
    Arch,
    /// What a crate refers to in others.
    Tables,
}

const SECTIONS: usize = Section::Tables as usize + 1;
const HEADER: usize = MAGIC.len() + 8 + 4 * SECTIONS;
/// The numbers before those of the expansions.
const HEAD: usize = 2;

/// The bytes of an image, whose check sum is right.
pub struct Image {
    bytes: Vec<u8>,
    /// Where each section ends.
    ends: [usize; SECTIONS],
}

impl core::fmt::Debug for Image {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Image({} bytes)", self.bytes.len())
    }
}

/// A sum that differs for bytes of which some are damaged or missing.
fn check_sum(bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks();
    let mut sum = bytes.len() as u64;
    let mut add = |word: u64| {
        sum = (sum.rotate_left(5) ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    };
    words.iter().for_each(|&word| add(u64::from_le_bytes(word)));
    let mut last = [0; 8];
    last[..rest.len()].copy_from_slice(rest);
    add(u64::from_le_bytes(last));
    sum
}

fn u32_at(bytes: &[u8], at: usize) -> usize {
    let word = bytes[at..at + 4].try_into().unwrap_or_default();
    u32::from_le_bytes(word) as usize
}

impl Image {
    /// The image with these bytes, unless they are damaged or for something else than `key`.
    pub fn new(bytes: Vec<u8>, key: Key) -> Option<Arc<Self>> {
        let image = Self::open(bytes)?;
        (image.head()[0] == key.number()).then(|| Arc::new(image))
    }

    /// The image with these bytes, unless they are damaged.
    fn open(bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() < HEADER || bytes[..MAGIC.len()] != MAGIC {
            return None;
        }
        let stated = bytes[MAGIC.len()..MAGIC.len() + 8].try_into().ok()?;
        if u64::from_le_bytes(stated) != check_sum(&bytes[MAGIC.len() + 8..]) {
            return None;
        }
        let mut end = HEADER;
        let ends = core::array::from_fn(|i| {
            end += u32_at(&bytes, MAGIC.len() + 8 + 4 * i);
            end
        });
        (end == bytes.len()).then_some(Self { bytes, ends })
    }

    /// The image with these bytes, which were made just now.
    fn of(bytes: Vec<u8>) -> Self {
        Self::open(bytes).expect("an image has its own check sum")
    }

    fn sum(&self) -> u64 {
        let sum = self.bytes[MAGIC.len()..].first_chunk();
        sum.map_or(0, |sum| u64::from_le_bytes(*sum))
    }

    /// The first numbers in the section of the expansions, see [`Library::write`].
    fn head(&self) -> [u32; HEAD] {
        let start = self.section(Section::Expansions).start;
        core::array::from_fn(|i| u32_at(&self.bytes, start + 4 * i) as u32)
    }

    /// The numbers of the expansions, see [`Expansions::after`](super::expansions::Expansions).
    fn expansions(&self) -> impl Iterator<Item = u32> {
        let words = self.bytes[self.section(Section::Expansions)].as_chunks().0;
        let words = words.iter().skip(HEAD);
        words.map(|&word| u32::from_le_bytes(word))
    }

    fn section(&self, of: Section) -> core::ops::Range<usize> {
        let i = of as usize;
        let start = i.checked_sub(1).map_or(HEADER, |i| self.ends[i]);
        start..self.ends[i]
    }

    fn string(&self, i: usize) -> &str {
        let ends = self.section(Section::StringEnds);
        let strings = self.section(Section::Strings);
        let end = |i: usize| strings.start + u32_at(&self.bytes, ends.start + 4 * i);
        let start = i.checked_sub(1).map_or(strings.start, end);
        // Written from strings, and the check sum is right.
        core::str::from_utf8(&self.bytes[start..end(i)]).unwrap_or_default()
    }
}

/// An image in a compilation, whose numbers for expansions and blocks follow those that the
/// compilation has given before.
#[derive(Debug)]
pub struct Loaded {
    image: Arc<Image>,
    /// The number before that of the first expansion.
    expansions: ExpansionId,
    blocks: BlockId,
    /// Where each text begins in the compilation. The first one is that of positions without one.
    texts: Vec<u32>,
    /// The same for the texts of other crates.
    others: Vec<u32>,
    /// That of most positions.
    edition: Edition,
    /// Those in the names of a crate.
    numbers: Option<Numbers>,
}

/// The body of a function or the value of a constant in an image.
#[derive(Debug)]
pub struct StoredPart<T> {
    of: Rc<Loaded>,
    at: u32,
    part: OnceCell<Result<Rc<T>, RustError>>,
}

impl<T: Stored> StoredPart<T> {
    pub(super) fn get(&self) -> Result<&Rc<T>, RustError> {
        let part = self.part.get_or_init(|| {
            let mut r = Reader::new(&self.of, Section::Bodies);
            r.at += self.at as usize;
            Result::read(&mut r).map(Rc::new)
        });
        part.as_ref().map_err(RustError::clone)
    }
}

/// A type that an image can hold.
pub trait Stored: Sized {
    fn write(&self, w: &mut Writer);
    fn read(r: &mut Reader<'_>) -> Self;
}

pub struct Reader<'a> {
    of: &'a Rc<Loaded>,
    bytes: &'a [u8],
    at: usize,
    /// The start of the last position, from which the next one is counted.
    last: u64,
}

impl<'a> Reader<'a> {
    /// Reads from the start of a section.
    fn new(of: &'a Rc<Loaded>, from: Section) -> Self {
        Self {
            of,
            bytes: &of.image.bytes,
            at: of.image.section(from).start,
            last: 0,
        }
    }

    /// Where the compilation has the position `at` of the image, see [`Places::place`].
    fn place(&self, at: u64) -> u32 {
        let (text, offset) = ((at >> 32) as u32, at as u32);
        let start = match text.checked_sub(OTHERS) {
            None => self.of.texts[text as usize],
            Some(other) => self.of.others[other as usize],
        };
        start + offset
    }

    fn byte(&mut self) -> u8 {
        let byte = self.bytes[self.at];
        self.at += 1;
        byte
    }

    fn number(&mut self) -> u64 {
        let (mut n, mut shift) = (0, 0);
        loop {
            let byte = self.byte();
            n |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return n;
            }
            shift += 7;
        }
    }

    fn len(&mut self) -> usize {
        self.number() as usize
    }

    fn text(&mut self) -> &'a str {
        let i = self.len();
        self.of.image.string(i)
    }

    /// The one of the names `known` that is written here. The writer has checked that it is one.
    fn name_of(&mut self, known: fn(&str) -> Option<&'static str>) -> &'static str {
        known(self.text()).unwrap_or_default()
    }

    /// A tag that no writer makes.
    fn unknown(&self, what: &str) -> ! {
        unreachable!("the image has an unknown {what} before {}", self.at)
    }
}

/// The number in an image of the first text that belongs to another crate.
const OTHERS: u32 = 1 << 31;

/// A text of a compilation of which an image is made.
struct TextPlace {
    /// Where it begins and ends in the compilation.
    start: u32,
    end: u32,
    /// Its number in the image, if something refers to it.
    number: Option<u32>,
}

/// The texts of the compilation in their order. The first one stands for the position of what has
/// no place.
struct Places {
    texts: Vec<TextPlace>,
    /// Those of other crates that the image refers to, in the order of their numbers.
    others: Vec<usize>,
    /// The one with the last position.
    last: usize,
}

impl Places {
    fn new(texts: Vec<TextPlace>) -> Self {
        Self {
            texts,
            others: Vec::new(),
            last: 0,
        }
    }

    /// The position `at` in the image: the number of the text and the offset in it.
    fn place(&mut self, at: u32) -> u64 {
        let is_in = |text: &TextPlace| (text.start..=text.end).contains(&at);
        if !is_in(&self.texts[self.last]) {
            let behind = self.texts.partition_point(|text| text.start <= at);
            self.last = behind.saturating_sub(1);
        }
        let text = &mut self.texts[self.last];
        let number = *text.number.get_or_insert_with(|| {
            self.others.push(self.last);
            OTHERS + self.others.len() as u32 - 1
        });
        u64::from(number) << 32 | u64::from(at - text.start)
    }
}

pub struct Writer {
    out: Vec<u8>,
    bodies: Vec<u8>,
    strings: HashMap<String, u32>,
    last: u64,
    blocks: HashMap<BlockId, u32>,
    places: Places,
    /// That of most positions.
    edition: Edition,
    /// The number of the expansions before those of the image.
    expansions: u32,
    /// While the names of a crate are written.
    marks: Option<Marks>,
}

impl Writer {
    fn new(places: Places, edition: Edition) -> Self {
        Self {
            out: Vec::new(),
            bodies: Vec::new(),
            strings: HashMap::default(),
            last: 0,
            blocks: HashMap::default(),
            places,
            edition,
            expansions: 0,
            marks: None,
        }
    }

    /// The numbers in the compilation of the texts of other crates.
    fn others(&self) -> impl Iterator<Item = usize> {
        self.places.others.iter().map(|text| text - 1)
    }

    fn number(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.out.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.out.push(n as u8);
    }

    fn text(&mut self, text: &str) {
        let next = self.strings.len() as u32;
        let i = match self.strings.get(text) {
            Some(&i) => i,
            None => {
                self.strings.insert(text.into(), next);
                next
            }
        };
        self.number(u64::from(i));
    }

    fn list<T: Stored>(&mut self, list: &[T]) {
        self.number(list.len() as u64);
        list.iter().for_each(|x| x.write(self));
    }

    /// What `write` writes, as a section or a body has it.
    fn section(&mut self, write: impl FnOnce(&mut Self)) -> Vec<u8> {
        let last = core::mem::take(&mut self.last);
        let out = core::mem::take(&mut self.out);
        write(self);
        self.last = last;
        core::mem::replace(&mut self.out, out)
    }

    /// Writes a body where nothing reads it by itself, and here the place of it.
    fn body(&mut self, write: impl FnOnce(&mut Self)) {
        let bytes = self.section(write);
        self.number(self.bodies.len() as u64);
        self.bodies.extend(bytes);
    }

    /// The image with the sections `rest` behind the strings, the expansions, and the bodies.
    fn finish(self, expansions: &[u32], rest: [&[u8]; 3]) -> Vec<u8> {
        let mut strings: Vec<(String, u32)> = self.strings.into_iter().collect();
        strings.sort_unstable_by_key(|&(_, i)| i);
        let (mut ends, mut all) = (Vec::new(), Vec::new());
        for (text, _) in &strings {
            all.extend(text.as_bytes());
            ends.extend((all.len() as u32).to_le_bytes());
        }
        let expansions: Vec<u8> = expansions.iter().flat_map(|n| n.to_le_bytes()).collect();
        let [items, arch, tables] = rest;
        let bodies = &self.bodies;
        let sections: [&[u8]; SECTIONS] = [&ends, &all, &expansions, bodies, items, arch, tables];
        let mut bytes = Vec::with_capacity(HEADER + sections.concat().len());
        bytes.extend([&MAGIC[..], &[0; 8]].concat());
        for section in sections {
            bytes.extend((section.len() as u32).to_le_bytes());
        }
        sections.iter().for_each(|section| bytes.extend(*section));
        let (sum, content) = bytes[MAGIC.len()..].split_at_mut(8);
        sum.copy_from_slice(&check_sum(content).to_le_bytes());
        bytes
    }
}

impl Library {
    /// The image of a library whose texts are all that is in `sources`.
    pub fn write(&self, sources: &SourceMap, key: Key) -> Vec<u8> {
        let start = sources.arch_start();
        let text = |start, end, number| TextPlace {
            start,
            end,
            number: Some(number),
        };
        let end = start.map_or(u32::MAX, |start| start - 1);
        let arch = start.map(|start| text(start, u32::MAX, 1));
        let texts = [text(0, end, 0)].into_iter().chain(arch).collect();
        let mut w = Writer::new(Places::new(texts), Edition::default());
        let items = w.section(|w| {
            self.core.write(w);
            self.std.write(w);
            self.imports.part(|at| at < end).write(w);
        });
        let arch = w.section(|w| {
            self.arch.write(w);
            self.imports.part(|at| at >= end).write(w);
        });
        let head: [u32; HEAD] = [key.number(), w.blocks.len() as u32];
        let expansions = [&head[..], &sources.expansions.after(0)].concat();
        w.finish(&expansions, [&items, &arch, &[]])
    }

    /// Reads the image into a compilation. Its texts `sources` begin with those of the library
    /// and have the whole one of `core::arch`, if the program names it.
    pub fn read(image: Arc<Image>, sources: &SourceMap) -> Self {
        let [_, blocks] = image.head();
        let arch = sources.arch_start();
        let loaded = Rc::new(Loaded {
            expansions: sources.expansions.append(image.expansions()),
            blocks: BlockId::fresh_ones(blocks),
            texts: [0].into_iter().chain(arch).collect(),
            others: Vec::new(),
            edition: Edition::default(),
            numbers: None,
            image,
        });
        let mut r = Reader::new(&loaded, Section::Items);
        let (core, std) = (Vec::read(&mut r), Vec::read(&mut r));
        let mut imports = MacroImports::read(&mut r);
        let mut items = Vec::new();
        if arch.is_some() {
            let mut r = Reader::new(&loaded, Section::Arch);
            items = Vec::read(&mut r);
            imports.extend(MacroImports::read(&mut r));
        }
        Self {
            core,
            std,
            arch: items,
            imports,
        }
    }
}

impl Stored for Span {
    fn write(&self, w: &mut Writer) {
        // A position that none is, for tokens without a place, has the distance 0 and no length.
        let start = w.places.place(self.start());
        let distance = (start as i64).wrapping_sub(w.last as i64);
        w.number((distance << 1 ^ distance >> 63) as u64);
        w.last = start;
        let has_marks = self.edition() != w.edition || self.allows_unstable();
        w.number((self.size() as u64) << 1 | u64::from(has_marks));
        if has_marks {
            w.out.push(self.marks());
        }
    }

    fn read(r: &mut Reader<'_>) -> Self {
        let n = r.number();
        let distance = (n >> 1) as i64 ^ -((n & 1) as i64);
        r.last = r.last.wrapping_add(distance as u64);
        let start = r.place(r.last);
        let n = r.number();
        let end = start.saturating_add((n >> 1) as u32);
        let place = Self::DUMMY.with(start, end);
        match n & 1 {
            0 => place.in_edition(r.of.edition),
            _ => place.with_marks(r.byte()),
        }
    }
}

impl Stored for ExpansionId {
    fn write(&self, w: &mut Writer) {
        w.number(u64::from(self.after(w.expansions)));
    }

    fn read(r: &mut Reader<'_>) -> Self {
        let n = r.number() as u32;
        r.of.expansions.nth_after(n)
    }
}

impl Stored for BlockId {
    fn write(&self, w: &mut Writer) {
        let next = w.blocks.len() as u32;
        let i = *w.blocks.entry(*self).or_insert(next);
        w.number(u64::from(i));
    }

    fn read(r: &mut Reader<'_>) -> Self {
        let i = r.number() as u32;
        r.of.blocks.nth_after(i)
    }
}

impl<T: Stored + Deferred> Stored for Part<T> {
    fn write(&self, w: &mut Writer) {
        w.body(|w| match self.get() {
            Ok(part) => {
                w.out.push(1);
                part.write(w);
            }
            Err(error) => {
                w.out.push(0);
                error.write(w);
            }
        });
    }

    fn read(r: &mut Reader<'_>) -> Self {
        Self::Stored(Rc::new(StoredPart {
            at: r.number() as u32,
            of: Rc::clone(r.of),
            part: OnceCell::new(),
        }))
    }
}

macro_rules! number {
    ($($ty:ty)*) => { $(
        impl Stored for $ty {
            fn write(&self, w: &mut Writer) {
                w.number(*self as u64);
            }
            fn read(r: &mut Reader<'_>) -> Self {
                r.number() as $ty
            }
        }
    )* };
}

number! { u8 u16 u32 u64 usize }

impl Stored for bool {
    fn write(&self, w: &mut Writer) {
        w.out.push(u8::from(*self));
    }
    fn read(r: &mut Reader<'_>) -> Self {
        r.byte() != 0
    }
}

impl Stored for char {
    fn write(&self, w: &mut Writer) {
        w.number(u64::from(u32::from(*self)));
    }
    fn read(r: &mut Reader<'_>) -> Self {
        char::from_u32(r.number() as u32).unwrap_or_default()
    }
}

impl Stored for u128 {
    fn write(&self, w: &mut Writer) {
        w.number(*self as u64);
        w.number((*self >> 64) as u64);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        u128::from(r.number()) | u128::from(r.number()) << 64
    }
}

impl Stored for f64 {
    fn write(&self, w: &mut Writer) {
        w.number(self.to_bits());
    }
    fn read(r: &mut Reader<'_>) -> Self {
        Self::from_bits(r.number())
    }
}

impl Stored for String {
    fn write(&self, w: &mut Writer) {
        w.text(self);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        r.text().into()
    }
}

impl Stored for Rc<str> {
    fn write(&self, w: &mut Writer) {
        w.text(self);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        r.text().into()
    }
}

impl<T: Stored> Stored for Option<T> {
    fn write(&self, w: &mut Writer) {
        w.out.push(u8::from(self.is_some()));
        self.iter().for_each(|x| x.write(w));
    }
    fn read(r: &mut Reader<'_>) -> Self {
        (r.byte() != 0).then(|| T::read(r))
    }
}

impl<T: Stored, E: Stored> Stored for Result<T, E> {
    fn write(&self, w: &mut Writer) {
        w.out.push(u8::from(self.is_ok()));
        match self {
            Ok(value) => value.write(w),
            Err(error) => error.write(w),
        }
    }
    fn read(r: &mut Reader<'_>) -> Self {
        match r.byte() {
            0 => Err(E::read(r)),
            _ => Ok(T::read(r)),
        }
    }
}

impl<T: Stored> Stored for Vec<T> {
    fn write(&self, w: &mut Writer) {
        w.list(self);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        let len = r.len();
        let mut list = Vec::with_capacity(len);
        list.extend((0..len).map(|_| T::read(r)));
        list
    }
}

impl<T: Stored> Stored for ThinVec<T> {
    fn write(&self, w: &mut Writer) {
        w.list(self);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        Vec::read(r).into()
    }
}

impl<T: Stored> Stored for Rc<[T]> {
    fn write(&self, w: &mut Writer) {
        w.list(self);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        Vec::read(r).into()
    }
}

impl Stored for BTreeSet<String> {
    fn write(&self, w: &mut Writer) {
        w.number(self.len() as u64);
        self.iter().for_each(|x| x.write(w));
    }
    fn read(r: &mut Reader<'_>) -> Self {
        (0..r.len()).map(|_| String::read(r)).collect()
    }
}

macro_rules! pointer {
    ($($name:ident)*) => { $(
        impl<T: Stored> Stored for $name<T> {
            fn write(&self, w: &mut Writer) {
                T::write(self, w);
            }
            fn read(r: &mut Reader<'_>) -> Self {
                Self::new(T::read(r))
            }
        }
    )* };
}

pointer! { Box Rc }

impl<A: Stored, B: Stored> Stored for (A, B) {
    fn write(&self, w: &mut Writer) {
        self.0.write(w);
        self.1.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        (A::read(r), B::read(r))
    }
}

#[cfg(test)]
mod tests;
