//! Rust programs with the output or the error that they have to give, by topics in `tests/rust`.
//!
//! A case is `== name`, the program, and `-- prints` with the output, or `-- error` with the
//! line, the column, and the start of the message of the first error. With
//! `BADC_RUST_REFERENCE=<rustc>` the reference compiler is checked instead of badc.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

mod common;
use common::TempDir;

const TIME_LIMIT: Duration = Duration::from_secs(60);

enum Expected {
    Prints(String),
    Error(String),
}

struct Case {
    name: String,
    program: String,
    expected: Expected,
}

fn case(text: &str) -> Case {
    let (name, rest) = text.split_once('\n').expect("a name");
    let (program, expected) = rest.split_once("\n-- ").expect("an expectation");
    let (kind, text) = expected.split_once('\n').unwrap_or((expected, ""));
    let text = text.trim_end().to_string();
    Case {
        name: name.to_string(),
        program: format!("{program}\n"),
        expected: match kind {
            "prints" => Expected::Prints(text),
            "error" => Expected::Error(text),
            _ => panic!("{name}: unknown expectation `{kind}`"),
        },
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
    let mut child = command.stderr(Stdio::piped()).spawn().expect("a program");
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let (out, err) = (read(out.unwrap()), read(err.unwrap()));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("a status") {
            break status;
        }
        if start.elapsed() > TIME_LIMIT {
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    (status.success(), out.join().unwrap(), err.join().unwrap())
}

/// The compilers to check: badc without and with optimization, or the reference compiler.
fn compilers() -> Vec<Command> {
    if let Some(reference) = std::env::var_os("BADC_RUST_REFERENCE") {
        let mut rustc = Command::new(reference);
        rustc.args(["--edition", "2024", "-A", "warnings"]);
        return vec![rustc];
    }
    let badc = |flags: &[&str]| {
        let mut badc = Command::new(env!("CARGO_BIN_EXE_badc"));
        badc.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
        // TODO: remove the variable when the new type checker is the default.
        badc.env("BADC_RUST_NEXT", "1").args(flags);
        badc
    };
    vec![badc(&[]), badc(&["-O", "--verify-ssa"])]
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
    let place = lines.find_map(|l| l.trim_start().strip_prefix("--> "))?;
    Some(format!("{} {message}", place.strip_prefix(&source)?))
}

/// What is wrong with the case, if anything is.
fn check(case: &Case, dir: &Path, number: usize) -> Result<(), String> {
    let source = dir.join(format!("case{number}.rs"));
    let program = dir.join(format!("case{number}{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&source, &case.program).unwrap();
    for mut compiler in compilers() {
        let (ok, _, messages) = run(compiler.arg("-o").arg(&program).arg(&source));
        match &case.expected {
            Expected::Error(want) => {
                let found = first_error(&messages, &source);
                if !found.as_ref().is_some_and(|f| f.starts_with(want)) {
                    let found = found.unwrap_or(messages);
                    return Err(format!("expected the error\n  {want}\nfound\n  {found}"));
                }
            }
            Expected::Prints(_) if !ok => return Err(messages),
            Expected::Prints(want) => {
                let (ok, output, messages) = run(&mut Command::new(&program));
                if !ok || output.trim_end() != want {
                    return Err(format!("expected\n{want}\nfound\n{output}{messages}"));
                }
            }
        }
    }
    Ok(())
}

fn check_topic(topic: &str, text: &str) {
    let dir = TempDir::new(&format!("badc-rust-{topic}"));
    let cases: Vec<Case> = text
        .split("\n== ")
        .map(|c| case(c.trim_start_matches("== ")))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(4));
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
    )*};
}

topics!(bounds constants declarations opaque_types);
