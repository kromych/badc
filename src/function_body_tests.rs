//! Exercise the common function-body interface with real frontend programs.

use crate::badc_codegen::Target;
use crate::badc_codegen::ssa::bodies::BodyOptions;
use crate::badc_codegen::ssa::shadow::{
    ReachGraph, compute_live_sets, dropped_live_functions, produce_ssa_funcs,
};
use crate::c5::compiler::Compiler;

fn lowered(src: &str, target: Target) -> Result<alloc::vec::Vec<alloc::string::String>, ()> {
    let opts = crate::c5::compiler::CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::with_options(src.into(), target, opts)
        .compile()
        .expect("compile");
    produce_ssa_funcs(&program, target, false, true)
        .map(|funcs| funcs.into_iter().map(|f| f.name).collect())
        .map_err(|_| ())
}

fn walked_names(src: &str, target: Target) -> alloc::vec::Vec<alloc::string::String> {
    lowered(src, target).expect("walk")
}

/// A function with internal linkage is marked so, unless something other than
/// the unit's calls keeps it: `used`, an alias, or the list of constructors or
/// destructors.
#[test]
fn a_function_that_another_caller_reaches_is_not_internal() {
    let src = "static int last;\n\
static void plain(int n) { last ^= n; }\n\
static __attribute__((constructor)) void starts(void) { last = 1; }\n\
static __attribute__((destructor)) void ends(void) { last = 2; }\n\
static __attribute__((used)) void named(int n) { last += n; }\n\
static void aliased(int n) { last -= n; }\n\
void other(int n) __attribute__((alias(\"aliased\")));\n\
void exported(void) { plain(1); starts(); ends(); named(2); aliased(3); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = crate::c5::compiler::CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.into(), target, opts)
            .compile()
            .expect("compile");
        let funcs = produce_ssa_funcs(&program, target, false, true).expect("walk");
        let internal: alloc::vec::Vec<&str> = (funcs.iter())
            .filter(|f| f.is_internal)
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(internal, ["plain"], "{target:?}");
    }
}

#[test]
fn returns_twice_only_guards_indirect_calls_when_the_address_is_taken() {
    let target = Target::LinuxX64;
    for (decl, expr, indirect, direct) in [
        ("int save(void);", "invoke(ordinary)", false, false),
        ("int save(void);", "save() + invoke(ordinary)", false, true),
        ("int save(void);", "invoke(save)", true, false),
        (
            "int save(void) { return 0; }",
            "invoke(ordinary)",
            false,
            false,
        ),
        (
            "inline int save(void) { return 0; }",
            "invoke(save)",
            true,
            false,
        ),
        (
            "int save(void); int (*fp)(void) = save;",
            "invoke(fp)",
            true,
            false,
        ),
        (
            "int save(void); _Thread_local int (*fp)(void) = save;",
            "invoke(fp)",
            true,
            false,
        ),
    ] {
        let src = alloc::format!(
            "__attribute__((returns_twice)) {decl}\n\
             int ordinary(void) {{ return 0; }}\n\
             int invoke(int (*fn)(void)) {{ return fn(); }}\n\
             int main(void) {{ return {expr}; }}"
        );
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let funcs = produce_ssa_funcs(&program, target, false, true).expect("walk");
        let invoke = funcs.iter().find(|f| f.name == "invoke").unwrap();
        assert_eq!(invoke.has_returns_twice_call, indirect, "{decl} {expr}");
        let main = funcs.iter().find(|f| f.name == "main").unwrap();
        assert_eq!(main.has_returns_twice_call, direct, "{decl} {expr}");
    }
}

#[cfg(any(feature = "c3", feature = "fortran", feature = "hare"))]
fn check_returns_twice_import(program: &crate::Program) {
    use crate::badc_codegen::ssa::shadow::prune_ssa_funcs;

    let target = Target::LinuxX64;
    let lowered = |optimize| produce_ssa_funcs(program, target, optimize, true).expect("lower");
    let taken = program.clone().bodies.take().expect("bodies in SSA");
    let taken = prune_ssa_funcs(taken, &ReachGraph::new(program, target), target);
    for (way, funcs) in [
        ("-O0", lowered(false)),
        ("-O", lowered(true)),
        ("taken", taken),
    ] {
        for (name, twice) in [("fork_child", true), ("once", false)] {
            let f = funcs.iter().find(|f| f.name == name).expect(name);
            assert_eq!(f.has_returns_twice_call, twice, "{name} {way}");
        }
    }
}

#[cfg(feature = "c3")]
#[test]
fn returns_twice_uses_the_c3_link_name() {
    let program = crate::c3::compile_source_with_options(
        r#"
            extern fn int duplicate() @cname("vfork");
            extern fn int ordinary();
            fn int fork_child() @export("fork_child") { return duplicate(); }
            fn int once() @export("once") { return ordinary(); }
        "#,
        &crate::c3::CompileOptions {
            target: Target::LinuxX64,
            ..Default::default()
        },
    )
    .expect("compile");
    check_returns_twice_import(&program);
}

#[cfg(feature = "hare")]
#[test]
fn returns_twice_uses_the_hare_link_name() {
    let program = crate::hare::compile_source(
        r#"
            @symbol("vfork") fn duplicate() int;
            fn ordinary() int;
            export fn fork_child() int = duplicate();
            export fn once() int = ordinary();
        "#,
        Target::LinuxX64,
    )
    .expect("compile");
    check_returns_twice_import(&program);
}

#[cfg(feature = "fortran")]
#[test]
fn returns_twice_uses_the_fortran_binding_label() {
    let program = crate::fortran::compile_source_with_options(
        r#"
            function fork_child() bind(c) result(r)
                integer :: r
                interface
                    integer function duplicate() bind(c, name="vfork")
                    end function
                end interface
                r = duplicate()
            end function
            function once() bind(c) result(r)
                integer :: r
                interface
                    integer function ordinary() bind(c)
                    end function
                end interface
                r = ordinary()
            end function
        "#,
        &crate::fortran::CompileOptions {
            target: Target::LinuxX64,
            ..Default::default()
        },
    )
    .expect("compile");
    check_returns_twice_import(&program);
}

#[cfg(feature = "modula2")]
#[test]
fn returns_twice_guards_a_modula2_procedure_parameter() {
    let target = Target::LinuxX64;
    let program = crate::m2::compile_with_options(
        "MODULE Jump;
         FROM SYSTEM IMPORT ADDRESS, ADR;
         FROM libc IMPORT setjmp;
         TYPE Save = PROCEDURE(ADDRESS): INTEGER;
         VAR fn: Save; env: ARRAY [0..511] OF CHAR;
         PROCEDURE Invoke(f: Save; p: ADDRESS): INTEGER;
         BEGIN RETURN f(p) END Invoke;
         BEGIN fn := setjmp; HALT(Invoke(fn, ADR(env))) END Jump.",
        crate::m2::CompileOptions::for_target(target),
    )
    .expect("compile");
    let funcs = produce_ssa_funcs(&program, target, false, true).expect("walk");
    let invoke = funcs
        .iter()
        .find(|f| {
            f.insts
                .iter()
                .any(|i| matches!(i, crate::badc_codegen::ir::Inst::CallIndirect { .. }))
        })
        .expect("indirect call");
    assert!(invoke.has_returns_twice_call);
}

#[cfg(feature = "inline-asm")]
#[test]
fn returns_twice_guard_includes_stack_pointer_clobbers_without_sp_in_the_template() {
    for (target, template, reg, guarded) in [
        (Target::LinuxX64, "nop", "rsp", true),
        (Target::LinuxAarch64, "nop", "sp", true),
        (Target::LinuxAarch64, "nop", "x4", false),
        (Target::LinuxX64, "mov %%rdx, %%rsp", "rdx", false),
    ] {
        let src = alloc::format!(
            r#"int main(void) {{ __asm__ volatile("{template}" ::: "{reg}"); return 0; }}"#
        );
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let funcs = produce_ssa_funcs(&program, target, false, true).expect("walk");
        let main = funcs.iter().find(|f| f.name == "main").unwrap();
        assert_eq!(main.has_sp_asm(), template.contains("rsp"));
        assert_eq!(main.has_returns_twice_call, guarded, "{target:?} {reg}");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn an_asm_template_keeps_the_function_its_assembler_name_names() {
    for (target, template) in [
        (Target::LinuxAarch64, "adr %x0, renamed_target"),
        (Target::LinuxX64, "lea renamed_target(%%rip), %0"),
    ] {
        let src = alloc::format!(
            "static int foo(void) __asm__(\"renamed_target\");\n\
             static int foo(void) {{ return 7; }}\n\
             void *addr_of_target(void) {{ void *p; __asm__(\"{template}\" : \"=r\"(p)); return p; }}\n"
        );
        let names = walked_names(&src, target);
        assert!(
            names.iter().any(|n| n == "renamed_target"),
            "{target:?}: {names:?}"
        );
    }
}

#[test]
fn an_alias_spelling_the_assembler_name_keeps_its_target() {
    let names = walked_names(
        "static int impl(void) __asm__(\"impl_asm\");\n\
         static int impl(void) { return 9; }\n\
         int pub(void) __attribute__((weak, alias(\"impl_asm\")));\n",
        Target::LinuxX64,
    );
    assert!(names.iter().any(|n| n == "impl_asm"), "{names:?}");
}

#[test]
fn an_overflow_builtin_result_pointer_keeps_what_it_reaches() {
    let names = walked_names(
        "static long sink;\n\
         static long *where(void) { return &sink; }\n\
         static int helper(int x) { return x + 1; }\n\
         int (*volatile fp)(int);\n\
         int f(long a) { return __builtin_add_overflow(a, 41L, (fp = helper, where())); }\n",
        Target::LinuxX64,
    );
    for want in ["where", "helper"] {
        assert!(names.iter().any(|n| n == want), "{want}: {names:?}");
    }
}

#[test]
fn data_counted_live_keeps_the_functions_it_names() {
    let src = "static int f(void) { return 1; }\n\
               static int (*const unused[])(void) = { f };\n\
               int main(void) { return 0; }\n";
    let program = Compiler::with_target(src.into(), Target::LinuxX64)
        .compile()
        .expect("compile");
    let graph = ReachGraph::new(&program, Target::LinuxX64);
    let f = crate::c5::irgen::bodies::finished(&program)
        .iter()
        .find(|f| f.name == "f")
        .expect("f")
        .ent_pc;
    assert!(!program.bodies.reachable(&graph, false).contains(&f));
    assert!(program.bodies.reachable(&graph, true).contains(&f));
}

/// A walk error fails the compile only for a live function: a root or a callee.
#[test]
fn a_walk_error_fails_the_compile_only_for_a_live_function() {
    let f = "typedef struct { long a, b; } pair;\n\
             static pair shared;\n\
             static pair f(void) { return __atomic_load_n(&shared, 5); }\n";
    let external = f.replacen("static pair f", "pair f", 1);
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        for (user, live) in [
            ("int g(void) { return sizeof(f()); }", false),
            ("int g(void) { if (0) return f().a; return 0; }", false),
            ("long g(void) { return f().a; }", true),
        ] {
            let src = alloc::format!("{f}{user}\n");
            assert_eq!(lowered(&src, target).is_err(), live, "{target:?}: {user}");
        }
        assert!(lowered(&external, target).is_err(), "{target:?}");
    }
}

/// The AST set holds what the liveness keeps over an unpruned walk, -O0 and -O.
#[test]
fn ast_reachability_keeps_what_the_unpruned_walk_keeps() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/c");
    let mut names: alloc::vec::Vec<alloc::string::String> = std::fs::read_dir(&dir)
        .expect("fixtures")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".c"))
        .collect();
    names.sort();
    let corpus: alloc::vec::Vec<(&str, ())> = names.iter().map(|n| (n.as_str(), ())).collect();
    let checked = core::sync::atomic::AtomicUsize::new(0);
    let target = Target::host();
    let failures = crate::c5::tests::parity_failures(&corpus, |name, _| {
        let src = crate::c5::tests::with_prelude(&crate::c5::tests::load_fixture(name));
        // A fixture this host rejects has no walk to compare.
        let program = Compiler::with_target(src, target).compile().ok()?;
        let graph = ReachGraph::new(&program, target);
        let reachable = program.bodies.reachable(&graph, false);
        let every = crate::c5::irgen::bodies::finished(&program)
            .iter()
            .map(|f| f.ent_pc)
            .collect();
        for optimize in [false, true] {
            let opts = BodyOptions {
                target,
                optimize,
                jump_tables: true,
                strict_align: false,
            };
            let (funcs, failed) = program.bodies.lower(&program, opts, &every);
            let unwalked = failed.iter().map(|&(pc, _)| pc).collect();
            let live = compute_live_sets(&funcs, &unwalked, &graph, false, None).func_pcs;
            if failed.iter().any(|(pc, _)| live.contains(pc)) {
                return None;
            }
            let dropped = dropped_live_functions(&program, &reachable, &live);
            if !dropped.is_empty() {
                return Some(alloc::format!("{name} (optimize {optimize}): {dropped:?}"));
            }
        }
        checked.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        None
    });
    assert!(
        failures.is_empty(),
        "the AST reachability dropped functions the SSA liveness keeps:\n  {}",
        failures.join("\n  ")
    );
    let checked = checked.into_inner();
    assert!(
        checked * 2 > corpus.len(),
        "{checked} of {} fixtures compared",
        corpus.len()
    );
}
