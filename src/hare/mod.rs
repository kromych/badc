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

use alloc::format;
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
    let fallback = opts.runtime_fallback.then(|| opts.clone());
    let (mut hir, mut typedefs) = parse_and_check(sources, opts)?;
    if let Some(opts) = fallback {
        let defines = |name: &str| {
            (hir.symbols.iter()).any(|s| {
                s.link_name == name
                    && matches!(
                        s.kind,
                        hir::SymKind::Func {
                            defined_here: true,
                            ..
                        }
                    )
            })
        };
        let (fixed, abort) = (defines("rt.abort_fixed"), defines("rt.abort"));
        if !fixed || !abort {
            let src = runtime_fallback_source(target, !fixed, !abort);
            let mut all = sources.to_vec();
            all.push(("<badc_rt_fallback>", &src));
            (hir, typedefs) = parse_and_check(&all, opts)?;
        }
    }
    let program = lower::lower_unit(&hir, target);
    Ok(HareOutput { program, typedefs })
}

/// Hare source defining `rt.abort_fixed` (with `abort_fixed`) and `rt.abort` (with
/// `abort`) through the C library, for a program linked without Hare's runtime: each
/// writes the runtime's `Abort: path:line:col: message` line to standard error, then
/// `abort` ends the process.
pub fn runtime_fallback_source(target: Target, abort_fixed: bool, abort: bool) -> String {
    let (write_sym, count_ty) = if target.is_windows() {
        ("_write", "uint")
    } else {
        ("write", "size")
    };
    let reasons: Vec<String> = (hir::FixedAbort::ALL.iter())
        .map(|r| format!("\"{}\"", r.message()))
        .collect();
    let mut src = format!(
        "@symbol(\"abort\") fn __badc_c_abort() never;\n\
         @symbol(\"{write_sym}\") fn __badc_c_write(fd: int, buf: *opaque, n: {count_ty}) int;\n\
         fn __badc_put(s: str) void = {{\n\
             __badc_c_write(2, *(&s: **opaque), len(s): {count_ty});\n\
         }};\n\
         fn __badc_put_u64(v: u64) void = {{\n\
             if (v >= 10) __badc_put_u64(v / 10);\n\
             let d = 48u8 + (v % 10): u8;\n\
             __badc_c_write(2, &d, 1);\n\
         }};\n\
         fn __badc_report(p: *str, l: u64, c: u64, msg: str) never = {{\n\
             __badc_put(\"Abort: \");\n\
             __badc_put(*p);\n\
             __badc_put(\":\");\n\
             __badc_put_u64(l);\n\
             __badc_put(\":\");\n\
             __badc_put_u64(c);\n\
             __badc_put(\": \");\n\
             __badc_put(msg);\n\
             __badc_put(\"\\n\");\n\
             __badc_c_abort();\n\
         }};\n\
         const __badc_reasons: [_]str = [{}];\n",
        reasons.join(", ")
    );
    if abort_fixed {
        src.push_str(
            "export @symbol(\"rt.abort_fixed\") fn __badc_rt_abort_fixed(\
                 p: *str, l: u64, c: u64, r: u64) never = {\n\
                 const msg = if (r < len(__badc_reasons): u64) __badc_reasons[r: size] else \"abort\";\n\
                 __badc_report(p, l, c, msg);\n\
             };\n",
        );
    }
    if abort {
        src.push_str(
            "export @symbol(\"rt.abort\") fn __badc_rt_abort(\
                 p: *str, l: u64, c: u64, msg: str) never = {\n\
                 __badc_report(p, l, c, msg);\n\
             };\n",
        );
    }
    src
}

/// The program one Hare source compiles to for `target`.
pub fn compile_source(source: &str, target: Target) -> HareResult<Program> {
    let mut opts = CheckOptions::new(target);
    opts.read_env_tds = false;
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    Ok(compile(&[("<hare>", source)], opts)?.program)
}
