//! The C function bodies as the backend reads them: the functions and
//! data objects each names, and their lowering to SSA.

use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::FunctionSsa;
use crate::badc_codegen::layout::{DataOffsets, DataRemap};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::bodies::{
    BodyOptions, FunctionBodies, Head, ssa_imports, synthetic_body_edges,
};
use crate::badc_codegen::ssa::shadow::{Node, ReachGraph};
use crate::badc_codegen::symbol::Symbol;
use crate::c5::ast::{Expr, ExprId, FinishedFunction};
use crate::c5::irgen::{
    GloAddr, binding_defined_here, bound_later, glo_ident_addr, live_fun_addr_val, live_fun_val,
};
use crate::c5::token::Token;
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// Every node the body of `f` can reference. The arenas are read whole, so no
/// node kind or field hides one; an unevaluated operand's identifiers count.
pub(crate) fn body_edges(
    graph: &ReachGraph,
    symbols: &[Symbol],
    f: &FinishedFunction,
    work: &mut Vec<Node>,
) {
    let ast = &f.ast;
    ast.data_offsets(|off| work.extend(graph.data(off)));
    for (id, e) in ast.exprs.iter().enumerate() {
        let Expr::Ident {
            sym,
            class,
            val,
            is_thread_local,
            ..
        } = *e
        else {
            continue;
        };
        if class == Token::Glo as i64 {
            if !is_thread_local {
                work.extend(match glo_ident_addr(symbols, ast, id as ExprId, sym, val) {
                    GloAddr::Resolved(off) => graph.data(off),
                    GloAddr::Extern => graph.extern_symbol(sym),
                });
            }
        } else if (class == Token::Fun as i64 || binding_defined_here(symbols, sym, class))
            && bound_later(symbols, sym, class).is_none()
        {
            // A call names the body, an inline definition's address the import.
            work.push(Node::Func(live_fun_val(symbols, sym, val) as usize));
            work.push(Node::Func(live_fun_addr_val(symbols, sym, val) as usize));
        }
    }
    for block in &ast.asm_blocks {
        graph.asm_names(&block.block.template, work);
    }
}

/// Names that bind STB_WEAK as function definitions another unit's may
/// replace: `weak` attributes and asm `.weak`, not pick-any definitions.
fn weak_function_names(program: &Program) -> alloc::collections::BTreeSet<&str> {
    use crate::c5::token::Token;
    program
        .symbols
        .iter()
        .filter(|s| s.is_weak && !s.pick_any && s.class == Token::Fun as i64 && !s.name.is_empty())
        .map(|s| s.def_link_name())
        .chain(program.asm_weak_names.iter().map(|s| s.as_str()))
        .collect()
}

/// Explicit `__attribute__((section))` placement per defined function.
fn function_sections(
    program: &Program,
) -> alloc::collections::BTreeMap<&str, &alloc::string::String> {
    use crate::c5::token::Token;
    program
        .symbols
        .iter()
        .filter(|s| s.class == Token::Fun as i64 && s.defined_here)
        .filter_map(|s| Some((s.def_link_name(), s.section_name.as_ref()?)))
        .collect()
}

/// `__attribute__((patchable_function_entry(N, M)))` per defined function.
fn function_patchable_entries(program: &Program) -> alloc::collections::BTreeMap<&str, (u32, u32)> {
    use crate::c5::token::Token;
    program
        .symbols
        .iter()
        .filter(|s| s.class == Token::Fun as i64 && s.defined_here)
        .filter_map(|s| Some((s.def_link_name(), s.patchable_function_entry?)))
        .collect()
}

/// The `-fsanitize=function` type hash per defined function.
fn function_type_hashes(
    program: &Program,
) -> alloc::collections::BTreeMap<&str, crate::badc_codegen::op::FunctionTypeHash> {
    use crate::c5::token::Token;
    (program.symbols.iter())
        .filter(|s| s.class == Token::Fun as i64 && s.defined_here)
        .filter_map(|s| Some((s.def_link_name(), s.function_type_hash?)))
        .collect()
}

/// Names of defined functions carrying `no_instrument_function`.
fn no_instrument_function_names(program: &Program) -> alloc::collections::BTreeSet<&str> {
    defined_function_names(program, |s| s.no_instrument_function)
}

/// Names of defined functions carrying `no_stack_protector`.
fn no_stack_protector_names(program: &Program) -> alloc::collections::BTreeSet<&str> {
    defined_function_names(program, |s| s.no_stack_protector)
}

fn defined_function_names(
    program: &Program,
    marked: impl Fn(&crate::badc_codegen::symbol::Symbol) -> bool,
) -> alloc::collections::BTreeSet<&str> {
    use crate::c5::token::Token;
    program
        .symbols
        .iter()
        .filter(|s| s.class == Token::Fun as i64 && s.defined_here && marked(s))
        .map(|s| s.def_link_name())
        .collect()
}

/// Assembler name per function identifier the unit emits under a name
/// other than the identifier: a GNU asm label, or an inline definition's
/// private body name. Only renamed entries appear; every other function
/// emits under its identifier.
fn renamed_functions(
    symbols: &[Symbol],
) -> alloc::collections::BTreeMap<&str, &alloc::string::String> {
    symbols.iter().filter_map(function_rename).collect()
}

fn function_rename(
    s: &crate::badc_codegen::symbol::Symbol,
) -> Option<(&str, &alloc::string::String)> {
    use crate::c5::token::Token;
    if s.class != Token::Fun as i64 || s.name.is_empty() {
        return None;
    }
    Some((
        s.name.as_str(),
        s.inline_body_name.as_ref().or(s.asm_name.as_ref())?,
    ))
}

/// The assembler name the walk emits `f` under.
fn emitted_name<'p>(
    renamed: &alloc::collections::BTreeMap<&str, &'p alloc::string::String>,
    f: &'p crate::c5::ast::FinishedFunction,
) -> &'p str {
    renamed
        .get(f.name.as_str())
        .map_or(f.name.as_str(), |&n| n.as_str())
}

/// Names of function definitions with internal linkage (C99 6.2.2).
fn internal_function_names(program: &Program) -> alloc::collections::BTreeSet<&str> {
    use crate::badc_codegen::symbol::Linkage;
    use crate::c5::token::Token;
    program
        .symbols
        .iter()
        .filter(|s| {
            s.linkage == Linkage::Internal
                && s.class == Token::Fun as i64
                && s.defined_here
                && !s.name.is_empty()
        })
        .map(|s| s.def_link_name())
        .collect()
}

/// The C frontend's bodies: each function's AST, which the walk lowers,
/// and the helpers the compiler built in SSA (import trampolines, the CRT
/// entry, destructor lists).
#[derive(Clone, Debug, Default)]
pub(crate) struct CBodies {
    pub(crate) functions: Vec<FinishedFunction>,
    pub(crate) synthetic: Vec<FunctionSsa>,
}

/// The function ASTs of a C program.
#[cfg(test)]
pub(crate) fn finished(program: &Program) -> &[FinishedFunction] {
    program.bodies.of::<CBodies>().map_or(&[], |b| &b.functions)
}

impl DataOffsets for CBodies {
    fn remap_data_offsets(&mut self, r: &dyn DataRemap) {
        for f in &mut self.functions {
            f.remap_data_offsets(r);
        }
        for f in &mut self.synthetic {
            f.remap_data_offsets(r);
        }
    }
}

impl FunctionBodies for CBodies {
    fn heads<'a>(&'a self, symbols: &'a [Symbol]) -> Vec<Head<'a>> {
        let renamed = renamed_functions(symbols);
        let walked = self.functions.iter().map(|f| Head {
            ent_pc: f.ent_pc,
            link_name: emitted_name(&renamed, f),
            source_name: Some(&f.name),
        });
        let synthetic = self.synthetic.iter().map(|f| Head {
            ent_pc: f.ent_pc,
            link_name: &f.name,
            source_name: None,
        });
        walked.chain(synthetic).collect()
    }

    fn reachable(&self, graph: &ReachGraph, all_data: bool) -> BTreeSet<usize> {
        let by_ent: BTreeMap<usize, &FinishedFunction> =
            self.functions.iter().map(|f| (f.ent_pc, f)).collect();
        let synthetic: BTreeMap<usize, &FunctionSsa> =
            self.synthetic.iter().map(|f| (f.ent_pc, f)).collect();
        let defined = by_ent.keys().chain(synthetic.keys()).copied().collect();
        let (funcs, _) = graph.solve(&defined, None, all_data, |pc, work| {
            if let Some(f) = by_ent.get(&pc) {
                body_edges(graph, &graph.program.symbols, f, work);
            } else if let Some(f) = synthetic.get(&pc) {
                synthetic_body_edges(f, work);
            }
        });
        funcs
    }

    /// Walks each function `reachable` holds and adds the synthetic bodies;
    /// a failed walk leaves its function out.
    fn lower(
        &self,
        program: &Program,
        opts: BodyOptions,
        reachable: &BTreeSet<usize>,
    ) -> (Vec<FunctionSsa>, Vec<(usize, C5Error)>) {
        let BodyOptions {
            target,
            optimize,
            jump_tables,
        } = opts;
        // Walker entries from AST snapshots, keyed by ent_pc.
        let mut walker_pcs: alloc::collections::BTreeSet<usize> =
            alloc::collections::BTreeSet::new();
        let weak_names = weak_function_names(program);
        let internal_names = internal_function_names(program);
        let sections = function_sections(program);
        let patchable_entries = function_patchable_entries(program);
        let type_hashes = function_type_hashes(program);
        let no_instrument = no_instrument_function_names(program);
        let no_stack_protector = no_stack_protector_names(program);
        let no_shadow_call_stack = defined_function_names(program, |s| s.no_shadow_call_stack);
        let renamed = renamed_functions(&program.symbols);
        let mut out: Vec<FunctionSsa> = Vec::with_capacity(self.functions.len());
        let mut failed = Vec::new();
        let mut ordered: Vec<usize> = (0..self.functions.len()).collect();
        ordered.sort_by_key(|&i| self.functions[i].ent_pc);
        for i in ordered {
            let f = &self.functions[i];
            if !reachable.contains(&f.ent_pc) {
                continue;
            }
            walker_pcs.insert(f.ent_pc);
            let walked = crate::c5::irgen::walk_function(
                f,
                &program.symbols,
                &program.structs,
                &program.quals,
                target,
                optimize,
                jump_tables,
                crate::badc_codegen::NamedRefs::of(program),
                program.freestanding,
                (
                    program.x86_features,
                    program.no_fp_regs,
                    program.wasm_simd128,
                ),
            )
            .map_err(|e| {
                // A deliberate rejection is an ordinary diagnostic; the
                // `internal compiler error` marker stays reserved for a broken
                // invariant, which also reports the offending node.
                if e.is_internal() {
                    C5Error::internal(alloc::format!(
                        "irgen: function `{}` (ent_pc={}): {}",
                        f.name,
                        f.ent_pc,
                        e,
                    ))
                } else {
                    C5Error::hard(
                        Code::UNSUPPORTED,
                        alloc::format!("in function `{}`: {}", f.name, e,),
                    )
                }
            });
            let (mut func, funclets) = match walked {
                Ok(walked) => walked,
                Err(e) => {
                    failed.push((f.ent_pc, e));
                    continue;
                }
            };
            // `FunctionSsa::name` is the assembler name from here down: it feeds
            // `Build::func_names`, every writer's symbol table, and the bare-name
            // lookup an inline-asm `call`/`bl` resolves against. The identifier
            // stays available through `Program::symbols` for DWARF.
            func.name = alloc::string::String::from(emitted_name(&renamed, f));
            func.is_inline = f.is_inline;
            func.is_always_inline = f.is_always_inline;
            func.is_noinline = f.is_noinline;
            func.is_naked = f.is_naked;
            func.is_noreturn = f.is_noreturn;
            func.fenv_access = f.fenv_access;
            func.conv = f.conv;
            func.is_weak = weak_names.contains(func.name.as_str());
            func.is_internal = internal_names.contains(func.name.as_str());
            func.section = sections.get(func.name.as_str()).map(|s| (*s).clone());
            func.patchable_entry = patchable_entries.get(func.name.as_str()).copied();
            func.type_hash = type_hashes.get(func.name.as_str()).copied();
            func.no_instrument = no_instrument.contains(func.name.as_str());
            func.no_stack_protector = no_stack_protector.contains(func.name.as_str());
            func.ssp.no_shadow_call_stack = no_shadow_call_stack.contains(func.name.as_str());
            // Seed declared multi-cell extents alongside the synthetic ones the
            // walker recorded. Slot coalescing reserves every interior cell.
            func.multi_cell_slots.extend_from_slice(&f.multi_cell_slots);
            func.array_slots.extend_from_slice(&f.array_slots);
            func.vector_objects.extend_from_slice(&f.vector_objects);
            // `n_params` on FinishedFunction is the parser's
            // declared count. The codegen prologue spills the
            // matching host-arg regs into slots [2, 2+n). Use the
            // max of the declared count and the touched count
            // (`walker_param_count`): a struct-by-value param
            // wraps its slot-2 read inside the entry-Mcpy whose
            // dst is `slot -N`, so the touched scan would miss
            // slot 2 and the codegen wouldn't spill the host arg
            // -- the callee then reads junk for the struct
            // address. The walker's count covers a hidden result pointer.
            let touched = walker_param_count(&func);
            func.n_params = touched.max(f.n_params).max(func.n_params);
            // A funclet takes cl's name, `$filt$` or `$fin$` and its number
            // after its function's, and the function's section.
            for mut funclet in funclets {
                let index = funclet.ent_pc - f.end_pc;
                funclet.name = alloc::format!("{}{}{index}", func.name, funclet.name);
                funclet.is_internal = true;
                funclet.section = func.section.clone();
                walker_pcs.insert(funclet.ent_pc);
                out.push(funclet);
            }
            out.push(func);
        }
        // The synthetic bodies join keyed by ent_pc, one entry per pc.
        let mut covered_pcs: alloc::collections::BTreeSet<usize> =
            walker_pcs.iter().copied().collect();
        for f in &self.synthetic {
            if covered_pcs.insert(f.ent_pc) {
                out.push(f.clone());
            }
        }
        out.sort_by_key(|f| f.ent_pc);
        // Correctness cleanup at every optimization level, before the
        // caller's static DCE reads the call graph: fold constant-condition
        // branches the walker could not drop (constant loop conditions)
        // and delete the unreachable blocks they orphan -- including the
        // tails sealed off behind `noreturn` calls -- so a dead arm's
        // calls neither pin a static function nor lower into calls
        // and relocations against symbols the program never references.
        // The fixed point also resolves a merge phi that a pruned branch
        // collapses to one incoming. The -O pipeline reruns this post-inline.
        crate::badc_codegen::passes::noreturn::run(&mut out, program, false);
        crate::badc_codegen::passes::simplify_branches::run(&mut out);
        (out, failed)
    }

    fn imports(&self, used: &mut dyn FnMut(i64)) {
        // A `Sys` identifier names an import, called or with its address
        // taken; `val` is the binding's flat index.
        for f in &self.functions {
            for expr in &f.ast.exprs {
                if let Expr::Ident { class, val, .. } = expr
                    && *class == Token::Sys as i64
                {
                    used(*val);
                }
            }
        }
        ssa_imports(&self.synthetic, used);
    }

    fn label_data_slots(&self) -> Vec<(u64, usize)> {
        (self.functions.iter())
            .flat_map(|f| f.label_data_slots.iter().map(|s| (s.data_offset, f.ent_pc)))
            .collect()
    }

    fn retain(&mut self, live: &BTreeSet<usize>, leak: bool) {
        let (kept, dead) = (core::mem::take(&mut self.functions).into_iter())
            .partition(|f| live.contains(&f.ent_pc));
        self.functions = kept;
        if leak {
            core::mem::forget::<Vec<FinishedFunction>>(dead);
        }
    }

    #[cfg(feature = "linker")]
    fn rename(&mut self, from: usize, to: usize, name: &str) {
        for f in self.functions.iter_mut().filter(|f| f.ent_pc == from) {
            f.end_pc = to + (f.end_pc - f.ent_pc);
            f.ent_pc = to;
            f.name = name.into();
        }
    }

    fn clone_box(&self) -> Box<dyn FunctionBodies> {
        Box::new(self.clone())
    }
}

/// Maximum param slot the function reads or writes. C5's
/// calling convention places declared param `i` (0-indexed) at
/// frame slot `i + 2`; the codegen prologue spills the matching
/// argument register into that slot. Returns the *touched*
/// count -- a declared-but-unused param is dropped so the frame
/// matches the body's actual reads.
fn walker_param_count(func: &FunctionSsa) -> usize {
    use crate::badc_codegen::ir::Inst;
    let mut max_seen: Option<i64> = None;
    for inst in &func.insts {
        let slot = match inst {
            Inst::LoadLocal { off, .. } => Some(*off),
            Inst::StoreLocal { off, .. } => Some(*off),
            Inst::LocalAddr(off) => Some(*off),
            _ => None,
        };
        if let Some(s) = slot
            && s >= 2
        {
            max_seen = Some(max_seen.map_or(s, |m| m.max(s)));
        }
    }
    // Param `i` (0-indexed) sits at slot `i + 2`, so the count
    // is `max_slot - 1` (e.g. only slot 2 touched -> 1 param).
    match max_seen {
        Some(s) => (s - 1).max(0) as usize,
        None => 0,
    }
}
