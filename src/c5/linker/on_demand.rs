//! The compiler-runtime and C-library sources a native link offers as its
//! last archive, compiled to programs an in-process run joins to its unit.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::c5::codegen::Target;
use crate::c5::compiler::{CompileOptions, Compiler};
use crate::c5::error::C5Error;
use crate::c5::program::Program;
use crate::c5::runtime::embedded_source_label;

/// One source, compiled, with the external names it defines.
pub(crate) struct Member {
    pub(crate) program: Program,
    pub(crate) strong: BTreeSet<String>,
    pub(crate) weak: BTreeSet<String>,
    /// A program the run was given whole: joined whether or not anything
    /// names what it defines, as a native link takes an object file, so
    /// its constructors run.
    pub(crate) eager: bool,
}

/// The on-demand sources for one target, compiled once a run needs them.
pub struct OnDemandSources {
    target: Target,
    options: CompileOptions,
    /// Labels and texts in the native link's order.
    sources: Vec<(String, &'static str)>,
    /// Programs compiled ahead of the run, joined before the sources.
    extra_programs: Vec<Program>,
    /// Names the run treats as referenced (`-u`), so the member defining
    /// one is pulled.
    required: Vec<String>,
    members: core::cell::OnceCell<Result<Vec<Member>, C5Error>>,
    /// The members as the interpreter runs them ([`Self::interp_members`]).
    interp_members: core::cell::OnceCell<Result<Vec<Member>, C5Error>>,
}

/// Ordered embedded compiler-rt and WASI libc source descriptors for a Wasm target.
#[cfg_attr(not(feature = "target-wasm"), allow(dead_code))]
pub(crate) fn wasm_on_demand_sources(
    target: Target,
    include_wasi: bool,
) -> Vec<(String, &'static str)> {
    const WASM_RT: &[&str] = &["divti3.c", "ti3.c", "float16.c", "float128.c"];
    const WASI_LIBC: &[&str] = &[
        "wasi_libc.c",
        "wasi_stdio.c",
        "wasi_math.c",
        "wasi_time.c",
        "ctype_ext.c",
        "getopt_ext.c",
        "pattern.c",
        "scanf_ext.c",
        "search_ext.c",
        "stdio_ext.c",
        "string_ext.c",
        "uchar_ext.c",
    ];
    let rt_iter = crate::c5::runtime::embedded_compiler_rt()
        .iter()
        .filter(|(name, _)| WASM_RT.contains(name))
        .map(|(name, body)| (embedded_source_label("compiler-rt", name, target), *body));
    if include_wasi {
        rt_iter
            .chain(
                crate::c5::runtime::embedded_libc()
                    .iter()
                    .filter(|(name, _)| WASI_LIBC.contains(name))
                    .map(|(name, body)| (embedded_source_label("libc", name, target), *body)),
            )
            .collect()
    } else {
        rt_iter.collect()
    }
}

/// Conservative file-scope candidate symbol index for an embedded C source.
///
/// Every non-`static`, non-`typedef` external function or object definition
/// in `src` appears in `idents`, unless `wildcard` is true (token-pasting `##`
/// detected), in which case the member is always treated as a candidate.
#[cfg_attr(not(feature = "target-wasm"), allow(dead_code))]
pub(crate) struct CandidateSyms {
    pub(crate) wildcard: bool,
    pub(crate) idents: BTreeSet<&'static str>,
}

#[cfg_attr(not(feature = "target-wasm"), allow(dead_code))]
impl CandidateSyms {
    pub(crate) fn scan(src: &'static str) -> Self {
        let bytes = src.as_bytes();
        let len = bytes.len();
        let mut idents: BTreeSet<&'static str> = BTreeSet::new();
        let mut stmt_idents: Vec<&'static str> = Vec::new();
        let mut stmt_static = false;
        let mut stmt_typedef = false;
        let mut stmt_extern = false;
        let mut stmt_has_eq = false;
        let mut in_init = false;
        let mut brace_depth = 0u32;
        let mut paren_depth = 0u32;
        let mut at_line_start = true;
        let mut i = 0usize;

        let flush = |stmt_idents: &mut Vec<&'static str>,
                     stmt_static: &mut bool,
                     stmt_typedef: &mut bool,
                     stmt_extern: &mut bool,
                     stmt_has_eq: &mut bool,
                     in_init: &mut bool,
                     is_block_start: bool,
                     out: &mut BTreeSet<&'static str>| {
            let pure_extern_decl = *stmt_extern && !*stmt_has_eq && !is_block_start;
            if !*stmt_static && !*stmt_typedef && !pure_extern_decl {
                for &id in stmt_idents.iter() {
                    out.insert(id);
                }
            }
            stmt_idents.clear();
            *stmt_static = false;
            *stmt_typedef = false;
            *stmt_extern = false;
            *stmt_has_eq = false;
            *in_init = false;
        };

        while i < len {
            let b = bytes[i];
            // Line comment.
            if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            // Block comment.
            if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    if bytes[i] == b'\n' {
                        at_line_start = true;
                    }
                    i += 1;
                }
                i = (i + 2).min(len);
                continue;
            }
            // String or char literal.
            if b == b'"' || b == b'\'' {
                let q = b;
                i += 1;
                while i < len && bytes[i] != q {
                    if bytes[i] == b'\\' && i + 1 < len {
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                i = (i + 1).min(len);
                at_line_start = false;
                continue;
            }
            // Preprocessor directive: skip to logical end of line, watching for `##`.
            if b == b'#' && at_line_start {
                i += 1;
                while i < len {
                    if bytes[i] == b'#' && i + 1 < len && bytes[i + 1] == b'#' {
                        return Self {
                            wildcard: true,
                            idents: BTreeSet::new(),
                        };
                    }
                    if bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] == b'\n' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'\\'
                        && i + 2 < len
                        && bytes[i + 1] == b'\r'
                        && bytes[i + 2] == b'\n'
                    {
                        i += 3;
                        continue;
                    }
                    if bytes[i] == b'\n' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                at_line_start = true;
                continue;
            }
            if b == b'\n' {
                at_line_start = true;
                i += 1;
                continue;
            }
            if b == b' ' || b == b'\t' || b == b'\r' {
                i += 1;
                continue;
            }
            at_line_start = false;

            if b == b'{' {
                if brace_depth == 0 {
                    flush(
                        &mut stmt_idents,
                        &mut stmt_static,
                        &mut stmt_typedef,
                        &mut stmt_extern,
                        &mut stmt_has_eq,
                        &mut in_init,
                        true,
                        &mut idents,
                    );
                    paren_depth = 0;
                }
                brace_depth += 1;
                i += 1;
                continue;
            }
            if b == b'}' {
                brace_depth = brace_depth.saturating_sub(1);
                i += 1;
                continue;
            }
            if brace_depth > 0 {
                i += 1;
                continue;
            }
            if b == b'(' {
                paren_depth += 1;
                i += 1;
                continue;
            }
            if b == b')' {
                paren_depth = paren_depth.saturating_sub(1);
                i += 1;
                continue;
            }
            if b == b'=' && paren_depth == 0 {
                stmt_has_eq = true;
                in_init = true;
                i += 1;
                continue;
            }
            if b == b',' && paren_depth == 0 {
                in_init = false;
                i += 1;
                continue;
            }
            if b == b';' {
                flush(
                    &mut stmt_idents,
                    &mut stmt_static,
                    &mut stmt_typedef,
                    &mut stmt_extern,
                    &mut stmt_has_eq,
                    &mut in_init,
                    false,
                    &mut idents,
                );
                paren_depth = 0;
                i += 1;
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let tok = &src[start..i];
                if paren_depth == 0 && !in_init {
                    match tok {
                        "static" => stmt_static = true,
                        "typedef" => stmt_typedef = true,
                        "extern" => stmt_extern = true,
                        _ => stmt_idents.push(tok),
                    }
                } else if !in_init {
                    stmt_idents.push(tok);
                }
                continue;
            }
            i += 1;
        }
        flush(
            &mut stmt_idents,
            &mut stmt_static,
            &mut stmt_typedef,
            &mut stmt_extern,
            &mut stmt_has_eq,
            &mut in_init,
            false,
            &mut idents,
        );
        Self {
            wildcard: false,
            idents,
        }
    }

    pub(crate) fn matches_any(&self, needed: &BTreeSet<String>) -> bool {
        if self.wildcard {
            return true;
        }
        needed.iter().any(|n| self.idents.contains(n.as_str()))
    }
}

impl OnDemandSources {
    /// The sources for `target`, compiled under `options`.
    pub fn new(target: Target, mut options: CompileOptions) -> Self {
        let sources: Vec<(String, &'static str)> = if target.is_wasm() {
            let include_wasi = target.is_wasi() && !options.freestanding;
            if !include_wasi {
                options.freestanding = true;
            }
            wasm_on_demand_sources(target, include_wasi)
        } else {
            (crate::c5::runtime::embedded_compiler_rt().iter())
                .map(|e| ("compiler-rt", e))
                .chain(
                    crate::c5::runtime::embedded_libc()
                        .iter()
                        .map(|e| ("libc", e)),
                )
                .map(|(dir, (name, body))| (embedded_source_label(dir, name, target), *body))
                .collect()
        };
        Self {
            target,
            options,
            sources,
            extra_programs: Vec::new(),
            required: Vec::new(),
            members: core::cell::OnceCell::new(),
            interp_members: core::cell::OnceCell::new(),
        }
    }

    /// Join `programs`, compiled ahead of the run, to an interpreter or JIT
    /// run before the sources, as a native link takes its objects before
    /// the libraries.
    pub fn with_programs(mut self, programs: Vec<Program>) -> Self {
        self.extra_programs = programs;
        self
    }

    /// Whether programs compiled ahead of the run are joined.
    pub(crate) fn has_extra_programs(&self) -> bool {
        !self.extra_programs.is_empty()
    }

    /// Treat `names` as referenced (`-u`).
    pub fn with_required(mut self, names: Vec<String>) -> Self {
        self.required = names;
        self
    }

    /// The names a run treats as referenced.
    pub(crate) fn required(&self) -> &[String] {
        &self.required
    }

    #[cfg(test)]
    pub(crate) fn of(target: Target, sources: &[(&str, &'static str)]) -> Self {
        Self {
            target,
            options: CompileOptions::default(),
            sources: (sources.iter()).map(|&(l, b)| (l.to_string(), b)).collect(),
            extra_programs: Vec::new(),
            required: Vec::new(),
            members: core::cell::OnceCell::new(),
            interp_members: core::cell::OnceCell::new(),
        }
    }

    /// The members defining anything for the target.
    pub(crate) fn members(&self) -> Result<&[Member], C5Error> {
        let compiled = self.members.get_or_init(|| self.compile(false));
        compiled.as_deref().map_err(Clone::clone)
    }

    /// [`Self::members`] for the interpreter, which runs no assembly: the
    /// sources see `__BADC_INTERP__` and take their C forms.
    pub(crate) fn interp_members(&self) -> Result<&[Member], C5Error> {
        let compiled = self.interp_members.get_or_init(|| self.compile(true));
        compiled.as_deref().map_err(Clone::clone)
    }

    fn compile(&self, interp: bool) -> Result<Vec<Member>, C5Error> {
        let mut out: Vec<Member> =
            Vec::with_capacity(self.extra_programs.len() + self.sources.len());
        for program in &self.extra_programs {
            let (strong, weak) = program.external_definitions();
            out.push(Member {
                program: program.clone(),
                strong,
                weak,
                eager: true,
            });
        }
        let mut options = self.options.clone();
        if interp {
            (options.defines).push(("__BADC_INTERP__".to_string(), "1".to_string()));
        }
        let (target, options) = (self.target, &options);
        let compile = |(label, body): &(String, &str)| {
            // The runtime is compiled as a toolchain builds its own: a
            // sanitizer handler running a check would recurse into it.
            let options = (options.clone())
                .with_source_label(label.clone())
                .with_no_entry_point(true)
                .with_sanitize(Default::default());
            let program = Compiler::with_options(body.to_string(), target, options).compile()?;
            let (strong, weak) = program.external_definitions();
            Ok(Member {
                program,
                strong,
                weak,
                eager: false,
            })
        };
        let members: Vec<Member> = if crate::c5::host::STD_HAS_THREADS {
            std::thread::scope(|scope| {
                let jobs: Vec<_> = (self.sources.iter())
                    .map(|source| scope.spawn(move || compile(source)))
                    .collect();
                (jobs.into_iter())
                    .map(|job| job.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                    .collect::<Result<_, C5Error>>()
            })?
        } else {
            (self.sources.iter())
                .map(compile)
                .collect::<Result<_, C5Error>>()?
        };
        out.extend(
            members
                .into_iter()
                .filter(|m| !m.strong.is_empty() || !m.weak.is_empty()),
        );
        Ok(out)
    }
}

/// Pull, as a link rescans an archive, each member defining a name in
/// `undefined`, globally or weakly (gABI, Symbol Table), until a pass pulls
/// none; `pull(i)` joins member `i` and returns the strong references it
/// leaves undefined.
pub(crate) fn select(
    members: &[Member],
    defined: &mut BTreeSet<String>,
    undefined: &mut BTreeSet<String>,
    mut pull: impl FnMut(usize) -> Result<Vec<String>, C5Error>,
) -> Result<(), C5Error> {
    let mut pulled = alloc::vec![false; members.len()];
    let pull_wanted = |pulled: &mut Vec<bool>, i: usize| {
        if pulled[i] {
            return Ok(false);
        }
        let m = &members[i];
        let names = || m.strong.iter().chain(&m.weak);
        if !m.eager && !names().any(|n| undefined.contains(n)) {
            return Ok(false);
        }
        pulled[i] = true;
        for n in names() {
            undefined.remove(n);
            defined.insert(n.clone());
        }
        for n in pull(i)? {
            if !defined.contains(&n) {
                undefined.insert(n);
            }
        }
        Ok(true)
    };
    super::rescan_members(members.len(), &mut pulled, pull_wanted, |_| false)
}
