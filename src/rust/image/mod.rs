//! The parsed form of the bundled library, as bytes that a release has in its binary or that lie
//! in a cache. Reading them takes the place of lexing and parsing the texts of the library and of
//! expanding its macros. The body of a function is read only when something asks for it.
//!
//! The bytes are those of one compiler for one configuration, see [`Key`]. They hold the items in
//! the order of the texts, each type of the syntax tree by its fields (`tree`), and numbers in
//! the LEB128 format. Positions are those in the texts of the library, one behind the other.

mod tree;

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::OnceCell;

use super::ast::{BlockId, Item, Part, ThinVec};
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

const MAGIC: [u8; 8] = *b"badcrs\x01\n";
/// The parts of an image, whose lengths are at its start behind `MAGIC` and the check sum.
const PARTS: usize = 6;
const HEADER: usize = MAGIC.len() + 8 + 4 * PARTS;
/// The numbers before those of the expansions.
const HEAD: usize = 3;

/// The bytes of an image, whose check sum is right.
pub struct Image {
    bytes: Vec<u8>,
    /// Where each part ends. They are the ends of the strings, the strings, the expansions, the
    /// bodies, the items, and the items of `core::arch`.
    ends: [usize; PARTS],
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
    pub fn new(bytes: Vec<u8>, key: Key) -> Option<Rc<Self>> {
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
        let image = (end == bytes.len()).then_some(Self { bytes, ends })?;
        (image.head()[0] == key.number()).then(|| Rc::new(image))
    }

    /// The first numbers in the part of the expansions, see [`Library::write`].
    fn head(&self) -> [u32; HEAD] {
        let start = self.part(2).start;
        core::array::from_fn(|i| u32_at(&self.bytes, start + 4 * i) as u32)
    }

    fn part(&self, i: usize) -> core::ops::Range<usize> {
        let start = i.checked_sub(1).map_or(HEADER, |i| self.ends[i]);
        start..self.ends[i]
    }

    fn string(&self, i: usize) -> &str {
        let (ends, strings) = (self.part(0), self.part(1));
        let end = |i: usize| strings.start + u32_at(&self.bytes, ends.start + 4 * i);
        let start = i.checked_sub(1).map_or(strings.start, end);
        // Written from strings, and the check sum is right.
        core::str::from_utf8(&self.bytes[start..end(i)]).unwrap_or_default()
    }
}

/// An image in a compilation, whose numbers for expansions and blocks follow those that the
/// compilation has given before.
#[derive(Debug)]
struct Loaded {
    image: Rc<Image>,
    /// The number before that of the first expansion.
    expansions: ExpansionId,
    blocks: BlockId,
    /// Where the text of `core::arch` begins in the image, and in the compilation.
    arch: (u32, u32),
}

/// The body of a function or the value of a constant in an image.
#[derive(Debug)]
pub struct StoredPart<T> {
    of: Rc<Loaded>,
    at: u32,
    part: OnceCell<Rc<T>>,
}

impl<T: Stored> StoredPart<T> {
    pub(super) fn get(&self) -> &Rc<T> {
        self.part.get_or_init(|| {
            let start = self.of.image.part(3).start;
            let mut r = Reader::new(&self.of, start + self.at as usize);
            Rc::new(T::read(&mut r))
        })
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
    last: u32,
}

impl<'a> Reader<'a> {
    fn new(of: &'a Rc<Loaded>, at: usize) -> Self {
        let bytes = &of.image.bytes;
        let last = 0;
        Self {
            of,
            bytes,
            at,
            last,
        }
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

#[derive(Default)]
pub struct Writer {
    out: Vec<u8>,
    bodies: Vec<u8>,
    strings: HashMap<String, u32>,
    last: u32,
    blocks: HashMap<BlockId, u32>,
}

impl Writer {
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

    /// Writes `part` where nothing reads it by itself, and here the place of it.
    fn apart<T: Stored>(&mut self, part: &T) {
        let (last, out) = (
            core::mem::take(&mut self.last),
            core::mem::take(&mut self.out),
        );
        part.write(self);
        self.last = last;
        let bytes = core::mem::replace(&mut self.out, out);
        self.number(self.bodies.len() as u64);
        self.bodies.extend(bytes);
    }

    /// The image with the parts `rest` behind the strings and the expansions.
    fn finish(self, expansions: &[u32], rest: [&[u8]; 2]) -> Vec<u8> {
        let mut strings: Vec<(String, u32)> = self.strings.into_iter().collect();
        strings.sort_unstable_by_key(|&(_, i)| i);
        let (mut ends, mut all) = (Vec::new(), Vec::new());
        for (text, _) in &strings {
            all.extend(text.as_bytes());
            ends.extend((all.len() as u32).to_le_bytes());
        }
        let expansions: Vec<u8> = expansions.iter().flat_map(|n| n.to_le_bytes()).collect();
        let parts: [&[u8]; PARTS] = [&ends, &all, &expansions, &self.bodies, rest[0], rest[1]];
        let mut content: Vec<u8> = Vec::new();
        for part in parts {
            content.extend((part.len() as u32).to_le_bytes());
        }
        parts.iter().for_each(|part| content.extend(*part));
        let sum = check_sum(&content).to_le_bytes();
        [&MAGIC[..], &sum, &content].concat()
    }
}

impl Library {
    /// The image of a library whose texts are all that is in `sources`.
    pub fn write(&self, sources: &SourceMap, key: Key) -> Vec<u8> {
        let mut w = Writer::default();
        self.core.write(&mut w);
        self.std.write(&mut w);
        self.imports.write(&mut w);
        let items = core::mem::take(&mut w.out);
        w.last = 0;
        self.arch.write(&mut w);
        let arch = core::mem::take(&mut w.out);
        let start = sources.arch_start().unwrap_or(u32::MAX);
        let head: [u32; HEAD] = [key.number(), start, w.blocks.len() as u32];
        let expansions = [&head[..], &sources.expansions.after(0)].concat();
        w.finish(&expansions, [&items, &arch])
    }

    /// Reads the image into a compilation. Its texts `sources` begin with those of the library
    /// and have the whole one of `core::arch`, if the program names it.
    pub fn read(image: Rc<Image>, sources: &SourceMap) -> Self {
        let [_, start, blocks] = image.head();
        let words = image.bytes[image.part(2)].as_chunks().0.iter().skip(HEAD);
        let words = words.map(|&word| u32::from_le_bytes(word));
        let loaded = Rc::new(Loaded {
            expansions: sources.expansions.append(words),
            blocks: BlockId::fresh_ones(blocks),
            arch: (start, sources.arch_start().unwrap_or(start)),
            image: Rc::clone(&image),
        });
        let mut r = Reader::new(&loaded, image.part(4).start);
        let (core, std) = (Vec::read(&mut r), Vec::read(&mut r));
        let imports = MacroImports::read(&mut r);
        let arch = match sources.arch_start() {
            Some(_) => Vec::read(&mut Reader::new(&loaded, image.part(5).start)),
            None => Vec::new(),
        };
        Self {
            core,
            std,
            arch,
            imports,
        }
    }
}

impl Stored for Span {
    fn write(&self, w: &mut Writer) {
        assert!(
            self.edition() == Edition::E2024,
            "a position of the library"
        );
        // A position that none is, for tokens without a place, has the distance 0 and no length.
        let distance = i64::from(self.start()) - i64::from(w.last);
        w.number((distance << 1 ^ distance >> 63) as u64);
        w.number(self.size() as u64);
        w.last = self.start();
    }

    fn read(r: &mut Reader<'_>) -> Self {
        let n = r.number();
        let distance = (n >> 1) as i64 ^ -((n & 1) as i64);
        r.last = (i64::from(r.last) + distance) as u32;
        let (from, to) = r.of.arch;
        let start = match r.last >= from {
            true => r.last - from + to,
            false => r.last,
        };
        let len = r.number() as u32;
        Self::DUMMY.with(start, start + len)
    }
}

impl Stored for ExpansionId {
    fn write(&self, w: &mut Writer) {
        w.number(u64::from(self.after(0)));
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
        let part = self.get().expect("the library is parsed at once");
        w.apart(&**part);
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
