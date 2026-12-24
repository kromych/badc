//! Hare frontend lowering directly to `badc`'s SSA for native code and WebAssembly.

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
    let names = file_names.clone();
    let mut hir = check::check_unit(&unit, file_names, opts).map_err(|mut e| {
        attach_source_lines(&mut e.warnings, &names, sources);
        e
    })?;
    hir.full_source_files = full_file_names;
    attach_source_lines(&mut hir.warnings, &names, sources);
    let td = typedef::emit_typedefs(&hir)
        .map_err(|m| HareError::new(ErrorKind::Internal, error::Loc::default(), m))?;
    Ok((hir, td))
}

/// Give each diagnostic the text of the source line it points at.
fn attach_source_lines(
    diagnostics: &mut [crate::diag::Diagnostic],
    file_names: &[String],
    sources: &[(&str, &str)],
) {
    for w in diagnostics {
        let Some(loc) = &w.loc else { continue };
        let file = file_names.iter().position(|f| *f == loc.file);
        let line = file.and_then(|i| sources.get(i)).and_then(|(_, src)| {
            let n = (loc.line as usize).checked_sub(1)?;
            src.lines().nth(n)
        });
        w.source_line = line.map(String::from);
    }
}

/// Compile one Hare module (one or more `(path, source)` subunits) to a `badc` SSA [`Program`]
/// and `.td` typedefs ready for optimization, native codegen, JIT, or VM execution.
pub fn compile(sources: &[(&str, &str)], opts: CheckOptions) -> HareResult<HareOutput> {
    let target = opts.target;
    let fallback = opts.runtime_fallback.then(|| opts.clone());
    let (mut hir, mut typedefs) = parse_and_check(sources, opts)?;
    let mut program = lower::lower_unit(&hir, target)?;
    if let Some(opts) = fallback {
        // The lowering names a runtime function in the program only where it
        // calls it, so an image without a C library, which calls none, takes
        // none of the fallback's references to it.
        let calls = |name: &str| (program.symbols.iter()).any(|s| s.link_name() == name);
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
        let missing: Vec<&str> = (RUNTIME_ENTRY_POINTS.iter().copied())
            .filter(|n| calls(n) && !defines(n))
            .filter(|n| !opts.runtime_elsewhere.iter().any(|e| e == n))
            .collect();
        if !missing.is_empty() {
            let src = runtime_fallback_source(target, &missing, false);
            let mut all = sources.to_vec();
            all.push(("<badc_rt_fallback>", &src));
            (hir, typedefs) = parse_and_check(&all, opts)?;
            program = lower::lower_unit(&hir, target)?;
        }
    }
    program.warnings = core::mem::take(&mut hir.warnings);
    Ok(HareOutput { program, typedefs })
}

/// The runtime functions the lowering calls, which a program linked without
/// Hare's runtime takes from [`runtime_fallback_source`].
pub const RUNTIME_ENTRY_POINTS: &[&str] = &[
    "rt.abort_fixed",
    "rt.abort",
    "rt.memcpy",
    "rt.memmove",
    "rt.memset",
    "rt.strcmp",
    "rt.malloc",
    "rt.free",
    "rt.ensure",
    "rt.unensure",
];

/// Hare source defining the `missing` entry points of
/// [`RUNTIME_ENTRY_POINTS`] through the C library, for a program linked
/// without Hare's runtime: exported for an object of its own, which the
/// program's modules call into, or local to the program it joins, which an
/// optimized object then keeps only where its code still calls. An abort
/// writes the runtime's `Abort: path:line:col: message` line to standard
/// error and ends the process with `abort`; a slice grows with `realloc`,
/// doubling its capacity.
pub fn runtime_fallback_source(target: Target, missing: &[&str], export: bool) -> String {
    let vis = if export { "export " } else { "" };
    let freestanding_wasm = target.is_wasm() && !target.is_wasi();
    let needs_abort = missing
        .iter()
        .any(|&n| n == "rt.abort" || n == "rt.abort_fixed");
    let mut src = String::new();
    if freestanding_wasm {
        src.push_str(
            "type __badc_slice = struct { data: nullable *opaque, length: size, capacity: size };\n",
        );
        for name in missing {
            let def = match *name {
                "rt.abort_fixed" => {
                    "@symbol(\"rt.abort_fixed\") fn __badc_rt_abort_fixed(\
                         p: *str, l: u64, c: u64, r: u64) never = {\n\
                         _ = p; _ = l; _ = c; _ = r;\n\
                         *(null: *u8) = 0;\n\
                         for (true) {};\n\
                     };\n"
                }
                "rt.abort" => {
                    "@symbol(\"rt.abort\") fn __badc_rt_abort(\
                         p: *str, l: u64, c: u64, msg: str) never = {\n\
                         _ = p; _ = l; _ = c; _ = msg;\n\
                         *(null: *u8) = 0;\n\
                         for (true) {};\n\
                     };\n"
                }
                "rt.memcpy" => {
                    "@symbol(\"rt.memcpy\") fn __badc_rt_memcpy(\
                         dst: *opaque, src: *opaque, amt: size) void = {\n\
                         const d = dst: *[*]u8, s = src: *[*]u8;\n\
                         for (let i = 0z; i < amt; i += 1) d[i] = s[i];\n\
                     };\n"
                }
                "rt.memmove" => {
                    "@symbol(\"rt.memmove\") fn __badc_rt_memmove(\
                         dst: *opaque, src: *opaque, amt: size) void = {\n\
                         const d = dst: *[*]u8, s = src: *[*]u8;\n\
                         if (dst: uintptr < src: uintptr) {\n\
                             for (let i = 0z; i < amt; i += 1) d[i] = s[i];\n\
                         } else if (dst: uintptr > src: uintptr) {\n\
                             for (let i = amt; i > 0; i -= 1) d[i - 1] = s[i - 1];\n\
                         };\n\
                     };\n"
                }
                "rt.memset" => {
                    "@symbol(\"rt.memset\") fn __badc_rt_memset(\
                         dst: *opaque, val: u8, amt: size) void = {\n\
                         const d = dst: *[*]u8;\n\
                         for (let i = 0z; i < amt; i += 1) d[i] = val;\n\
                     };\n"
                }
                "rt.strcmp" => {
                    "@symbol(\"rt.strcmp\") fn __badc_rt_strcmp(a: str, b: str) bool = {\n\
                         if (len(a) != len(b)) return false;\n\
                         const ap = *(&a: **[*]u8), bp = *(&b: **[*]u8);\n\
                         for (let i = 0z; i < len(a); i += 1) {\n\
                             if (ap[i] != bp[i]) return false;\n\
                         };\n\
                         return true;\n\
                     };\n"
                }
                "rt.malloc" => {
                    "@symbol(\"rt.malloc\") fn __badc_rt_malloc(n: size) nullable *opaque = {\n\
                         _ = n;\n\
                         return null;\n\
                     };\n"
                }
                "rt.free" => {
                    "@symbol(\"rt.free\") fn __badc_rt_free(p: nullable *opaque) void = {\n\
                         _ = p;\n\
                     };\n"
                }
                "rt.ensure" => {
                    "@symbol(\"rt.ensure\") fn __badc_rt_ensure(\
                         sp: *opaque, membsz: size) bool = {\n\
                         _ = membsz;\n\
                         const s = sp: *__badc_slice;\n\
                         return s.capacity >= s.length;\n\
                     };\n"
                }
                "rt.unensure" => {
                    "@symbol(\"rt.unensure\") fn __badc_rt_unensure(\
                         s: *opaque, membsz: size) void = {\n\
                         _ = s;\n\
                         _ = membsz;\n\
                     };\n"
                }
                _ => "",
            };
            if !def.is_empty() {
                src.push_str(vis);
                src.push_str(def);
            }
        }
        return src;
    }

    let (write_sym, count_ty, write_ret_ty) = if target.is_windows() {
        ("_write", "uint", "int")
    } else {
        ("write", "size", "size")
    };
    src.push_str(
        "@symbol(\"memcpy\") fn __badc_c_memcpy(d: *opaque, s: *opaque, n: size) *opaque;\n\
         @symbol(\"memmove\") fn __badc_c_memmove(d: *opaque, s: *opaque, n: size) *opaque;\n\
         @symbol(\"memset\") fn __badc_c_memset(d: *opaque, c: int, n: size) *opaque;\n\
         @symbol(\"malloc\") fn __badc_c_malloc(n: size) nullable *opaque;\n\
         @symbol(\"realloc\") fn __badc_c_realloc(p: nullable *opaque, n: size) nullable *opaque;\n\
         @symbol(\"free\") fn __badc_c_free(p: nullable *opaque) void;\n\
         type __badc_slice = struct { data: nullable *opaque, length: size, capacity: size };\n",
    );
    if needs_abort {
        let reasons: Vec<String> = (hir::FixedAbort::ALL.iter())
            .map(|r| format!("\"{}\"", r.message()))
            .collect();
        src.push_str(&format!(
            "@symbol(\"abort\") fn __badc_c_abort() never;\n\
             @symbol(\"{write_sym}\") fn __badc_c_write(fd: int, buf: *opaque, n: {count_ty}) {write_ret_ty};\n\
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
        ));
    }
    for name in missing {
        let def = match *name {
            "rt.abort_fixed" => {
                "@symbol(\"rt.abort_fixed\") fn __badc_rt_abort_fixed(\
                     p: *str, l: u64, c: u64, r: u64) never = {\n\
                     const msg = if (r < len(__badc_reasons): u64) __badc_reasons[r: size] \
                     else \"abort\";\n\
                     __badc_report(p, l, c, msg);\n\
                 };\n"
            }
            "rt.abort" => {
                "@symbol(\"rt.abort\") fn __badc_rt_abort(\
                     p: *str, l: u64, c: u64, msg: str) never = {\n\
                     __badc_report(p, l, c, msg);\n\
                 };\n"
            }
            "rt.memcpy" => {
                "@symbol(\"rt.memcpy\") fn __badc_rt_memcpy(\
                     dst: *opaque, src: *opaque, amt: size) void = {\n\
                     __badc_c_memcpy(dst, src, amt);\n\
                 };\n"
            }
            "rt.memmove" => {
                "@symbol(\"rt.memmove\") fn __badc_rt_memmove(\
                     dst: *opaque, src: *opaque, amt: size) void = {\n\
                     __badc_c_memmove(dst, src, amt);\n\
                 };\n"
            }
            "rt.memset" => {
                "@symbol(\"rt.memset\") fn __badc_rt_memset(\
                     dst: *opaque, val: u8, amt: size) void = {\n\
                     __badc_c_memset(dst, val: int, amt);\n\
                 };\n"
            }
            "rt.strcmp" => {
                "@symbol(\"rt.strcmp\") fn __badc_rt_strcmp(a: str, b: str) bool = {\n\
                     if (len(a) != len(b)) return false;\n\
                     const ap = *(&a: **[*]u8), bp = *(&b: **[*]u8);\n\
                     for (let i = 0z; i < len(a); i += 1) {\n\
                         if (ap[i] != bp[i]) return false;\n\
                     };\n\
                     return true;\n\
                 };\n"
            }
            "rt.malloc" => {
                "@symbol(\"rt.malloc\") fn __badc_rt_malloc(n: size) nullable *opaque = \
                     __badc_c_malloc(n);\n"
            }
            "rt.free" => {
                "@symbol(\"rt.free\") fn __badc_rt_free(p: nullable *opaque) void = {\n\
                     __badc_c_free(p);\n\
                 };\n"
            }
            "rt.ensure" => {
                "@symbol(\"rt.ensure\") fn __badc_rt_ensure(\
                     sp: *opaque, membsz: size) bool = {\n\
                     const s = sp: *__badc_slice;\n\
                     if (s.capacity >= s.length) return true;\n\
                     let cap = if (s.capacity == 0) s.length else s.capacity * 2;\n\
                     for (cap < s.length) cap *= 2;\n\
                     const p = __badc_c_realloc(s.data, cap * membsz);\n\
                     if (p == null) return false;\n\
                     s.data = p;\n\
                     s.capacity = cap;\n\
                     return true;\n\
                 };\n"
            }
            "rt.unensure" => {
                "@symbol(\"rt.unensure\") fn __badc_rt_unensure(\
                     s: *opaque, membsz: size) void = {\n\
                     _ = s;\n\
                     _ = membsz;\n\
                 };\n"
            }
            _ => "",
        };
        if !def.is_empty() {
            src.push_str(vis);
            src.push_str(def);
        }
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
