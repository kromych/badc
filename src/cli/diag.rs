use std::io::IsTerminal;
use std::sync::atomic::{AtomicU8, Ordering};

/// `-fdiagnostics-color`'s choice: 0 when stderr being a terminal decides,
/// 1 always, 2 never.
static COLOR: AtomicU8 = AtomicU8::new(0);

/// Color diagnostics always (`Some(true)`), never, or when stderr is a
/// terminal (`None`), as `-fdiagnostics-color=always|never|auto` selects.
pub(crate) fn set_color(always: Option<bool>) {
    COLOR.store(
        always.map_or(0, |a| if a { 1 } else { 2 }),
        Ordering::Relaxed,
    );
}

/// Whether diagnostics are colored under the choice `set_color` takes.
pub(crate) fn resolve_color(choice: Option<bool>) -> bool {
    choice.unwrap_or_else(|| std::io::stderr().is_terminal())
}

/// Whether diagnostics are colored.
pub(crate) fn color_diagnostics() -> bool {
    resolve_color(match COLOR.load(Ordering::Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    })
}

/// Print `msg` to stderr through `colorize_diagnostic`. Use for any
/// user-visible error or warning the CLI emits -- it's a no-op for
/// messages that don't look like a diagnostic, so plain "badc: file not
/// found" lines pass through unchanged.
pub(crate) fn eprint_diagnostic(msg: impl core::fmt::Display) {
    let s = msg.to_string();
    eprintln!("{}", colorize_diagnostic(&s, color_diagnostics()));
}

/// Add ANSI color around the severity word (`warning:`, `error:`,
/// `info:` / `note:`) inside a diagnostic line. Accepts either the GNU
/// shape `<file>:<line>: warning: <msg>` or any line whose severity
/// word is followed by a colon and a space; the rest stays untouched.
/// Falls through unchanged when stderr isn't a TTY so build logs stay
/// greppable.
///
/// This scans text because most sites still build their message as a
/// string. A [`badc::diag::Diagnostic`] carries its level and renders
/// its own color, so a migrated site does not pass through here.
pub(crate) fn colorize_diagnostic(line: &str, is_tty: bool) -> std::borrow::Cow<'_, str> {
    if !is_tty {
        return std::borrow::Cow::Borrowed(line);
    }
    if line.contains('\n') {
        return std::borrow::Cow::Owned(
            line.split('\n')
                .map(|l| colorize_diagnostic(l, is_tty))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    // After the `<file>:<line>: ` anchor, or at the front for a
    // severity-first line. The severity words are an allow-list so a
    // user-supplied identifier containing `:` is not re-colored.
    for severity in badc::diag::Severity::SCAN_ORDER {
        for word in [severity.word(), severity.capitalized()] {
            let color = severity.color();
            let reset = badc::diag::RESET;
            let needle = format!(" {word}: ");
            if let Some(pos) = line.find(&needle) {
                let prefix = &line[..pos + 1];
                let rest = &line[pos + needle.len()..];
                return std::borrow::Cow::Owned(format!("{prefix}{color}{word}:{reset} {rest}"));
            }
            let head = format!("{word}: ");
            if let Some(rest) = line.strip_prefix(&head) {
                return std::borrow::Cow::Owned(format!("{color}{word}:{reset} {rest}"));
            }
        }
    }
    std::borrow::Cow::Borrowed(line)
}

/// One diagnostic as this driver prints it: its own color when stderr
/// is a terminal, keyed on the level rather than on a scan of the text.
pub(crate) fn rendered(diagnostic: &badc::diag::Diagnostic, tty: bool) -> String {
    let mut out = String::new();
    let _ = diagnostic.render(&mut out, tty);
    out
}

/// A failed phase's error as this driver prints it: one line per
/// diagnostic it carries, each colored by its own level, every line
/// under `prefix`. A runtime fault has one line, colored by its text.
pub(crate) fn error_lines(prefix: &str, e: &badc::C5Error, tty: bool) -> Vec<String> {
    match e {
        badc::C5Error::Compile(diagnostics) => diagnostics
            .iter()
            .map(|d| format!("{prefix}{}", rendered(d, tty)))
            .collect(),
        other => vec![colorize_diagnostic(&format!("{prefix}{other}"), tty).into_owned()],
    }
}

/// Print a failed phase's error to stderr, as [`error_lines`] renders it.
pub(crate) fn eprint_error(prefix: &str, e: &badc::C5Error) {
    for line in error_lines(prefix, e, color_diagnostics()) {
        eprintln!("{line}");
    }
}

/// Print a unit's diagnostics and report whether it may go on. A
/// warning raised to an error does not unwind at its site: the unit
/// parses whole and fails here, at the phase boundary.
pub(crate) fn report_unit_diagnostics(
    log: &mut TuLog,
    tty: bool,
    program: &badc::Program,
) -> Result<(), ()> {
    for line in &program.notes {
        log.diag(tty, line);
    }
    report_diagnostics(log, tty, &program.warnings)
}

/// Print a phase's cataloged diagnostics and report whether the unit may
/// go on: one at the error level fails it here, at the phase boundary, and
/// one a warning raised adds the `warnings treated as errors` note.
pub(crate) fn report_diagnostics(
    log: &mut TuLog,
    tty: bool,
    diagnostics: &[badc::diag::Diagnostic],
) -> Result<(), ()> {
    use badc::diag::Level;
    for d in diagnostics {
        log.raw(rendered(d, tty));
    }
    let error = |d: &&badc::diag::Diagnostic| d.level == Level::Error;
    let raised = |d: &&badc::diag::Diagnostic| d.code.default_level() != Level::Error;
    if diagnostics.iter().filter(error).any(|d| raised(&d)) {
        log.diag(tty, "badc: error: warnings treated as errors");
    }
    if diagnostics.iter().any(|d| error(&d)) {
        return Err(());
    }
    Ok(())
}

/// Print `diagnostics` to stderr now, as [`report_diagnostics`] records
/// them, and report whether none is at the error level.
#[cfg(any(
    feature = "hare",
    feature = "zig",
    feature = "fortran",
    feature = "c3",
    feature = "modula2"
))]
pub(crate) fn eprint_diagnostics(diagnostics: &[badc::diag::Diagnostic]) -> Result<(), ()> {
    let mut log = TuLog::default();
    let ok = report_diagnostics(&mut log, color_diagnostics(), diagnostics);
    log.flush();
    ok
}

/// Report each `-W` spelling that turns on a gcc or clang warning badc
/// does not implement.
pub(crate) fn report_unimplemented_warnings(sink: &mut badc::diag::Sink, spellings: &[String]) {
    for spelling in spellings {
        sink.emit(
            badc::diag::Code::UNIMPLEMENTED_WARNING_OPTION,
            None,
            format!(
                "`{spelling}` names a gcc or clang warning badc does not implement; \
                 it has no effect"
            ),
        );
    }
}

/// Per-translation-unit diagnostic buffer. Under `--jobs` workers
/// finish out of order, so each records its `info:` / warning / error
/// lines here and the driver replays them in source order: stderr stays
/// grouped per source and byte-identical to a sequential build. Lines
/// are stored pre-formatted (colorized where the sequential path
/// colorized) and replayed verbatim.
#[derive(Default)]
pub(crate) struct TuLog {
    lines: Vec<String>,
}

impl TuLog {
    /// Record a diagnostic line, colorized for a TTY exactly as
    /// `eprint_diagnostic` prints it.
    pub(crate) fn diag(&mut self, tty: bool, msg: impl core::fmt::Display) {
        self.lines
            .push(colorize_diagnostic(&msg.to_string(), tty).into_owned());
    }
    /// Record a line verbatim (the include trace prints uncolored).
    pub(crate) fn raw(&mut self, line: String) {
        self.lines.push(line);
    }
    /// Record a failed phase's error, one line per diagnostic.
    pub(crate) fn error(&mut self, tty: bool, prefix: &str, e: &badc::C5Error) {
        self.lines.extend(error_lines(prefix, e, tty));
    }
    /// Replay every recorded line to stderr.
    pub(crate) fn flush(&self) {
        for l in &self.lines {
            eprintln!("{l}");
        }
    }
}
