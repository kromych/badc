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
pub struct Head<'a> {
    pub ent_pc: usize,
    /// The assembler name, which asm templates and the link see.
    pub link_name: &'a str,
    /// The declared name of a body lowered from source; such a body is
    /// lowered only when reachable.
    pub source_name: Option<&'a str>,
}

/// The inputs of a lowering to SSA that the lowering's options fix.
#[derive(Clone, Copy)]
pub struct BodyOptions {
    pub target: Target,
    pub optimize: bool,
    pub jump_tables: bool,
    /// `-mstrict-align`: each access has to be proven aligned, or is made in parts.
    pub strict_align: bool,
}

/// A frontend's function bodies as the backend reads them.
pub trait FunctionBodies: DataOffsets + core::fmt::Debug + Send + core::any::Any {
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
    /// Hands over bodies that are in SSA already, for a lowering that is the
    /// last to read them. Their names and imports stay.
    fn take_ssa(&mut self) -> Option<TakenSsa> {
        None
    }
    /// Moves the body at `from` to the free entry pc `to`, under `name`.
    fn rename(&mut self, from: usize, to: usize, name: &str);
    /// Rebind references to objects whose definition another unit supplies.
    /// A frontend lowering after the join already sees the updated symbols.
    #[cfg(feature = "linker")]
    fn redirect_data(&mut self, _symbols: &BTreeMap<i64, u32>) {}
    fn clone_box(&self) -> Box<dyn FunctionBodies>;
}

/// Bodies in SSA, and what their program keeps of them.
pub struct TakenSsa {
    funcs: Vec<FunctionSsa>,
    left: TakenBodies,
}

/// A unit's [`FunctionBodies`].
pub struct Bodies(Box<dyn FunctionBodies>);

impl Bodies {
    /// [`FunctionBodies::take_ssa`], leaving the names and the imports here.
    #[cfg(feature = "native-emit")]
    pub fn take(&mut self) -> Option<Vec<FunctionSsa>> {
        let TakenSsa { funcs, left } = self.0.take_ssa()?;
        *self = Self::new(left);
        Some(funcs)
    }

    pub fn new(bodies: impl FunctionBodies) -> Self {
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
pub struct SsaBodies(pub Vec<FunctionSsa>);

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
        reachable_ssa(&self.0, graph, all_data)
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

    fn take_ssa(&mut self) -> Option<TakenSsa> {
        let funcs = core::mem::take(&mut self.0);
        let left = TakenBodies(funcs.iter().map(TakenBody::of).collect());
        Some(TakenSsa { funcs, left })
    }

    fn retain(&mut self, live: &BTreeSet<usize>, leak: bool) {
        let (kept, dead) =
            (core::mem::take(&mut self.0).into_iter()).partition(|f| live.contains(&f.ent_pc));
        self.0 = kept;
        if leak {
            core::mem::forget::<Vec<FunctionSsa>>(dead);
        }
    }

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

/// The bodies of `funcs` that a root of `graph` reaches, every object live
/// under `all_data`.
pub(crate) fn reachable_ssa(
    funcs: &[FunctionSsa],
    graph: &ReachGraph,
    all_data: bool,
) -> BTreeSet<usize> {
    let by_ent: BTreeMap<usize, &FunctionSsa> = funcs.iter().map(|f| (f.ent_pc, f)).collect();
    let defined = by_ent.keys().copied().collect();
    let (reached, _) = graph.solve(&defined, None, all_data, |pc, work| {
        if let Some(f) = by_ent.get(&pc) {
            let counts = super::operands::compute_use_counts(f);
            super::shadow::ssa_body_edges(f, &counts, graph, work);
        }
    });
    reached
}

/// What is left of a body in SSA that a lowering has taken over.
#[derive(Clone, Debug)]
struct TakenBody {
    ent_pc: usize,
    name: alloc::string::String,
    /// The import bindings that it names.
    imports: Vec<i64>,
}

impl TakenBody {
    fn of(f: &FunctionSsa) -> Self {
        let mut imports = Vec::new();
        ssa_imports(core::slice::from_ref(f), &mut |binding| {
            if !imports.contains(&binding) {
                imports.push(binding);
            }
        });
        Self {
            ent_pc: f.ent_pc,
            name: f.name.clone(),
            imports,
        }
    }
}

#[derive(Clone, Debug)]
struct TakenBodies(Vec<TakenBody>);

impl DataOffsets for TakenBodies {
    fn remap_data_offsets(&mut self, _: &dyn DataRemap) {}
}

impl FunctionBodies for TakenBodies {
    fn heads<'a>(&'a self, _: &'a [Symbol]) -> Vec<Head<'a>> {
        let head = |f: &'a TakenBody| Head {
            ent_pc: f.ent_pc,
            link_name: &f.name,
            source_name: None,
        };
        self.0.iter().map(head).collect()
    }

    fn reachable(&self, _: &ReachGraph, _: bool) -> BTreeSet<usize> {
        unreachable!("the bodies are taken")
    }

    fn lower(
        &self,
        _: &Program,
        _: BodyOptions,
        _: &BTreeSet<usize>,
    ) -> (Vec<FunctionSsa>, Vec<(usize, C5Error)>) {
        unreachable!("the bodies are taken")
    }

    fn imports(&self, used: &mut dyn FnMut(i64)) {
        self.0
            .iter()
            .flat_map(|f| &f.imports)
            .for_each(|&i| used(i));
    }

    fn label_data_slots(&self) -> Vec<(u64, usize)> {
        Vec::new()
    }

    fn retain(&mut self, live: &BTreeSet<usize>, _: bool) {
        self.0.retain(|f| live.contains(&f.ent_pc));
    }

    fn rename(&mut self, _: usize, _: usize, _: &str) {
        unreachable!("the bodies are taken")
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
pub fn ssa_imports(funcs: &[FunctionSsa], used: &mut dyn FnMut(i64)) {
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
pub fn synthetic_body_edges(f: &FunctionSsa, work: &mut Vec<Node>) {
    for inst in &f.insts {
        if let Inst::Call { target_pc: pc, .. } | Inst::ImmCode(pc) = inst {
            work.push(Node::Func(*pc));
        }
    }
}
