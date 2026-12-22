//! The compiler-runtime and C-library sources a native link offers as its
//! last archive, compiled to programs an in-process run joins to its unit.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::c5::compiler::{CompileOptions, Compiler};
use crate::c5::error::C5Error;
use crate::c5::program::Program;
use crate::c5::runtime::embedded_source_label;
use crate::c5::target::Target;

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

/// The on-demand sources for one target, indexed once a run needs them and
/// each compiled once a name its index lists is wanted.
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
    members: core::cell::OnceCell<Result<Pool, C5Error>>,
    /// The members as the interpreter runs them ([`Self::interp_members`]).
    interp_members: core::cell::OnceCell<Result<Pool, C5Error>>,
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
                "wasi_math_exp.c",
                "wasi_math_log.c",
                "wasi_math_trig.c",
                "wasi_math_trigl.c",
                "wasi_math_invtrigl.c",
                "wasi_math_exp2l.c",
                "wasi_math_expl.c",
                "wasi_math_logl.c",
                "wasi_math_powl.c",
                "wasi_math_erfl.c",
                "wasi_math_lgammal.c",
                "wasi_math_tgammal.c",
                "wasi_math_special.c",
                "wasi_time.c",
                "ctype_ext.c",
                "exp10.c",
                "isnan.c",
                "strings_ext.c",
                "fortran_cond.c",
                "fortran_fmt.c",
                "fortran_fmtcheck.c",
                "fortran_ioerr.c",
                "fortran_iomsg.c",
                "fortran_rec.c",
                "fortran_unit.c",
                "getopt_ext.c",
                "math_defs.c",
                "pattern.c",
                "scalbn.c",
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

    /// The sources' labels and texts, in the link's order.
    #[cfg(test)]
    pub(crate) fn sources(&self) -> &[(String, &'static str)] {
        &self.sources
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

    /// The members a native run joins.
    pub(crate) fn members(&self) -> Result<&Pool, C5Error> {
        let pool = self.members.get_or_init(|| self.pool(false));
        pool.as_ref().map_err(Clone::clone)
    }

    /// [`Self::members`] for the interpreter, which runs no assembly: the
    /// sources see `__BADC_INTERP__` and take their C forms.
    pub(crate) fn interp_members(&self) -> Result<&Pool, C5Error> {
        let pool = self.interp_members.get_or_init(|| self.pool(true));
        pool.as_ref().map_err(Clone::clone)
    }

    fn pool(&self, interp: bool) -> Result<Pool, C5Error> {
        let eager = (self.extra_programs.iter())
            .map(|program| {
                let (strong, weak) = program.link_definitions();
                let program = program.clone();
                Member {
                    program,
                    strong,
                    weak,
                    eager: true,
                }
            })
            .collect();
        let mut options = self.options.clone();
        if interp {
            (options.defines).push(("__BADC_INTERP__".to_string(), "1".to_string()));
        }
        // The runtime is compiled as a toolchain builds its own: a
        // sanitizer handler running a check would recurse into it.
        let options = |label: &str| {
            (options.clone())
                .with_source_label(label.to_string())
                .with_no_entry_point(true)
                .with_own_source(true)
                .with_sanitize(Default::default())
        };
        let target = self.target;
        let index = map_concurrently(&self.sources, |(label, body)| {
            let options = options(label);
            super::pool_index::source_definitions(body, target, &options).map(|names| Source {
                text: body,
                options,
                names,
                member: core::cell::OnceCell::new(),
            })
        });
        let sources = index.into_iter().collect::<Result<_, C5Error>>()?;
        Ok(Pool {
            target,
            eager,
            sources,
        })
    }
}

/// `f` over `items` on the calling thread and the threads the budget lends;
/// the results come back in the order of `items`.
pub fn map_concurrently<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let lent = crate::c5::threads::LentThreads::take(items.len().saturating_sub(1));
    crate::c5::threads::run_on(items.iter().collect(), &lent, f)
}

/// One on-demand source: what it compiles under, the names its index lists,
/// and the member it compiles to.
struct Source {
    text: &'static str,
    options: CompileOptions,
    names: BTreeSet<String>,
    member: core::cell::OnceCell<Member>,
}

/// The programs a run was given whole, then the on-demand sources.
pub(crate) struct Pool {
    target: Target,
    eager: Vec<Member>,
    sources: Vec<Source>,
}

impl Pool {
    /// Compile, together, every source not yet compiled whose index lists a
    /// name `wanted` holds.
    fn compile_wanted(&self, wanted: impl Fn(&str) -> bool) -> Result<(), C5Error> {
        let due: Vec<&Source> = (self.sources.iter())
            .filter(|s| s.member.get().is_none() && s.names.iter().any(|n| wanted(n)))
            .collect();
        let jobs: Vec<(&str, &CompileOptions)> = due.iter().map(|s| (s.text, &s.options)).collect();
        let target = self.target;
        let compiled = map_concurrently(&jobs, |&(text, options)| {
            let program = Compiler::with_options(text.to_string(), target, options.clone());
            let program = program.compile()?;
            let (strong, weak) = program.link_definitions();
            Ok(Member {
                program,
                strong,
                weak,
                eager: false,
            })
        });
        for (s, member) in due.into_iter().zip(compiled) {
            let _ = s.member.set(member?);
        }
        Ok(())
    }

    /// Member `i`: a program given whole, else the source compiled when its
    /// index lists a name `wanted` holds.
    fn member(&self, i: usize, wanted: impl Fn(&str) -> bool) -> Result<Option<&Member>, C5Error> {
        let Some(s) = i.checked_sub(self.eager.len()) else {
            return Ok(Some(&self.eager[i]));
        };
        let source = &self.sources[s];
        if !source.names.iter().any(|n| wanted(n)) {
            return Ok(None);
        }
        self.compile_wanted(wanted)?;
        Ok(source.member.get())
    }
}

/// Pull, as a link rescans an archive, each member defining a name in
/// `undefined`, globally or weakly (gABI, Symbol Table), until a pass pulls
/// none; `pull` joins a member and returns the strong references it leaves
/// undefined.
pub(crate) fn select(
    pool: &Pool,
    defined: &mut BTreeSet<String>,
    undefined: &mut BTreeSet<String>,
    mut pull: impl FnMut(&Member) -> Result<Vec<String>, C5Error>,
) -> Result<(), C5Error> {
    let count = pool.eager.len() + pool.sources.len();
    let mut pulled = alloc::vec![false; count];
    let pull_wanted = |pulled: &mut Vec<bool>, i: usize| {
        if pulled[i] {
            return Ok(false);
        }
        let Some(m) = pool.member(i, |n| undefined.contains(n))? else {
            return Ok(false);
        };
        let names = || m.strong.iter().chain(&m.weak);
        if !m.eager && !names().any(|n| undefined.contains(n)) {
            return Ok(false);
        }
        pulled[i] = true;
        for n in names() {
            undefined.remove(n);
            defined.insert(n.clone());
        }
        for n in pull(m)? {
            if !defined.contains(&n) {
                undefined.insert(n);
            }
        }
        Ok(true)
    };
    super::rescan_members(count, &mut pulled, pull_wanted, |_| false)
}
