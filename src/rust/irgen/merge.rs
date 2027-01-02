//! Functions that are the same code become one.
//!
//! The instances of a generic function often differ only in types whose values are handled in the
//! same way, such as references to different types. About three of five functions of a large
//! program are such copies, and each would be optimized and written for itself. A program cannot
//! tell them apart: the addresses of two functions may be equal.

use super::*;
use crate::badc_codegen::ssa::same_code::{classes, for_each_callee_mut};
use crate::hash::HashMap;

impl ModuleIrGen<'_> {
    /// Leaves the first one of each set of functions with the same code and, for backtraces, the
    /// same name.
    pub(super) fn merge_functions(&mut self) {
        // A debugger shows the types of the instance.
        if self.debug_info {
            return;
        }
        let mut names: HashMap<&str, usize> = HashMap::default();
        let mut kinds: HashMap<usize, usize> = HashMap::default();
        let shown = self.hir.frames.as_ref().map(|frames| &frames.names);
        for f in &self.hir.fns {
            let is_reached = self.reachable_fns[f.id.0 as usize];
            if !is_reached || f.head.link_name.is_external() || self.asm_sym_fns.contains(&f.id) {
                continue;
            }
            let name = shown.and_then(|names| names.get(&f.id));
            let next = names.len();
            let kind = *names.entry(name.map_or("", |n| n)).or_insert(next);
            kinds.insert(self.entry_of(f.id), kind);
        }
        let may_merge = |f: &FunctionSsa| match f.on_frames {
            OnFrames::Nothing if !f.is_naked && f.section.is_none() => {
                kinds.get(&f.ent_pc).copied()
            }
            _ => None,
        };
        let classes = classes(&self.ssa_funcs, may_merge);
        let mut first: HashMap<u32, usize> = HashMap::default();
        let mut other: HashMap<usize, usize> = HashMap::default();
        for (f, class) in self.ssa_funcs.iter().zip(classes) {
            let one = *first.entry(class).or_insert(f.ent_pc);
            if one != f.ent_pc {
                other.insert(f.ent_pc, one);
            }
        }
        if other.is_empty() {
            return;
        }
        self.ssa_funcs.retain(|f| !other.contains_key(&f.ent_pc));
        let one = |pc: usize| other.get(&pc).copied().unwrap_or(pc);
        for f in &mut self.ssa_funcs {
            for_each_callee_mut(f, |pc| *pc = one(*pc));
        }
        for reloc in self.code_relocs.iter_mut().chain(&mut self.tls_code_relocs) {
            reloc.target_ent_pc = one(reloc.target_ent_pc as usize) as u64;
        }
        for pc in self.fn_ent_pcs.iter_mut().flatten() {
            *pc = one(*pc);
        }
    }
}
