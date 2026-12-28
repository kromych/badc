/// The program that `--test` makes of a crate.
pub mod __testing {
    use crate::any::Any;
    use crate::fs::File;
    use crate::io::{self, IsTerminal, Write};
    use crate::mem;
    use crate::num::NonZero;
    use crate::panic::{self, AssertUnwindSafe, PanicHookInfo};
    use crate::process::ExitCode;
    use crate::sync::mpsc::{self, Sender};
    use crate::sync::{Arc, Mutex, PoisonError};
    use crate::thread::{self, JoinHandle};
    use crate::time::{Duration, Instant};
    use crate::vec;
    use crate::{env, format};

    #[derive(Clone, Copy)]
    pub enum Ignore {
        No,
        Yes,
        Because(&'static str),
    }

    #[derive(Clone, Copy)]
    pub enum ShouldPanic {
        No,
        Yes,
        /// With a message that contains the text.
        With(&'static str),
    }

    #[derive(Clone, Copy)]
    pub struct Test {
        pub name: &'static str,
        pub location: &'static str,
        pub ignore: Ignore,
        pub should_panic: ShouldPanic,
        pub run: fn() -> ExitCode,
    }

    const FAILED: u8 = 101;
    const PATIENCE: Duration = Duration::from_secs(60);

    pub fn main(tests: &[Test]) -> ExitCode {
        let args: Vec<String> = env::args().collect();
        match run(&args, tests) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(FAILED),
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::from(FAILED)
            }
        }
    }

    fn run(args: &[String], tests: &[Test]) -> Result<bool, String> {
        let (program, args) = args.split_first().map_or(("...", args), |(p, args)| (&**p, args));
        let given = Given::parse(args)?;
        if given.has("help") {
            println!("Usage: {program} [OPTIONS] [FILTERS...]{USAGE}");
            return Ok(true);
        }
        let options = Options::new(given)?;
        let mut selected: Vec<Test> = tests.iter().filter(|t| options.selects(t)).copied().collect();
        if options.ignored != Ignored::Skipped {
            selected.iter_mut().for_each(|t| t.ignore = Ignore::No);
        }
        let written = match options.lists {
            true => list(&options, &selected).map(|()| true),
            false => {
                if options.captures {
                    show_captured_before_aborting();
                }
                run_all(&options, &selected, tests.len() - selected.len())
            }
        };
        written.map_err(|e| format!("io error when listing tests: {e:?}"))
    }

    // The options.

    #[derive(Clone, Copy, PartialEq)]
    enum Takes {
        Nothing,
        Value,
        /// The last one counts, or all of them.
        Values,
    }

    /// The options by their short and long names.
    const OPTIONS: [(&str, &str, Takes); 24] = [
        ("", "include-ignored", Takes::Nothing),
        ("", "ignored", Takes::Nothing),
        ("", "force-run-in-process", Takes::Nothing),
        ("", "exclude-should-panic", Takes::Nothing),
        ("", "test", Takes::Nothing),
        ("", "bench", Takes::Nothing),
        ("", "list", Takes::Nothing),
        ("", "fail-fast", Takes::Nothing),
        ("h", "help", Takes::Nothing),
        ("", "logfile", Takes::Value),
        ("", "no-capture", Takes::Nothing),
        ("", "test-threads", Takes::Values),
        ("", "skip", Takes::Values),
        ("q", "quiet", Takes::Nothing),
        ("", "exact", Takes::Nothing),
        ("", "color", Takes::Values),
        ("", "format", Takes::Value),
        ("", "show-output", Takes::Nothing),
        ("Z", "", Takes::Value),
        ("", "report-time", Takes::Nothing),
        ("", "ensure-time", Takes::Nothing),
        ("", "shuffle", Takes::Nothing),
        ("", "shuffle-seed", Takes::Value),
        ("", "nocapture", Takes::Nothing),
    ];

    /// Those that need `-Z unstable-options`, which only a nightly compiler's programs have.
    const UNSTABLE: [&str; 7] = [
        "force-run-in-process",
        "exclude-should-panic",
        "fail-fast",
        "report-time",
        "ensure-time",
        "shuffle",
        "shuffle-seed",
    ];

    const USAGE: &str = "

Options:
        --include-ignored
                        Run ignored and not ignored tests
        --ignored       Run only ignored tests
        --test          Run tests and not benchmarks
        --bench         Run benchmarks instead of tests
        --list          List all tests and benchmarks
    -h, --help          Display this message
        --logfile PATH  Write logs to the specified file (deprecated)
        --no-capture    don't capture stdout/stderr of each task, allow
                        printing directly
        --test-threads n_threads
                        Number of threads used for running tests in parallel
        --skip FILTER   Skip tests whose names contain FILTER (this flag can
                        be used multiple times)
    -q, --quiet         Display one character per test instead of one line.
                        Alias to --format=terse
        --exact         Exactly match filters rather than by substring
        --color auto|always|never
                        Configure coloring of output:
                        auto = colorize if stdout is a tty and tests are run
                        on serially (default);
                        always = always colorize output;
                        never = never colorize output;
        --format pretty|terse
                        Configure formatting of output:
                        pretty = Print verbose output;
                        terse = Display one character per test;
        --show-output   Show captured stdout of successful tests

The FILTER string is tested against the name of all tests, and only those
tests whose names contain the filter are run. Multiple filter strings may
be passed, which will run all tests matching any of the filters.

By default, all tests are run in parallel. This can be altered with the
--test-threads flag when running tests (set it to 1).

All tests have their standard output and standard error captured by default.
This can be overridden with the --no-capture flag.";

    /// The arguments of the program, as `getopts` reads them.
    struct Given {
        /// The values of each of `OPTIONS`, empty ones if it takes none.
        values: Vec<Vec<String>>,
        free: Vec<String>,
    }

    fn option_named(name: &str) -> Result<usize, String> {
        let at = OPTIONS.iter().position(|(short, long, _)| [*short, *long].contains(&name));
        at.filter(|_| !name.is_empty()).ok_or_else(|| format!("Unrecognized option: '{name}'"))
    }

    impl Given {
        fn parse(args: &[String]) -> Result<Given, String> {
            let mut given = Given { values: vec![Vec::new(); OPTIONS.len()], free: Vec::new() };
            let mut args = args.iter();
            while let Some(arg) = args.next() {
                if arg == "--" {
                    given.free.extend(args.cloned());
                    break;
                }
                // The options in the argument, and a value for the last one.
                let mut names = Vec::new();
                let mut value = None;
                if let Some(long) = arg.strip_prefix("--") {
                    let (name, rest) = match long.split_once('=') {
                        Some((name, rest)) => (name, Some(rest)),
                        None => (long, None),
                    };
                    names.push((name, option_named(name)?));
                    value = rest;
                } else if let Some(letters) = arg.strip_prefix('-').filter(|s| !s.is_empty()) {
                    for (start, c) in letters.char_indices() {
                        let (name, rest) = letters[start..].split_at(c.len_utf8());
                        let option = option_named(name)?;
                        names.push((name, option));
                        if OPTIONS[option].2 != Takes::Nothing && !rest.is_empty() {
                            value = Some(rest);
                            break;
                        }
                    }
                } else {
                    given.free.push(arg.clone());
                }
                let last = names.len().wrapping_sub(1);
                for (i, (name, option)) in names.into_iter().enumerate() {
                    let value = value.filter(|_| i == last);
                    let value = match (OPTIONS[option].2, value) {
                        (Takes::Nothing, None) => String::new(),
                        (Takes::Nothing, Some(_)) => {
                            return Err(format!("Option '{name}' does not take an argument"));
                        }
                        (_, Some(value)) => String::from(value),
                        (_, None) => match args.next() {
                            Some(value) => value.clone(),
                            None => return Err(format!("Argument to option '{name}' missing")),
                        },
                    };
                    given.values[option].push(value);
                }
            }
            for ((short, long, takes), values) in OPTIONS.iter().zip(&given.values) {
                if *takes != Takes::Values && values.len() > 1 {
                    let name = if long.is_empty() { short } else { long };
                    return Err(format!("Option '{name}' given more than once"));
                }
            }
            Ok(given)
        }

        fn of(&self, name: &str) -> &[String] {
            option_named(name).map_or(&[], |option| &self.values[option])
        }
        fn has(&self, name: &str) -> bool {
            !self.of(name).is_empty()
        }
        fn last(&self, name: &str) -> Option<&str> {
            self.of(name).last().map(String::as_str)
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Ignored {
        Skipped,
        Included,
        Only,
    }

    struct Options {
        lists: bool,
        filters: Vec<String>,
        skip: Vec<String>,
        is_exact: bool,
        ignored: Ignored,
        runs_tests: bool,
        captures: bool,
        shows_output: bool,
        has_color: bool,
        is_terse: bool,
        threads: Option<usize>,
        log: Option<String>,
    }

    impl Options {
        fn new(given: Given) -> Result<Options, String> {
            if given.has("Z") {
                return Err("the option `Z` is only accepted on the nightly compiler".into());
            }
            if let Some(name) = UNSTABLE.into_iter().find(|name| given.has(name)) {
                let kind = if name == "shuffle-seed" { "option" } else { "flag" };
                return Err(format!(
                    "The \"{name}\" {kind} is only accepted on the nightly compiler with \
                     -Z unstable-options"
                ));
            }
            let ignored = match (given.has("include-ignored"), given.has("ignored")) {
                (true, true) => {
                    let message =
                        "the options --include-ignored and --ignored are mutually exclusive";
                    return Err(message.into());
                }
                (true, false) => Ignored::Included,
                (false, true) => Ignored::Only,
                (false, false) => Ignored::Skipped,
            };
            let captures = !given.has("no-capture")
                && !given.has("nocapture")
                && env::var("RUST_TEST_NOCAPTURE").map_or(true, |v| v == "0");
            let mut threads = None;
            for text in given.of("test-threads") {
                threads = match text.parse::<usize>() {
                    Ok(0) => return Err("argument for --test-threads must not be 0".into()),
                    Ok(n) => Some(n),
                    Err(e) => {
                        return Err(format!(
                            "argument for --test-threads must be a number > 0 (error: {e})"
                        ));
                    }
                };
            }
            let mut has_color = captures && io::stdout().is_terminal();
            for text in given.of("color") {
                has_color = match text.as_str() {
                    "auto" => captures && io::stdout().is_terminal(),
                    "always" => true,
                    "never" => false,
                    text => {
                        return Err(format!(
                            "argument for --color must be auto, always, or never (was {text})"
                        ));
                    }
                };
            }
            let knows_colors = env::var("TERM").map_or(cfg!(windows), |term| term != "dumb");
            let is_terse = match given.last("format") {
                None => given.has("quiet"),
                Some("pretty") => false,
                Some("terse") => true,
                Some(format @ ("json" | "junit")) => {
                    return Err(format!(
                        "The \"{format}\" format is only accepted on the nightly compiler with \
                         -Z unstable-options"
                    ));
                }
                Some(format) => {
                    return Err(format!(
                        "argument for --format must be pretty, terse, json or junit (was {format})"
                    ));
                }
            };
            if given.has("logfile") {
                eprint!("warning: `--logfile` is deprecated");
            }
            Ok(Options {
                lists: given.has("list"),
                skip: given.of("skip").to_vec(),
                is_exact: given.has("exact"),
                ignored,
                runs_tests: !given.has("bench") || given.has("test"),
                captures,
                shows_output: given.has("show-output"),
                has_color: has_color && knows_colors,
                is_terse,
                threads,
                log: given.last("logfile").map(String::from),
                filters: given.free,
            })
        }

        fn selects(&self, test: &Test) -> bool {
            let matches = |filter: &String| match self.is_exact {
                true => test.name == filter,
                false => test.name.contains(&**filter),
            };
            (self.filters.is_empty() || self.filters.iter().any(matches))
                && !self.skip.iter().any(matches)
                && (self.ignored != Ignored::Only || !matches!(test.ignore, Ignore::No))
        }
    }

    // The output.

    #[derive(Clone, Copy)]
    enum Color {
        Red = 31,
        Green = 32,
        Yellow = 33,
    }

    struct Console {
        out: io::Stdout,
        log: Option<File>,
        has_color: bool,
        is_terse: bool,
    }

    fn list(options: &Options, tests: &[Test]) -> io::Result<()> {
        let mut console = Console::new(options)?;
        for test in tests {
            console.text(format!("{}: test\n", test.name))?;
            console.log(|| format!("test {}\n", test.name))?;
        }
        if options.is_terse {
            return Ok(());
        }
        let (blank, plural) = match tests.len() {
            0 => ("", "s"),
            1 => ("\n", ""),
            _ => ("\n", "s"),
        };
        console.text(format!("{blank}{} test{plural}, 0 benchmarks\n", tests.len()))
    }

    impl Console {
        fn new(options: &Options) -> io::Result<Console> {
            let log = options.log.as_ref().map(File::create).transpose()?;
            let &Options { has_color, is_terse, .. } = options;
            Ok(Console { out: io::stdout(), log, has_color, is_terse })
        }
        fn text(&mut self, text: impl AsRef<str>) -> io::Result<()> {
            self.out.write_all(text.as_ref().as_bytes())?;
            self.out.flush()
        }
        fn colored(&mut self, word: &str, color: Color) -> io::Result<()> {
            match self.has_color {
                true => self.text(format!("\x1b[{}m{word}\x1b(B\x1b[m", color as u8)),
                false => self.text(word),
            }
        }
        fn log(&mut self, line: impl FnOnce() -> String) -> io::Result<()> {
            match &mut self.log {
                Some(log) => log.write_all(line().as_bytes()),
                None => Ok(()),
            }
        }
        fn name(&mut self, test: &Test) -> io::Result<()> {
            let panics = match (test.ignore, test.should_panic) {
                (Ignore::No, ShouldPanic::Yes | ShouldPanic::With(_)) => " - should panic",
                _ => "",
            };
            self.text(format!("test {}{panics} ... ", test.name))
        }
        /// The outputs of tests, and then their names.
        fn outputs(&mut self, title: &str, tests: &[(&str, Vec<u8>)]) -> io::Result<()> {
            let title = format!("\n{title}:\n");
            self.text(&title)?;
            let mut outputs = String::new();
            for (name, output) in tests.iter().filter(|(_, output)| !output.is_empty()) {
                let output = String::from_utf8_lossy(output);
                outputs.push_str(&format!("---- {name} stdout ----\n{output}\n"));
            }
            if !outputs.is_empty() {
                self.text(format!("\n{outputs}"))?;
            }
            let mut names: Vec<&str> = tests.iter().map(|(name, _)| *name).collect();
            names.sort();
            names.into_iter().try_fold(self.text(&title)?, |(), name| {
                self.text(format!("    {name}\n"))
            })
        }
    }

    // The tests.

    enum Outcome {
        Passed,
        Failed,
        FailedBecause(String),
        Ignored,
    }

    /// The outcome of the test with the index `at`, and what the test wrote.
    struct Done {
        at: usize,
        outcome: Outcome,
        output: Vec<u8>,
    }

    struct Running {
        at: usize,
        /// When to say that the test takes long. `None` after that.
        patience: Option<Instant>,
        thread: Option<JoinHandle<()>>,
    }

    #[derive(Default)]
    struct Totals<'a> {
        passed: Vec<(&'a str, Vec<u8>)>,
        failed: Vec<(&'a str, Vec<u8>)>,
        ignored: usize,
        /// The results in the current line of the terse form.
        column: usize,
    }

    /// Whether no panic can be caught, so that a test that should panic cannot be judged.
    const ENDS_AT_PANIC: bool = cfg!(not(any(unix, windows)));

    fn default_threads() -> usize {
        match env::var("RUST_TEST_THREADS") {
            Ok(text) => match text.parse::<NonZero<usize>>() {
                Ok(n) => n.get(),
                Err(_) => panic!("RUST_TEST_THREADS is `{text}`, should be a positive integer."),
            },
            Err(_) => thread::available_parallelism().map_or(1, NonZero::get),
        }
    }

    fn run_all(options: &Options, tests: &[Test], filtered_out: usize) -> io::Result<bool> {
        let mut console = Console::new(options)?;
        let start = Instant::now();
        let threads = options.threads.unwrap_or_else(default_threads);
        let is_parallel = threads > 1;
        let plural = if tests.len() == 1 { "" } else { "s" };
        console.text(format!("\nrunning {} test{plural}\n", tests.len()))?;
        let mut totals = Totals::default();
        let (sender, results) = mpsc::channel();
        let mut waiting = tests.iter().enumerate();
        let mut running: Vec<Running> = Vec::new();
        loop {
            while running.len() < threads
                && let Some((at, test)) = waiting.next()
            {
                if !is_parallel && !console.is_terse {
                    console.name(test)?;
                }
                let is_ignored = !options.runs_tests
                    || !matches!(test.ignore, Ignore::No)
                    || ENDS_AT_PANIC && !matches!(test.should_panic, ShouldPanic::No);
                let thread = match is_ignored {
                    true => {
                        let _ = sender.send(Done {
                            at,
                            outcome: Outcome::Ignored,
                            output: Vec::new(),
                        });
                        None
                    }
                    false => start_test(at, *test, options.captures, &sender),
                };
                let patience = is_parallel.then(|| Instant::now() + PATIENCE);
                running.push(Running { at, patience, thread });
            }
            if running.is_empty() {
                break;
            }
            let mut done = loop {
                let Some(limit) = running.iter().filter_map(|r| r.patience).min() else {
                    break results.recv().unwrap();
                };
                let left = limit.saturating_duration_since(Instant::now());
                if let Ok(done) = results.recv_timeout(left) {
                    break done;
                }
                let now = Instant::now();
                for r in running.iter_mut().filter(|r| r.patience.is_some_and(|p| p <= now)) {
                    r.patience = None;
                    let (name, limit) = (tests[r.at].name, PATIENCE.as_secs());
                    console.text(format!(
                        "test {name} has been running for over {limit} seconds\n"
                    ))?;
                }
            };
            let of_done = running.iter().position(|r| r.at == done.at).unwrap();
            let thread = running.swap_remove(of_done).thread;
            if thread.is_some_and(|t| t.join().is_err()) && matches!(done.outcome, Outcome::Passed) {
                done.outcome = Outcome::FailedBecause("panicked after reporting success".into());
            }
            let test = &tests[done.at];
            if is_parallel && !console.is_terse {
                console.name(test)?;
            }
            totals.add(test, done, tests.len(), &mut console)?;
        }
        totals.finish(options, tests, filtered_out, start.elapsed(), &mut console)
    }

    impl<'a> Totals<'a> {
        fn count(&self) -> usize {
            self.passed.len() + self.failed.len() + self.ignored
        }

        fn add(
            &mut self,
            test: &Test,
            done: Done,
            total: usize,
            console: &mut Console,
        ) -> io::Result<()> {
            let Done { outcome, mut output, .. } = done;
            let reason = match test.ignore {
                Ignore::Because(reason) => Some(reason),
                _ => None,
            };
            console.log(|| {
                let result = match (&outcome, reason) {
                    (Outcome::Passed, _) => String::from("ok"),
                    (Outcome::Failed, _) => String::from("failed"),
                    (Outcome::FailedBecause(message), _) => format!("failed: {message}"),
                    (Outcome::Ignored, Some(reason)) => format!("ignored: {reason}"),
                    (Outcome::Ignored, None) => String::from("ignored"),
                };
                format!("{result} {}\n", test.name)
            })?;
            let (sign, word, color) = match (&outcome, reason) {
                (Outcome::Passed, _) => (".", String::from("ok"), Color::Green),
                (Outcome::Ignored, None) => ("i", String::from("ignored"), Color::Yellow),
                (Outcome::Ignored, Some(reason)) => {
                    ("i", format!("ignored, {reason}"), Color::Yellow)
                }
                _ => ("", String::from("FAILED"), Color::Red),
            };
            if let Outcome::FailedBecause(message) = &outcome {
                output.extend_from_slice(format!("note: {message}").as_bytes());
            }
            // The terse form ends the line of signs before a failure.
            if console.is_terse && sign.is_empty() && self.column != 0 {
                self.end_line(total, console)?;
            }
            match outcome {
                Outcome::Passed => self.passed.push((test.name, output)),
                Outcome::Failed | Outcome::FailedBecause(_) => {
                    self.failed.push((test.name, output));
                }
                Outcome::Ignored => self.ignored += 1,
            }
            if !console.is_terse {
                console.colored(&word, color)?;
                console.text("\n")
            } else if sign.is_empty() {
                console.text(format!("{} --- ", test.name))?;
                console.colored(&word, color)?;
                console.text("\n")
            } else {
                console.colored(sign, color)?;
                self.column += 1;
                match self.column == 87 {
                    true => self.end_line(total, console),
                    false => Ok(()),
                }
            }
        }

        fn end_line(&mut self, total: usize, console: &mut Console) -> io::Result<()> {
            self.column = 0;
            console.text(format!(" {}/{total}\n", self.count()))
        }

        fn finish(
            self,
            options: &Options,
            tests: &[Test],
            filtered_out: usize,
            time: Duration,
            console: &mut Console,
        ) -> io::Result<bool> {
            if options.shows_output {
                console.outputs("successes", &self.passed)?;
            }
            let has_passed = self.failed.is_empty();
            if !has_passed {
                console.outputs("failures", &self.failed)?;
            }
            console.text("\ntest result: ")?;
            match has_passed {
                true => console.colored("ok", Color::Green)?,
                false => console.colored("FAILED", Color::Red)?,
            }
            console.text(format!(
                ". {} passed; {} failed; {} ignored; 0 measured; {filtered_out} filtered out; \
                 finished in {:.2}s\n\n",
                self.passed.len(),
                self.failed.len(),
                self.ignored,
                time.as_secs_f64(),
            ))?;
            if console.is_terse
                && let [Test { name, ignore: Ignore::Because(reason), .. }] = tests
                && self.ignored == 1
            {
                console.text(format!("test: {name}, ignore_message: {reason}\n\n"))?;
            }
            Ok(has_passed)
        }
    }

    /// Runs the test in a thread with its name, or here if there can be no more threads.
    fn start_test(
        at: usize,
        test: Test,
        captures: bool,
        sender: &Sender<Done>,
    ) -> Option<JoinHandle<()>> {
        let sender = sender.clone();
        let run = Arc::new(move || {
            let written = Arc::new(Mutex::new(Vec::new()));
            if captures {
                io::set_output_capture(Some(Arc::clone(&written)));
            }
            let run = || crate::backtrace::__rust_begin_short_backtrace(test.run);
            let result = panic::catch_unwind(AssertUnwindSafe(run));
            io::set_output_capture(None);
            let outcome = judge(&test, result);
            let output = mem::take(&mut *written.lock().unwrap_or_else(PoisonError::into_inner));
            let _ = sender.send(Done { at, outcome, output });
        });
        let theirs = Arc::clone(&run);
        match thread::Builder::new().name(test.name.into()).spawn(move || theirs()) {
            Ok(thread) => Some(thread),
            Err(e) => {
                use io::ErrorKind::{OutOfMemory, Unsupported, WouldBlock};
                // There is no room for another thread, as Unix or as Windows says it, or there
                // are none at all.
                if !matches!(e.kind(), WouldBlock | OutOfMemory | Unsupported) {
                    panic!("failed to spawn thread to run test: {e}");
                }
                run();
                None
            }
        }
    }

    fn judge(test: &Test, result: Result<ExitCode, Box<dyn Any + Send>>) -> Outcome {
        let (expected, payload) = match (test.should_panic, result) {
            (ShouldPanic::No, Ok(ExitCode::SUCCESS)) | (ShouldPanic::Yes, Err(_)) => {
                return Outcome::Passed;
            }
            (ShouldPanic::No, _) => return Outcome::Failed,
            (_, Ok(_)) => {
                let message = format!("test did not panic as expected at {}", test.location);
                return Outcome::FailedBecause(message);
            }
            (ShouldPanic::With(expected), Err(payload)) => (expected, payload),
        };
        let text = match payload.downcast_ref::<String>() {
            Some(text) => Some(&**text),
            None => payload.downcast_ref::<&'static str>().copied(),
        };
        match text {
            Some(text) if text.contains(expected) => Outcome::Passed,
            Some(text) => Outcome::FailedBecause(format!(
                "panic did not contain expected string\n      panic message: {text:?}\n \
                 expected substring: {expected:?}"
            )),
            None => Outcome::FailedBecause(format!(
                "expected panic with string value,\n found non-string value: `{:?}`\n     \
                 expected substring: {expected:?}",
                (*payload).type_id()
            )),
        }
    }

    /// A panic that ends the process shows what the thread wrote until then.
    fn show_captured_before_aborting() {
        let show = panic::take_hook();
        panic::set_hook(Box::new(move |info: &PanicHookInfo<'_>| {
            if (ENDS_AT_PANIC || !info.can_unwind())
                && let Some(written) = io::set_output_capture(None)
                && let Ok(written) = written.lock()
            {
                let mut out = io::stdout();
                let _ = out.write_all(&written).and_then(|()| out.flush());
            }
            show(info);
        }));
    }
}
