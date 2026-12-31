//! The compiler-runtime and C-library sources a native link offers as its
//! last archive, compiled to programs an in-process run joins to its unit.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::C5Error;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::target::Target;
use crate::c5::compiler::{CompileOptions, Compiler};
use crate::runtime::embedded_source_label;

use crate::badc_backend::linker::TargetCLibrary;
use crate::badc_backend::linker::on_demand::{
    Member, RuntimeMembers, RuntimeSources, map_concurrently,
};

/// The on-demand sources for one target, indexed once a run needs them and
/// each compiled once a name its index lists is wanted.
pub struct OnDemandSources {
    target: Target,
    options: CompileOptions,
    /// Labels and texts in the native link's order.
    sources: Vec<(String, &'static str)>,
    /// Programs compiled ahead of the run, joined before the sources.
    extra_programs: Vec<Program>,
    /// How many of them a link would take ahead of the run's own program.
    programs_ahead: usize,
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
                "mem.c",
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
            let rt_iter = crate::runtime::embedded_compiler_rt()
                .iter()
                .filter(|(name, _)| WASM_RT.contains(name))
                .map(|(name, body)| (embedded_source_label("compiler-rt", name, target), *body));
            if include_wasi {
                rt_iter
                    .chain(
                        crate::runtime::embedded_libc()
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
            (crate::runtime::embedded_compiler_rt().iter())
                .map(|e| ("compiler-rt", e))
                .chain(crate::runtime::embedded_libc().iter().map(|e| ("libc", e)))
                .map(|(dir, (name, body))| (embedded_source_label(dir, name, target), *body))
                .collect()
        };
        Self {
            target,
            options,
            sources,
            extra_programs: Vec::new(),
            programs_ahead: 0,
            required: Vec::new(),
            members: core::cell::OnceCell::new(),
            interp_members: core::cell::OnceCell::new(),
        }
    }

    /// Join `programs`, compiled ahead of the run, to an interpreter or JIT
    /// run before the sources, as a native link takes its objects before
    /// the libraries: whole, so that their constructors run. The first `ahead`
    /// come before the run's own program where the order decides.
    pub fn with_programs(mut self, programs: Vec<Program>, ahead: usize) -> Self {
        self.programs_ahead = ahead.min(programs.len());
        self.extra_programs = programs;
        self
    }

    /// Treat `names` as referenced (`-u`).
    pub fn with_required(mut self, names: Vec<String>) -> Self {
        self.required = names;
        self
    }

    /// The sources' labels and texts, in the link's order.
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
            programs_ahead: 0,
            required: Vec::new(),
            members: core::cell::OnceCell::new(),
            interp_members: core::cell::OnceCell::new(),
        }
    }

    fn pool(&self, interp: bool) -> Result<Pool, C5Error> {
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
        Ok(Pool { target, sources })
    }
}

impl RuntimeSources for OnDemandSources {
    fn ahead(&self) -> usize {
        self.programs_ahead
    }
    fn library(&self, target: Target) -> TargetCLibrary {
        super::TargetCLibrary::new(target).0
    }

    /// `program`, then those joined to it, each name with one definition;
    /// `None` when none is.
    fn joined_units(&self, program: &Program) -> Result<Option<Vec<Program>>, C5Error> {
        if self.extra_programs.is_empty() {
            return Ok(None);
        }
        let mut units = self.extra_programs.clone();
        units.insert(self.programs_ahead, program.clone());
        crate::badc_backend::joined::settle(&mut units)?;
        units[..=self.programs_ahead].rotate_right(1);
        Ok(Some(units))
    }

    /// The names a run treats as referenced.
    fn required(&self) -> &[String] {
        &self.required
    }

    /// The members a native run joins.
    fn members(&self) -> Result<&dyn RuntimeMembers, C5Error> {
        let pool = self.members.get_or_init(|| self.pool(false));
        Ok(pool.as_ref().map_err(Clone::clone)?)
    }

    /// [`Self::members`] for the interpreter, which runs no assembly: the
    /// sources see `__BADC_INTERP__` and take their C forms.
    fn interp_members(&self) -> Result<&dyn RuntimeMembers, C5Error> {
        let pool = self.interp_members.get_or_init(|| self.pool(true));
        Ok(pool.as_ref().map_err(Clone::clone)?)
    }
}

/// One on-demand source: what it compiles under, the names its index lists,
/// and the member it compiles to.
struct Source {
    text: &'static str,
    options: CompileOptions,
    names: BTreeSet<String>,
    member: core::cell::OnceCell<Member>,
}

/// The on-demand sources.
struct Pool {
    target: Target,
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
            })
        });
        for (s, member) in due.into_iter().zip(compiled) {
            let _ = s.member.set(member?);
        }
        Ok(())
    }
}

impl RuntimeMembers for Pool {
    fn len(&self) -> usize {
        self.sources.len()
    }

    /// Member `i`, compiled when its index lists a name `wanted` holds.
    fn member(&self, i: usize, wanted: &BTreeSet<String>) -> Result<Option<&Member>, C5Error> {
        let source = &self.sources[i];
        if !source.names.iter().any(|n| wanted.contains(n)) {
            return Ok(None);
        }
        self.compile_wanted(|n| wanted.contains(n))?;
        Ok(source.member.get())
    }
}
