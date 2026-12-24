//! Procedural macros. The macros of a crate run in a program of their own, which answers the
//! requests of the parser.
//!
//! The programs are kept in a cache. The key of a program is made from everything that its
//! crates were read from, so a program is built once for the same sources and options.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::UNIX_EPOCH;

use badc::rust::{MacroKind, ProcMacro};

use super::args::Cli;
use super::rust::rust_debug_assertions_enabled;

/// The number of programs that are built at the same time.
const BUILDS: usize = 4;

/// The number of builds inside one another: a macro can be made with macros of its own.
const MAX_DEPTH: u32 = 16;

/// An FNV-1a hash of byte strings and their lengths.
#[derive(Clone, Copy)]
pub(super) struct Digest(u64);

impl Digest {
    pub(super) fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub(super) fn add(&mut self, bytes: &[u8]) {
        let len = (bytes.len() as u64).to_le_bytes();
        for &b in len.iter().chain(bytes) {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x1000_0000_01b3);
        }
    }
}

/// A program, or why there is none.
type Built = Result<PathBuf, String>;

enum Program {
    Unbuilt(Job),
    Started(JoinHandle<Built>),
    Done(Built),
}

/// What is known of a parsed crate.
#[derive(Clone)]
struct Parsed {
    /// What it was read from.
    digest: Digest,
    /// The crates that it can refer to.
    uses: BTreeSet<String>,
}

/// The macros of the procedural macro crates of a compilation.
pub(super) struct ProcMacros<'a> {
    cli: &'a Cli,
    /// The compiler and its library.
    base: Digest,
    /// The crates parsed so far.
    crates: RefCell<BTreeMap<String, Parsed>>,
    programs: RefCell<BTreeMap<String, Program>>,
    builds: Arc<Builds>,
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
            crates: RefCell::default(),
            programs: RefCell::default(),
            builds: Arc::default(),
        }
    }

    /// Records the crate `name`, which was read from what `digest` has and in which paths begin
    /// with `roots`. Starts the build of the program for its `macros`, unless this process builds
    /// such a program: that needs only the macros it uses, and its own program is not one of them.
    pub(super) fn add_crate(
        &self,
        name: &str,
        digest: Digest,
        roots: &BTreeSet<String>,
        macros: &[ProcMacro],
    ) {
        let mut crates = self.crates.borrow_mut();
        let deps = self.cli.front.rust_extern_deps.iter();
        let aliases = deps.filter(|(owner, ..)| owner == name);
        let aliases: BTreeMap<_, _> = aliases.map(|(_, alias, target)| (alias, target)).collect();
        let names = roots.iter().map(|root| *aliases.get(root).unwrap_or(&root));
        let uses = names
            .filter(|used| crates.contains_key(*used))
            .cloned()
            .collect();
        crates.insert(name.into(), Parsed { digest, uses });
        drop(crates);
        if macros.is_empty() {
            return;
        }
        let job = Job::new(self, name, macros);
        let program = if job.program.is_file() {
            Program::Done(Ok(job.program))
        } else if depth() > 0 {
            Program::Unbuilt(job)
        } else {
            let builds = Arc::clone(&self.builds);
            Program::Started(std::thread::spawn(move || builds.run(|| job.build())))
        };
        self.programs.borrow_mut().insert(name.into(), program);
    }

    /// Records that `name` is another name of the crate `key`.
    pub(super) fn name_crate(&self, name: &str, key: &str) {
        let mut crates = self.crates.borrow_mut();
        if let Some(parsed) = crates.get(key).cloned() {
            crates.insert(name.into(), parsed);
        }
    }

    fn program(&self, krate: &str) -> Built {
        let mut programs = self.programs.borrow_mut();
        let built = match programs.remove(krate) {
            Some(Program::Done(built)) => built,
            Some(Program::Unbuilt(job)) => job.build(),
            Some(Program::Started(build)) => {
                let failed = |_| Err(String::from("the build of its program failed"));
                build.join().unwrap_or_else(failed)
            }
            None => Err(format!("`{krate}` is not a procedural macro crate")),
        };
        programs.insert(krate.into(), Program::Done(built.clone()));
        built
    }

    /// The crates that `root` is made of.
    fn closure(&self, root: &str) -> BTreeSet<String> {
        let crates = self.crates.borrow();
        let mut found = BTreeSet::from([String::from(root)]);
        let mut next = vec![root];
        while let Some(name) = next.pop() {
            for used in crates.get(name).into_iter().flat_map(|parsed| &parsed.uses) {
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
        for (_, program) in core::mem::take(self.programs.get_mut()) {
            if let Program::Started(build) = program {
                let _ = build.join();
            }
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
    fn run(&self, build: impl FnOnce() -> Built) -> Built {
        let ignore = PoisonError::into_inner;
        let mut running = self.running.lock().unwrap_or_else(ignore);
        while *running >= BUILDS {
            running = self.ended.wait(running).unwrap_or_else(ignore);
        }
        *running += 1;
        drop(running);
        let built = match self.is_over.load(Ordering::Relaxed) {
            true => Err(String::from("the compilation is over")),
            false => build(),
        };
        *self.running.lock().unwrap_or_else(ignore) -= 1;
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
}

impl Job {
    fn new(macros: &ProcMacros<'_>, krate: &str, of_crate: &[ProcMacro]) -> Self {
        let cli = macros.cli;
        let crates = macros.closure(krate);
        let mut args = Vec::new();
        let mut option = |name: &str, value: String| {
            args.push(String::from(name));
            args.push(value);
        };
        if let Some(home) = &cli.badc_home {
            option("--badc-home", home.to_string_lossy().into_owned());
        }
        for (name, path) in &cli.front.rust_externs {
            if crates.contains(name) {
                option("--extern", format!("{name}={path}"));
            }
        }
        for (name, key, value) in &cli.front.rust_extern_cfgs {
            if crates.contains(name) {
                let value = value
                    .as_ref()
                    .map_or(String::new(), |v| format!("=\"{v}\""));
                option("--extern-cfg", format!("{name}:{key}{value}"));
            }
        }
        let (mut dirs, mut archives) = (BTreeSet::new(), BTreeSet::new());
        for (name, key, value) in &cli.front.rust_extern_envs {
            if crates.contains(name) {
                option("--extern-env", format!("{name}:{key}={value}"));
                // The libraries that the build script of the crate has made.
                if key == "OUT_DIR" && !value.is_empty() {
                    dirs.insert(value.clone());
                    archives.extend(static_libraries(Path::new(value)));
                }
            }
        }
        for (owner, alias, target) in &cli.front.rust_extern_deps {
            if crates.contains(owner) && crates.contains(target) {
                option("--extern-dep", format!("{owner}:{alias}={target}"));
            }
        }
        if let Some(sysroot) = &cli.sysroot {
            option("--sysroot", sysroot.to_string_lossy().into_owned());
        }
        dirs.extend(cli.link.library_paths.iter().cloned());
        dirs.into_iter().for_each(|dir| option("-L", dir));
        for dir in &cli.link.framework_paths {
            option("-F", dir.clone());
        }
        args.extend(archives.iter().map(|a| a.to_string_lossy().into_owned()));

        let source = program_source(krate, of_crate);
        let debug_assertions = rust_debug_assertions_enabled(cli);
        let mut key = macros.base;
        key.add(source.as_bytes());
        key.add(&[u8::from(debug_assertions)]);
        args.iter().for_each(|arg| key.add(arg.as_bytes()));
        let parsed = macros.crates.borrow();
        for parsed in crates.iter().filter_map(|name| parsed.get(name)) {
            key.add(&parsed.digest.0.to_le_bytes());
        }
        for archive in &archives {
            let modified = std::fs::metadata(archive).and_then(|meta| meta.modified());
            let modified = modified.unwrap_or(UNIX_EPOCH).duration_since(UNIX_EPOCH);
            key.add(&modified.unwrap_or_default().as_nanos().to_le_bytes());
        }
        let dir = std::env::var_os("BADC_PROC_MACRO_CACHE").filter(|dir| !dir.is_empty());
        let dir = dir.map_or_else(|| std::env::temp_dir().join("badc_pm_cache"), PathBuf::from);
        let extension = std::env::consts::EXE_SUFFIX;
        Self {
            program: dir.join(format!("pm_{:016x}{extension}", key.0)),
            source,
            args,
            debug_assertions,
        }
    }

    fn build(self) -> Built {
        let failed = |what: &str, e: std::io::Error| format!("cannot {what}: {e}");
        let depth = depth() + 1;
        if depth > MAX_DEPTH {
            return Err(String::from("procedural macros are nested too deeply"));
        }
        if let Some(dir) = self.program.parent() {
            std::fs::create_dir_all(dir).map_err(|e| failed("make the cache", e))?;
        }
        // Another compilation may be building the same program. The lock ends with the process.
        let lock = std::fs::File::create(self.program.with_extension("lock"));
        let _locked = lock.and_then(|file| file.lock().map(|()| file));
        if self.program.is_file() {
            return Ok(self.program);
        }
        let part = |extension: &str| {
            let name = format!("{}.{extension}", std::process::id());
            self.program.with_extension(name)
        };
        let (source, output, response) = (part("rs"), part("tmp"), part("rsp"));
        let mut args = self.args;
        args.push(source.to_string_lossy().into_owned());
        args.push(String::from("-o"));
        args.push(output.to_string_lossy().into_owned());
        std::fs::write(&source, &self.source).map_err(|e| failed("write a file", e))?;
        std::fs::write(&response, args.join("\n")).map_err(|e| failed("write a file", e))?;

        let compiler = std::env::current_exe().map_err(|e| failed("find the compiler", e))?;
        let mut command = Command::new(compiler);
        command.arg(format!("@{}", response.display()));
        command.env("BADC_PM_DEPTH", depth.to_string());
        command.env("BADC_THREADS", "1");
        if self.debug_assertions {
            command.env_remove("BADC_PM_NO_DEBUG_ASSERTIONS");
        } else {
            command.env("BADC_PM_NO_DEBUG_ASSERTIONS", "1");
        }
        let result = command.output();
        let _ = std::fs::remove_file(&source);
        let _ = std::fs::remove_file(&response);
        let result = result.map_err(|e| failed("run the compiler", e))?;
        if !result.status.success() {
            let _ = std::fs::remove_file(&output);
            let messages = String::from_utf8_lossy(&result.stderr);
            return Err(format!(
                "the crate does not compile:\n{}",
                messages.trim_end()
            ));
        }
        match std::fs::rename(&output, &self.program) {
            Err(e) if !self.program.is_file() => Err(failed("store the program", e)),
            _ => Ok(self.program),
        }
    }
}

/// The number of programs for macros that are being built around this process.
fn depth() -> u32 {
    let depth = std::env::var("BADC_PM_DEPTH").ok();
    depth.and_then(|depth| depth.parse().ok()).unwrap_or(0)
}

fn static_libraries(dir: &Path) -> Vec<PathBuf> {
    let extension = if cfg!(windows) { "lib" } else { "a" };
    let is_library = |path: &PathBuf| {
        let found = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension));
        found && path.is_file()
    };
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|e| e.path()).filter(is_library).collect()
}

/// The source of the program that runs `macros`. A request has the lengths of the name of the
/// function, of the arguments, and of the item, and then these texts; the answer is the length
/// of the expansion and its text.
fn program_source(krate: &str, macros: &[ProcMacro]) -> String {
    let mut arms = String::new();
    for ProcMacro { function, kind, .. } in macros {
        let args = match kind {
            MacroKind::Attr => "args, item",
            MacroKind::Bang | MacroKind::Derive => "args",
        };
        arms += &format!("        \"{function}\" => {krate}::{function}({args}),\n");
    }
    format!(
        "\
fn text(len: usize) -> String {{
    let mut bytes = vec![0u8; len];
    std::io::Read::read_exact(&mut std::io::stdin(), &mut bytes).unwrap();
    String::from_utf8(bytes).unwrap()
}}

fn tokens(len: usize) -> proc_macro::TokenStream {{
    proc_macro::TokenStream::from_str_unchecked(&text(len))
}}

fn main() {{
    proc_macro::__set_available(true);
    let mut head = [0u8; 24];
    while std::io::Read::read_exact(&mut std::io::stdin(), &mut head).is_ok() {{
        let len = |i: usize| u64::from_le_bytes(head[i..i + 8].try_into().unwrap()) as usize;
        let name = text(len(0));
        let args = tokens(len(8));
        let item = tokens(len(16));
        let expansion = match name.as_str() {{
{arms}            _ => panic!(\"no such macro\"),
        }};
        let expansion = expansion.to_string();
        let mut answer = (expansion.len() as u64).to_le_bytes().to_vec();
        answer.extend_from_slice(expansion.as_bytes());
        std::io::Write::write_all(&mut std::io::stdout(), &answer).unwrap();
        std::io::Write::flush(&mut std::io::stdout()).unwrap();
    }}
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
    running: RefCell<BTreeMap<String, Runner>>,
    /// The number of expansions.
    pub(super) count: Cell<usize>,
}

impl<'a> Runners<'a> {
    pub(super) fn new(macros: &'a ProcMacros<'a>, env: Vec<(&'a str, &'a str)>) -> Self {
        Self {
            macros,
            env,
            running: RefCell::default(),
            count: Cell::new(0),
        }
    }

    pub(super) fn expand(
        &self,
        mac: &ProcMacro,
        args: &str,
        item: Option<&str>,
    ) -> Result<String, String> {
        self.count.set(self.count.get() + 1);
        let mut running = self.running.borrow_mut();
        let mut runner = match running.remove(&mac.krate) {
            Some(runner) => runner,
            None => Runner::start(&self.macros.program(&mac.krate)?, &self.env)
                .map_err(|e| format!("cannot start its program: {e}"))?,
        };
        match runner.request(&mac.function, args, item.unwrap_or_default()) {
            Ok(expansion) => {
                running.insert(mac.krate.clone(), runner);
                Ok(expansion)
            }
            Err(e) => Err(runner.end(&e)),
        }
    }
}

struct Runner {
    child: Child,
    answers: ChildStdout,
    /// What the program prints on its standard error.
    messages: Option<JoinHandle<Vec<u8>>>,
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
            child,
            answers,
            messages: Some(messages),
        })
    }

    fn request(&mut self, name: &str, args: &str, item: &str) -> std::io::Result<String> {
        let input = self
            .child
            .stdin
            .as_mut()
            .ok_or(std::io::ErrorKind::BrokenPipe)?;
        let texts = [name, args, item];
        let mut request: Vec<u8> = Vec::new();
        for text in texts {
            request.extend((text.len() as u64).to_le_bytes());
        }
        for text in texts {
            request.extend(text.as_bytes());
        }
        input.write_all(&request)?;
        input.flush()?;
        let mut len = [0; 8];
        self.answers.read_exact(&mut len)?;
        let mut expansion = Vec::new();
        let len = u64::from_le_bytes(len);
        (&mut self.answers).take(len).read_to_end(&mut expansion)?;
        if expansion.len() as u64 != len {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        String::from_utf8(expansion).map_err(|_| std::io::ErrorKind::InvalidData.into())
    }

    /// Why the program ended without an answer.
    fn end(mut self, error: &std::io::Error) -> String {
        let messages = self.finish();
        let messages = String::from_utf8_lossy(&messages);
        match messages.trim() {
            "" => format!("its program failed: {error}"),
            text => format!("its program failed:\n{text}"),
        }
    }

    fn finish(&mut self) -> Vec<u8> {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
        let messages = self.messages.take().map(JoinHandle::join);
        messages.and_then(Result::ok).unwrap_or_default()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        // What the macros have printed is for the user.
        let _ = std::io::stderr().write_all(&self.finish());
    }
}
