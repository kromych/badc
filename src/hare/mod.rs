//! Hare language frontend targeting badc's SSA middle end and native backends.

pub mod ast;
pub mod check;
pub mod error;
pub mod hir;
pub mod lex;
pub mod lower;
pub mod parse;
pub mod token;
pub mod typedef;
pub mod types;

#[cfg(test)]
mod tests;

pub use check::CheckOptions;
pub use error::{ErrorKind, HareError, HareResult, Loc};

use alloc::string::String;
use alloc::vec::Vec;

use crate::{Program, Target};
use ast::Unit;
use hir::HirUnit;
use parse::Parser;

/// Output of compiling a Hare module: a `badc` SSA [`Program`] plus `.td` typedefs.
#[derive(Debug, Clone)]
pub struct HareOutput {
    pub program: Program,
    pub typedefs: String,
}

/// A separator of the host's file paths: `/`, and on Windows `\` as well.
fn is_path_separator(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

fn strip_mod_path_prefix<'a>(path: &'a str, prefix: Option<&str>) -> &'a str {
    let Some(raw) = prefix else {
        return path;
    };
    if raw.is_empty() {
        return path;
    }
    let trimmed = raw.trim_end_matches(is_path_separator);
    let stripped = if trimmed.is_empty() {
        path.strip_prefix(is_path_separator)
    } else {
        path.strip_prefix(trimmed)
            .and_then(|r| r.strip_prefix(is_path_separator))
    };
    match stripped {
        Some(rest) if !rest.is_empty() => rest,
        _ => path,
    }
}

/// Parse and type-check one Hare module consisting of one or more `(path, source)` subunits.
pub fn parse_and_check(
    sources: &[(&str, &str)],
    opts: CheckOptions,
) -> HareResult<(HirUnit, String)> {
    let mut subunits = Vec::with_capacity(sources.len());
    let mut file_names = Vec::with_capacity(sources.len());
    let mut full_file_names = Vec::with_capacity(sources.len());
    for (i, (path, src)) in sources.iter().enumerate() {
        full_file_names.push(String::from(*path));
        let display = strip_mod_path_prefix(path, opts.mod_path.as_deref());
        file_names.push(String::from(display));
        let sub = Parser::new(src, i)
            .parse_subunit(i)
            .map_err(|e| e.with_file(display))?;
        subunits.push(sub);
    }
    let unit = Unit {
        ns: opts.ns.clone(),
        subunits,
    };
    let mut hir = check::check_unit(&unit, file_names, opts)?;
    hir.full_source_files = full_file_names;
    let td = typedef::emit_typedefs(&hir);
    Ok((hir, td))
}

/// Compile one Hare module (one or more `(path, source)` subunits) to a `badc` SSA [`Program`]
/// and `.td` typedefs ready for optimization, native codegen, JIT, or VM execution.
pub fn compile(sources: &[(&str, &str)], opts: CheckOptions) -> HareResult<HareOutput> {
    let target = opts.target;
    let (hir, typedefs) = parse_and_check(sources, opts)?;
    let program = lower::lower_unit(&hir, target);
    Ok(HareOutput { program, typedefs })
}

/// The program one Hare source compiles to for `target`.
pub fn compile_source(source: &str, target: Target) -> HareResult<Program> {
    let mut opts = CheckOptions::new(target);
    opts.read_env_tds = false;
    opts.emit_native_init_funcs = true;
    Ok(compile(&[("<hare>", source)], opts)?.program)
}
