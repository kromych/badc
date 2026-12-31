//! Records of crates in the cache.
//!
//! That of a crate of procedural macros lies beside the program for them. It names the macros, and
//! everything that the parse of the crate and of those that it is made of has read. If all of that
//! is the same, a compilation takes the macros from the record and parses none of these crates for
//! them.
//!
//! That of another crate has its parsed form (`KeptCrate`). It holds as long as the crate reads the
//! same, and as long as those that it uses have the same macros and names.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;

use badc::rust::span::{CrateText, Edition, SourceText};
use badc::rust::{CrateImage, MacroKind, ProcMacro};

use super::args::Cli;
use super::cache;

const MAGIC: [u8; 8] = *b"badcpm\x01\n";
const MAGIC_OF_CRATE: [u8; 8] = *b"badccr\x01\n";
const KINDS: [MacroKind; 3] = [MacroKind::Bang, MacroKind::Attr, MacroKind::Derive];

/// A sum over byte strings and their lengths.
#[derive(Clone, Copy)]
pub(super) struct Digest(u64);

impl Digest {
    pub(super) fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub(super) fn of(bytes: &[u8]) -> u64 {
        let mut digest = Self::new();
        digest.add(bytes);
        digest.0
    }

    pub(super) fn add(&mut self, bytes: &[u8]) {
        self.add_number(bytes.len() as u64);
        let (words, rest) = bytes.as_chunks();
        for word in words {
            self.add_number(u64::from_le_bytes(*word));
        }
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.add_number(u64::from_le_bytes(last));
    }

    pub(super) fn add_number(&mut self, number: u64) {
        self.0 = (self.0.rotate_left(5) ^ number).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    pub(super) fn number(self) -> u64 {
        self.0
    }
}

/// Something that the parse of a crate has read, or that was not there.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Input {
    /// A file, with the digest of its bytes if it is there.
    File(String, Option<u64>),
    /// An environment variable, with the digest of its value if it is set.
    Variable(String, Option<u64>),
}

impl Input {
    /// What a record has of it: a number for its kind and for whether it was there, its name, and
    /// the digest.
    fn parts(&self) -> (u64, &str, u64) {
        let (kind, name, digest) = match self {
            Input::File(path, digest) => (0, path, digest),
            Input::Variable(key, digest) => (1, key, digest),
        };
        let tag = kind + 2 * u64::from(digest.is_some());
        (tag, name, digest.unwrap_or_default())
    }

    fn from_parts(tag: u64, name: String, digest: u64) -> Option<Self> {
        let digest = (tag >= 2).then_some(digest);
        match tag {
            0 | 2 => Some(Input::File(name, digest)),
            1 | 3 => Some(Input::Variable(name, digest)),
            _ => None,
        }
    }
}

/// The name of the file with the program that has the `key`.
pub(super) fn program_name(key: u64) -> String {
    format!("pm_{key:016x}{}", std::env::consts::EXE_SUFFIX)
}

/// The bytes of the file `path`, `None` if there is no such file.
pub(super) fn read_file(path: &str) -> std::io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The variables that options give one crate.
#[derive(Clone)]
pub(super) struct Variables<'a>(pub(super) Vec<(&'a str, &'a str)>);

impl<'a> Variables<'a> {
    pub(super) fn of(cli: &'a Cli, krate: Option<&str>) -> Self {
        let given = cli.front.rust.extern_envs.iter();
        let given = given.filter(|(owner, ..)| Some(owner.as_str()) == krate);
        Self(given.map(|(_, k, v)| (k.as_str(), v.as_str())).collect())
    }

    /// The value for the crate. The last option counts.
    pub(super) fn get(&self, key: &str) -> Option<String> {
        let given = self.0.iter().rev().find(|(k, _)| *k == key);
        match given {
            Some((_, value)) => Some(String::from(*value)),
            None => std::env::var(key).ok(),
        }
    }
}

/// The files that records name, each of which is read once.
#[derive(Default)]
pub(super) struct Files(BTreeMap<String, Option<Option<u64>>>);

impl Files {
    /// Whether `path` is what an [`Input::File`] tells.
    fn is(&mut self, path: &str, digest: Option<u64>) -> bool {
        let now = match self.0.get(path) {
            Some(&now) => now,
            None => {
                let now = read_file(path).ok();
                let now = now.map(|bytes| bytes.map(|bytes| Digest::of(&bytes)));
                self.0.insert(path.into(), now);
                now
            }
        };
        now == Some(digest)
    }
}

/// What a parsed crate was made from.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Origins {
    pub(super) inputs: BTreeSet<Input>,
    /// The crates that it refers to.
    pub(super) uses: BTreeSet<String>,
}

impl Origins {
    pub(super) fn add_to(&self, key: &mut Digest) {
        for input in &self.inputs {
            let (tag, name, digest) = input.parts();
            key.add_number(tag);
            key.add(name.as_bytes());
            key.add_number(digest);
        }
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct Record {
    /// The key of the program.
    pub(super) program: u64,
    /// The macros by the names that invocations use.
    pub(super) macros: Vec<(String, ProcMacro)>,
    /// The crate itself and those that it is made of.
    pub(super) crates: BTreeMap<String, Origins>,
}

/// The place of the record for a crate. The key is a digest of the compiler and of the options
/// that concern the crate and those that it can use.
pub(super) struct Place {
    pub(super) path: PathBuf,
    pub(super) key: u64,
    /// The crate, and those that it can use.
    pub(super) crates: BTreeSet<String>,
}

impl Record {
    /// The record for the crate `krate` with the `edition` at `place`, if everything in it still
    /// holds. The program is beside it.
    pub(super) fn read(
        place: &Place,
        (krate, edition): (&str, Edition),
        cli: &Cli,
        files: &mut Files,
    ) -> Option<Self> {
        let bytes = std::fs::read(&place.path).ok()?;
        let record = Self::from_bytes(&bytes, place.key, (krate, edition))?;
        let holds = record.crates.iter().all(|(name, origins)| {
            let variables = Variables::of(cli, Some(name));
            origins.inputs.iter().all(|input| match input {
                Input::File(path, digest) => files.is(path, *digest),
                Input::Variable(key, digest) => {
                    let value = variables.get(key);
                    value.map(|value| Digest::of(value.as_bytes())) == *digest
                }
            })
        });
        (holds && record.program_path(place).is_file()).then_some(record)
    }

    /// The program, which is in the same directory as the record.
    pub(super) fn program_path(&self, place: &Place) -> PathBuf {
        place.path.with_file_name(program_name(self.program))
    }

    /// The file for the record at `place`.
    pub(super) fn draft(&self, place: &Place) -> Draft {
        Draft {
            path: place.path.clone(),
            bytes: self.to_bytes(place.key),
        }
    }

    fn to_bytes(&self, key: u64) -> Vec<u8> {
        let mut w = Writer(Vec::new());
        w.number(key);
        w.number(self.program);
        w.list(&self.macros, |w, (name, mac)| {
            w.text(name);
            w.text(&mac.function);
            let kind = KINDS.iter().position(|kind| *kind == mac.kind);
            w.number(kind.unwrap_or_default() as u64);
            w.list(&mac.helpers, |w, helper| w.text(helper));
            w.list(&mac.allowed, |w, feature| w.text(feature));
        });
        w.list(&self.crates, |w, (name, origins)| {
            w.text(name);
            w.list(&origins.uses, |w, used| w.text(used));
            w.list(&origins.inputs, Writer::input);
        });
        let sum = Digest::of(&w.0).to_le_bytes();
        [&MAGIC[..], &sum, &w.0].concat()
    }

    /// The record with these bytes, unless they are damaged or for something else than `key`.
    fn from_bytes(bytes: &[u8], key: u64, (krate, edition): (&str, Edition)) -> Option<Self> {
        let content = bytes.strip_prefix(&MAGIC)?;
        let (sum, content) = content.split_first_chunk()?;
        if u64::from_le_bytes(*sum) != Digest::of(content) {
            return None;
        }
        let mut r = Reader(content);
        if r.number()? != key {
            return None;
        }
        let record = Self {
            program: r.number()?,
            macros: r.list(|r| {
                let name = r.text()?;
                let mac = ProcMacro {
                    krate: krate.into(),
                    edition,
                    function: r.text()?,
                    kind: *KINDS.get(usize::try_from(r.number()?).ok()?)?,
                    helpers: r.list(Reader::text)?,
                    allowed: r.list(Reader::text)?,
                };
                Some((name, mac))
            })?,
            crates: r.list(|r| {
                let name = r.text()?;
                let uses = r.list(Reader::text)?;
                let inputs = r.list(Reader::input)?;
                Some((name, Origins { inputs, uses }))
            })?,
        };
        r.0.is_empty().then_some(record)
    }
}

/// A crate that is parsed, with what it was made from.
pub(super) struct KeptCrate {
    pub(super) image: CrateImage,
    pub(super) inputs: BTreeSet<Input>,
    /// The names with which paths in it begin.
    pub(super) roots: BTreeSet<String>,
}

/// The place of the record of a parsed crate, and what the crates that it can use have to look
/// like, by their names.
pub(super) struct PlaceOfCrate {
    pub(super) path: PathBuf,
    pub(super) key: u64,
    pub(super) uses: Vec<(String, u64)>,
}

impl KeptCrate {
    /// The fewest bytes of items that are worth a file.
    const MIN_SIZE: usize = 4096;

    /// The crate with the record at `place`, if everything in it still holds. `variables` are
    /// those of the crate.
    pub(super) fn read(
        place: &PlaceOfCrate,
        variables: &Variables<'_>,
        of: CrateText,
    ) -> Option<Self> {
        let bytes = std::fs::read(&place.path).ok()?;
        let mut r = Reader(bytes.strip_prefix(&MAGIC_OF_CRATE)?);
        let [sum, head, names] = [r.number()?, r.number()?, r.number()?];
        let (head, images) = r.0.split_at_checked(usize::try_from(head).ok()?)?;
        let (names, items) = images.split_at_checked(usize::try_from(names).ok()?)?;
        if sum != Digest::of(head) {
            return None;
        }
        let mut r = Reader(head);
        let uses = |r: &mut Reader<'_>| Some((r.text()?, r.number()?));
        if r.number()? != place.key || r.list::<_, Vec<_>>(uses)? != place.uses {
            return None;
        }
        let inputs: BTreeSet<Input> = r.list(Reader::input)?;
        let (roots, files) = (r.list(Reader::text)?, r.list::<_, Vec<_>>(Reader::text)?);
        let mut texts = BTreeMap::new();
        for input in &inputs {
            match input {
                Input::File(path, digest) => {
                    let bytes = read_file(path).ok()?;
                    if bytes.as_deref().map(Digest::of) != *digest {
                        return None;
                    }
                    if files.contains(path) {
                        let text = String::from_utf8(bytes?).ok()?;
                        texts.insert(path, SourceText::new(path.as_str(), text, of));
                    }
                }
                Input::Variable(key, digest) => {
                    let value = variables.get(key);
                    if value.map(|value| Digest::of(value.as_bytes())) != *digest {
                        return None;
                    }
                }
            }
        }
        let texts = files.iter().map(|file| texts.get(file).map(Arc::clone));
        let texts = texts.collect::<Option<Vec<_>>>()?;
        Some(Self {
            image: CrateImage::new(names.to_vec(), items.to_vec(), texts)?,
            inputs,
            roots,
        })
    }

    /// Writes the record. Without the file the next compilation parses the crate again.
    pub(super) fn write(&self, place: &PlaceOfCrate) {
        let [names, items] = self.image.bytes();
        if items.len() < Self::MIN_SIZE {
            return;
        }
        let mut w = Writer(Vec::new());
        w.number(place.key);
        w.list(&place.uses, |w, (name, sum)| {
            w.text(name);
            w.number(*sum);
        });
        w.list(&self.inputs, Writer::input);
        w.list(&self.roots, |w, root| w.text(root));
        w.list(self.image.texts(), |w, text| w.text(&text.name));
        let sizes = [Digest::of(&w.0), w.0.len() as u64, names.len() as u64];
        let sizes = sizes.map(u64::to_le_bytes).concat();
        let bytes = [&MAGIC_OF_CRATE, &*sizes, &w.0, names, items].concat();
        let _ = cache::write(&place.path, &bytes);
    }
}

/// A record that is written when its program is there.
pub(super) struct Draft {
    path: PathBuf,
    bytes: Vec<u8>,
}

impl Draft {
    /// Without the file the next compilation parses the crates again.
    pub(super) fn write(&self) {
        let _ = cache::write(&self.path, &self.bytes);
    }
}

struct Writer(Vec<u8>);

impl Writer {
    fn number(&mut self, n: u64) {
        self.0.extend(n.to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.number(text.len() as u64);
        self.0.extend(text.as_bytes());
    }

    fn input(&mut self, input: &Input) {
        let (tag, name, digest) = input.parts();
        self.number(tag);
        self.text(name);
        self.number(digest);
    }

    fn list<I: IntoIterator<IntoIter: ExactSizeIterator>>(
        &mut self,
        list: I,
        write: impl Fn(&mut Self, I::Item),
    ) {
        let list = list.into_iter();
        self.number(list.len() as u64);
        list.for_each(|x| write(self, x));
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn number(&mut self) -> Option<u64> {
        let (number, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u64::from_le_bytes(*number))
    }

    fn text(&mut self) -> Option<String> {
        let len = usize::try_from(self.number()?).ok()?;
        let (text, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        String::from_utf8(text.to_vec()).ok()
    }

    fn input(&mut self) -> Option<Input> {
        Input::from_parts(self.number()?, self.text()?, self.number()?)
    }

    fn list<T, L: FromIterator<T>>(&mut self, read: impl Fn(&mut Self) -> Option<T>) -> Option<L> {
        (0..self.number()?).map(|_| read(self)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        let mac = |function: &str, kind, helpers: &[&str]| ProcMacro {
            krate: "mac".into(),
            edition: Edition::E2021,
            function: function.into(),
            kind,
            helpers: helpers.iter().map(|&h| h.into()).collect(),
            allowed: vec!["core_intrinsics".into()],
        };
        let origins = |inputs: Vec<Input>, uses: &[&str]| Origins {
            inputs: inputs.into_iter().collect(),
            uses: uses.iter().map(|&used| used.into()).collect(),
        };
        let file = |name: &str, digest| Input::File(name.into(), digest);
        let variable = |name: &str, digest| Input::Variable(name.into(), digest);
        let own = vec![file("mac.rs", Some(1)), file("a/mod.rs", None)];
        let used = vec![variable("SET", Some(0)), variable("UNSET", None)];
        Record {
            program: 1,
            macros: vec![
                ("Made".into(), mac("make", MacroKind::Derive, &["with"])),
                ("call".into(), mac("call", MacroKind::Bang, &[])),
            ],
            crates: BTreeMap::from([
                ("mac".into(), origins(own, &["used"])),
                ("used".into(), origins(used, &[])),
            ]),
        }
    }

    #[test]
    fn a_record_has_what_was_written() {
        let of = ("mac", Edition::E2021);
        let bytes = record().to_bytes(7);
        assert!(Record::from_bytes(&bytes, 7, of) == Some(record()));
        assert!(Record::from_bytes(&bytes, 8, of).is_none());
    }

    #[test]
    fn damaged_records_are_refused() {
        let of = ("mac", Edition::E2021);
        let bytes = record().to_bytes(7);
        for at in 0..bytes.len() {
            assert!(Record::from_bytes(&bytes[..at], 7, of).is_none(), "{at}");
            for bit in 0..8 {
                let mut damaged = bytes.clone();
                damaged[at] ^= 1 << bit;
                assert!(Record::from_bytes(&damaged, 7, of).is_none(), "{at} {bit}");
            }
        }
        // Without its sum nothing of it is out of bounds either.
        for at in 16..bytes.len() {
            let mut damaged = bytes.clone();
            damaged[at] = 0xff;
            let sum = Digest::of(&damaged[16..]).to_le_bytes();
            damaged[8..16].copy_from_slice(&sum);
            let _ = Record::from_bytes(&damaged, 7, of);
        }
    }
}
