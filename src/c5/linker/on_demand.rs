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

impl OnDemandSources {
    /// The sources for `target`, compiled under `options`.
    pub fn new(target: Target, mut options: CompileOptions) -> Self {
        let sources: Vec<(String, &'static str)> = if target.is_wasm() {
            const WASM_RT: &[&str] = &[
                "compiler_rt.c",
                "divti3.c",
                "ti3.c",
                "float16.c",
                "float128.c",
            ];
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
            let include_wasi = target.is_wasi() && !options.freestanding;
            if !include_wasi {
                options.freestanding = true;
            }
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
                            .map(|(name, body)| {
                                (embedded_source_label("libc", name, target), *body)
                            }),
                    )
                    .collect()
            } else {
                rt_iter.collect()
            }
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
