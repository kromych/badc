//! In-process runs join the on-demand sources as a native link joins them.

use crate::OnDemandSources;
use crate::{CompileOptions, Compiler, StdHost, Target, Vm};

/// `<d.c>`, which nothing asks for, would end the run with 99.
const POOL: &[(&str, &str)] = &[
    ("<a.c>", "int g(void); int f(void) { return g() + 1; }"),
    (
        "<b.c>",
        "extern int counter; int g(void) { return counter * 10; }",
    ),
    (
        "<c.c>",
        "int g(void); int counter = 4; int (*pg)(void) = g;",
    ),
    (
        "<d.c>",
        "void exit(int); int unused(void) { return 0; }\n\
         __attribute__((constructor)) static void d(void) { exit(99); }",
    ),
];

/// `<a.c>` with a `<b.c>` that would end the run with 99.
const SHADOWED_POOL: &[(&str, &str)] = &[
    ("<a.c>", "int g(void); int f(void) { return g() + 1; }"),
    ("<b.c>", "void exit(int); int g(void) { exit(99); }"),
];

const STRING_EXTENSIONS: &str = "#include <string.h>\n\
    int main(void) { const char *s = \"abc\";\n\
      char *p = strchrnul(s, 'z'); char *q = memrchr(s, 'a', 3);\n\
      return (int)(p - s) * 10 + (int)(q - s); }";

/// The program's `memrchr` wins over `string_ext.c`'s.
const OWN_DEFINITION: &str = "#include <string.h>\n\
    void *memrchr(const void *s, int c, size_t n) { (void)c; (void)n; return (void *)s; }\n\
    int main(void) { const char *s = \"abc\";\n\
      return (int)(strchrnul(s, 'b') - s) + (memrchr(s, 'c', 3) == s) * 10; }";

/// Pulls `<a.c>`, which pulls `<b.c>`, which pulls `<c.c>`; `<d.c>` stays out.
const TRANSITIVE: &str = "int f(void); extern int (*pg)(void);\n\
    int main(void) { return f() + pg(); }";

/// `<a.c>`'s `g` is the program's; `<b.c>` stays out.
const PROGRAM_FIRST: &str = "int f(void); int g(void) { return 6; }\n\
    int main(void) { return f(); }";

fn compile(src: &str, target: Target) -> crate::Program {
    Compiler::with_options(src.to_string(), target, CompileOptions::default())
        .compile()
        .expect("compile")
}

/// Targets whose C library lacks the string extensions, from any host.
const NON_LINUX: [Target; 3] = [
    Target::MacOSAarch64,
    Target::WindowsX64,
    Target::WindowsAarch64,
];

fn interp_exit(src: &str, target: Target) -> i64 {
    Vm::new(compile(src, target)).run().expect("run")
}

fn interp_exit_with_pool(src: &str, pool: &[(&str, &'static str)]) -> i64 {
    let pool = OnDemandSources::of(Target::host(), pool);
    let program = compile(src, Target::host());
    Vm::with_sources(program, StdHost::default(), &pool)
        .run()
        .expect("run")
}

#[test]
fn a_function_only_the_on_demand_sources_define_runs_under_the_interpreter() {
    for target in NON_LINUX {
        assert_eq!(interp_exit(STRING_EXTENSIONS, target), 30, "{target:?}");
    }
}

#[test]
fn the_programs_definition_wins_over_an_on_demand_source_under_the_interpreter() {
    for target in NON_LINUX {
        assert_eq!(interp_exit(OWN_DEFINITION, target), 11, "{target:?}");
    }
}

#[test]
fn on_demand_members_pull_the_members_they_need_under_the_interpreter() {
    assert_eq!(interp_exit_with_pool(TRANSITIVE, POOL), 81);
}

#[test]
fn a_members_reference_binds_to_the_programs_definition_under_the_interpreter() {
    assert_eq!(interp_exit_with_pool(PROGRAM_FIRST, SHADOWED_POOL), 7);
}

/// A member that takes the address of a function the interpreter supplies.
const SUPPLIED_POOL: &[(&str, &str)] = &[(
    "<s.c>",
    "#include <string.h>\nvoid *member_strlen(void) { return (void *)strlen; }",
)];
const SUPPLIED_ADDRESS: &str = "#include <string.h>\nvoid *member_strlen(void);\n\
    int main(void) { return (void *)strlen == member_strlen() ? 7 : 1; }";

/// A function's address is the same in every unit (C17 6.5.9p6).
#[test]
fn a_functions_address_is_the_same_in_every_unit_under_the_interpreter() {
    assert_eq!(interp_exit_with_pool(SUPPLIED_ADDRESS, SUPPLIED_POOL), 7);
}

/// The interpreter defines `__dso_handle`, the Itanium C++ ABI's image
/// handle, where a native link does: the runtime's object, as on Linux, also
/// for macOS, whose image header the interpreter cannot reach.
#[test]
fn the_interpreter_defines_dso_handle_where_a_native_link_does() {
    let src = "extern void *__dso_handle;\n\
               int main(void) { return __dso_handle == &__dso_handle ? 7 : 1; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        assert_eq!(interp_exit(src, target), 7, "{target:?}");
    }
}

/// A program calling a function only a pool source defines, weakly.
const WEAK_USER: &str = "extern int weak_seven(void);\nint main(void) { return weak_seven(); }\n";
const WEAK_POOL: &[(&str, &str)] = &[(
    "w.c",
    "__attribute__((weak)) int weak_seven(void) { return 7; }\n",
)];

/// gABI, Symbol Table: a member is pulled for a name it defines weakly.
#[test]
fn a_weak_definition_pulls_its_on_demand_source_under_the_interpreter() {
    assert_eq!(interp_exit_with_pool(WEAK_USER, WEAK_POOL), 7);
}

/// `<e.c>` does not compile; its index names nothing the run wants.
const UNWANTED_POOL: &[(&str, &str)] = &[
    ("<b.c>", "int g(void) { return 6; }"),
    ("<e.c>", "int unwanted(void) { return undeclared; }"),
];
const CALLS_G: &str = "int g(void); int main(void) { return g(); }";

#[test]
fn a_source_defining_no_wanted_name_is_not_compiled_under_the_interpreter() {
    assert_eq!(interp_exit_with_pool(CALLS_G, UNWANTED_POOL), 6);
}

#[cfg(any(
    target_os = "linux",
    all(target_os = "macos", target_arch = "aarch64"),
    target_os = "windows",
))]
mod jit {
    use super::*;
    use crate::{NativeOptions, jit_run_with_options, jit_run_with_sources};

    fn jit_exit(src: &str) -> i32 {
        let program = compile(src, Target::host());
        jit_run_with_options(&program, &[], NativeOptions::new(), &mut |_| {}).expect("jit_run")
    }

    fn jit_exit_with_pool(src: &str, pool: &[(&str, &'static str)]) -> i32 {
        let program = compile(src, Target::host());
        let pool = OnDemandSources::of(Target::host(), pool);
        jit_run_with_sources(&program, &[], NativeOptions::new(), &pool, &mut |_| {})
            .expect("jit_run_with_sources")
    }

    #[test]
    fn a_joined_program_is_taken_whole_under_the_jit() {
        let program = compile(NAMES_HELPER, Target::host());
        let sources = joined(Target::host());
        let rc = jit_run_with_sources(&program, &[], NativeOptions::new(), &sources, &mut |_| {})
            .expect("jit_run_with_sources");
        assert_eq!(rc, 42);
    }

    #[test]
    fn another_units_definition_outranks_a_header_binding_under_the_jit() {
        let program = compile(CALLS_BOUND_PUTS, Target::host());
        let sources = defines_puts(Target::host());
        let rc = jit_run_with_sources(&program, &[], NativeOptions::new(), &sources, &mut |_| {})
            .expect("jit_run_with_sources");
        assert_eq!(rc, 7);
    }

    #[test]
    fn a_call_takes_the_programs_external_definition_whatever_the_header_under_the_jit() {
        for (caller, head, want) in WCSTOD_CASES {
            let sources = defines_wcstod(Target::host(), head);
            let program = calls_wcstod(caller, Target::host());
            let rc =
                jit_run_with_sources(&program, &[], NativeOptions::new(), &sources, &mut |_| {})
                    .expect("jit_run_with_sources");
            assert_eq!(rc, want, "{caller:?} {head:?}");
        }
    }

    #[test]
    fn a_function_only_the_on_demand_sources_define_runs_under_the_jit() {
        assert_eq!(jit_exit(STRING_EXTENSIONS), 30);
    }

    #[test]
    fn the_programs_definition_wins_over_an_on_demand_source_under_the_jit() {
        assert_eq!(jit_exit(OWN_DEFINITION), 11);
    }

    #[test]
    fn a_weak_definition_pulls_its_on_demand_source_under_the_jit() {
        assert_eq!(jit_exit_with_pool(WEAK_USER, WEAK_POOL), 7);
    }

    #[test]
    fn on_demand_members_pull_the_members_they_need_under_the_jit() {
        assert_eq!(jit_exit_with_pool(TRANSITIVE, POOL), 81);
    }

    #[test]
    fn a_members_reference_binds_to_the_programs_definition_under_the_jit() {
        assert_eq!(jit_exit_with_pool(PROGRAM_FIRST, SHADOWED_POOL), 7);
    }

    #[test]
    fn a_source_defining_no_wanted_name_is_not_compiled_under_the_jit() {
        assert_eq!(jit_exit_with_pool(CALLS_G, UNWANTED_POOL), 6);
    }
}

/// A unit given whole beside the program: it defines nothing the program
/// names, and its constructor sets what `main` returns.
const CONSTRUCTOR_ONLY: &str = "extern int seen;\n\
    __attribute__((constructor)) static void init(void) { seen += 40; }\n";
const HELPER: &str = "int helper(void) { return 2; }\n";
const NAMES_HELPER: &str = "int seen; int helper(void);\n\
    int main(void) { return seen + helper(); }\n";

fn joined(target: Target) -> OnDemandSources {
    let unit = |src: &str| {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .expect("compile")
    };
    OnDemandSources::of(target, &[])
        .with_programs(alloc::vec![unit(CONSTRUCTOR_ONLY), unit(HELPER)], 0)
}

/// A call to a function the bundled header binds, and a unit that defines it.
const CALLS_BOUND_PUTS: &str = "#include <stdio.h>\nint main(void) { return puts(\"x\"); }\n";

fn defines_puts(target: Target) -> OnDemandSources {
    let opts = CompileOptions::default().with_no_entry_point(true);
    let src = "int puts(const char *s) { return *s == 'x' ? 7 : 1; }\n";
    let unit = Compiler::with_options(src.to_string(), target, opts).compile();
    OnDemandSources::of(target, &[]).with_programs(alloc::vec![unit.expect("compile")], 0)
}

/// A caller of wcstod, a function libc/lib defines on Windows and the
/// interpreter does not supply, and a unit defining it: each through the
/// bundled header or declaring it itself, the definition external, weak or
/// static. The caller exits 7 where it reaches the unit's definition and 1
/// where it reaches [`WCSTOD_POOL`]'s.
const WCSTOD_CASES: [(&str, &str, i32); 4] = [
    ("#include <wchar.h>\n", "#include <stddef.h>\n", 7),
    (
        "#include <wchar.h>\n",
        "#include <stddef.h>\n__attribute__((weak))",
        7,
    ),
    ("#include <wchar.h>\n", "#include <stddef.h>\nstatic", 1),
    (
        "#include <stddef.h>\ndouble wcstod(const wchar_t *, wchar_t **);\n",
        "#include <wchar.h>\n",
        7,
    ),
];

fn calls_wcstod(caller: &str, target: Target) -> crate::Program {
    let src =
        alloc::format!("{caller}int main(void) {{ return wcstod(L\"1.5\", 0) == 2.5 ? 7 : 1; }}\n");
    compile(&src, target)
}

/// A member defining wcstod as libc/lib's sources do on Windows: as
/// `__c5_wcstod`, with `wcstod` its weak alias.
const WCSTOD_POOL: &[(&str, &str)] = &[(
    "<wcstod.c>",
    "#include <stddef.h>\n\
     double __c5_wcstod(const wchar_t *s, wchar_t **e) { (void)s; (void)e; return 1.5; }\n\
     __typeof__(__c5_wcstod) __c5_weak_wcstod __asm__(\"wcstod\")\n\
       __attribute__((weak, alias(\"__c5_wcstod\")));\n",
)];

/// [`WCSTOD_POOL`] joined by a unit defining wcstod after `head`.
fn defines_wcstod(target: Target, head: &str) -> OnDemandSources {
    let opts = CompileOptions::default().with_no_entry_point(true);
    let src = alloc::format!(
        "{head} double wcstod(const wchar_t *s, wchar_t **e) {{ (void)s; (void)e; return 2.5; }}\n\
         double own(void) {{ return wcstod(L\"\", 0); }}\n"
    );
    let unit = Compiler::with_options(src, target, opts).compile();
    OnDemandSources::of(target, WCSTOD_POOL).with_programs(alloc::vec![unit.expect("compile")], 0)
}

/// On Windows a bundled header names wcstod `__c5_wcstod`; a unit's external
/// definition answers that name and the plain one, with its binding, whether
/// or not the unit includes the header, and a static one neither.
#[test]
fn a_call_takes_the_programs_external_definition_whatever_the_header_under_the_interpreter() {
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        for (caller, head, want) in WCSTOD_CASES {
            let sources = defines_wcstod(target, head);
            let program = calls_wcstod(caller, target);
            let rc = (Vm::with_sources(program, StdHost::default(), &sources).run()).expect("run");
            assert_eq!(rc, i64::from(want), "{target:?} {caller:?} {head:?}");
        }
    }
}

/// Callers of strtod through the bundled header and declaring it themselves:
/// the second binds to the function the interpreter supplies on every
/// target, the first on Windows, where the header names it `__c5_strtod`.
const STRTOD_CALLERS: [&str; 2] = [
    "#include <stdlib.h>\n",
    "double strtod(const char *, char **);\n",
];

fn calls_strtod(caller: &str, target: Target, test: &str) -> crate::Program {
    compile(&alloc::format!("{caller}{test}"), target)
}

/// A user unit's external definition of a function the interpreter supplies
/// answers the program's other units, as it does in an image: a weak one too,
/// a static one only its own.
#[test]
fn a_user_units_definition_outranks_a_function_the_interpreter_supplies() {
    let test = "int main(void) { return strtod(\"1.5\", 0) == 2.5 ? 7 : 1; }\n";
    for target in [Target::host(), Target::WindowsX64] {
        for (caller, (spec, want)) in (STRTOD_CALLERS.iter())
            .flat_map(|c| [("", 7), ("__attribute__((weak))", 7), ("static", 1)].map(|d| (c, d)))
        {
            let opts = CompileOptions::default().with_no_entry_point(true);
            let src = alloc::format!(
                "{spec} double strtod(const char *s, char **e) {{ (void)s; (void)e; return 2.5; }}\n\
                 double own(void) {{ return strtod(\"\", 0); }}\n"
            );
            let unit = Compiler::with_options(src, target, opts)
                .compile()
                .expect("compile");
            let sources = OnDemandSources::of(target, &[]).with_programs(alloc::vec![unit], 0);
            let program = calls_strtod(caller, target, test);
            let rc = (Vm::with_sources(program, StdHost::default(), &sources).run()).expect("run");
            assert_eq!(rc, want, "{target:?} {caller:?} `{spec}`");
        }
    }
}

/// A library member pulled for another name leaves the interpreter's own
/// function in place of its definition.
#[test]
fn a_pulled_members_definition_yields_to_a_function_the_interpreter_supplies() {
    const POOL: &[(&str, &str)] = &[(
        "<m.c>",
        "double strtod(const char *s, char **e) { (void)s; (void)e; return 2.5; }\n\
         int pulled(void) { return 3; }\n",
    )];
    let test = "int pulled(void);\n\
        int main(void) { return pulled() == 3 && strtod(\"1.5\", 0) == 1.5 ? 7 : 1; }\n";
    for target in [Target::host(), Target::WindowsX64] {
        let program = calls_strtod(STRTOD_CALLERS[1], target, test);
        let sources = OnDemandSources::of(target, POOL);
        let rc = (Vm::with_sources(program, StdHost::default(), &sources).run()).expect("run");
        assert_eq!(rc, 7, "{target:?}");
    }
}

/// The definition outranks the binding, as an object's does in an image.
#[test]
fn another_units_definition_outranks_a_header_binding_under_the_interpreter() {
    let target = Target::host();
    let program = compile(CALLS_BOUND_PUTS, target);
    let rc = Vm::with_sources(program, StdHost::default(), &defines_puts(target))
        .run()
        .expect("run");
    assert_eq!(rc, 7);
}

#[test]
fn an_aligned_entry_in_another_unit_has_one_address() {
    const LIB: &[(&str, &str)] = &[(
        "<aligned.c>",
        "static int value;\n\
         __attribute__((aligned(4096))) int f(void) { return value; }\n\
         __attribute__((constructor)) static void init(void) { value = 42; }\n\
         int (*local)(void) = f;",
    )];
    let src = "int f(void); extern int (*local)(void);\n\
        int (*remote)(void) = f;\n\
        int main(void) {\n\
            if (local != f || local != remote || ((unsigned long long)f & 4095)) return 1;\n\
            return local() == 42 && remote() == 42 && f() == 42 ? 0 : 2;\n\
        }";
    for target in [Target::LinuxX64, Target::Wasm32Wasi] {
        let sources = OnDemandSources::of(target, LIB);
        let vm = Vm::with_sources(compile(src, target), StdHost::default(), &sources);
        assert_eq!(vm.run().expect("run"), 0, "{target:?}");
    }
}

/// A program joined to the run is taken whole, as a native link takes an
/// object file: the one nothing names runs its constructor.
#[test]
fn a_joined_program_is_taken_whole_under_the_interpreter() {
    let target = Target::host();
    let program = compile(NAMES_HELPER, target);
    let rc = Vm::with_sources(program, StdHost::default(), &joined(target))
        .run()
        .expect("run");
    assert_eq!(rc, 42);
}

/// The constructors of the program and of the units joined to it run in the
/// link's order within a priority, whatever place the program has in it.
#[test]
fn constructors_run_in_the_links_order_wherever_the_program_stands() {
    let target = Target::host();
    let unit = |digit: u32, head: &str| {
        let src = alloc::format!(
            "{head} __attribute__((constructor)) static void c(void) {{ seen = seen * 10 + {digit}; }}\n\
             __attribute__((constructor(200))) static void p(void) {{ first = first * 10 + {digit}; }}\n"
        );
        let opts = CompileOptions::default().with_no_entry_point(true);
        (Compiler::with_options(src, target, opts).compile()).expect("compile")
    };
    for (ahead, want) in [(0, 312), (1, 132), (2, 123)] {
        let program = unit(
            3,
            "int seen, first; int main(void) { return seen == first ? seen : -1; }\n",
        );
        let others = [1, 2].map(|d| unit(d, "extern int seen, first;"));
        let sources = OnDemandSources::of(target, &[]).with_programs(others.to_vec(), ahead);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            let options = crate::NativeOptions::new();
            let rc = crate::jit_run_with_sources(&program, &[], options, &sources, &mut |_| {});
            assert_eq!(rc.expect("the JIT"), want, "{ahead}");
        }
        let rc = Vm::with_sources(program, StdHost::default(), &sources).run();
        assert_eq!(rc.expect("the interpreter"), i64::from(want), "{ahead}");
    }
}

type Names = alloc::collections::BTreeSet<String>;

/// What `src` defines as its index reads it, as its program and as its
/// object list it; `None` where `options` does not compile it.
fn definitions(src: &str, target: Target, options: &CompileOptions) -> Option<[Names; 3]> {
    let indexed = crate::source_definitions(src, target, options).expect("index");
    let program = Compiler::with_options(src.to_string(), target, options.clone());
    let program = program.compile().ok()?;
    let (strong, weak) = program.external_definitions();
    let mut emit = crate::NativeOptions::new().for_embedded_sources();
    emit.output_kind = crate::OutputKind::Relocatable;
    let image = crate::emit_native_reporting(program, target, emit, None)
        .ok()?
        .image;
    let object = crate::parse_native_elf(&image).expect("object");
    let defined =
        |s: &&crate::NativeSymbol| s.binding != 0 && s.section != crate::NativeSymSection::Undef;
    let in_object = object
        .symbols
        .iter()
        .filter(defined)
        .map(|s| s.name.clone())
        .collect();
    Some([indexed, strong.into_iter().chain(weak).collect(), in_object])
}

/// The declarations an index reads, each with what it defines.
const DECLARATIONS: &[&str] = &[
    "int f(void) { return 0; }",
    "static int g(void) { return 1; } int h; static int k;",
    "extern int e; extern int i = 3; extern int fn(void);",
    "typedef int T; T v, (w); typedef T U;",
    "int (*fp)(void) = 0; int (pf)(void) { return 0; }",
    "void (*handler(int s, void (*h)(int)))(int) { (void)s; return h; }",
    "struct S { int a; } s; struct Tag; enum E { A, B } e1;",
    "int lab(void) __asm__(\"renamed\"); int lab(void) { return 2; }",
    "__attribute__((weak)) int wk(void) { return 0; }",
    "int tgt(void) { return 0; } int al(void) __attribute__((alias(\"tgt\")));",
    "#pragma weak pw\nint pw(void) { return 0; }\n#pragma weak nowhere",
    "int f2(void) { return 0; }\n#pragma weak walias = f2",
    "inline int inl(void) { return 0; } extern inline int einl(void) { return 1; }",
    "int plain(void); inline int plain(void) { return 0; }",
    "inline int called(void) { return 0; } int caller(void) { return called(); }",
    "static int st(void); int st(void) { return 0; } int use_st(void) { return st(); }",
    "inline int ex(void); extern int ex(void); inline int ex(void) { return 0; }",
    "inline int gi(void); extern inline int gi(void) { return 0; }",
    "__attribute__((gnu_inline)) inline int ga(void) { return 0; }",
    "__attribute__((gnu_inline)) extern inline int gb(void) { return 0; }",
    "__attribute__((used)) inline int kept(void) { return 0; }",
    #[cfg(feature = "assembler")]
    "__asm__(\".globl asm_fn\\nasm_fn:\\n ret\\n\");",
    "#define DEF(n) int n(void) { return 0; }\nDEF(made)",
    "#ifdef _WIN32\nint win_only(void) { return 0; }\n#else\nint not_win(void) { return 0; }\n#endif",
    "int arr[3] = {1, 2, 3}, *ptr = arr; _Thread_local int tl;",
    "#include <math.h>\nint uses_math(void) { return (int)fabs(-1.0); }",
];

/// The index of a source lists the external names its object defines, under
/// the C17 6.7.4p7 and the GNU89 inline rules, on every native target.
#[test]
fn a_sources_index_lists_the_names_it_defines() {
    let options = CompileOptions::default().with_no_entry_point(true);
    for options in [options.clone(), options.with_gnu89_inline(true)] {
        for target in super::native_targets() {
            for src in DECLARATIONS {
                let [indexed, _, in_object] = definitions(src, target, &options).expect("compile");
                assert_eq!(indexed, in_object, "{target:?}: {src}");
            }
        }
    }
}

/// Each on-demand source's index lists the names its program and its object
/// define on every native target, under each setting the pool compiles it
/// with.
/// Release-only: it compiles every source 30 times.
#[test]
#[cfg_attr(debug_assertions, ignore = "release builds run it")]
fn each_on_demand_sources_index_lists_the_names_it_defines() {
    let base = || {
        (CompileOptions::default())
            .with_no_entry_point(true)
            .with_own_source(true)
    };
    let define = |name: &str| base().with_defines(alloc::vec![(name.to_string(), "1".to_string())]);
    let settings = [
        base(),
        define("__BADC_EFI__"),
        define("__BADC_INTERP__"),
        base().with_code_model(crate::badc_codegen::CodeModel::Kernel),
        #[cfg(feature = "optimizer")]
        base().with_optimize(true),
        base().with_no_fp_regs(true),
    ];
    let sources = crate::runtime::embedded_compiler_rt().iter();
    let sources: alloc::vec::Vec<_> = sources.chain(crate::runtime::embedded_libc()).collect();
    let mut wrong = alloc::vec::Vec::new();
    for target in super::native_targets() {
        for (i, options) in settings.iter().enumerate() {
            for (name, body) in &sources {
                let Some([indexed, in_program, in_object]) = definitions(body, target, options)
                else {
                    continue;
                };
                if indexed != in_object || indexed != in_program {
                    let at = alloc::format!("{target:?} setting {i} {name}");
                    wrong.push(alloc::format!(
                        "{at}: {indexed:?} {in_program:?} {in_object:?}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Units whose external definitions the object writer decides: aliases,
/// weak bindings, and what file-scope `asm` labels, sets, and declares.
const UNIT_DEFINITIONS: &[&str] = &[
    "int f(void) { return 0; } int g; int i = 1; static int s; extern int e;",
    "__attribute__((weak)) int wk(void) { return 0; } __attribute__((weak)) int wd = 1;",
    "int tgt(void) { return 0; } int al(void) __attribute__((alias(\"tgt\")));\n\
     int wal(void) __attribute__((weak, alias(\"tgt\")));",
    #[cfg(feature = "assembler")]
    "__asm__(\".globl asm_fn\\nasm_fn:\\n ret\\n.globl elsewhere\\n\");",
    #[cfg(feature = "assembler")]
    "__asm__(\".weak wl\\nwl:\\n ret\\n.weak wnowhere\\n\");",
    "#pragma weak pw\nint pw(void) { return 0; }\n#pragma weak nowhere",
    "int f2(void) { return 0; }\n#pragma weak walias = f2\n#pragma weak wdangling = absent",
    #[cfg(feature = "assembler")]
    "__asm__(\".globl s1\\n.globl s2\\nlbl:\\n ret\\n.set s1, lbl\\n.set s2, absent\\n\");",
    #[cfg(feature = "assembler")]
    "__asm__(\".comm cm, 8, 8\\n.globl ab\\n.set ab, 42\\n\");",
    #[cfg(feature = "assembler")]
    "static int sf(void) { return 0; } int use(void) { return sf(); }\n\
     __asm__(\".globl sf\");",
    "__attribute__((visibility(\"hidden\"))) int hid(void) { return 0; }\n\
     _Thread_local int tl = 1; int tent;",
    "int lab(void) __asm__(\"renamed\"); int lab(void) { return 2; }",
];

/// `Program::external_definitions` lists exactly the global and the weak
/// definitions of the unit's object, on every native target.
#[test]
fn a_programs_external_definitions_are_its_objects() {
    let mut wrong = alloc::vec::Vec::new();
    for target in super::native_targets() {
        for src in UNIT_DEFINITIONS {
            let options = CompileOptions::default().with_no_entry_point(true);
            let program = Compiler::with_options(src.to_string(), target, options).compile();
            let program = program.unwrap_or_else(|e| panic!("{target:?}: {src}: {e:?}"));
            let listed = program.external_definitions();
            let mut emit = crate::NativeOptions::new();
            emit.output_kind = crate::OutputKind::Relocatable;
            let image = crate::emit_native_reporting(program, target, emit, None).expect("emit");
            let object = crate::parse_native_elf(&image.image).expect("object");
            let bound = |binding: u8| -> Names {
                let symbols = object.symbols.iter();
                let defined = symbols.filter(|s| s.section != crate::NativeSymSection::Undef);
                defined
                    .filter(|s| s.binding == binding)
                    .map(|s| s.name.clone())
                    .collect()
            };
            if (&listed.0, &listed.1) != (&bound(1), &bound(2)) {
                let object = (bound(1), bound(2));
                wrong.push(alloc::format!(
                    "{target:?}: {src}\n  {listed:?}\n  {object:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// No reference that a C library binding or a libc member's own binding makes
/// is one a libc member defines on the target: the definition would satisfy
/// it in place of the library's export. A function binding's reference is the
/// export's name, an object binding's the local name. An interposer's
/// definition is meant to satisfy it.
#[test]
#[cfg(feature = "inline-asm")]
fn no_c_library_binding_names_what_a_libc_member_defines() {
    let options = (CompileOptions::default())
        .with_no_entry_point(true)
        .with_own_source(true);
    let sources = crate::runtime::embedded_compiler_rt().iter();
    let sources: alloc::vec::Vec<_> = sources.chain(crate::runtime::embedded_libc()).collect();
    let mut wrong = alloc::vec::Vec::new();
    for target in super::native_targets() {
        // The Windows stack probes in compiler_rt.c use file-scope assembly.
        if target.is_windows() && !cfg!(feature = "assembler") {
            continue;
        }
        let mut defined = alloc::collections::BTreeMap::new();
        let mut bound = alloc::vec::Vec::new();
        for (member, body) in &sources {
            let program = Compiler::with_options(body.to_string(), target, options.clone());
            let program = program.compile().expect(member);
            let mut emit = crate::NativeOptions::new().for_embedded_sources();
            emit.output_kind = crate::OutputKind::Relocatable;
            let image = crate::emit_native_reporting(program, target, emit, None).expect("emit");
            let object = crate::parse_native_elf(&image.image).expect("object");
            let defines = (object.symbols.iter())
                .filter(|s| s.binding != 0 && s.section != crate::NativeSymSection::Undef);
            defined.extend(defines.map(|s| (s.name.clone(), *member)));
            bound.extend(
                object
                    .import_dylib_map
                    .into_iter()
                    .map(|(n, _)| (n, *member)),
            );
        }
        for name in target.c_library_names() {
            let export = target.c_library_binding(name).expect("row");
            let refers = if export.data { name } else { export.symbol };
            bound.push((refers.to_string(), "the C library table"));
        }
        let pe = target.binary_format() == crate::badc_codegen::target::BinaryFormat::Pe;
        for name in crate::runtime::CRT_INTERPOSERS.iter().filter(|_| pe) {
            if !defined.contains_key(*name) {
                wrong.push(alloc::format!(
                    "{target:?}: no libc member defines `{name}`"
                ));
            }
        }
        for (name, by) in bound {
            let interposed = crate::runtime::CRT_INTERPOSERS.contains(&name.as_str());
            if let Some(member) = defined.get(&name).filter(|_| !interposed) {
                wrong.push(alloc::format!(
                    "{target:?}: `{name}` bound by {by}, defined by {member}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
