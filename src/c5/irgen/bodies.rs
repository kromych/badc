//! The C function bodies as the backend reads them: the functions and
//! data objects each names, and their lowering to SSA.

use crate::c5::Target;
use crate::c5::ast::{Expr, ExprId, FinishedFunction};
use crate::c5::codegen::ssa::shadow::{Node, ReachGraph};
use crate::c5::diag::Code;
use crate::c5::error::C5Error;
use crate::c5::ir::FunctionSsa;
use crate::c5::irgen::{
    GloAddr, binding_defined_here, bound_later, glo_ident_addr, live_fun_addr_val, live_fun_val,
};
use crate::c5::program::Program;
use crate::c5::symbol::Symbol;
use crate::c5::token::Token;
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
            if !is_thread_local
                && let GloAddr::Resolved(off) = glo_ident_addr(symbols, ast, id as ExprId, sym, val)
            {
                work.extend(graph.data(off));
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
fn function_type_hashes(program: &Program) -> alloc::collections::BTreeMap<&str, u32> {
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
    marked: impl Fn(&crate::c5::symbol::Symbol) -> bool,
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
    program: &Program,
) -> alloc::collections::BTreeMap<&str, &alloc::string::String> {
    program.symbols.iter().filter_map(function_rename).collect()
}

pub(crate) fn function_rename(
    s: &crate::c5::symbol::Symbol,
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

/// The assembler name [`walk_program`] emits `f` under.
pub(crate) fn emitted_name<'p>(
    renamed: &alloc::collections::BTreeMap<&str, &'p alloc::string::String>,
    f: &'p crate::c5::ast::FinishedFunction,
) -> &'p str {
    renamed
        .get(f.name.as_str())
        .map_or(f.name.as_str(), |&n| n.as_str())
}

/// Names of function definitions with internal linkage (C99 6.2.2).
fn internal_function_names(program: &Program) -> alloc::collections::BTreeSet<&str> {
    use crate::c5::symbol::Linkage;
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

/// Walks each entry of `program.finished_functions` that `reachable` holds
/// and adds the synthetic and linked bodies, in `ent_pc` order; a failed
/// walk leaves its function out and its error, by entry pc, in the second.
pub(crate) fn walk_program(
    program: &Program,
    target: Target,
    optimize: bool,
    jump_tables: bool,
    reachable: &alloc::collections::BTreeSet<usize>,
) -> (Vec<FunctionSsa>, Vec<(usize, C5Error)>) {
    // Walker entries from AST snapshots, keyed by ent_pc.
    let mut walker_pcs: alloc::collections::BTreeSet<usize> = alloc::collections::BTreeSet::new();
    let weak_names = weak_function_names(program);
    let internal_names = internal_function_names(program);
    let sections = function_sections(program);
    let patchable_entries = function_patchable_entries(program);
    let type_hashes = function_type_hashes(program);
    let no_instrument = no_instrument_function_names(program);
    let no_stack_protector = no_stack_protector_names(program);
    let renamed = renamed_functions(program);
    let mut out: Vec<FunctionSsa> = Vec::with_capacity(program.finished_functions.len());
    let mut failed = Vec::new();
    let mut ordered: Vec<usize> = (0..program.finished_functions.len()).collect();
    ordered.sort_by_key(|&i| program.finished_functions[i].ent_pc);
    for i in ordered {
        let f = &program.finished_functions[i];
        if !reachable.contains(&f.ent_pc) {
            continue;
        }
        walker_pcs.insert(f.ent_pc);
        let walked = crate::c5::irgen::walk_function(
            f,
            &program.symbols,
            &program.structs,
            target,
            optimize,
            jump_tables,
            crate::c5::codegen::NamedRefs::of(program),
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
    // Parser-emitted helpers (sys-trampolines) come through
    // `program.synthetic_ssa_funcs`. `program.user_ssa_funcs`
    // carries every other walker-translated function not present
    // in `finished_functions`. Merge both into the output, keyed
    // by ent_pc to keep the entry-per-PC invariant.
    let mut covered_pcs: alloc::collections::BTreeSet<usize> = walker_pcs.iter().copied().collect();
    for f in &program.synthetic_ssa_funcs {
        if covered_pcs.insert(f.ent_pc) {
            out.push(f.clone());
        }
    }
    for f in &program.user_ssa_funcs {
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
    crate::c5::codegen::passes::noreturn::run(&mut out, program, false);
    crate::c5::codegen::passes::simplify_branches::run(&mut out);
    (out, failed)
}

/// Maximum param slot the function reads or writes. C5's
/// calling convention places declared param `i` (0-indexed) at
/// frame slot `i + 2`; the codegen prologue spills the matching
/// argument register into that slot. Returns the *touched*
/// count -- a declared-but-unused param is dropped so the frame
/// matches the body's actual reads.
fn walker_param_count(func: &FunctionSsa) -> usize {
    use crate::c5::ir::Inst;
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
