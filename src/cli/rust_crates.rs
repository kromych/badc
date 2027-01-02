//! The crates of a Rust compilation: where their files, their environment, and the expansions
//! of procedural macros come from.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};

use badc::rust::ast::Crate;
use badc::rust::diag::Phase;
use badc::rust::links::GivenLink;
use badc::rust::span::{CrateText, Edition, SourceText, Span};
use badc::rust::{
    CfgContext, CompileOptions, CrateEnv, CrateGraph, CrateImage, CrateNames, Crates, Errors,
    MacroImports, Next, Origin, ParseEnv, ParseHost, ProcMacro, RustError, Source,
};

use super::STACK_GRANTED;
use super::args::Cli;
use super::cache;
use super::diag::eprint_diagnostic;
use super::inputs::StdinSource;
use super::rust_externs::{Externs, Queue, edition_of, macro_crates};
use super::rust_macros::{Counts, PipeErrors, ProcMacros, Runners, lock};
use super::rust_records::{
    Digest, Files, Input, KeptCrate, Place, PlaceOfCrate, Record, Variables, read_file,
};

/// What one crate asks for.
struct Host<'a> {
    variables: Variables<'a>,
    runners: Runners<'a>,
    /// Everything that the crate was made from so far.
    inputs: RefCell<BTreeSet<Input>>,
}

impl Host<'_> {
    fn note(&self, input: Input) {
        self.inputs.borrow_mut().insert(input);
    }
}

impl ParseHost for Host<'_> {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let bytes = read_file(path).map_err(|e| e.to_string())?;
        self.note(Input::File(path.into(), bytes.as_deref().map(Digest::of)));
        Ok(bytes)
    }

    fn env(&self, key: &str) -> Option<String> {
        let value = self.variables.get(key);
        let digest = value.as_ref().map(|value| Digest::of(value.as_bytes()));
        self.note(Input::Variable(key.into(), digest));
        value
    }

    fn expand(
        &self,
        mac: &ProcMacro,
        request: &[u8],
        reply: &mut dyn FnMut(&[u8]) -> Next,
    ) -> Result<(), String> {
        self.runners.expand(mac, request, reply)
    }
}

/// Counts for `BADC_RUST_STATS`.
#[derive(Default)]
pub(super) struct LoadStats {
    pub(super) files: usize,
    /// The crates that no record has.
    pub(super) parsed: usize,
    pub(super) macros: Counts,
}

pub(super) struct Loader<'a> {
    cli: &'a Cli,
    opts: &'a CompileOptions,
    cfg: CfgContext,
    /// For the crates of `--extern` options in the program.
    program_cfg: CfgContext,
    /// For those that run in the compiler, by name.
    compiler_cfg: (CfgContext, BTreeSet<&'a str>),
    macros: ProcMacros<'a>,
    externs: Externs,
    parsed: AtomicUsize,
    expanded: Mutex<Counts>,
    /// Whoever writes a record first removes those that nothing has used for long.
    old_files: Once,
}

/// A crate of an `--extern` option before the crate to compile is parsed.
enum Extern<'a> {
    /// The compilation needs nothing of it.
    Unneeded,
    /// Its macros are in a record.
    Macros(Vec<(String, ProcMacro)>),
    /// It has the same ingredients as the crate with this number.
    Same(usize),
    Text(Text<'a>),
}

/// A crate that is parsed.
struct Text<'a> {
    path: &'a str,
    edition: Edition,
    cfg: CfgContext,
    /// Where its record goes if it has macros.
    place: Option<Place>,
    parsed: OnceLock<CrateImage>,
}

/// What the parse of a crate gives.
struct Parsed {
    krate: Result<Crate, Vec<RustError>>,
    inputs: BTreeSet<Input>,
    roots: BTreeSet<String>,
    macros: Vec<(String, ProcMacro)>,
}

impl<'a> Loader<'a> {
    pub(super) fn new(cli: &'a Cli, opts: &'a CompileOptions) -> Self {
        let mut library = Digest::new();
        for text in opts.library.texts() {
            library.add(text.as_bytes());
        }
        let cfg = opts.cfg_context();
        // All code of the program is for the same processor and treats a panic in the same way.
        let program_cfg = CfgContext {
            test_mode: false,
            flags: BTreeSet::new(),
            key_values: BTreeMap::new(),
            ..cfg.clone()
        };
        // The command that compiles procedural macros has no options for either.
        let compiler_cfg = CfgContext {
            debug_assertions: cfg.debug_assertions,
            ..CfgContext::for_target(badc::Target::host())
        };
        let macros = macro_crates(cli);
        let externs = Externs::new(cli, &macros);
        let in_compiler = match program_cfg == compiler_cfg {
            true => BTreeSet::new(),
            false => crates_in_compiler(cli, macros),
        };
        Self {
            cli,
            opts,
            cfg,
            program_cfg,
            compiler_cfg: (compiler_cfg, in_compiler),
            macros: ProcMacros::new(cli, library),
            externs,
            parsed: AtomicUsize::default(),
            expanded: Mutex::default(),
            old_files: Once::new(),
        }
    }

    /// Reads and parses the crate with the root file `root` and those of the `--extern` options.
    pub(super) fn load(
        &self,
        root: &str,
        stdin: &StdinSource,
    ) -> Result<(CrateGraph, LoadStats), Errors> {
        let _pipes = PipeErrors::new();
        let externs = self.externs();
        self.parse_externs(&externs, stdin);
        let mut crates = self.crates(true)?;
        let fail = |crates: &Crates, list: Vec<RustError>| Errors {
            list,
            sources: Rc::clone(&crates.sources),
        };
        let front = &self.cli.front;
        let (mut numbers, mut found) = (BTreeMap::new(), Vec::new());
        let mut imports = MacroImports::default();
        for number in self.externs.order() {
            let name = &front.rust.externs[number].0;
            let index = match &externs[number] {
                Extern::Unneeded => continue,
                Extern::Same(other) => numbers[&front.rust.externs[*other].0],
                Extern::Macros(_) | Extern::Text(_) => found.len() + 1,
            };
            numbers.insert(name.clone(), index);
            let added = self.add(&mut crates, &externs, number);
            added.map_err(|e| fail(&crates, vec![e]))?;
            match &externs[number] {
                Extern::Text(_) => {
                    let read = crates.read(name).map_err(|list| fail(&crates, list));
                    let (mut krate, own) = read?;
                    let links = self.links_of(Some(name));
                    krate.links = links.map_err(|list| fail(&crates, list))?;
                    krate.link_folders = link_folders(self.cli, name);
                    imports.extend(own);
                    found.push(krate);
                }
                Extern::Macros(_) => {
                    let edition = edition_of(self.cli, name);
                    found.push(Crate::of_macros(name.clone(), edition));
                }
                Extern::Same(_) | Extern::Unneeded => {}
            }
        }

        let text = CrateText {
            origin: Origin::Own,
            edition: front.rust.edition,
        };
        let (text, input) = self.root_text(root, text, stdin);
        let mark = crates.mark();
        let source = crates.sources.add_text(text);
        let own = source.map_err(Vec::from).and_then(|source| {
            let mut krate = self
                .parse(&crates, &source, input, None, (&self.cfg, false))
                .krate?;
            krate.links = self.links_of(None)?;
            krate.link_folders = link_folders(self.cli, "");
            Ok(krate)
        });
        let own = own.map_err(|list| fail(&crates, list))?;
        imports.extend(crates.imports_since(mark));
        found.insert(0, own);
        if let Some(name) = &front.rust.crate_name {
            numbers.entry(name.clone()).or_insert(0);
        }
        let owners = front.rust.extern_deps.iter().map(|(owner, ..)| owner);
        let owners = owners.chain(front.rust.extern_lists.iter().map(|(owner, _)| owner));
        let crate_names = owners.map(|owner| {
            let key = (!owner.is_empty()).then(|| owner.clone());
            (key, crate_names(self.cli, owner))
        });
        let stats = LoadStats {
            files: crates.sources.count(),
            parsed: self.parsed.load(Ordering::Relaxed),
            macros: *lock(&self.expanded),
        };
        let graph = CrateGraph {
            sources: crates.sources,
            crates: found,
            extern_crates: numbers,
            crate_names: crate_names.collect(),
            macro_imports: imports,
        };
        Ok((graph, stats))
    }

    fn crates(&self, has_items: bool) -> Result<Crates, Errors> {
        Crates::new(&self.opts.library, self.opts.target, has_items)
    }

    /// Makes the crate with this number known to `crates`, which know those that it uses.
    fn add(
        &self,
        crates: &mut Crates,
        externs: &[Extern<'_>],
        number: usize,
    ) -> Result<(), RustError> {
        let names = &self.cli.front.rust.externs;
        let name = &names[number].0;
        if crates.has(name) {
            return Ok(());
        }
        match &externs[number] {
            Extern::Unneeded => {}
            Extern::Macros(macros) => crates.add_macros(name, macros),
            Extern::Same(other) => {
                self.add(crates, externs, *other)?;
                crates.name_crate(name, &names[*other].0);
            }
            Extern::Text(text) => {
                let image = text.parsed.get().expect("a crate comes after what it uses");
                crates.add(name, image)?;
            }
        }
        Ok(())
    }

    /// Parses the crates of `--extern` options on several threads. After an error, only what
    /// comes before it in the order is of use.
    fn parse_externs(&self, externs: &[Extern<'_>], stdin: &StdinSource) {
        let order = self.externs.order();
        let is_parsed = |&&number: &&usize| matches!(externs[number], Extern::Text(_));
        let count = order.iter().filter(is_parsed).count();
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let threads = self.cli.backend_threads.unwrap_or(threads).min(count);
        let is_ahead = |number: usize| matches!(externs[number], Extern::Text(_) | Extern::Same(_));
        let same_as = |number: usize| match externs[number] {
            Extern::Same(other) => Some(other),
            _ => None,
        };
        let queue = Queue::new(&self.externs, &order, is_ahead, same_as);
        let work = || {
            if count == 0 {
                return;
            }
            // The errors of the library are those of the main thread.
            let Ok(mut crates) = self.crates(false) else {
                return queue.stop();
            };
            while let Some(turn) = queue.next() {
                let is_right = self.parse_extern(&mut crates, externs, turn.number, stdin);
                turn.end(is_right);
            }
        };
        if threads < 2 {
            return work();
        }
        std::thread::scope(|scope| {
            for _ in 0..threads {
                let stack = STACK_GRANTED.load(Ordering::Relaxed);
                let thread = std::thread::Builder::new().stack_size(stack);
                if thread.spawn_scoped(scope, work).is_err() {
                    break;
                }
            }
            // If the system gives no thread, this one does all, and otherwise it helps.
            work();
        });
    }

    /// Parses the crate with this number, unless it is the same as another one. Returns whether it
    /// has no errors.
    fn parse_extern(
        &self,
        crates: &mut Crates,
        externs: &[Extern<'_>],
        number: usize,
        stdin: &StdinSource,
    ) -> bool {
        let names = &self.cli.front.rust.externs;
        let name = &names[number].0;
        let used = self.externs.seen_by(number);
        let usable: BTreeSet<&str> = used.iter().map(|&used| names[used].0.as_str()).collect();
        let text = match &externs[number] {
            Extern::Text(text) => text,
            Extern::Same(other) => {
                self.macros.name_crate(name, &names[*other].0, &usable);
                return true;
            }
            Extern::Unneeded | Extern::Macros(_) => return true,
        };
        let of = CrateText {
            origin: Origin::Extern,
            edition: text.edition,
        };
        let place = self.place_of_crate(externs, number, text, &used);
        let kept = place
            .as_ref()
            .and_then(|place| KeptCrate::read(place, &Variables::of(self.cli, Some(name)), of));
        if let Some(kept) = kept {
            place.iter().for_each(|place| cache::note_use(&place.path));
            let made_of = (kept.inputs, &kept.roots);
            self.macros
                .add_crate(name, made_of, &usable, Vec::new(), None);
            let _ = text.parsed.set(kept.image);
            return true;
        }
        let (root, input) = self.root_text(text.path, of, stdin);
        let mut added = Ok(());
        for used in self.externs.order() {
            if usable.contains(names[used].0.as_str()) {
                added = added.and_then(|()| self.add(crates, externs, used));
            }
        }
        let mut leaves_parts = true;
        loop {
            let mark = crates.mark();
            let source = added.and_then(|()| crates.sources.add_text(Arc::clone(&root)));
            let source = source.expect("the texts of a program have less than 4 GiB");
            let how = (&text.cfg, leaves_parts);
            let parsed = self.parse(crates, &source, input.clone(), Some(name), how);
            let is_right = parsed.krate.is_ok();
            let image = crates.take(mark, parsed.krate);
            // If a body that was left out has an item, all of them are parsed with the crate.
            if crates.sources.has_hidden_items.take() && leaves_parts {
                (leaves_parts, added) = (false, Ok(()));
                continue;
            }
            let kept = KeptCrate {
                image,
                inputs: parsed.inputs,
                roots: parsed.roots,
            };
            // The macros of a crate have a record of their own.
            if let Some(place) = place.filter(|_| is_right && parsed.macros.is_empty()) {
                kept.write(&place);
                self.old_files
                    .call_once(|| place.path.parent().into_iter().for_each(cache::remove_old));
            }
            let place = text.place.as_ref().filter(|_| is_right);
            let made_of = (kept.inputs, &kept.roots);
            self.macros
                .add_crate(name, made_of, &usable, parsed.macros, place);
            let _ = text.parsed.set(kept.image);
            return is_right;
        }
    }

    /// The place for the record of a crate that can use the crates `used`, if there is a cache.
    fn place_of_crate(
        &self,
        externs: &[Extern<'_>],
        number: usize,
        text: &Text<'_>,
        used: &BTreeSet<usize>,
    ) -> Option<PlaceOfCrate> {
        let rust = &self.cli.front.rust;
        let name = &rust.externs[number].0;
        if text.path == "-" {
            return None;
        }
        let own_name = rust.extern_names.iter().find(|(of, _)| of == name);
        let known = crate_names(self.cli, name);
        let options = [
            name.clone(),
            String::from(text.path),
            format!("{:?} {:?} {:?}", text.edition, text.cfg, own_name),
            format!("{:?} {}", known.known, known.is_complete),
            format!("{:?}", Variables::of(self.cli, Some(name)).0),
            format!("{}", rust.runs_macros_of.as_ref() == Some(name)),
        ];
        let used = used.iter().map(|&used| {
            let same = match &externs[used] {
                Extern::Same(other) => *other,
                _ => used,
            };
            // Of a crate with procedural macros, only the program for them matters.
            let program = self.macros.key_of(&rust.externs[same].0);
            let sum = program.or_else(|| match &externs[same] {
                Extern::Text(text) => text.parsed.get().map(CrateImage::sum_of_names),
                _ => None,
            });
            (rust.externs[used].0.clone(), sum.unwrap_or(0))
        });
        self.macros.place_of_crate(&options, used.collect())
    }

    /// Where the compilation knows each crate of an `--extern` option from.
    fn externs(&self) -> Vec<Extern<'a>> {
        let known = self.records();
        let names = &self.cli.front.rust.externs;
        let mut found: Vec<Extern<'a>> = names.iter().map(|_| Extern::Unneeded).collect();
        let mut numbers = BTreeMap::new();
        let mut same: BTreeMap<Ingredients<'_>, usize> = BTreeMap::new();
        let mut known: Vec<Option<ExternSource>> = known.into_iter().map(Some).collect();
        for number in self.externs.order() {
            let (name, path) = &names[number];
            let place = match known[number].take() {
                None | Some(ExternSource::Unneeded) => continue,
                Some(ExternSource::Record(place, record)) => {
                    numbers.insert(name.clone(), number);
                    found[number] = Extern::Macros(record.macros.clone());
                    self.macros.add_record(name, record, &place);
                    continue;
                }
                Some(ExternSource::Text(place)) => place,
            };
            let made_of = Ingredients::new(self.cli, name, path, self.cfg_of(name), &numbers);
            if let Some(&other) = same.get(&made_of) {
                numbers.insert(name.clone(), other);
                found[number] = Extern::Same(other);
                continue;
            }
            found[number] = Extern::Text(Text {
                path,
                edition: made_of.edition,
                cfg: made_of.cfg.clone(),
                place,
                parsed: OnceLock::new(),
            });
            same.insert(made_of, number);
            numbers.insert(name.clone(), number);
        }
        found
    }

    /// The records of the crates of `--extern` options.
    fn records(&self) -> Vec<ExternSource> {
        let mut files = Files::default();
        let source = |(i, (name, _)): (usize, &(String, String))| {
            if !self.externs.has_macros(i) {
                return ExternSource::Text(None);
            }
            let Some(place) = self.record_place(i) else {
                return ExternSource::Text(None);
            };
            let edition = edition_of(self.cli, name);
            match Record::read(&place, (name, edition), self.cli, &mut files) {
                Some(record) => ExternSource::Record(place, record),
                None => ExternSource::Text(Some(place)),
            }
        };
        let externs = self.cli.front.rust.externs.iter().enumerate();
        let mut sources: Vec<ExternSource> = externs.map(source).collect();
        let is_recorded = |source: &ExternSource| matches!(source, ExternSource::Record(..));
        let is_recorded: Vec<bool> = sources.iter().map(is_recorded).collect();
        for (source, is_needed) in sources.iter_mut().zip(self.externs.needs(&is_recorded)) {
            if !is_needed {
                *source = ExternSource::Unneeded;
            }
        }
        sources
    }

    /// The place of the record for the crate `i` of `--extern` options, if there is a cache.
    fn record_place(&self, i: usize) -> Option<Place> {
        let externs = &self.cli.front.rust.externs;
        let (mut crates, mut cfgs) = (BTreeSet::new(), String::new());
        for used in self.externs.closure(i) {
            let name = &externs[used].0;
            cfgs += &format!("{:?}", self.cfg_of(name));
            crates.insert(name.clone());
        }
        self.macros.place(&externs[i].0, crates, &cfgs)
    }

    /// The text of the root file of a crate, which the command line names.
    fn root_text(
        &self,
        path: &str,
        of: CrateText,
        stdin: &StdinSource,
    ) -> (Arc<SourceText>, Input) {
        let (name, text) = match path {
            "-" => (String::from("<stdin>"), stdin.read()),
            _ => match std::fs::read_to_string(path) {
                Ok(text) => (String::from(path), text),
                Err(e) => {
                    eprint_diagnostic(format!("badc: error: cannot read `{path}`: {e}"));
                    std::process::exit(1);
                }
            },
        };
        let input = Input::File(name.clone(), Some(Digest::of(text.as_bytes())));
        (SourceText::new(name, text, of), input)
    }

    /// The native libraries that the options name for a crate.
    fn links_of(&self, name: Option<&str>) -> Result<Vec<GivenLink>, Vec<RustError>> {
        let links = self.cli.front.rust.extern_links.iter();
        let links = links.filter(|(owner, _)| owner == name.unwrap_or_default());
        let links = links.map(|(owner, library)| {
            GivenLink::parse(library, self.cli.target).map_err(|message| {
                let message = format!("--extern-link {owner}:{library}: {message}");
                vec![RustError::new(Phase::Parse, Span::DUMMY, message)]
            })
        });
        links.collect()
    }

    /// Parses the crate `name` of an `--extern` option, or the one to compile. `leaves_parts` tells
    /// whether bodies are parsed after it.
    fn parse(
        &self,
        crates: &Crates,
        source: &Source,
        input: Input,
        name: Option<&str>,
        (cfg, leaves_parts): (&CfgContext, bool),
    ) -> Parsed {
        let front = &self.cli.front;
        let variables = Variables::of(self.cli, name);
        let host = Host {
            runners: Runners::new(&self.macros, variables.0.clone()),
            variables,
            inputs: RefCell::new(BTreeSet::from([input])),
        };

        let mut parse = CrateEnv::new(&crates.sources, &crates.names, cfg.clone());
        parse.part = CrateText {
            origin: source.origin,
            edition: source.edition,
        };
        parse.leaves_parts = leaves_parts;
        let own_name = front.rust.crate_name.clone();
        let own_name = own_name.unwrap_or_else(|| crate_name_of(&source.name));
        parse.crate_name = Some(String::from(name.unwrap_or(&own_name)));
        let mut names = front.rust.extern_names.iter();
        let given = names.find(|(owner, _)| Some(owner.as_str()) == name);
        parse.own_name = match name {
            Some(_) => given.map(|(_, own)| own.clone()),
            None => front.rust.crate_name.clone(),
        };
        {
            let mut names = crates.names.borrow_mut();
            match name {
                Some(name) => parse.root = names.crate_root(name),
                // A dependency with the same name comes first.
                None if front.rust.crate_name.is_some() => names.name_own_crate(&own_name),
                None => {}
            }
            let rust = &front.rust;
            names.has_crate_names |= !rust.extern_deps.is_empty() || !rust.extern_lists.is_empty();
            let known = crate_names(self.cli, name.unwrap_or_default());
            for (alias, target) in &known.known {
                names.add_extern(parse.root, alias, target);
            }
            if known.is_complete {
                names.close_externs(parse.root);
            }
        }
        self.parsed.fetch_add(1, Ordering::Relaxed);
        let parse = ParseEnv::new(parse, Some(&host));
        let mut krate = parse.parse(source);
        *lock(&self.expanded) += host.runners.counts.get();
        let roots = match &krate {
            Ok(krate) => krate.path_roots.clone(),
            Err(_) => BTreeSet::new(),
        };
        let macros = name.map(|name| crates.names.borrow().proc_macros(name));
        let macros = macros.unwrap_or_default();
        // Such a crate exports nothing else (Reference, `macro.proc.proc_macro.crate-type`).
        let is_run = front.rust.runs_macros_of.as_deref() == name;
        if let (Ok(krate), Some(name)) = (&mut krate, name)
            && !macros.is_empty()
            && !is_run
        {
            *krate = Crate::of_macros(name.into(), source.edition);
        }
        Parsed {
            krate,
            inputs: host.inputs.take(),
            roots,
            macros,
        }
    }

    /// The configuration of a crate of an `--extern` option.
    fn cfg_of(&self, name: &str) -> CfgContext {
        let (compiler_cfg, in_compiler) = &self.compiler_cfg;
        let mut cfg = match in_compiler.contains(name) {
            true => compiler_cfg.clone(),
            false => self.program_cfg.clone(),
        };
        for (owner, (key, value)) in &self.cli.front.rust.extern_cfgs {
            if owner != name {
                continue;
            }
            match value {
                Some(value) => {
                    let values = cfg.key_values.entry(key.clone()).or_default();
                    values.insert(value.clone());
                }
                None => {
                    cfg.flags.insert(key.clone());
                }
            }
        }
        cfg
    }
}

/// Where the compilation knows a crate of an `--extern` option from.
enum ExternSource {
    /// It needs nothing of it. Macros are made of it for which there are records.
    Unneeded,
    /// The macros are in a record.
    Record(Place, Record),
    /// The crate is parsed. If it has macros, their record is for this place.
    Text(Option<Place>),
}

/// The crates of `--extern` options that run in the compiler: those of procedural macros, and
/// those that the program does not use itself. A crate that has no list of the names that it knows
/// can use each other one.
fn crates_in_compiler<'a>(cli: &'a Cli, macros: BTreeSet<&'a str>) -> BTreeSet<&'a str> {
    let externs = &cli.front.rust.externs;
    let mut in_program = BTreeSet::new();
    let mut open = vec![String::new()];
    while let Some(name) = open.pop() {
        let names = crate_names(cli, &name);
        if macros.is_empty() || !names.is_complete {
            return macros;
        }
        for used in names.known.into_values() {
            if !macros.contains(used.as_str()) && in_program.insert(used.clone()) {
                open.push(used);
            }
        }
    }
    let externs = externs.iter().map(|(name, _)| name.as_str());
    externs.filter(|name| !in_program.contains(*name)).collect()
}

/// What a crate is made of. Two names with the same ingredients, such as a renamed dependency
/// has, are one crate. A package that Cargo builds for this machine and for the target is two if
/// it has other features, or if the machine has another configuration.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Ingredients<'a> {
    file: PathBuf,
    edition: Edition,
    cfg: CfgContext,
    env: Vec<(&'a str, &'a str)>,
    links: Vec<&'a str>,
    link_folders: Vec<String>,
    /// The names that it has for others, with the numbers of those, and whether these are all.
    names: (BTreeMap<String, Option<usize>>, bool),
}

impl<'a> Ingredients<'a> {
    /// Those of the crate `name`. `known` has the numbers of the crates before it.
    fn new(
        cli: &'a Cli,
        name: &str,
        path: &str,
        cfg: CfgContext,
        known: &BTreeMap<String, usize>,
    ) -> Self {
        let rust = &cli.front.rust;
        let env = rust.extern_envs.iter().filter(|(of, ..)| of == name);
        let links = rust.extern_links.iter().filter(|(of, _)| of == name);
        let names = crate_names(cli, name);
        let numbers = (names.known.into_iter()).map(|(name, of)| (name, known.get(&of).copied()));
        Self {
            file: canonical(Path::new(path)),
            edition: edition_of(cli, name),
            cfg,
            env: env.map(|(_, k, v)| (k.as_str(), v.as_str())).collect(),
            links: links.map(|(_, library)| library.as_str()).collect(),
            link_folders: link_folders(cli, name),
            names: (numbers.collect(), names.is_complete),
        }
    }
}

/// The folders that the options name for the libraries of the crate `owner`, or with "" of the one
/// to compile.
pub(super) fn link_folders(cli: &Cli, owner: &str) -> Vec<String> {
    let folders = cli.front.rust.extern_searches.iter();
    let folders = folders.filter(|(of, _)| of == owner);
    folders.map(|(_, folder)| folder.clone()).collect()
}

/// The names that the options give the crate `owner`, or with "" the one to compile, for others.
pub(super) fn crate_names(cli: &Cli, owner: &str) -> CrateNames {
    let front = &cli.front;
    let mut names = CrateNames::default();
    for (of, list) in &front.rust.extern_lists {
        if of == owner {
            names.is_complete = true;
            let list = list.iter().map(|name| (name.clone(), name.clone()));
            names.known.extend(list);
        }
    }
    for (of, alias, target) in &front.rust.extern_deps {
        if of == owner {
            names.known.insert(alias.clone(), target.clone());
        }
    }
    names
}

/// The name of a crate for which there is no `--crate-name`.
fn crate_name_of(path: &str) -> String {
    let stem = Path::new(path).file_stem().and_then(|s| s.to_str());
    match stem {
        Some(stem) if !stem.starts_with('<') => stem.replace('-', "_"),
        _ => String::from("main"),
    }
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
