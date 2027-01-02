//! The parsed form of a crate that a program uses. A thread can make it while others parse other
//! crates: it needs only what [`Crates`] know of those before it. The numbers in the bytes do not
//! depend on what else the thread has parsed.

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::ops::Range;

use super::names::{KnownMacros, Marks, Numbers};
use super::{BlockId, Image, Loaded, Places, Reader, Section, Stored, TextPlace, Writer};
use crate::badc_codegen::target::Target;
use crate::rust::ast::Crate;
use crate::rust::diag::{Errors, Note, Phase, RustError};
use crate::rust::expansions::ExpansionId;
use crate::rust::hygiene::{Context, CrateId, MacroId};
use crate::rust::limit::RecursionLimit;
use crate::rust::links::GivenLink;
use crate::rust::lints::AllowedLints;
use crate::rust::macro_names::{MacroImports, MacroNames, ModId, Module, ProcMacro};
use crate::rust::span::{SourceMap, SourceText};
use crate::rust::{LibrarySources, Source};

structs! {
    Crate { name, edition, limit, allowed_lints, attrs, items, path_roots, is_for_host, links, link_folders }
    GivenLink { name, library, has_kind }
    RustError { phase, span, message, notes, is_consequence, may_follow }
    Note { span, message }
    MacroTables { own_macros, other_macros, expansions, sites }
}

enums! {
    Phase { Lex, Macro, Parse, Sema, Lower }
}

/// What the names of a crate refer to by numbers.
struct MacroTables {
    own_macros: u32,
    /// Those of other crates, by the crates and their numbers there.
    other_macros: Vec<(String, u32)>,
    /// See [`Marks::expansions`].
    expansions: Vec<(u64, u32)>,
    /// The macros whose names are looked up at their definition, with their modules.
    sites: Vec<(u32, u32)>,
}

/// A parsed crate, or the errors in it.
#[derive(Debug, Clone)]
pub struct CrateImage {
    /// What other crates can know of its macros. That does not depend on the bodies of functions.
    names: Arc<Image>,
    items: Arc<Image>,
    texts: Vec<Arc<SourceText>>,
}

impl CrateImage {
    /// The crate with these names and items, unless some bytes are damaged. `texts` are those that
    /// it was made of.
    pub fn new(names: Vec<u8>, items: Vec<u8>, texts: Vec<Arc<SourceText>>) -> Option<Self> {
        let names = Arc::new(Image::open(names)?);
        let items = Arc::new(Image::open(items)?);
        Some(Self {
            names,
            items,
            texts,
        })
    }

    /// The bytes of the names, and those of the items.
    pub fn bytes(&self) -> [&[u8]; 2] {
        [&self.names.bytes, &self.items.bytes]
    }

    pub fn texts(&self) -> &[Arc<SourceText>] {
        &self.texts
    }

    /// A number that is another one if other crates can know something else of this one.
    pub fn sum_of_names(&self) -> u64 {
        self.names.sum()
    }
}

/// What is known of a crate.
#[derive(Debug, Clone)]
struct Known {
    items: Arc<Image>,
    expansions: ExpansionId,
    /// The numbers of its texts among all.
    texts: Range<usize>,
    macros: KnownMacros,
}

/// How much there was before the parse of a crate.
#[derive(Debug, Clone, Copy)]
pub struct Mark {
    texts: usize,
    expansions: u32,
    modules: ModId,
    contexts: usize,
}

/// The crates that a thread knows. A parse of the next one goes on with `sources` and `names`.
#[derive(Debug)]
pub struct Crates {
    pub sources: Rc<SourceMap>,
    pub names: Rc<RefCell<MacroNames>>,
    /// The number of the texts of the library.
    library: usize,
    known: BTreeMap<String, Known>,
    /// Whether the items of the crates are read, too.
    has_items: bool,
}

impl Crates {
    pub fn new(library: &LibrarySources, target: Target, has_items: bool) -> Result<Self, Errors> {
        let sources = Rc::new(SourceMap::default());
        let names = sources.add_library(library, target);
        let names = names.and_then(|()| MacroNames::new(&sources));
        let names = names.map_err(|e| Errors {
            list: Vec::from([e]),
            sources: Rc::clone(&sources),
        })?;
        Ok(Self {
            library: sources.count(),
            names: Rc::new(RefCell::new(names)),
            sources,
            known: BTreeMap::new(),
            has_items,
        })
    }

    /// Whether a crate is known by the name `key`.
    pub fn has(&self, key: &str) -> bool {
        self.known.contains_key(key)
    }

    pub fn mark(&self) -> Mark {
        let names = self.names.borrow();
        Mark {
            texts: self.sources.count(),
            expansions: self.sources.expansions.count(),
            modules: names.next_module(),
            contexts: names.contexts.borrow().count(),
        }
    }

    /// Makes the crate known by the name `key`. Those that it uses are known already.
    pub fn add(&mut self, key: &str, krate: &CrateImage) -> Result<(), RustError> {
        let (image, first) = (&krate.names, self.sources.count());
        for text in &krate.texts {
            self.sources.add_text(Arc::clone(text))?;
        }
        let texts = first..first + krate.texts.len();
        // The expansions in bodies come after those that the names refer to.
        let expansions = &self.sources.expansions;
        let expansions = match self.has_items {
            true => expansions.append(krate.items.expansions()),
            false => expansions.append(image.expansions()),
        };
        let of = Rc::new(self.loaded(image, expansions, texts.clone()));
        let mut r = Reader::new(&of, Section::Tables);
        let others = Vec::read(&mut r);
        let MacroTables {
            own_macros,
            other_macros,
            expansions: marks,
            sites,
        } = MacroTables::read(&mut r);
        let mut of = Rc::into_inner(of).expect("tables have no bodies");
        of.others = self.starts_of(others);

        let mut names = self.names.borrow_mut();
        let macros = KnownMacros {
            first: MacroId::fresh_ones(own_macros),
            count: own_macros,
            krate: key.into(),
        };
        let others = other_macros.iter();
        let others = others.map(|(of, n)| self.known[of].macros.first.nth_after(*n));
        let mut numbers = Numbers {
            modules: names.next_module(),
            macros: macros.first,
            others: others.collect(),
            contexts: Vec::from([Context::default()]),
            defs: Vec::new(),
        };
        {
            let mut contexts = names.contexts.borrow_mut();
            for (mac, inner) in marks {
                let inner = numbers.contexts[inner as usize];
                let context = contexts.mark(inner, numbers.mac(mac));
                numbers.contexts.push(context);
            }
            let own = (0..own_macros).map(|n| macros.first.nth_after(n));
            own.for_each(|mac| contexts.set_crate(mac, CrateId::Other(key.into())));
            for (mac, module) in sites {
                let module = numbers.modules.nth_after(module);
                contexts.set_site(macros.first.nth_after(mac), module);
            }
        }
        of.numbers = Some(numbers);
        // The modules refer to the macros that they declare, which come first.
        let of = Rc::new(of);
        let mut r = Reader::new(&of, Section::Items);
        let (defs, at) = (Vec::read(&mut r), r.at);
        let mut of = Rc::into_inner(of).expect("macros have no bodies");
        of.numbers.as_mut().expect("they are there").defs = defs;
        let of = Rc::new(of);
        let mut r = Reader::new(&of, Section::Items);
        r.at = at;
        names.add_crate(key, Vec::<Module>::read(&mut r));
        let known = Known {
            items: Arc::clone(&krate.items),
            expansions,
            texts,
            macros,
        };
        self.known.insert(key.into(), known);
        Ok(())
    }

    /// An image of a crate with these texts, whose tables are not read yet.
    fn loaded(&self, image: &Arc<Image>, expansions: ExpansionId, texts: Range<usize>) -> Loaded {
        let [_, blocks] = image.head();
        let own = texts.clone().map(|i| self.sources.nth(i).start);
        Loaded {
            image: Arc::clone(image),
            expansions,
            blocks: BlockId::fresh_ones(blocks),
            texts: core::iter::once(0).chain(own).collect(),
            others: Vec::new(),
            edition: self.sources.nth(texts.start).edition,
            numbers: None,
        }
    }

    /// Where these texts start, each of which has its crate and its number there.
    fn starts_of(&self, texts: Vec<(String, usize)>) -> Vec<u32> {
        let start = |(key, i): (String, usize)| {
            let first = match &*key {
                "" => 0,
                _ => self.known[&key].texts.start,
            };
            self.sources.nth(first + i).start
        };
        texts.into_iter().map(start).collect()
    }

    /// Makes the procedural macros of the crate `key` known. Nothing else is needed of it.
    pub fn add_macros(&mut self, key: &str, macros: &[(String, ProcMacro)]) {
        self.names.borrow_mut().add_proc_macros(key, macros);
    }

    /// The imports of macros in the crate to compile, which was parsed since `mark`.
    pub fn imports_since(&self, mark: Mark) -> MacroImports {
        let names = self.names.borrow();
        names.macro_imports_since(mark.modules, &self.sources.expansions)
    }

    /// Makes the crate `key` known by the name `name`, too.
    pub fn name_crate(&mut self, name: &str, key: &str) {
        self.names.borrow_mut().name_crate(name, key);
        if let Some(known) = self.known.get(key).cloned() {
            self.known.insert(name.into(), known);
        }
    }

    /// The crate that is known by the name `key`, with the imports of macros in it.
    pub fn read(&self, key: &str) -> Result<(Crate, MacroImports), Vec<RustError>> {
        let known = &self.known[key];
        let of = self.loaded(&known.items, known.expansions, known.texts.clone());
        let of = Rc::new(of);
        let others = Vec::read(&mut Reader::new(&of, Section::Tables));
        let mut of = Rc::into_inner(of).expect("tables have no bodies");
        of.others = self.starts_of(others);
        let of = Rc::new(of);
        let mut r = Reader::new(&of, Section::Items);
        self.sources
            .want_arch(bool::read(&mut r), Vec::read(&mut r));
        Result::read(&mut r)
    }

    /// The crate with the text and the number there of the text with the number `i`.
    fn crate_of_text(&self, i: usize) -> (String, usize) {
        if i < self.library {
            return (String::new(), i);
        }
        let mut known = self
            .known
            .iter()
            .filter(|(_, known)| known.texts.contains(&i));
        let (_, known) = known.next().expect("each text belongs to a crate");
        let key = String::from(&*known.macros.krate);
        (key, i - known.texts.start)
    }

    /// The image of the crate that was parsed since `mark`. Nothing else is left of it here.
    pub fn take(&mut self, mark: Mark, parsed: Result<Crate, Vec<RustError>>) -> CrateImage {
        // The bodies that were left out are parsed with the items. What they add to the names has
        // no meaning outside.
        let names = Arc::new(self.names_since(mark));
        let imports = self.imports_since(mark);
        let texts = self.sources.texts();
        let texts = texts.all();
        let own: Vec<_> = texts[mark.texts..]
            .iter()
            .map(|text| text.shared())
            .collect();
        let mut w = Writer::new(places(texts, mark.texts), own[0].edition);
        w.expansions = mark.expansions;
        let items = parsed.map(|krate| (krate, imports));
        let items = w.section(|w| items.write(w));
        let arch = self.sources.take_arch();
        let head = w.section(|w| arch.write(w));
        let others: Vec<_> = w.others().map(|i| self.crate_of_text(i)).collect();
        let tables = w.section(|w| others.write(w));
        let numbers = self.sources.expansions.after(mark.expansions);
        let expansions = [&[0, w.blocks.len() as u32], &numbers[..]].concat();
        let bytes = w.finish(&expansions, [&[head, items].concat(), &[], &tables]);
        self.forget(mark);
        CrateImage {
            names,
            items: Arc::new(Image::of(bytes)),
            texts: own,
        }
    }

    fn names_since(&self, mark: Mark) -> Image {
        let (texts, names) = (self.sources.texts(), self.names.borrow());
        let texts = texts.all();
        let known = self
            .known
            .iter()
            .filter(|(key, known)| *known.macros.krate == ***key);
        let mut known: Vec<_> = known.map(|(_, known)| known.macros.clone()).collect();
        known.sort_unstable_by_key(|macros| macros.first);
        let mut w = Writer::new(places(texts, mark.texts), texts[mark.texts].edition);
        w.expansions = mark.expansions;
        w.marks = Some(Marks::new(Rc::clone(&names.contexts), known, mark.modules));
        let modules = w.section(|w| w.list(names.modules_since(mark.modules)));
        // A macro refers to no other one with a definition.
        let defs = w.marks.as_mut().map(Marks::take_defs).unwrap_or_default();
        let defs = w.section(|w| defs.write(w));
        let marks = w.marks.take().expect("they are there");
        let tables = MacroTables {
            own_macros: marks.own_macros.len() as u32,
            sites: marks.sites(),
            other_macros: marks.other_macros,
            expansions: marks.expansions,
        };
        let others: Vec<_> = w.others().map(|i| self.crate_of_text(i)).collect();
        let tables = w.section(|w| {
            others.write(w);
            tables.write(w);
        });
        let numbers = self.sources.expansions.after(mark.expansions);
        let expansions = [&[0, w.blocks.len() as u32], &numbers[..]].concat();
        Image::of(w.finish(&expansions, [&[defs, modules].concat(), &[], &tables]))
    }

    fn forget(&mut self, mark: Mark) {
        let mut names = self.names.borrow_mut();
        names.forget_since(mark.modules);
        names.contexts.borrow_mut().truncate(mark.contexts);
        self.sources.truncate(mark.texts);
        self.sources.expansions.truncate(mark.expansions);
    }
}

/// The places in an image of a crate with the texts from the number `own` on.
fn places(texts: &[Arc<Source>], own: usize) -> Places {
    let none = TextPlace {
        start: 0,
        end: 0,
        number: Some(0),
    };
    let texts = texts.iter().enumerate().map(|(i, source)| TextPlace {
        start: source.start,
        end: source.start + source.text.len() as u32,
        number: (i >= own).then(|| (i - own) as u32 + 1),
    });
    Places::new(core::iter::once(none).chain(texts).collect())
}

impl Stored for RecursionLimit {
    fn write(&self, w: &mut Writer) {
        self.number().write(w);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        Self::of_number(u32::read(r))
    }
}

impl Stored for AllowedLints {
    fn write(&self, w: &mut Writer) {
        self.bits().write(w);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        Self::of_bits(u8::read(r))
    }
}
