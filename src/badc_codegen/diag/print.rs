//! Rendering. Everything goes through [`core::fmt::Write`], so the
//! library, the `no_std` build and the CLI print identically.
//!
//! Every diagnostic ends with its code and its name, each in its own
//! bracket. A controllable one spells the name as gcc's `[-Wname]`
//! tail, byte for byte, so a tool matching `\[-W([\w-]+)\]` keeps
//! working; a hard one, which no option selects, spells it bare, as
//! `--explain` takes it.

use alloc::format;
use core::fmt;

use super::catalog::rows;
use super::code::{Class, Code, Level};
use super::message::{Diagnostic, Loc};

/// The word a diagnostic line carries, and the attribute it takes on a
/// terminal. Color keys on the level and the class, never on the text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Note,
}

/// Ends the colored run.
pub const RESET: &str = "\x1b[0m";

impl Severity {
    /// The order a scan over an already formatted line must try the
    /// words in: the first match wins, so a line naming two severities
    /// takes the one this order puts first.
    pub const SCAN_ORDER: [Severity; 4] = [
        Severity::Error,
        Severity::Warning,
        Severity::Info,
        Severity::Note,
    ];

    pub const fn of(level: Level, class: Class) -> Severity {
        match (class, level) {
            (Class::Note, _) => Severity::Note,
            (_, Level::Error) => Severity::Error,
            _ => Severity::Warning,
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
            Severity::Note => "note",
        }
    }

    pub const fn capitalized(self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Info => "Info",
            Severity::Note => "Note",
        }
    }

    pub const fn color(self) -> &'static str {
        match self {
            Severity::Error => "\x1b[1;31m",
            Severity::Warning => "\x1b[1;33m",
            Severity::Info => "\x1b[1;32m",
            Severity::Note => "\x1b[1;36m",
        }
    }
}

impl Diagnostic {
    pub fn render(&self, out: &mut impl fmt::Write, color: bool) -> fmt::Result {
        let severity = Severity::of(self.level, self.code.class());
        render_line(out, color, self.loc.as_ref(), severity, &self.text)?;
        // The code, then the name as a selector spells it: the `-W`
        // option where one applies, the bare name otherwise.
        write!(out, " [{}]", self.code)?;
        match self.code.class() {
            Class::Controllable => write!(out, " [-W{}]", self.code.name())?,
            Class::Hard | Class::Note => write!(out, " [{}]", self.code.name())?,
        }
        // The echoed source line follows the brackets.
        render_echo(out, self.source_line.as_deref(), self.loc.as_ref())?;
        for note in &self.notes {
            out.write_char('\n')?;
            render_line(out, color, note.loc.as_ref(), Severity::Note, &note.text)?;
            render_echo(out, note.source_line.as_deref(), note.loc.as_ref())?;
        }
        Ok(())
    }
}

/// The echoed `source` line, and a caret with tildes under the columns
/// `loc` covers. A tab before the caret stays a tab, so the caret lines up.
fn render_echo(out: &mut impl fmt::Write, source: Option<&str>, loc: Option<&Loc>) -> fmt::Result {
    let Some(source) = source else {
        return Ok(());
    };
    out.write_char('\n')?;
    out.write_str(source)?;
    let Some(cols) = loc.and_then(|l| l.columns) else {
        return Ok(());
    };
    let mut pad = (cols.start.saturating_sub(1) as usize).min(source.len());
    while !source.is_char_boundary(pad) {
        pad -= 1;
    }
    out.write_char('\n')?;
    for ch in source[..pad].chars() {
        out.write_char(if ch == '\t' { '\t' } else { ' ' })?;
    }
    let width = (cols.width as usize).clamp(1, source.len().saturating_sub(pad).max(1));
    out.write_char('^')?;
    for _ in 1..width {
        out.write_char('~')?;
    }
    Ok(())
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.render(f, false)
    }
}

fn render_line(
    out: &mut impl fmt::Write,
    color: bool,
    loc: Option<&Loc>,
    severity: Severity,
    text: &str,
) -> fmt::Result {
    if let Some(loc) = loc {
        write!(out, "{}:{}", loc.file, loc.line)?;
        if let Some(cols) = loc.columns {
            write!(out, ":{}", cols.start)?;
        }
        out.write_str(": ")?;
    }
    let text = crate::badc_codegen::mach_o_name::shown(text);
    if color {
        write!(
            out,
            "{}{}:{RESET} {text}",
            severity.color(),
            severity.word()
        )
    } else {
        write!(out, "{}: {text}", severity.word())
    }
}

const W_CODE: usize = 6;
const W_LEVEL: usize = 8;
const W_CLASS: usize = 13;
const W_GROUPS: usize = 18;
const W_STATUS: usize = 8;

/// The whole catalog, one row per line. This is what
/// `--list-diagnostics` prints and what `tests/diagnostics/catalog.txt`
/// pins, so a change to the contract is a visible diff.
pub fn list_catalog(out: &mut impl fmt::Write) -> fmt::Result {
    // The name column fits the longest name, so a separator of at least
    // two spaces keeps every column apart.
    let w_name = rows().map(|r| r.name.len()).max().unwrap_or(0) + 1;
    write_row(
        out,
        w_name,
        [
            "code",
            "name",
            "default",
            "class",
            "groups",
            "status",
            "description",
        ],
    )?;
    for row in rows() {
        write_row(
            out,
            w_name,
            [
                &format!("{}", row.code),
                row.name,
                row.default_level.as_str(),
                row.class.as_str(),
                &group_list(row.code),
                row.status.as_str(),
                row.description,
            ],
        )?;
    }
    Ok(())
}

fn write_row(out: &mut impl fmt::Write, w_name: usize, cells: [&str; 7]) -> fmt::Result {
    let [code, name, level, class, groups, status, description] = cells;
    writeln!(
        out,
        "{code:<W_CODE$} {name:<w_name$} {level:<W_LEVEL$} {class:<W_CLASS$} \
         {groups:<W_GROUPS$} {status:<W_STATUS$} {description}"
    )
}

/// One row in full, for `--explain`.
pub fn explain(out: &mut impl fmt::Write, code: Code) -> fmt::Result {
    let Some(row) = code.row() else {
        return Ok(());
    };
    writeln!(out, "{} {}", row.code, row.name)?;
    writeln!(out, "  description  {}", row.description)?;
    writeln!(out, "  default      {}", row.default_level.as_str())?;
    writeln!(out, "  class        {}", row.class.as_str())?;
    writeln!(out, "  groups       {}", group_list(code))?;
    writeln!(out, "  status       {}", row.status.as_str())?;
    if !row.aliases.is_empty() {
        writeln!(out, "  aliases      {}", row.aliases.join(", "))?;
    }
    Ok(())
}

fn group_list(code: Code) -> alloc::string::String {
    let groups = code.groups();
    if groups.is_empty() {
        return "-".into();
    }
    let mut out = alloc::string::String::new();
    for name in groups.names() {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(name);
    }
    out
}
