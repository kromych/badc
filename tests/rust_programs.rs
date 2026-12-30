//! Rust programs with the output or the error that they have to give, by topics in `tests/rust`.
//!
//! A case is `== name`, the program, and `-- prints` with the output, or `-- error` with the
//! line, the column, and the start of the message of the first error, or `*` for any place.
//! `-- errors` lists all lines with errors, each with one of its errors; the column and the
//! message can be `*`. The lines that begin with `note` have the notes of badc in their order,
//! with their places if they have any, or without a line for them none of the notes count.
//! `-- prints unlike rustc` and `-- errors unlike rustc` are for programs for which the
//! reference compiler has another result, against the Reference or against soundness.
//! `-- tests` and arguments stand before the output of the program that runs the tests of the
//! source, one at a time, without the times and the numbers of threads.
//! Other crates can come before the program: `-- crate name`, or `-- macros name` for one of
//! procedural macros, and the text of each, and then `-- program`. The edition is that of 2024
//! unless the name ends with `, edition <year>`; that of another crate is the one of the case
//! unless its name ends so. With `BADC_RUST_REFERENCE=<rustc>` the reference compiler is checked
//! instead of badc.
//! The programs that print something also run for `wasm32-wasi`, whose addresses have 32 bits.
//! `-- wasm prints` is the output there if it differs, and `-- wasm lacks <what>` says why a
//! program does not run there.

use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

mod common;
use common::TempDir;

/// What a program that hangs gets. A virtual machine on a busy host needs a minute for some.
const TIME_LIMIT: Duration = Duration::from_secs(300);

enum Expected {
    Prints(String),
    Error(String),
    /// The errors, and the notes.
    Errors(Vec<String>, Vec<String>),
    /// The arguments, and the output.
    Tests(String, String),
}

struct Crate {
    name: String,
    has_proc_macros: bool,
    edition: String,
    text: String,
}

/// What a program does as WebAssembly.
enum Wasm {
    /// The same as anywhere else.
    Same,
    Prints(String),
    /// It does not run for want of something.
    Lacks,
}

struct Case {
    name: String,
    /// The other crates. Each can use those before it.
    crates: Vec<Crate>,
    program: String,
    expected: Expected,
    wasm: Wasm,
    /// The reference compiler has another result.
    differs: bool,
}

const LATEST: &str = "2024";
const UNLIKE: &str = "unlike rustc";

/// A name without the edition at its end, and the edition.
fn split_edition(name: &str) -> (&str, Option<&str>) {
    let parts = name.rsplit_once(", edition ");
    parts.map_or((name, None), |(name, year)| (name, Some(year)))
}

fn case(text: &str) -> Case {
    let (name, rest) = text.split_once('\n').expect("a name");
    let (first, rest) = match rest.strip_prefix("-- ") {
        Some(rest) => (None, rest),
        None => {
            let (program, rest) = rest.split_once("\n-- ").expect("an expectation");
            (Some(program), rest)
        }
    };
    let (mut crates, mut program) = (Vec::new(), first.map(|text| format!("{text}\n")));
    let (_, edition) = split_edition(name);
    let mut expected = None;
    let mut wasm = Wasm::Same;
    let mut differs = false;
    for part in rest.split("\n-- ") {
        let (kind, text) = part.split_once('\n').unwrap_or((part, ""));
        match kind.split_once(' ').unwrap_or((kind, "")) {
            ("crate" | "macros", name) => {
                let (name, own) = split_edition(name);
                crates.push(Crate {
                    name: name.to_string(),
                    has_proc_macros: kind.starts_with("macros"),
                    edition: own.or(edition).unwrap_or(LATEST).to_string(),
                    text: format!("{text}\n"),
                });
            }
            ("program", _) => program = Some(format!("{text}\n")),
            ("prints", unlike) => {
                expected = Some(Expected::Prints(text.trim_end().to_string()));
                differs = unlike == UNLIKE;
            }
            ("wasm", "prints") => wasm = Wasm::Prints(text.trim_end().to_string()),
            ("wasm", lacks) if lacks.starts_with("lacks ") => wasm = Wasm::Lacks,
            ("error", _) => expected = Some(Expected::Error(text.trim_end().to_string())),
            ("errors", unlike) => {
                let lines = text.trim_end().lines();
                let is_note = |l: &&str| l.starts_with("note ");
                let (notes, errors): (Vec<&str>, Vec<&str>) = lines.partition(is_note);
                let owned = |lines: Vec<&str>| lines.into_iter().map(String::from).collect();
                expected = Some(Expected::Errors(owned(errors), owned(notes)));
                differs = unlike == UNLIKE;
            }
            ("tests", args) => {
                expected = Some(Expected::Tests(
                    args.to_string(),
                    text.trim_end().to_string(),
                ));
            }
            _ => panic!("{name}: unknown part `{kind}`"),
        }
    }
    Case {
        name: name.to_string(),
        crates,
        program: program.expect("a program"),
        expected: expected.expect("an expectation"),
        wasm,
        differs,
    }
}

fn read(mut from: impl Read + Send + 'static) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
    })
}

/// Whether the command succeeds, and what it writes to its output and to its error output.
fn run(command: &mut Command) -> (bool, String, String) {
    let command = command.stdin(Stdio::null()).stdout(Stdio::piped());
    let child = command.stderr(Stdio::piped()).spawn();
    let mut child = child.unwrap_or_else(|e| panic!("{command:?}: {e}"));
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let (out, err) = (read(out.unwrap()), read(err.unwrap()));
    let start = Instant::now();
    let mut is_late = false;
    let status = loop {
        if let Some(status) = child.try_wait().expect("a status") {
            break status;
        }
        if start.elapsed() > TIME_LIMIT {
            is_late = true;
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let (out, mut err) = (out.join().unwrap(), err.join().unwrap());
    if is_late {
        err += &format!("\nnot done after {TIME_LIMIT:?}");
    }
    (status.success(), out, err)
}

impl Case {
    fn edition(&self) -> &str {
        split_edition(&self.name).1.unwrap_or(LATEST)
    }
}

/// The reference compiler, if it is the one to check, with the features that are not stable.
fn reference() -> Option<Command> {
    let mut rustc = Command::new(std::env::var_os("BADC_RUST_REFERENCE")?);
    rustc.args(["-A", "warnings"]);
    rustc.env("RUSTC_BOOTSTRAP", "1");
    Some(rustc)
}

/// Whether the program has nothing to do with panics, so that it does the same if they abort.
fn knows_no_panics(case: &Case) -> bool {
    const WORDS: [&str; 6] = ["panic", "unwind", ".join()", "overflow", "exit(", "assert"];
    matches!(case.expected, Expected::Prints(_)) && !WORDS.iter().any(|w| case.program.contains(w))
}

/// The compilers for a case: badc without and with optimization, the latter also without
/// unwinding where that makes no difference, or the reference compiler.
fn compilers(case: &Case) -> Vec<Command> {
    if let Some(rustc) = reference() {
        return vec![rustc];
    }
    let badc = |flags: &[&str]| {
        let mut badc = Command::new(env!("CARGO_BIN_EXE_badc"));
        badc.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
        badc.args(flags);
        badc
    };
    let mut all = vec![badc(&[]), badc(&["-O", "--verify-ssa"])];
    if knows_no_panics(case) {
        all.push(badc(&["-O", "--verify-ssa", "--rust-panic=abort"]));
    }
    all
}

/// The place and the message of the first error: `path:1:2: error: message` of badc, or
/// `error[E0001]: message` and `--> path:1:2` of the reference compiler.
fn first_error(messages: &str, source: &Path) -> Option<String> {
    let source = format!("{}:", source.display());
    let mut lines = messages.lines();
    let first = lines.find(|l| l.starts_with("error") || l.starts_with(&source))?;
    if let Some(rest) = first.strip_prefix(&source) {
        return Some(rest.replacen(": error:", "", 1));
    }
    let message = first.split_once(": ")?.1;
    let mut own = lines.take_while(|l| !l.starts_with("error"));
    match own.find_map(|l| l.trim_start().strip_prefix("--> ")) {
        Some(place) => Some(format!("{} {message}", place.strip_prefix(&source)?)),
        // It is about the crate as a whole.
        None => Some(format!("- {message}")),
    }
}

/// All errors with a place in the source, in the same form.
fn all_errors(messages: &str, source: &Path) -> Vec<String> {
    let source = format!("{}:", source.display());
    let mut found = Vec::new();
    let mut message = None;
    for line in messages.lines() {
        if let Some((place, text)) = line
            .strip_prefix(&source)
            .and_then(|l| l.split_once(": error: "))
        {
            found.push(format!("{place} {text}"));
        } else if line.starts_with("error") {
            message = line.split_once(": ").map(|(_, text)| text);
        } else if let Some(place) = line.trim_start().strip_prefix("--> ")
            && let (Some(place), Some(text)) = (place.strip_prefix(&source), message.take())
        {
            found.push(format!("{place} {text}"));
        }
    }
    found
}

/// The notes, in the form `note 1:2 message`, or `note message` without a place.
fn all_notes(messages: &str, source: &Path) -> Vec<String> {
    let source = format!("{}:", source.display());
    let notes = messages.lines().filter_map(|line| {
        if let Some(message) = line.strip_prefix("note: ") {
            return Some(format!("note {message}"));
        }
        let (place, message) = line.strip_prefix(&source)?.split_once(": note: ")?;
        Some(format!("note {place} {message}"))
    });
    notes.collect()
}

/// The line, the column, and the message.
fn parts(error: &str) -> (&str, &str, &str) {
    let (place, message) = error.split_once(' ').unwrap_or((error, "*"));
    let (line, column) = place.split_once(':').unwrap_or((place, "*"));
    (line, column, message)
}

/// What differs between the errors that a program has to have and those that are found.
fn compare_errors(want: &[String], found: &[String]) -> Result<(), String> {
    let is_one = |want: &str, found: &str| {
        let (want, found) = (parts(want), parts(found));
        want.0 == found.0
            && (want.1 == "*" || want.1 == found.1)
            && (want.2 == "*" || found.2.starts_with(want.2))
    };
    let missing = want.iter().filter(|w| !found.iter().any(|f| is_one(w, f)));
    let missing = missing.map(|w| format!("  missing: {w}"));
    let is_wanted = |f: &&String| want.iter().any(|w| parts(w).0 == parts(f).0);
    let others = found.iter().filter(|f| !is_wanted(f));
    let others = others.map(|f| format!("  not expected: {f}"));
    let wrong: Vec<String> = missing.chain(others).collect();
    match wrong.is_empty() {
        true => Ok(()),
        false => Err(wrong.join("\n")),
    }
}

/// What a program of tests prints, without what differs from run to run.
fn without_times(output: &str, source: &Path) -> String {
    let output = output.replace(&source.display().to_string(), "program.rs");
    let mut lines = Vec::new();
    // The reference says at the first panic how to get backtraces.
    let is_note = |line: &&str| line.starts_with("note: run with `RUST_BACKTRACE=1`");
    for line in output.trim_end().lines().filter(|line| !is_note(line)) {
        let line = line
            .split_once("; finished in ")
            .map_or(line, |(line, _)| line);
        lines.push(match line.split_once(") panicked at ") {
            Some((thread, place)) => {
                let thread = thread
                    .rsplit_once(" (")
                    .map_or(thread, |(thread, _)| thread);
                format!("{thread} panicked at {place}")
            }
            None => line.to_string(),
        });
    }
    lines.join("\n")
}

/// Writes the other crates of a case and returns the arguments that name them. The reference
/// compiler takes them compiled.
fn other_crates(case: &Case, dir: &Path) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    if reference().is_some() {
        args.push(format!("-L{}", dir.display()));
    }
    // A crate can have the name of the program.
    let sources = dir.join("crates");
    if !case.crates.is_empty() {
        std::fs::create_dir(&sources).unwrap();
    }
    for krate in &case.crates {
        let name = &krate.name;
        let source = sources.join(format!("{name}.rs"));
        std::fs::write(&source, &krate.text).unwrap();
        let mut file = source.clone();
        if let Some(mut rustc) = reference() {
            let (kind, prefix, suffix) = match krate.has_proc_macros {
                true => ("proc-macro", DLL_PREFIX, DLL_SUFFIX),
                false => ("rlib", "lib", ".rlib"),
            };
            file = dir.join(format!("{prefix}{name}{suffix}"));
            rustc.args(["--edition", &krate.edition]);
            rustc.args(["-C", "metadata=dependency", "--cap-lints", "allow"]);
            rustc.args(["--crate-type", kind, "--crate-name", name, "-o"]);
            let (ok, _, messages) = run(rustc.arg(&file).arg(&source).args(&args));
            if !ok {
                return Err(messages);
            }
        }
        args.push("--extern".to_string());
        args.push(format!("{name}={}", file.display()));
        if reference().is_none() {
            args.push("--extern-edition".to_string());
            args.push(format!("{name}:{}", krate.edition));
        }
    }
    Ok(args)
}

/// Runs the WASI program `process.argv[1]` with the arguments that follow.
const NODE: &str = r#"
const { WASI } = require('node:wasi');
const [, file, ...args] = process.argv;
const wasi = new WASI({ version: 'preview1', args: [file, ...args], env: process.env,
    preopens: { '/': require('node:path').dirname(file) } });
const module = new WebAssembly.Module(require('node:fs').readFileSync(file));
wasi.start(new WebAssembly.Instance(module, wasi.getImportObject()));
"#;

/// What is wrong with the case as WebAssembly. A program is compiled once, with optimization if
/// the number of the case is even.
fn check_wasm(case: &Case, source: &Path, crates: &[String], number: usize) -> Result<(), String> {
    let (args, want) = match (&case.wasm, &case.expected) {
        (Wasm::Lacks, _) | (_, Expected::Error(_) | Expected::Errors(..)) => return Ok(()),
        (Wasm::Prints(want), Expected::Tests(args, _)) => (args.as_str(), want),
        (_, Expected::Tests(args, want)) => (args.as_str(), want),
        (Wasm::Prints(want), _) | (_, Expected::Prints(want)) => ("", want),
    };
    let tests = matches!(case.expected, Expected::Tests(..));
    let program = source.with_extension("wasm");
    let mut badc = Command::new(env!("CARGO_BIN_EXE_badc"));
    badc.arg("--target=wasm32-wasi");
    if number.is_multiple_of(2) {
        badc.args(["-O", "--verify-ssa"]);
    }
    badc.args(tests.then_some("--rust-test"));
    badc.args(crates).args(["--edition", case.edition(), "-o"]);
    let (ok, _, messages) = run(badc.arg(&program).arg(source));
    if !ok {
        return Err(format!("for WebAssembly: {messages}"));
    }
    let mut node = Command::new("node");
    node.args(["--no-warnings", "-e", NODE]).arg(&program);
    node.args(args.split_whitespace())
        .env("RUST_BACKTRACE", "0");
    let (ok, output, messages) = run(&mut node);
    let output = without_times(&output, source);
    match (ok || tests) && output == *want {
        true => Ok(()),
        false => Err(format!(
            "as WebAssembly: expected\n{want}\nfound\n{output}\n{messages}"
        )),
    }
}

/// Limits how many cases of all topics run at a time.
struct Turn;

static BUSY: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

impl Turn {
    fn take() -> Self {
        let limit = common::threads(2);
        let busy = BUSY.0.lock().unwrap();
        *BUSY.1.wait_while(busy, |busy| *busy >= limit).unwrap() += 1;
        Self
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *BUSY.0.lock().unwrap() -= 1;
        BUSY.1.notify_one();
    }
}

/// What is wrong with the case, if anything is.
fn check(case: &Case, dir: &Path, number: usize) -> Result<(), String> {
    if case.differs && reference().is_some() {
        return Ok(());
    }
    let _turn = Turn::take();
    let dir = dir.join(format!("case{number}"));
    std::fs::create_dir(&dir).unwrap();
    let source = dir.join("program.rs");
    let program = dir.join(format!("program{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&source, &case.program).unwrap();
    let crates = other_crates(case, &dir)?;
    for mut compiler in compilers(case) {
        compiler.args(&crates).args(["--edition", case.edition()]);
        if let Expected::Tests(..) = case.expected {
            compiler.arg(if reference().is_some() {
                "--test"
            } else {
                "--rust-test"
            });
        }
        compiler.arg("-o").arg(&program).arg(&source);
        let (ok, _, messages) = run(&mut compiler);
        match &case.expected {
            Expected::Error(want) => {
                let found = first_error(&messages, &source);
                let is_it = |found: &String| match (want.strip_prefix("* "), found.split_once(' '))
                {
                    (Some(want), Some((_, message))) => message.starts_with(want),
                    _ => found.starts_with(want),
                };
                if !found.as_ref().is_some_and(is_it) {
                    let found = found.unwrap_or(messages);
                    return Err(format!("expected the error\n  {want}\nfound\n  {found}"));
                }
            }
            Expected::Errors(want, notes) => {
                let errors = compare_errors(want, &all_errors(&messages, &source));
                errors.map_err(|e| format!("the errors differ\n{e}"))?;
                let found = all_notes(&messages, &source);
                if !notes.is_empty() && reference().is_none() && found != *notes {
                    let (want, found) = (notes.join("\n  "), found.join("\n  "));
                    return Err(format!("expected\n  {want}\nfound\n  {found}"));
                }
            }
            Expected::Prints(_) | Expected::Tests(..) if !ok => return Err(messages),
            Expected::Tests(args, want) => {
                let mut tests = Command::new(&program);
                tests
                    .args(["--test-threads", "1"])
                    .args(args.split_whitespace());
                tests.env("RUST_BACKTRACE", "0").env("TERM", "xterm");
                let (_, output, messages) = run(&mut tests);
                let output = without_times(&output, &source);
                if output != *want {
                    return Err(format!("expected\n{want}\nfound\n{output}\n{messages}"));
                }
            }
            Expected::Prints(want) => {
                let (ok, output, messages) = run(&mut Command::new(&program));
                if !ok || output.trim_end() != want {
                    return Err(format!("expected\n{want}\nfound\n{output}{messages}"));
                }
            }
        }
    }
    if reference().is_some() || !common::node_runs() {
        return Ok(());
    }
    check_wasm(case, &source, &crates, number)
}

fn check_topic(topic: &str, text: &str) {
    common::requires("node", common::node_runs());
    let dir = TempDir::new(&format!("badc-rust-{topic}"));
    let cases: Vec<Case> = text
        .split("\n== ")
        .map(|c| case(c.trim_start_matches("== ")))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = common::threads(4);
    let failures = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(case) = cases.get(number) else {
                        break;
                    };
                    if let Err(e) = check(case, &dir, number) {
                        let failure = format!("{topic}, {}: {e}", case.name);
                        failures.lock().unwrap().push(failure);
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    let (failed, all) = (failures.len(), cases.len());
    assert!(
        failed == 0,
        "{failed} of {all} cases:\n{}",
        failures.join("\n\n")
    );
}

macro_rules! topics {
    ($($topic:ident)*) => {$(
        #[test]
        fn $topic() {
            let text = include_str!(concat!("rust/", stringify!($topic), ".txt"));
            check_topic(stringify!($topic), text);
        }
    )*
        const TOPICS: &[&str] = &[$(stringify!($topic)),*];
    };
}

#[test]
fn every_file_is_a_topic() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rust");
    let files = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path());
    let names = files.map(|f| f.file_stem().unwrap().to_string_lossy().into_owned());
    let mut names: Vec<String> = names.collect();
    names.sort();
    assert_eq!(names, TOPICS);
}

topics!(assembly auto_traits borrows bounds closures constants crates declarations drops
    expressions function_types futures generics impls imports inference layouts library
    lifetimes limits macros moves names notes opaque_types panics patterns rules syntax testing threads
    tokens trait_objects unions unlike_rustc unsafety unwinding variadic well_formed);
