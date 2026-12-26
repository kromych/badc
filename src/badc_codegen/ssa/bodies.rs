//! The function bodies a unit hands the backend, each frontend in its own
//! form behind [`FunctionBodies`]: what the prune ahead of lowering reads,
//! and the lowering to SSA.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::shadow::{Node, ReachGraph};
use crate::badc_codegen::Target;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{FunctionSsa, Inst, Terminator};
use crate::badc_codegen::layout::{DataOffsets, DataRemap};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::symbol::Symbol;

/// A body's entry pc and the names it goes by.
pub(crate) struct Head<'a> {
    pub ent_pc: usize,
    /// The assembler name, which asm templates and the link see.
    pub link_name: &'a str,
    /// The declared name of a body lowered from source; such a body is
    /// lowered only when reachable.
    pub source_name: Option<&'a str>,
}

/// The inputs of a lowering to SSA that the lowering's options fix.
#[derive(Clone, Copy)]
pub(crate) struct BodyOptions {
    pub target: Target,
    pub optimize: bool,
    pub jump_tables: bool,
}

/// A frontend's function bodies as the backend reads them.
pub(crate) trait FunctionBodies:
    DataOffsets + core::fmt::Debug + Send + core::any::Any
{
    /// Every body.
    fn heads<'a>(&'a self, symbols: &'a [Symbol]) -> Vec<Head<'a>>;
    /// The bodies a root of `graph` reaches, every object live under `all_data`.
    fn reachable(&self, graph: &ReachGraph, all_data: bool) -> BTreeSet<usize>;
    /// The bodies `reachable` holds in SSA, in entry-pc order, and the error
    /// of each that failed to lower, by entry pc.
    fn lower(
        &self,
        program: &Program,
        opts: BodyOptions,
        reachable: &BTreeSet<usize>,
    ) -> (Vec<FunctionSsa>, Vec<(usize, C5Error)>);
    /// Each import binding the bodies name, first use first.
    fn imports(&self, used: &mut dyn FnMut(i64));
    /// Data slots holding a `&&label` address, each with the entry pc of
    /// the function the label lives in.
    fn label_data_slots(&self) -> Vec<(u64, usize)>;
    /// Drops the bodies `live` lacks; under `leak` their storage stays
    /// allocated, for a process that exits before it would be reused.
    fn retain(&mut self, live: &BTreeSet<usize>, leak: bool);
    /// Moves the body at `from` to the free entry pc `to`, under `name`.
    #[cfg(feature = "linker")]
    fn rename(&mut self, from: usize, to: usize, name: &str);
    /// Rebind references to objects whose definition another unit supplies.
    /// A frontend lowering after the join already sees the updated symbols.
    #[cfg(feature = "linker")]
    fn redirect_data(&mut self, _symbols: &BTreeMap<i64, u32>) {}
    fn clone_box(&self) -> Box<dyn FunctionBodies>;
}

/// A unit's [`FunctionBodies`].
pub(crate) struct Bodies(Box<dyn FunctionBodies>);

impl Bodies {
    pub(crate) fn new(bodies: impl FunctionBodies) -> Self {
        Bodies(Box::new(bodies))
    }

    /// The bodies as `T`, when they are one.
    #[cfg(test)]
    pub(crate) fn of<T: FunctionBodies>(&self) -> Option<&T> {
        (&*self.0 as &dyn core::any::Any).downcast_ref()
    }
}

impl Default for Bodies {
    fn default() -> Self {
        Self::new(SsaBodies::default())
    }
}

impl Clone for Bodies {
    fn clone(&self) -> Self {
        Bodies(self.0.clone_box())
    }
}

impl core::fmt::Debug for Bodies {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl core::ops::Deref for Bodies {
    type Target = dyn FunctionBodies;
    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

impl core::ops::DerefMut for Bodies {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut *self.0
    }
}

/// Bodies a frontend lowered to SSA itself.
#[derive(Clone, Debug, Default)]
pub(crate) struct SsaBodies(pub(crate) Vec<FunctionSsa>);

/// Resolve calls and stack switches before any pass can reuse frame slots.
/// A function pointer can reach a different body through memory or an
/// argument. Once a returns-twice address is taken, conservatively guard
/// indirect callers throughout the unit, including earlier bodies.
pub(super) fn mark_returns_twice(program: &Program, target: Target, funcs: &mut [FunctionSsa]) {
    use crate::badc_codegen::ir::returns_twice_fn_name;
    use crate::badc_codegen::symbol::SymbolClass;

    let mut entries: BTreeSet<_> = program
        .extern_function_imports
        .iter()
        .filter(|(_, name)| returns_twice_fn_name(name))
        .map(|&(pc, _)| pc)
        .collect();
    let mut bindings: BTreeSet<_> = program
        .dylibs
        .iter()
        .flat_map(|lib| &lib.bindings)
        .enumerate()
        .filter(|(_, b)| {
            !b.is_data
                && (returns_twice_fn_name(&b.local_name) || returns_twice_fn_name(&b.real_symbol))
        })
        .map(|(i, _)| i as i64)
        .collect();
    for s in &program.symbols {
        if s.is_returns_twice_callee() {
            if s.is_fun_entity() && (s.val > 0 || s.val == 0 && s.defined_here) {
                entries.insert(s.val as usize);
                // C inline definitions use a separate import for their address.
                if let Some(pc) = s.inline_addr_pc {
                    entries.insert(pc as usize);
                }
            } else if s.class == SymbolClass::Sys as i64 {
                bindings.insert(s.val);
            }
        }
    }
    for &(pc, binding) in &program.sys_trampolines {
        if bindings.contains(&binding) {
            entries.insert(pc as usize);
        }
    }
    if !entries.is_empty() {
        for (alias, pc) in super::shadow::alias_import_bindings(program) {
            if entries.contains(&pc) {
                entries.insert(alias);
            }
        }
    }
    let mut taken = program
        .code_relocs
        .iter()
        .chain(&program.tls_code_relocs)
        .any(|r| entries.contains(&(r.target_ent_pc as usize)));
    let returns_twice = |&(_, sym): &(u32, u32)| {
        program
            .symbols
            .get(sym as usize)
            .is_some_and(Symbol::is_returns_twice_callee)
    };
    let mut indirect = Vec::new();
    for (index, f) in funcs.iter_mut().enumerate() {
        f.has_returns_twice_call |= f.extern_call_refs.iter().any(returns_twice);
        taken |= f.extern_imm_code_refs.iter().any(returns_twice);
        let mut calls_indirectly = false;
        for (site, inst) in f.insts.iter().enumerate() {
            // Entry zero can be a real definition or an unresolved symbol
            // reference. The latter was checked by symbol above.
            let resolved = |pc: usize, refs: &[(u32, u32)]| {
                entries.contains(&pc) && (pc != 0 || !refs.iter().any(|&(v, _)| v as usize == site))
            };
            match inst {
                Inst::Call { target_pc, .. } => {
                    f.has_returns_twice_call |= resolved(*target_pc, &f.extern_call_refs)
                }
                Inst::CallExt { binding_idx, .. } => {
                    f.has_returns_twice_call |= bindings.contains(binding_idx)
                }
                Inst::ImmCode(pc) => taken |= resolved(*pc, &f.extern_imm_code_refs),
                Inst::ImmExtCode(binding) => taken |= bindings.contains(binding),
                Inst::CallIndirect { .. } => calls_indirectly = true,
                // has_sp_asm already guards templates naming sp. A clobber
                // can move it without any mention in the template.
                Inst::InlineAsm { asm, .. } => f.has_returns_twice_call |= asm.clobbers_sp(target),
                _ => {}
            }
        }
        if calls_indirectly && !f.has_returns_twice_call {
            indirect.push(index);
        }
    }
    if taken {
        for index in indirect {
            funcs[index].has_returns_twice_call = true;
        }
    }
}

impl DataOffsets for SsaBodies {
    fn remap_data_offsets(&mut self, r: &dyn DataRemap) {
        for f in &mut self.0 {
            f.remap_data_offsets(r);
        }
    }
}

impl FunctionBodies for SsaBodies {
    fn heads<'a>(&'a self, _: &'a [Symbol]) -> Vec<Head<'a>> {
        let head = |f: &'a FunctionSsa| Head {
            ent_pc: f.ent_pc,
            link_name: &f.name,
            source_name: None,
        };
        self.0.iter().map(head).collect()
    }

    fn reachable(&self, graph: &ReachGraph, all_data: bool) -> BTreeSet<usize> {
        let by_ent: BTreeMap<usize, &FunctionSsa> = self.0.iter().map(|f| (f.ent_pc, f)).collect();
        let defined = by_ent.keys().copied().collect();
        let (funcs, _) = graph.solve(&defined, None, all_data, |pc, work| {
            if let Some(f) = by_ent.get(&pc) {
                let counts = super::operands::compute_use_counts(f);
                super::shadow::ssa_body_edges(f, &counts, graph, work);
            }
        });
        funcs
    }

    fn lower(
        &self,
        _: &Program,
        _: BodyOptions,
        reachable: &BTreeSet<usize>,
    ) -> (Vec<FunctionSsa>, Vec<(usize, C5Error)>) {
        let mut covered = BTreeSet::new();
        let mut out: Vec<FunctionSsa> = (self.0.iter())
            .filter(|f| reachable.contains(&f.ent_pc) && covered.insert(f.ent_pc))
            .cloned()
            .collect();
        out.sort_by_key(|f| f.ent_pc);
        (out, Vec::new())
    }

    fn imports(&self, used: &mut dyn FnMut(i64)) {
        ssa_imports(&self.0, used);
    }

    fn label_data_slots(&self) -> Vec<(u64, usize)> {
        Vec::new()
    }

    fn retain(&mut self, live: &BTreeSet<usize>, leak: bool) {
        let (kept, dead) =
            (core::mem::take(&mut self.0).into_iter()).partition(|f| live.contains(&f.ent_pc));
        self.0 = kept;
        if leak {
            core::mem::forget::<Vec<FunctionSsa>>(dead);
        }
    }

    #[cfg(feature = "linker")]
    fn rename(&mut self, from: usize, to: usize, name: &str) {
        for f in self.0.iter_mut().filter(|f| f.ent_pc == from) {
            f.end_pc = to + (f.end_pc - f.ent_pc);
            f.ent_pc = to;
            f.name = name.into();
            f.is_weak = false;
            f.is_internal = true;
        }
    }

    #[cfg(feature = "linker")]
    fn redirect_data(&mut self, symbols: &BTreeMap<i64, u32>) {
        for f in &mut self.0 {
            let named: BTreeSet<_> = f.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();
            for (v, inst) in f.insts.iter_mut().enumerate() {
                if let Inst::ImmData(off) = inst
                    && let Some(&sym) = symbols.get(off)
                    && !named.contains(&(v as u32))
                {
                    f.extern_imm_data_refs.push((v as u32, sym));
                    *off = 0;
                }
            }
        }
    }

    fn clone_box(&self) -> Box<dyn FunctionBodies> {
        Box::new(self.clone())
    }
}

/// The bodies of a program a frontend lowered to SSA itself.
#[cfg(test)]
pub(crate) fn prebuilt(program: &Program) -> &[FunctionSsa] {
    program.bodies.of::<SsaBodies>().map_or(&[], |b| &b.0)
}

/// Each import binding `funcs` call or take the address of, first use first.
pub(crate) fn ssa_imports(funcs: &[FunctionSsa], used: &mut dyn FnMut(i64)) {
    for func in funcs {
        for inst in &func.insts {
            if let Inst::CallExt { binding_idx, .. } | Inst::ImmExtCode(binding_idx) = inst {
                used(*binding_idx);
            }
        }
        for blk in &func.blocks {
            if let Terminator::TailExt(idx) = blk.terminator {
                used(idx);
            }
        }
    }
}

/// The functions a body the compiler built in SSA calls or takes the
/// address of.
pub(crate) fn synthetic_body_edges(f: &FunctionSsa, work: &mut Vec<Node>) {
    for inst in &f.insts {
        if let Inst::Call { target_pc: pc, .. } | Inst::ImmCode(pc) = inst {
            work.push(Node::Func(*pc));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::shadow::{
        ReachGraph, compute_live_sets, dropped_live_functions, produce_ssa_funcs,
    };
    use super::BodyOptions;
    use crate::badc_codegen::Target;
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
    fn check_returns_twice_import(program: &super::Program) {
        for optimize in [false, true] {
            let funcs =
                produce_ssa_funcs(program, Target::LinuxX64, optimize, true).expect("lower");
            for (name, twice) in [("fork_child", true), ("once", false)] {
                let f = funcs.iter().find(|f| f.name == name).expect(name);
                assert_eq!(
                    f.has_returns_twice_call, twice,
                    "{name} optimize={optimize}"
                );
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
                    .any(|i| matches!(i, super::Inst::CallIndirect { .. }))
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
}
