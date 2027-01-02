//! Options of the Rust frontend.

use badc::rust::span::Edition;

use super::{Args, ParseError, Parser, operand};

/// A flag, or a key with a value, that `cfg` predicates name.
type Cfg = (String, Option<String>);

#[derive(Clone, Debug, Default)]
pub(crate) struct RustOptions {
    /// `--rust-no-checks`: no bounds and division checks.
    pub(crate) no_checks: bool,
    /// Whether `debug_assertions` is set and integer overflow is checked. Without an option,
    /// that is so unless `-O` is given.
    pub(crate) debug_assertions: Option<bool>,
    /// Whether a panic ends the program without running destructors. Without an option the
    /// target decides.
    pub(crate) aborts: Option<bool>,
    /// `--rust-optimize-macros`: the programs of procedural macros are built with `-O`.
    pub(crate) optimize_macros: bool,
    /// `--rust-test`: the program runs the functions with `#[test]`.
    pub(crate) test: bool,
    pub(crate) cfgs: Vec<Cfg>,
    /// `--extern`: other crates and their root files.
    pub(crate) externs: Vec<(String, String)>,
    pub(crate) extern_cfgs: Vec<(String, Cfg)>,
    pub(crate) edition: Edition,
    pub(crate) extern_editions: Vec<(String, Edition)>,
    /// `--extern-crate-name`: the names of crates for themselves.
    pub(crate) extern_names: Vec<(String, String)>,
    /// `--extern-env`: a crate, and a variable for its `env!` with the value.
    pub(crate) extern_envs: Vec<(String, String, String)>,
    /// `--extern-dep`: a crate, the name that it uses, and the crate with that name. The first is
    /// empty for the crate to compile.
    pub(crate) extern_deps: Vec<(String, String, String)>,
    /// `--extern-deps`: the names of all other crates that the paths of a crate can begin with.
    /// Without it they are those of all `--extern` options.
    pub(crate) extern_lists: Vec<(String, Vec<String>)>,
    /// `--extern-link`: a crate, empty for the one to compile, and a library that it needs.
    pub(crate) extern_links: Vec<(String, String)>,
    /// `--extern-search`: a crate, as for a library, and a folder that has libraries of it.
    pub(crate) extern_searches: Vec<(String, String)>,
    pub(crate) crate_name: Option<String>,
    /// `--rust-runs-macros-of`: the program calls the functions of this procedural macro crate.
    pub(crate) runs_macros_of: Option<String>,
}

/// A name, or a name and a value, which can be in quotes.
fn cfg(spec: &str) -> Option<Cfg> {
    let (key, value) = match spec.split_once('=') {
        Some((key, value)) => {
            let quoted = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
            (key, Some(quoted.unwrap_or(value).into()))
        }
        None => (spec, None),
    };
    Some((badc::rust::cfg_name(key)?, value))
}

/// What has the meaning of rustc's option `arg` here. `next` is the argument behind it.
pub(super) fn own_name_of(arg: &str, next: Option<&str>) -> Option<&'static str> {
    let codegen = match arg.strip_prefix("-C") {
        Some("") => next,
        Some(joined) => Some(joined),
        None => match arg.strip_prefix("--codegen") {
            Some("") => next,
            rest => rest.and_then(|r| r.strip_prefix('=')),
        },
    };
    if let Some(codegen) = codegen {
        return match codegen.split_once('=').unwrap_or((codegen, "")) {
            ("opt-level", "0") => Some("`-O0`"),
            ("opt-level", _) => Some("`-O`"),
            ("debuginfo", _) => Some("`-g`"),
            ("panic", "unwind") => Some("`--rust-panic=unwind`"),
            ("panic", _) => Some("`--rust-panic=abort`"),
            ("debug-assertions", _) => Some("`--rust-debug-assertions`"),
            ("target-cpu", _) => Some("`-march=<cpu>`"),
            ("link-arg" | "link-args", _) => Some("`-Wl,<option>`"),
            _ => None,
        };
    }
    match arg.split_once('=').unwrap_or((arg, "")).0 {
        "--test" => Some("`--rust-test`"),
        "-V" => Some("`--version`"),
        "--out-dir" => Some("`-o <file>`"),
        "--crate-type" => Some("`-c` for an object, and `-shared` for a library"),
        "--emit" => Some("`-S` for assembly, `-c` for an object, and `-fsyntax-only` for a check"),
        _ => None,
    }
}

impl Parser {
    pub(super) fn rust_option(
        &mut self,
        arg: &str,
        iter: &mut Args<'_>,
    ) -> Result<bool, ParseError> {
        let rust = &mut self.front.rust;
        match arg {
            "--rust-checks" => rust.no_checks = false,
            "--rust-no-checks" => rust.no_checks = true,
            "--rust-debug-assertions" => rust.debug_assertions = Some(true),
            "--rust-no-debug-assertions" => rust.debug_assertions = Some(false),
            "--rust-panic=unwind" => rust.aborts = Some(false),
            "--rust-panic=abort" => rust.aborts = Some(true),
            "--rust-optimize-macros" => rust.optimize_macros = true,
            "--rust-test" => rust.test = true,
            _ => return self.rust_value_option(arg, iter),
        }
        Ok(true)
    }

    /// An option whose value follows it, or `=`.
    fn rust_value_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        let (name, joined) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (arg, None),
        };
        let form = match name {
            "--cfg" => "<flag> or <key>=<value>",
            "--edition" => "2015, 2018, 2021, or 2024",
            "--crate-name" | "--rust-runs-macros-of" => "a name",
            "--extern" => "<name>=<path>",
            "--extern-edition" => "<crate>:<edition>",
            "--extern-crate-name" => "<crate>:<name>",
            "--extern-cfg" => "<crate>:<cfg>",
            "--extern-env" => "<crate>:<name>=<value>",
            "--extern-dep" => "<crate>:<name>=<other>",
            "--extern-deps" => "<crate>:<name>,..",
            "--extern-link" => "<crate>:<library>",
            "--extern-search" => "<crate>:<folder>",
            _ => return Ok(false),
        };
        let missing = format!("badc: error: {name} requires {form}");
        let value = match joined {
            Some(value) => value.to_string(),
            None => operand(iter, &missing)?,
        };
        let wrong = || ParseError::diag(format!("{missing}, got `{value}`"));
        let rust = &mut self.front.rust;
        // `<left><separator><right>` with neither empty.
        let split = |text: &str, separator: char| {
            let (left, right) = text.split_once(separator)?;
            let (left, right) = (left.trim(), right.trim());
            let is_whole = !left.is_empty() && !right.is_empty();
            is_whole.then(|| (left.to_string(), right.to_string()))
        };
        match name {
            "--cfg" => rust.cfgs.push(cfg(&value).ok_or_else(wrong)?),
            "--edition" => rust.edition = Edition::named(&value).ok_or_else(wrong)?,
            "--crate-name" => rust.crate_name = Some(value),
            "--rust-runs-macros-of" => rust.runs_macros_of = Some(value),
            "--extern" => {
                let (krate, path) = split(&value, '=').ok_or_else(wrong)?;
                match rust.externs.iter().find(|(other, _)| *other == krate) {
                    None => rust.externs.push((krate, path)),
                    Some((_, other)) if *other == path => {}
                    Some((_, other)) => {
                        let message = "badc: error: --extern gives the crate";
                        let message =
                            format!("{message} `{krate}` twice, as `{other}` and `{path}`");
                        return Err(ParseError::diag(message));
                    }
                }
            }
            "--extern-edition" => {
                let (krate, year) = split(&value, ':').ok_or_else(wrong)?;
                let edition = Edition::named(&year).ok_or_else(wrong)?;
                rust.extern_editions.push((krate, edition));
            }
            "--extern-crate-name" => {
                rust.extern_names
                    .push(split(&value, ':').ok_or_else(wrong)?);
            }
            "--extern-cfg" => {
                let (krate, spec) = split(&value, ':').ok_or_else(wrong)?;
                rust.extern_cfgs
                    .push((krate, cfg(&spec).ok_or_else(wrong)?));
            }
            _ => {
                let (krate, rest) = value.split_once(':').ok_or_else(wrong)?;
                let krate = krate.trim().to_string();
                match name {
                    // The value of a variable can be empty.
                    "--extern-env" => {
                        let (key, text) = rest.split_once('=').ok_or_else(wrong)?;
                        let parts = (krate, key.trim().to_string(), text.to_string());
                        rust.extern_envs.push(parts);
                    }
                    "--extern-dep" => {
                        let (alias, other) = split(rest, '=').ok_or_else(wrong)?;
                        rust.extern_deps.push((krate, alias, other));
                    }
                    "--extern-link" => rust.extern_links.push((krate, rest.to_string())),
                    "--extern-search" if rest.is_empty() => return Err(wrong()),
                    "--extern-search" => rust.extern_searches.push((krate, rest.to_string())),
                    _ => {
                        let names = rest.split(',').filter(|name| !name.is_empty());
                        let names = names.map(String::from).collect();
                        rust.extern_lists.push((krate, names));
                    }
                }
            }
        }
        Ok(true)
    }
}
