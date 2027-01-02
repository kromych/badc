//! Procedural macros. The macros of a crate run in a program of their own, which answers the
//! requests of the parser.
//!
//! The programs are kept in a cache. The key of a program is made from everything that its
//! crates were read from, so a program is built once for the same sources and options.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, UNIX_EPOCH};

use badc::rust::links::GivenLink;
use badc::rust::{MacroKind, NESTED_REQUEST, Next, ProcMacro};

use super::args::Cli;
use super::cache;
use super::inputs::find_native_link;
use super::rust::rust_debug_assertions_enabled;
use super::rust_crates::{crate_names, link_folders};
use super::rust_records::{
    Digest, Draft, Input, Origins, Place, PlaceOfCrate, Record, program_name,
};

/// The number of threads that the builds share.
fn all_threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// The number of programs that are built at the same time.
fn max_builds() -> usize {
    (all_threads() / 2).clamp(2, 12)
}

/// The number of builds inside one another: a macro can be made with macros of its own.
const MAX_DEPTH: usize = 16;
/// The programs for macros that are being built around a process, with a `/` before each.
const BUILDING: &str = "BADC_PM_BUILDING";

/// A program, or why there is none.
type Built = Result<PathBuf, String>;

/// The program for the macros of a crate. The first one who needs it builds it, unless a thread
/// has begun before.
struct Program {
    /// A number that is another one if something else is in it.
    key: u64,
    job: Mutex<Option<Job>>,
    built: OnceLock<Built>,
}

impl Program {
    fn new(key: u64, job: Job) -> Self {
        Self {
            key,
            job: Mutex::new(Some(job)),
            built: OnceLock::new(),
        }
    }

    fn done(key: u64, built: Built) -> Self {
        Self {
            key,
            job: Mutex::default(),
            built: built.into(),
        }
    }

    fn get(&self, build: impl FnOnce(Job) -> Built) -> Built {
        let built = self.built.get_or_init(|| {
            let job = lock(&self.job).take();
            job.map_or_else(
                || Err(String::from("the build of its program failed")),
                build,
            )
        });
        built.clone()
    }
}

/// The value, whatever has happened to other threads.
pub(super) fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is known of a parsed crate.
#[derive(Clone)]
struct Parsed {
    origins: Origins,
    /// The names with which paths in it begin, if this process has parsed it.
    roots: BTreeSet<String>,
}

/// The macros of the procedural macro crates of a compilation.
pub(super) struct ProcMacros<'a> {
    cli: &'a Cli,
    /// The compiler and its library.
    base: Digest,
    /// The crates parsed so far.
    crates: Mutex<BTreeMap<String, Parsed>>,
    programs: Mutex<BTreeMap<String, Arc<Program>>>,
    /// The threads that build programs.
    threads: Mutex<Vec<JoinHandle<()>>>,
    builds: Arc<Builds>,
    /// The directory with the programs and their records, or why there is none.
    directory: OnceLock<Result<PathBuf, String>>,
}

impl<'a> ProcMacros<'a> {
    pub(super) fn new(cli: &'a Cli, library: Digest) -> Self {
        let mut base = library;
        if let Ok(exe) = std::env::current_exe()
            && let Ok(meta) = std::fs::metadata(&exe)
        {
            let modified = meta.modified().unwrap_or(UNIX_EPOCH);
            let modified = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
            base.add(&meta.len().to_le_bytes());
            base.add(&modified.as_nanos().to_le_bytes());
        }
        Self {
            cli,
            base,
            crates: Mutex::default(),
            programs: Mutex::default(),
            threads: Mutex::default(),
            builds: Arc::default(),
            directory: OnceLock::new(),
        }
    }

    fn directory(&self) -> Result<&Path, String> {
        let made = self.directory.get_or_init(|| {
            let made = cache::directory("BADC_PROC_MACRO_CACHE", "macros");
            made.map_err(|e| format!("cannot make the cache: {e}"))
        });
        made.as_deref().map_err(String::clone)
    }

    /// Notes the crate `name`, which was made from `inputs` and in which paths begin with
    /// `roots`; it can use the crates `usable`. Starts the build of the program for its `macros`,
    /// unless this process builds such a program: that needs only the macros it uses, and its own
    /// program is not one of them.
    pub(super) fn add_crate(
        &self,
        name: &str,
        (inputs, roots): (BTreeSet<Input>, &BTreeSet<String>),
        usable: &BTreeSet<&str>,
        macros: Vec<(String, ProcMacro)>,
        place: Option<&Place>,
    ) {
        self.insert(name, inputs, roots.clone(), usable);
        if macros.is_empty() {
            return;
        }
        let mut is_started = false;
        let program = match Job::new(self, name, macros, place) {
            Err(e) => Program::done(0, Err(e)),
            Ok((key, job)) if job.program.is_file() => {
                cache::note_use(&job.program);
                job.record.iter().for_each(Draft::write);
                Program::done(key, Ok(job.program))
            }
            Ok((key, job)) => {
                is_started = std::env::var_os(BUILDING).is_none();
                Program::new(key, job)
            }
        };
        let program = Arc::new(program);
        if is_started {
            let (builds, program) = (Arc::clone(&self.builds), Arc::clone(&program));
            let build = move || {
                let _ = program.get(|job| builds.run(|n| job.build(n)));
            };
            lock(&self.threads).push(std::thread::spawn(build));
        }
        lock(&self.programs).insert(name.into(), program);
    }

    /// Notes the crate `name` with the record at `place`, and those that it is made of.
    pub(super) fn add_record(&self, name: &str, record: Record, place: &Place) {
        let program = record.program_path(place);
        cache::note_use(&place.path);
        cache::note_use(&program);
        let mut crates = lock(&self.crates);
        for (name, origins) in record.crates {
            let roots = BTreeSet::new();
            crates.entry(name).or_insert(Parsed { origins, roots });
        }
        let program = Arc::new(Program::done(record.program, Ok(program)));
        lock(&self.programs).insert(name.into(), program);
    }

    /// The place of the record for the crate `name`, which can use `crates` with the
    /// configurations `cfgs`. There is none without a cache.
    pub(super) fn place(&self, name: &str, crates: BTreeSet<String>, cfgs: &str) -> Option<Place> {
        let directory = self.directory().ok()?;
        let mut key = self.base;
        Options::new(self.cli, name, &crates).add_to(&mut key);
        key.add(&[u8::from(rust_debug_assertions_enabled(self.cli))]);
        key.add(cfgs.as_bytes());
        let key = key.number();
        Some(Place {
            path: directory.join(format!("pm_{key:016x}.rec")),
            key,
            crates,
        })
    }

    /// The place for the record of a parsed crate, which `options` tell apart from others.
    pub(super) fn place_of_crate(
        &self,
        options: &[String],
        uses: Vec<(String, u64)>,
    ) -> Option<PlaceOfCrate> {
        let mut key = self.base;
        options.iter().for_each(|option| key.add(option.as_bytes()));
        let key = key.number();
        Some(PlaceOfCrate {
            path: self.directory().ok()?.join(format!("rs_{key:016x}.crate")),
            key,
            uses,
        })
    }

    /// A number that is another one if the program for the macros of the crate `krate` can do
    /// something else.
    pub(super) fn key_of(&self, krate: &str) -> Option<u64> {
        let programs = lock(&self.programs);
        programs.get(krate).map(|program| program.key)
    }

    /// Notes that `name` is another name of the crate `key`. The options can have other names
    /// for its dependencies as well.
    pub(super) fn name_crate(&self, name: &str, key: &str, usable: &BTreeSet<&str>) {
        let parsed = lock(&self.crates).get(key).cloned();
        if let Some(parsed) = parsed {
            self.insert(name, parsed.origins.inputs, parsed.roots, usable);
        }
    }

    fn insert(
        &self,
        name: &str,
        inputs: BTreeSet<Input>,
        roots: BTreeSet<String>,
        usable: &BTreeSet<&str>,
    ) {
        let mut crates = lock(&self.crates);
        let known = crate_names(self.cli, name);
        let names = roots.iter().filter_map(|root| match known.known.get(root) {
            Some(target) => Some(target),
            None => (!known.is_complete).then_some(root),
        });
        let names = names.filter(|used| usable.contains(&***used) && crates.contains_key(*used));
        let uses = names.cloned().collect();
        let origins = Origins { inputs, uses };
        crates.insert(name.into(), Parsed { origins, roots });
    }

    fn program(&self, krate: &str) -> Built {
        let program = lock(&self.programs).get(krate).cloned();
        let Some(program) = program else {
            return Err(format!("`{krate}` is not a procedural macro crate"));
        };
        // While this process builds such a program, it waits and gives the build its threads.
        let threads = std::env::var_os(BUILDING).is_some();
        let threads = threads.then(|| self.cli.backend_threads.unwrap_or(1));
        program.get(|job| self.builds.run(|n| job.build(threads.unwrap_or(n))))
    }

    /// The crates that `root` is made of.
    fn closure(&self, root: &str) -> BTreeSet<String> {
        let crates = lock(&self.crates);
        let mut found = BTreeSet::from([String::from(root)]);
        let mut next = vec![root];
        while let Some(name) = next.pop() {
            let uses = crates.get(name).map(|parsed| &parsed.origins.uses);
            for used in uses.into_iter().flatten() {
                if found.insert(used.clone()) {
                    next.push(used);
                }
            }
        }
        found
    }
}

impl Drop for ProcMacros<'_> {
    /// Waits for the builds that are running, which leave files behind otherwise.
    fn drop(&mut self) {
        self.builds.is_over.store(true, Ordering::Relaxed);
        for thread in lock(&self.threads).drain(..) {
            let _ = thread.join();
        }
    }
}

/// Limits the number of builds that run at the same time.
#[derive(Default)]
struct Builds {
    running: Mutex<usize>,
    ended: Condvar,
    /// Whether nobody needs the programs any more.
    is_over: AtomicBool,
}

impl Builds {
    /// Calls `build` with the number of threads that it can use.
    fn run(&self, build: impl FnOnce(usize) -> Built) -> Built {
        let mut running = lock(&self.running);
        while *running >= max_builds() {
            running = (self.ended.wait(running)).unwrap_or_else(PoisonError::into_inner);
        }
        *running += 1;
        let threads = (all_threads() / *running).max(1);
        drop(running);
        let built = match self.is_over.load(Ordering::Relaxed) {
            true => Err(String::from("the compilation is over")),
            false => build(threads),
        };
        *lock(&self.running) -= 1;
        self.ended.notify_one();
        built
    }
}

/// The build of the program for the macros of one crate.
struct Job {
    /// The place of the program in the cache.
    program: PathBuf,
    source: String,
    args: Vec<String>,
    debug_assertions: bool,
    record: Option<Draft>,
}

/// The options for a compilation that builds the macros of a crate.
struct Options {
    args: Vec<String>,
    /// When the native libraries that it needs were changed.
    libraries: Vec<Duration>,
}

impl Options {
    /// The options for the macros of `krate`, which is made of `crates`.
    fn new(cli: &Cli, krate: &str, crates: &BTreeSet<String>) -> Self {
        let mut args = Vec::new();
        let mut option = |name: &str, value: String| {
            args.push(String::from(name));
            args.push(value);
        };
        if let Some(home) = &cli.badc_home {
            option("--badc-home", home.to_string_lossy().into_owned());
        }
        option("--rust-runs-macros-of", String::from(krate));
        for (name, path) in &cli.front.rust.externs {
            if crates.contains(name) {
                option("--extern", format!("{name}={path}"));
            }
        }
        for (name, own) in &cli.front.rust.extern_names {
            if crates.contains(name) {
                option("--extern-crate-name", format!("{name}:{own}"));
            }
        }
        for (name, edition) in &cli.front.rust.extern_editions {
            if crates.contains(name) {
                option("--extern-edition", format!("{name}:{edition}"));
            }
        }
        for (name, (key, value)) in &cli.front.rust.extern_cfgs {
            if crates.contains(name) {
                let value = value
                    .as_ref()
                    .map_or(String::new(), |v| format!("=\"{v}\""));
                option("--extern-cfg", format!("{name}:{key}{value}"));
            }
        }
        // Where the build scripts of the crates write comes before what others name.
        let (mut dirs, mut libraries) = (Vec::new(), Vec::new());
        for (name, key, value) in &cli.front.rust.extern_envs {
            if crates.contains(name) {
                option("--extern-env", format!("{name}:{key}={value}"));
                if key == "OUT_DIR" && !value.is_empty() && !dirs.contains(value) {
                    dirs.push(value.clone());
                }
            }
        }
        for (name, library) in &cli.front.rust.extern_links {
            if crates.contains(name) {
                option("--extern-link", format!("{name}:{library}"));
                let given = GivenLink::parse(library, badc::Target::host());
                libraries.extend(given.map(|given| (given, link_folders(cli, name))));
            }
        }
        for (name, folder) in &cli.front.rust.extern_searches {
            if crates.contains(name) {
                option("--extern-search", format!("{name}:{folder}"));
            }
        }
        for (owner, alias, target) in &cli.front.rust.extern_deps {
            if crates.contains(owner) && crates.contains(target) {
                option("--extern-dep", format!("{owner}:{alias}={target}"));
            }
        }
        for (owner, names) in &cli.front.rust.extern_lists {
            if crates.contains(owner) {
                option("--extern-deps", format!("{owner}:{}", names.join(",")));
            }
        }
        // The program runs here. The folders given for another target have the libraries of that.
        let is_for_host = cli.target == badc::Target::host();
        if is_for_host {
            dirs.extend(cli.link.library_paths.iter().cloned());
        }
        dirs.iter().for_each(|dir| option("-L", dir.clone()));
        if let Some(sysroot) = cli.sysroot.as_ref().filter(|_| is_for_host) {
            option("--sysroot", sysroot.to_string_lossy().into_owned());
        }
        for dir in cli.link.framework_paths.iter().filter(|_| is_for_host) {
            option("-F", dir.clone());
        }

        // The macros that the crate itself uses are built in the same way.
        if cli.front.rust.optimize_macros {
            args.extend(["-O", "--rust-optimize-macros"].map(String::from));
        }

        let host = badc::Target::host();
        let files = libraries.iter();
        let files = files.filter_map(|(given, folders)| {
            find_native_link(given.library(), &[&folders[..], &dirs].concat(), host)
        });
        let changed = |file| {
            let modified = std::fs::metadata(file).and_then(|meta| meta.modified());
            let modified = modified.unwrap_or(UNIX_EPOCH).duration_since(UNIX_EPOCH);
            modified.unwrap_or_default()
        };
        Self {
            libraries: files.map(changed).collect(),
            args,
        }
    }

    fn add_to(&self, key: &mut Digest) {
        self.args.iter().for_each(|arg| key.add(arg.as_bytes()));
        for changed in &self.libraries {
            key.add(&changed.as_nanos().to_le_bytes());
        }
    }
}

impl Job {
    /// The build with the key of the program.
    fn new(
        macros: &ProcMacros<'_>,
        krate: &str,
        of_crate: Vec<(String, ProcMacro)>,
        place: Option<&Place>,
    ) -> Result<(u64, Self), String> {
        let cli = macros.cli;
        let crates = macros.closure(krate);
        let options = Options::new(cli, krate, &crates);
        let source = program_source(krate, &of_crate);
        let debug_assertions = rust_debug_assertions_enabled(cli);
        let mut key = macros.base;
        key.add(source.as_bytes());
        key.add(&[u8::from(debug_assertions)]);
        options.add_to(&mut key);
        let parsed = lock(&macros.crates);
        for parsed in crates.iter().filter_map(|name| parsed.get(name)) {
            parsed.origins.add_to(&mut key);
        }
        let program = key.number();
        let record = place.map(|place| {
            let origins = |name: &String| Some((name.clone(), parsed.get(name)?.origins.clone()));
            let record = Record {
                program,
                macros: of_crate,
                crates: place.crates.iter().filter_map(origins).collect(),
            };
            record.draft(place)
        });
        let job = Self {
            program: macros.directory()?.join(program_name(program)),
            source,
            args: options.args,
            debug_assertions,
            record,
        };
        Ok((program, job))
    }

    fn build(self, threads: usize) -> Built {
        let failed = |what: &str, e: std::io::Error| format!("cannot {what}: {e}");
        let own = self
            .program
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let building = std::env::var(BUILDING).unwrap_or_default();
        // The build would wait for itself.
        if building.split('/').any(|program| program == own) {
            return Err(String::from("the crate that defines the macro uses it"));
        }
        let building = format!("{building}/{own}");
        if building.split('/').count() > MAX_DEPTH + 1 {
            return Err(String::from("procedural macros are nested too deeply"));
        }
        let program = self.program;
        // Another compilation may be building the same program. The lock ends with the process.
        let lock = std::fs::File::create(program.with_extension("lock"));
        let _locked = lock.and_then(|file| file.lock().map(|()| file));
        if program.is_file() {
            self.record.iter().for_each(Draft::write);
            return Ok(program);
        }
        program
            .parent()
            .iter()
            .for_each(|dir| cache::remove_old(dir));
        let part = |extension: &str| {
            let name = format!("{}.{extension}", std::process::id());
            program.with_extension(name)
        };
        let (source, output, response) = (part("rs"), part("tmp"), part("rsp"));
        let mut args = self.args;
        args.push(source.to_string_lossy().into_owned());
        args.push(String::from("-o"));
        args.push(output.to_string_lossy().into_owned());
        std::fs::write(&source, &self.source).map_err(|e| failed("write a file", e))?;
        let text = super::rsp::quoted(&args);
        std::fs::write(&response, text).map_err(|e| failed("write a file", e))?;

        let compiler = std::env::current_exe().map_err(|e| failed("find the compiler", e))?;
        let mut command = Command::new(compiler);
        command.arg(format!("@{}", response.display()));
        command.env(BUILDING, building);
        command.arg(format!("--backend-threads={threads}"));
        command.arg(match self.debug_assertions {
            true => "--rust-debug-assertions",
            false => "--rust-no-debug-assertions",
        });
        let result = command.output();
        let _ = std::fs::remove_file(&source);
        let _ = std::fs::remove_file(&response);
        let result = result.map_err(|e| failed("run the compiler", e))?;
        if !result.status.success() {
            let _ = std::fs::remove_file(&output);
            return Err(failure(&result));
        }
        match std::fs::rename(&output, &program) {
            Err(e) if !program.is_file() => Err(failed("store the program", e)),
            _ => {
                self.record.iter().for_each(Draft::write);
                Ok(program)
            }
        }
    }
}

/// Why the compiler did not make the program. If the system ended it, it says nothing itself.
fn failure(compiler: &std::process::Output) -> String {
    let messages = String::from_utf8_lossy(&compiler.stderr);
    match messages.trim_end() {
        "" => format!("the compiler of its crate ended with {}", compiler.status),
        messages => format!("the crate does not compile:\n{messages}"),
    }
}

/// The source of the program that runs `macros`.
fn program_source(krate: &str, macros: &[(String, ProcMacro)]) -> String {
    let mut arms = String::new();
    for (_, ProcMacro { function, kind, .. }) in macros {
        let args = match kind {
            MacroKind::Attr => "args, item",
            MacroKind::Bang | MacroKind::Derive => "args",
        };
        arms += &format!("        \"{function}\" => {krate}::{function}({args}),\n");
    }
    format!(
        "\
#![feature(proc_macro_internals)]
fn main() {{
    proc_macro::bridge::serve(|name, args, item| match name {{
{arms}        _ => panic!(\"no such macro\"),
    }});
}}
"
    )
}

/// While it lives, a write to a program that has ended is an error and not a signal.
pub(super) struct PipeErrors {
    #[cfg(unix)]
    before: usize,
}

#[cfg(unix)]
mod sigpipe {
    pub(super) const SIGPIPE: i32 = 13;
    pub(super) const SIG_IGN: usize = 1;
    unsafe extern "C" {
        pub(super) fn signal(signum: i32, handler: usize) -> usize;
    }
}

impl PipeErrors {
    #[cfg(unix)]
    pub(super) fn new() -> Self {
        // SAFETY: `signal` has this type, and ignoring a signal runs no code of the program.
        let before = unsafe { sigpipe::signal(sigpipe::SIGPIPE, sigpipe::SIG_IGN) };
        Self { before }
    }

    #[cfg(not(unix))]
    pub(super) fn new() -> Self {
        Self {}
    }
}

#[cfg(unix)]
impl Drop for PipeErrors {
    fn drop(&mut self) {
        // SAFETY: this is the handler that `signal` gave back.
        unsafe { sigpipe::signal(sigpipe::SIGPIPE, self.before) };
    }
}

/// The programs that run for one crate, in the environment of the crate.
pub(super) struct Runners<'a> {
    macros: &'a ProcMacros<'a>,
    env: Vec<(&'a str, &'a str)>,
    running: RefCell<BTreeMap<String, Rc<Runner>>>,
    pub(super) counts: Cell<Counts>,
}

/// What the expansions of procedural macros cost.
#[derive(Default, Clone, Copy)]
pub(super) struct Counts {
    pub(super) expansions: usize,
    /// The questions that macros ask the compiler while they run.
    pub(super) questions: usize,
    /// The time that the compiler waits for programs to be built, and for macros to run.
    pub(super) built: Duration,
    pub(super) ran: Duration,
}

impl std::ops::AddAssign for Counts {
    fn add_assign(&mut self, other: Self) {
        self.expansions += other.expansions;
        self.questions += other.questions;
        self.built += other.built;
        self.ran += other.ran;
    }
}

impl<'a> Runners<'a> {
    pub(super) fn new(macros: &'a ProcMacros<'a>, env: Vec<(&'a str, &'a str)>) -> Self {
        Self {
            macros,
            env,
            running: RefCell::default(),
            counts: Cell::default(),
        }
    }

    /// Expands an invocation of `mac`. `reply` can expand others meanwhile, also of the crate
    /// of `mac`.
    pub(super) fn expand(
        &self,
        mac: &ProcMacro,
        request: &[u8],
        reply: &mut dyn FnMut(&[u8]) -> Next,
    ) -> Result<(), String> {
        let runner = self.runner(&mac.krate)?;
        let is_nested = runner.is_waiting();
        let (start, mut questions) = (Instant::now(), 0);
        let ran = runner.run(request, &mut |message| {
            let next = reply(message);
            questions += usize::from(matches!(next, Next::Answer(_)));
            next
        });
        let mut counts = self.counts.get();
        counts.expansions += 1;
        counts.questions += questions;
        if !is_nested {
            counts.ran += start.elapsed();
        }
        self.counts.set(counts);
        let ended = match ran {
            Ok(true) => return Ok(()),
            Ok(false) => {
                let _ = runner.child.borrow_mut().kill();
                Ok(())
            }
            Err(e) => Err(runner.end(&e)),
        };
        self.running.borrow_mut().remove(&mac.krate);
        ended
    }

    /// The program of the crate `krate`, which starts if it does not run.
    fn runner(&self, krate: &str) -> Result<Rc<Runner>, String> {
        if let Some(runner) = self.running.borrow().get(krate) {
            return Ok(Rc::clone(runner));
        }
        let start = Instant::now();
        let program = self.macros.program(krate)?;
        let mut counts = self.counts.get();
        counts.built += start.elapsed();
        self.counts.set(counts);
        let runner = Runner::start(&program, &self.env)
            .map_err(|e| format!("cannot start its program: {e}"))?;
        let runner = Rc::new(runner);
        let mut running = self.running.borrow_mut();
        running.insert(krate.into(), Rc::clone(&runner));
        Ok(runner)
    }
}

struct Runner {
    child: RefCell<Child>,
    answers: RefCell<ChildStdout>,
    /// What the program prints on its standard error.
    messages: Cell<Option<JoinHandle<Vec<u8>>>>,
    /// The number of expansions that have not ended.
    depth: Cell<u32>,
}

impl Runner {
    fn start(program: &Path, env: &[(&str, &str)]) -> std::io::Result<Self> {
        let mut command = Command::new(program);
        command.envs(env.iter().copied());
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn()?;
        let missing = || std::io::Error::other("no pipe");
        let answers = child.stdout.take().ok_or_else(missing)?;
        let mut errors = child.stderr.take().ok_or_else(missing)?;
        // A program that fills the pipe would wait for a reader.
        let messages = std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = errors.read_to_end(&mut text);
            text
        });
        Ok(Self {
            child: child.into(),
            answers: answers.into(),
            messages: Some(messages).into(),
            depth: Cell::new(0),
        })
    }

    /// Whether the program waits for the expansion of other macros.
    fn is_waiting(&self) -> bool {
        self.depth.get() > 0
    }

    /// Sends a request and answers the messages of the program up to the last one. Returns
    /// whether the program can go on.
    fn run(&self, request: &[u8], reply: &mut dyn FnMut(&[u8]) -> Next) -> std::io::Result<bool> {
        match self.is_waiting() {
            true => self.send(&[&[NESTED_REQUEST], request].concat())?,
            false => self.send(request)?,
        }
        self.depth.update(|depth| depth + 1);
        let ran = self.reply_all(reply);
        self.depth.update(|depth| depth - 1);
        ran
    }

    fn reply_all(&self, reply: &mut dyn FnMut(&[u8]) -> Next) -> std::io::Result<bool> {
        loop {
            match reply(&self.receive()?) {
                Next::Answer(answer) => self.send(&answer)?,
                Next::Done => return Ok(true),
                Next::Stop => return Ok(false),
            }
        }
    }

    fn send(&self, message: &[u8]) -> std::io::Result<()> {
        let mut child = self.child.borrow_mut();
        let input = child.stdin.as_mut();
        let input = input.ok_or(std::io::ErrorKind::BrokenPipe)?;
        let len = u32::try_from(message.len()).map_err(std::io::Error::other)?;
        input.write_all(&[&len.to_le_bytes(), message].concat())?;
        input.flush()
    }

    fn receive(&self) -> std::io::Result<Vec<u8>> {
        let (mut len, mut answers) = ([0; 4], self.answers.borrow_mut());
        answers.read_exact(&mut len)?;
        let len = u32::from_le_bytes(len);
        let mut message = Vec::new();
        let answers = &mut *answers;
        answers.take(u64::from(len)).read_to_end(&mut message)?;
        match message.len() == len as usize {
            true => Ok(message),
            false => Err(std::io::ErrorKind::UnexpectedEof.into()),
        }
    }

    /// Why the program ended without an answer.
    fn end(&self, error: &std::io::Error) -> String {
        let (status, messages) = self.finish();
        let how = match status {
            Ok(status) if !status.success() => status.to_string(),
            _ => error.to_string(),
        };
        match String::from_utf8_lossy(&messages).trim() {
            "" => format!("its program failed, {how}"),
            text => format!("its program failed, {how}:\n{text}"),
        }
    }

    fn finish(&self) -> (std::io::Result<ExitStatus>, Vec<u8>) {
        let mut child = self.child.borrow_mut();
        drop(child.stdin.take());
        let status = child.wait();
        let messages = self.messages.take().map(JoinHandle::join);
        (status, messages.and_then(Result::ok).unwrap_or_default())
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        // What the macros have printed is for the user.
        let _ = std::io::stderr().write_all(&self.finish().1);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::{ExitStatus, Output};

    #[test]
    fn a_compiler_that_the_system_ended_is_named_by_its_status() {
        let ended = |status, stderr: &str| {
            super::failure(&Output {
                status: ExitStatus::from_raw(status),
                stdout: Vec::new(),
                stderr: stderr.into(),
            })
        };
        assert_eq!(
            ended(9, ""),
            "the compiler of its crate ended with signal: 9 (SIGKILL)"
        );
        assert_eq!(
            ended(1 << 8, "a.rs:1:1: error: no\n"),
            "the crate does not compile:\na.rs:1:1: error: no"
        );
    }
}
