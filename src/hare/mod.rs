//! Hare language frontend targeting badc's SSA middle end and native backends.

pub mod ast;
pub mod check;
pub mod error;
pub mod hir;
pub mod lex;
pub mod parse;
pub mod token;
pub mod typedef;
pub mod types;

pub use check::CheckOptions;
pub use error::{ErrorKind, HareError, HareResult, Loc};

use alloc::string::String;
use alloc::vec::Vec;

use ast::Unit;
use hir::HirUnit;
use parse::Parser;

/// Parse and type-check one Hare module consisting of one or more `(path, source)` subunits.
pub fn parse_and_check(
    sources: &[(&str, &str)],
    opts: CheckOptions,
) -> HareResult<(HirUnit, String)> {
    let mut subunits = Vec::with_capacity(sources.len());
    let mut file_names = Vec::with_capacity(sources.len());
    for (i, (path, src)) in sources.iter().enumerate() {
        file_names.push(String::from(*path));
        let sub = Parser::new(src, i)
            .parse_subunit(i)
            .map_err(|e| e.with_file(*path))?;
        subunits.push(sub);
    }
    let unit = Unit {
        ns: opts.ns.clone(),
        subunits,
    };
    let hir = check::check_unit(&unit, file_names, opts)?;
    let td = typedef::emit_typedefs(&hir);
    Ok((hir, td))
}
