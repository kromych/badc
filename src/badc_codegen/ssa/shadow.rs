//! The SSA the codegen backends and the VM lower: the program's bodies
//! that a root reaches, and the data those leave live.

use crate::badc_codegen::Target;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::FunctionSsa;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::bodies::BodyOptions;
use alloc::vec::Vec;

/// Bodies handed to a lowering in place of the AST walk, plus the frame
/// slots the passes that produced them promoted out (the debug-info
/// emitter drops those stale locations).
#[derive(Debug, Default)]
pub struct PrebuiltSsa {
    pub funcs: Vec<FunctionSsa>,
    pub promoted_local_slots: alloc::collections::BTreeMap<usize, Vec<i64>>,
    /// The functions reachable before the -O pipeline ran, which the
    /// walk cannot re-derive from `funcs`: see
    /// [`compute_live_sets`]'s `reachable_owners`.
    pub reachable_owners: alloc::collections::BTreeSet<usize>,
    /// `passes::ipa_const_param`'s entry range per parameter, by entry
    /// PC, for the passes that run on these bodies and read ranges.
    pub param_ranges: ParamRanges,
    /// The bodies are the program's own as its frontend made them, before
    /// the prune and every pass.
    pub is_raw: bool,
}

/// Entry range of each parameter of a function, by entry PC.
pub(crate) type ParamRanges =
    alloc::collections::BTreeMap<usize, Vec<crate::badc_codegen::passes::value_range::Range>>;

/// What a [`super::super::LowerMode::DataLivenessProbe`] lowering stops at: the static DCE's live
/// sets and the post-inline bodies they were read from, lowered against the compacted `.data`.
#[derive(Debug)]
pub struct DataLiveness {
    pub sets: LiveSets,
    pub ssa: PrebuiltSsa,
}

/// Drop every `FunctionSsa` unreachable per [`compute_live_sets`], then
/// report the data objects the pruned bodies leave unreferenced. Runs
/// after the function set was mutated (the -O pipeline's inliner and
/// branch folds); at the default level the prune is the one
/// [`produce_ssa_funcs`] applies. `force` keeps the report when nothing
/// is dead: a probe caller compacts the program from this report alone,
/// so it needs the all-live set even when
/// no object drops. A caller lowering an already-compacted image passes
/// `false`, and `None` then means the image is exactly the reachable set.
pub(crate) fn drop_unreachable_statics(
    funcs: &mut Vec<FunctionSsa>,
    graph: &ReachGraph,
    reachable_owners: &alloc::collections::BTreeSet<usize>,
    force: bool,
) -> Option<LiveSets> {
    // The prune removes bodies and changes none, so both solves share
    // the use counts.
    let counts = &mut Default::default();
    count_all_uses(funcs);
    drop_unreachable_functions(funcs, graph, reachable_owners, counts);
    let sets = compute_live_sets_counted(
        funcs,
        &Default::default(),
        graph,
        (false, Some(reachable_owners)),
        counts,
    );
    (force || sets.data_live.iter().any(|&l| !l)).then_some(sets)
}

/// Counts the uses in each function, which keeps them, on the backend threads.
fn count_all_uses(funcs: &mut [FunctionSsa]) {
    super::pool::for_each_mut(funcs, |f| {
        super::operands::compute_use_counts(f);
    });
}

/// Drop every function that no root reaches. `counts` takes the use counts of
/// the bodies.
pub(crate) fn drop_unreachable_functions(
    funcs: &mut Vec<FunctionSsa>,
    graph: &ReachGraph,
    reachable_owners: &alloc::collections::BTreeSet<usize>,
    counts: &mut UseCounts,
) {
    let live = compute_live_sets_counted(
        funcs,
        &Default::default(),
        graph,
        (true, Some(reachable_owners)),
        counts,
    )
    .func_pcs;
    funcs.retain(|f| {
        let keep = live.contains(&f.ent_pc);
        #[cfg(feature = "codegen_test")]
        if !keep && std::env::var("BADC_DEBUG_STATIC_DCE").is_ok() {
            std::eprintln!(
                "[static_dce] dropping unreachable function `{}` ent_pc={}",
                f.name,
                f.ent_pc,
            );
        }
        keep
    });
}

/// The program's bodies a root reaches, in SSA and section order.
pub fn produce_ssa_funcs(
    program: &Program,
    target: Target,
    optimize: bool,
    jump_tables: bool,
) -> Result<Vec<FunctionSsa>, C5Error> {
    let options = BodyOptions {
        target,
        optimize,
        jump_tables,
        strict_align: false,
    };
    produce_ssa_funcs_with(program, options)
}

/// [`produce_ssa_funcs`] with all options of a lowering.
pub fn produce_ssa_funcs_with(
    program: &Program,
    options: BodyOptions,
) -> Result<Vec<FunctionSsa>, C5Error> {
    produce_ssa_funcs_on(&ReachGraph::new(program, options.target), options)
}

/// [`produce_ssa_funcs`] over the graph a lowering builds once.
pub(crate) fn produce_ssa_funcs_on(
    graph: &ReachGraph,
    options: BodyOptions,
) -> Result<Vec<FunctionSsa>, C5Error> {
    #[cfg(test)]
    super::thread_state::count(|w| w.ssa_builds += 1);
    let program = graph.program;
    let bodies = &*program.bodies;
    // The pass over the bodies' own form mirrors compute_live_sets and
    // drops the unit's dead functions before lowering, so the lowering
    // -- and the -O passes over its output -- never see them. The SSA
    // pass below re-derives the set from the lowered bodies; the
    // assertion catches a first pass that dropped a function the SSA
    // pass keeps (a lowered body still naming it).
    // Every object stays under the knob, and so must what one names.
    let all_data = data_dce_disabled();
    let reachable = bodies.reachable(graph, all_data);
    let (funcs, failed) = bodies.lower(program, options, &reachable);
    // C99 6.2.2: a function with internal linkage that no reachable
    // code or data references is unobservable; drop it before codegen
    // so the unused `static inline` helpers headers pull into every
    // unit do not reach the image.
    let unwalked = failed.iter().map(|&(pc, _)| pc).collect();
    let live = compute_live_sets(&funcs, &unwalked, graph, all_data, None).func_pcs;
    // The AST set also holds functions only an unevaluated operand or a
    // folded arm names, so a failed walk is an error only once live.
    if let Some((_, e)) = failed.into_iter().find(|(pc, _)| live.contains(pc)) {
        return Err(e);
    }
    #[cfg(debug_assertions)]
    {
        let dropped = dropped_live_functions(program, &reachable, &live);
        assert!(
            dropped.is_empty(),
            "the AST reachability dropped functions the SSA liveness keeps: {dropped:?}"
        );
    }
    Ok(live_funcs(funcs, &live, graph, options.target))
}

/// The functions of `funcs` in `live`, as every lowering starts from them:
/// those with internal linkage and the callers of functions that return twice
/// are marked, and they are in section order.
fn live_funcs(
    mut funcs: Vec<FunctionSsa>,
    live: &alloc::collections::BTreeSet<usize>,
    graph: &ReachGraph,
    target: Target,
) -> Vec<FunctionSsa> {
    funcs.retain(|f| live.contains(&f.ent_pc));
    for f in &mut funcs {
        f.is_internal |= graph.internal_funcs.contains(&f.ent_pc);
    }
    super::bodies::mark_returns_twice(graph.program, target, &mut funcs);
    #[cfg(feature = "codegen_test")]
    measure_dead_data(&funcs, graph);
    order_by_section(funcs, graph.program)
}

/// [`produce_ssa_funcs_on`] for bodies that a frontend has made in SSA, taken
/// over from the program.
pub(crate) fn prune_ssa_funcs(
    mut funcs: Vec<FunctionSsa>,
    graph: &ReachGraph,
    target: Target,
) -> Vec<FunctionSsa> {
    #[cfg(test)]
    super::thread_state::count(|w| w.ssa_builds += 1);
    let mut covered = alloc::collections::BTreeSet::new();
    funcs.retain(|f| covered.insert(f.ent_pc));
    count_all_uses(&mut funcs);
    let live = super::bodies::reachable_ssa(&funcs, graph, data_dce_disabled());
    funcs.sort_by_key(|f| f.ent_pc);
    live_funcs(funcs, &live, graph, target)
}

/// The bodies lowered from source that the SSA liveness `live` keeps and
/// `reachable` lacks.
#[cfg(any(debug_assertions, test))]
pub(crate) fn dropped_live_functions<'p>(
    program: &'p Program,
    reachable: &alloc::collections::BTreeSet<usize>,
    live: &alloc::collections::BTreeSet<usize>,
) -> Vec<&'p str> {
    (program.bodies.heads(&program.symbols).into_iter())
        .filter(|h| live.contains(&h.ent_pc) && !reachable.contains(&h.ent_pc))
        .filter_map(|h| h.source_name)
        .collect()
}

/// Import-placeholder pcs that resolve inside this unit: entries of
/// `extern_function_imports` whose name a function alias defines, mapped
/// to the ent_pc of the alias chain's defined function. A weak alias
/// keeps references symbolic so a relocatable object leaves them to the
/// linker; a consumer that is itself the link -- the interpreter, the
/// JIT, a single-unit final image -- binds them with this map.
pub(crate) fn alias_import_bindings(
    program: &Program,
) -> alloc::collections::BTreeMap<usize, usize> {
    use crate::badc_codegen::symbol::SymbolClass;
    let mut out = alloc::collections::BTreeMap::new();
    if program.function_aliases.is_empty() {
        return out;
    }
    let defined: alloc::collections::BTreeMap<&str, usize> = program
        .symbols
        .iter()
        .filter(|s| s.class == SymbolClass::Fun as i64 && s.defined_here && !s.name.is_empty())
        .map(|s| (s.link_name(), s.val as usize))
        .collect();
    for (pc, name) in &program.extern_function_imports {
        let mut n = name.as_str();
        for _ in 0..=program.function_aliases.len() {
            if let Some(&ent) = defined.get(n) {
                out.insert(*pc, ent);
                break;
            }
            // An alias at an offset names no function entry, so a call
            // through it stays an unbound import.
            match program.function_aliases.iter().find(|a| a.name == n) {
                Some(a) if a.addend == 0 => n = a.target.as_str(),
                _ => break,
            }
        }
    }
    out
}

/// Rewrite call and code-address sites carrying an import placeholder
/// that [`alias_import_bindings`] resolves to a function of this unit.
pub fn bind_alias_imports(program: &Program, funcs: &mut [FunctionSsa]) {
    use crate::badc_codegen::ir::Inst;
    let map = alias_import_bindings(program);
    if map.is_empty() {
        return;
    }
    for f in funcs {
        for inst in &mut f.insts {
            match inst {
                Inst::Call { target_pc, .. } => {
                    if let Some(&t) = map.get(target_pc) {
                        *target_pc = t;
                    }
                }
                Inst::ImmCode(pc) => {
                    if let Some(&t) = map.get(pc) {
                        *pc = t;
                    }
                }
                _ => {}
            }
        }
    }
}

/// Stable-partition the emission order so functions placed in a named
/// section (`__attribute__((section("name")))`) come last, grouped by
/// section name. The relocatable writer carves each group off the tail
/// of `.text` into its section; grouping keeps intra-section direct
/// branches at a fixed relative distance, so only cross-section
/// references need relocations.
fn order_by_section(mut funcs: Vec<FunctionSsa>, program: &Program) -> Vec<FunctionSsa> {
    use crate::badc_codegen::symbol::SymbolClass;
    let section_of: alloc::collections::BTreeMap<&str, &str> = program
        .symbols
        .iter()
        .filter(|s| {
            s.class == SymbolClass::Fun as i64 && s.defined_here && s.section_name.is_some()
        })
        .map(|s| (s.link_name(), s.section_name.as_deref().unwrap_or("")))
        .collect();
    if section_of.is_empty() {
        return funcs;
    }
    // `None` (default `.text`) sorts before every named group. A funclet,
    // which no symbol names, carries its function's section.
    fn group<'f>(
        section_of: &alloc::collections::BTreeMap<&'f str, &'f str>,
        f: &'f FunctionSsa,
    ) -> Option<&'f str> {
        (section_of.get(f.name.as_str()).copied()).or(f.section.as_deref())
    }
    funcs.sort_by(|a, b| group(&section_of, a).cmp(&group(&section_of, b)));
    funcs
}

/// Result of [`compute_live_sets`]: live function ent_pcs, the sorted
/// data-object start offsets, and the per-object live flag (interval i
/// spans `[starts[i], starts[i+1])`, the last running to the data end).
#[derive(Debug)]
pub struct LiveSets {
    pub func_pcs: alloc::collections::BTreeSet<usize>,
    pub starts: Vec<i64>,
    pub data_live: Vec<bool>,
}

impl LiveSets {
    /// Every function and data object of `program` live.
    pub fn everything(program: &Program) -> Self {
        let starts = data_object_starts(program);
        LiveSets {
            func_pcs: (program.bodies.heads(&program.symbols).iter())
                .map(|h| h.ent_pc)
                .collect(),
            data_live: alloc::vec![true; starts.len()],
            starts,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Node {
    Func(usize),
    Data(usize),
}

/// Sorted `.data` object boundaries: offset 0, every recorded object
/// start, and every named-global offset. The single boundary model for
/// both the liveness walk and the compaction that applies its result.
pub(crate) fn data_object_starts(program: &Program) -> Vec<i64> {
    use crate::badc_codegen::symbol::SymbolClass;
    let data_len = program.image_len() as i64;
    let mut start_set: alloc::collections::BTreeSet<i64> = alloc::collections::BTreeSet::new();
    start_set.insert(0);
    for &s in &program.data_object_starts {
        if (0..data_len).contains(&s) {
            start_set.insert(s);
        }
    }
    // A `_Thread_local` symbol's `val` is an offset into the separate
    // TLS image, not `.data`; conflating it here would plant a spurious
    // `.data` object boundary at a coinciding low offset and split a
    // real object.
    let mut extents: Vec<(i64, i64)> = (program.symbols.iter())
        .filter(|sym| {
            sym.class == SymbolClass::Glo as i64
                && sym.defined_here
                && !sym.is_thread_local
                && (0..data_len).contains(&sym.val)
        })
        .map(|sym| (sym.val, sym.val + sym.data_byte_size.max(0)))
        .collect();
    extents.sort_unstable();
    // A symbol inside another's extent names part of that object, as a
    // storage-associated (EQUIVALENCE) member does, and starts none.
    let (mut reach, mut group) = (i64::MIN, None::<(i64, i64)>);
    for (start, end) in extents {
        match group {
            Some((at, far)) if at == start => group = Some((at, far.max(end))),
            _ => {
                reach = reach.max(group.map_or(i64::MIN, |g| g.1));
                if start >= reach {
                    start_set.insert(start);
                }
                group = Some((start, end));
            }
        }
    }
    start_set.into_iter().collect()
}

/// Function and data reachability of a unit (C99 6.2.2: an unreferenced internal
/// definition is dropped); a pass adds each function's own edges.
pub struct ReachGraph<'p> {
    pub program: &'p Program,
    /// The object format whose spelling asm templates name symbols in.
    asm_format: crate::badc_codegen::target::BinaryFormat,
    data_len: i64,
    starts: Vec<i64>,
    /// Assembler names of the defined objects and of every function.
    named: alloc::collections::BTreeMap<&'p str, Node>,
    code_edges: Vec<Vec<usize>>,
    data_edges: Vec<Vec<usize>>,
    /// What a symbol keeps; an object with its owner if block-scope.
    symbol_funcs: Vec<usize>,
    /// The functions that only this unit calls: those with internal linkage
    /// (C99 6.2.2) that no alias, attribute, or list of constructors or
    /// destructors keeps for another caller.
    internal_funcs: alloc::collections::BTreeSet<usize>,
    symbol_objects: Vec<(usize, Option<u64>)>,
    /// What a by-name reference binds to: [`unit_names`], as the writer binds.
    ///
    /// [`unit_names`]: crate::badc_codegen::unit_names
    binds: alloc::collections::BTreeMap<&'p str, Node>,
    /// Import placeholders naming a definition of the unit.
    import_binds: alloc::collections::BTreeMap<usize, Node>,
}

impl<'p> ReachGraph<'p> {
    /// It holds no body's own edges, so one serves a lowering before and after
    /// the -O pipeline, which adds and renames no function.
    pub(crate) fn new(program: &'p Program, target: Target) -> Self {
        use crate::badc_codegen::UnitName;
        use crate::badc_codegen::symbol::Linkage;
        use crate::badc_codegen::symbol::SymbolClass;
        let starts = data_object_starts(program);
        let n = starts.len();
        let mut graph = ReachGraph {
            program,
            asm_format: target.binary_format(),
            data_len: program.image_len() as i64,
            starts,
            named: alloc::collections::BTreeMap::new(),
            code_edges: alloc::vec![Vec::new(); n],
            data_edges: alloc::vec![Vec::new(); n],
            symbol_funcs: Vec::new(),
            internal_funcs: alloc::collections::BTreeSet::new(),
            symbol_objects: Vec::new(),
            binds: alloc::collections::BTreeMap::new(),
            import_binds: alloc::collections::BTreeMap::new(),
        };
        for s in &program.symbols {
            let keeps = (matches!(s.linkage, Linkage::External) && !s.discardable) || s.is_used;
            if s.class == SymbolClass::Glo as i64
                && s.defined_here
                && !s.is_thread_local
                && let Some(i) = graph.interval(s.val)
            {
                if !s.name.is_empty() {
                    graph.named.insert(s.link_name(), Node::Data(i));
                }
                if keeps {
                    graph.symbol_objects.push((i, s.owner_ent_pc));
                }
            }
            // A section attribute selects placement and keeps nothing.
            if s.class == SymbolClass::Fun as i64 {
                if keeps || s.is_alias {
                    graph.symbol_funcs.push(s.val as usize);
                } else if s.defined_here && s.linkage == Linkage::Internal {
                    graph.internal_funcs.insert(s.val as usize);
                }
            }
        }
        for pc in (graph.symbol_funcs.iter().copied()).chain(program.called_from_outside()) {
            graph.internal_funcs.remove(&pc);
        }
        let heads = program.bodies.heads(&program.symbols);
        for h in &heads {
            if !h.link_name.is_empty() {
                graph.named.insert(h.link_name, Node::Func(h.ent_pc));
            }
        }
        let names =
            crate::badc_codegen::unit_names(program, heads.iter().map(|h| (h.link_name, h.ent_pc)));
        for (name, def) in names {
            let node = match def {
                UnitName::Data(off) => graph.data(off as i64),
                UnitName::Func(pc, _) => Some(Node::Func(pc)),
            };
            graph.binds.extend(node.map(|n| (name, n)));
        }
        for (pc, name) in &program.extern_function_imports {
            if let Some(&n) = graph.binds.get(name.as_str()) {
                graph.import_binds.insert(*pc, n);
            }
        }
        for r in &program.extern_data_relocs {
            match (
                graph.interval(r.data_offset as i64),
                graph.binds.get(r.symbol_name.as_str()),
            ) {
                (Some(i), Some(&Node::Data(t))) => graph.data_edges[i].push(t),
                (Some(i), Some(&Node::Func(pc))) => graph.code_edges[i].push(pc),
                _ => {}
            }
        }
        // A slot the loader binds to a binding holds no trampoline.
        for r in &program.code_relocs {
            if program.bound_trampoline(r.target_ent_pc).is_none()
                && let Some(i) = graph.interval(r.data_offset as i64)
            {
                graph.code_edges[i].push(r.target_ent_pc as usize);
            }
        }
        // A `&&label` slot keeps its function as a function pointer does.
        for (off, ent_pc) in program.label_data_slots() {
            if let Some(i) = graph.interval(off as i64) {
                graph.code_edges[i].push(ent_pc);
            }
        }
        // By the anchor: a one-past-the-end target is the next object's start.
        for r in &program.data_relocs {
            if let (Some(i), Some(t)) = (
                graph.interval(r.data_offset as i64),
                graph.interval(r.target_anchor as i64),
            ) {
                graph.data_edges[i].push(t);
            }
        }
        graph
    }

    fn interval(&self, off: i64) -> Option<usize> {
        (0..self.data_len)
            .contains(&off)
            .then(|| match self.starts.binary_search(&off) {
                Ok(i) => i,
                Err(i) => i.saturating_sub(1),
            })
    }

    pub fn data(&self, off: i64) -> Option<Node> {
        self.interval(off).map(Node::Data)
    }

    /// The definition of the unit an extern reference to symbol `sym` binds
    /// to by name, as an assembler binds a reference within its file.
    pub fn extern_symbol(&self, sym: u32) -> Option<Node> {
        let s = self.program.symbols.get(sym as usize)?;
        (!s.defined_here).then(|| self.binds.get(s.link_name()).copied())?
    }

    pub fn asm_names(&self, text: &[u8], work: &mut Vec<Node>) {
        push_asm_names(text, &self.named, self.asm_format, work);
    }

    /// The roots, and the block-scope statics a symbol keeps by owner: an
    /// edge from the owner, or a root once `reachable_owners` holds it.
    fn roots(
        &self,
        defined: &alloc::collections::BTreeSet<usize>,
        reachable_owners: Option<&alloc::collections::BTreeSet<usize>>,
        assume_data_live: bool,
    ) -> (Vec<Node>, alloc::collections::BTreeMap<usize, Vec<usize>>) {
        let program = self.program;
        let mut work: Vec<Node> = Vec::new();
        let mut owner_deps: alloc::collections::BTreeMap<usize, Vec<usize>> =
            alloc::collections::BTreeMap::new();
        for &pc in &self.symbol_funcs {
            if defined.contains(&pc) {
                work.push(Node::Func(pc));
            }
        }
        for &(i, owner) in &self.symbol_objects {
            match owner {
                Some(pc) if !reachable_owners.is_some_and(|o| o.contains(&(pc as usize))) => {
                    owner_deps.entry(pc as usize).or_default().push(i);
                }
                _ => work.push(Node::Data(i)),
            }
        }
        // An alias chain's defined end (a weak alias's `val` is an import).
        for a in &program.function_aliases {
            let mut t = a.target.as_str();
            for _ in 0..program.function_aliases.len() {
                match program.function_aliases.iter().find(|x| x.name == t) {
                    Some(next) => t = next.target.as_str(),
                    None => break,
                }
            }
            if let Some(&Node::Func(pc)) = self.named.get(t) {
                work.push(Node::Func(pc));
            }
        }
        work.extend(program.called_from_outside().map(Node::Func));
        // The NULL guard.
        if !self.starts.is_empty() {
            work.push(Node::Data(0));
        }
        // The TLS template is kept whole.
        for r in &program.tls_data_relocs {
            work.extend(self.data(r.target_anchor as i64));
        }
        for r in &program.tls_code_relocs {
            work.push(Node::Func(r.target_ent_pc as usize));
        }
        // A name in a file-scope `asm()` keeps nothing: the template is not
        // scanned for names and the assembler resolves them; `used` keeps a
        // definition.
        if assume_data_live {
            work.extend((0..self.starts.len()).map(Node::Data));
        }
        (work, owner_deps)
    }

    /// Close the roots over the `.data` edges and those `body_edges` pushes per
    /// reached pc: the reached pcs (import placeholders among them), live intervals.
    pub fn solve(
        &self,
        defined: &alloc::collections::BTreeSet<usize>,
        reachable_owners: Option<&alloc::collections::BTreeSet<usize>>,
        assume_data_live: bool,
        mut body_edges: impl FnMut(usize, &mut Vec<Node>),
    ) -> (alloc::collections::BTreeSet<usize>, Vec<bool>) {
        let (mut work, owner_deps) = self.roots(defined, reachable_owners, assume_data_live);
        let mut funcs = alloc::collections::BTreeSet::new();
        let mut data_live = alloc::vec![false; self.starts.len()];
        while let Some(node) = work.pop() {
            match node {
                Node::Func(pc) => {
                    if !funcs.insert(pc) {
                        continue;
                    }
                    if let Some(deps) = owner_deps.get(&pc) {
                        work.extend(deps.iter().map(|&d| Node::Data(d)));
                    }
                    work.extend(self.import_binds.get(&pc).copied());
                    body_edges(pc, &mut work);
                }
                Node::Data(i) => {
                    if core::mem::replace(&mut data_live[i], true) {
                        continue;
                    }
                    work.extend(self.code_edges[i].iter().map(|&t| Node::Func(t)));
                    work.extend(self.data_edges[i].iter().map(|&d| Node::Data(d)));
                }
            }
        }
        (funcs, data_live)
    }
}

/// [`ReachGraph`] solved over SSA bodies; `unwalked` are definitions with
/// no body to read. `assume_data_live` pre-marks all data
/// live for callers running after the `.data` image is final.
///
/// `reachable_owners` names functions reachable before the -O pipeline
/// rewrote the call graph. A `used` block-scope static of such an owner
/// is a root rather than an edge: the object is emitted once the owner
/// is reached, and inlining the owner into its callers -- or folding
/// away the branch its last call sat in -- leaves the owner's code in
/// the image with no call edge left to reach it by. `None` for a caller
/// running on the walker's own output, where the call graph is the
/// source's.
pub(crate) fn compute_live_sets(
    funcs: &[FunctionSsa],
    unwalked: &alloc::collections::BTreeSet<usize>,
    graph: &ReachGraph,
    assume_data_live: bool,
    reachable_owners: Option<&alloc::collections::BTreeSet<usize>>,
) -> LiveSets {
    let solve = (assume_data_live, reachable_owners);
    compute_live_sets_counted(funcs, unwalked, graph, solve, &mut Default::default())
}

/// The use counts of functions, by entry pc.
type UseCounts = alloc::collections::BTreeMap<usize, alloc::sync::Arc<Vec<u32>>>;

/// [`compute_live_sets`] reading each body's use counts from `counts`, by
/// entry pc, and filling it with those it computes; every body it holds
/// must be unchanged since.
fn compute_live_sets_counted(
    funcs: &[FunctionSsa],
    unwalked: &alloc::collections::BTreeSet<usize>,
    graph: &ReachGraph,
    (assume_data_live, reachable_owners): (bool, Option<&alloc::collections::BTreeSet<usize>>),
    counts: &mut UseCounts,
) -> LiveSets {
    let by_ent: alloc::collections::BTreeMap<usize, &FunctionSsa> =
        funcs.iter().map(|f| (f.ent_pc, f)).collect();
    let defined = by_ent.keys().chain(unwalked).copied().collect();
    let (func_pcs, data_live) =
        graph.solve(&defined, reachable_owners, assume_data_live, |pc, work| {
            let Some(f) = by_ent.get(&pc) else { return };
            let counts =
                (counts.entry(pc)).or_insert_with(|| super::operands::compute_use_counts(f));
            ssa_body_edges(f, counts, graph, work);
        });
    LiveSets {
        func_pcs,
        starts: graph.starts.clone(),
        data_live,
    }
}

/// The functions and data objects SSA body `f` names, `counts` its use counts.
pub(crate) fn ssa_body_edges(
    f: &FunctionSsa,
    counts: &[u32],
    graph: &ReachGraph,
    work: &mut Vec<Node>,
) {
    use crate::badc_codegen::ir::Inst;
    // A region's scope table names its funclet.
    for t in f.seh_scopes.iter().filter_map(|s| s.handler.funclet()) {
        work.push(Node::Func(t));
    }
    // An address keeps its referent only if emitted: the use counts
    // behind the emitters' dead-code skip.
    for blk in &f.blocks {
        for i in blk.inst_range.clone() {
            match &f.insts[i as usize] {
                Inst::Call { target_pc, .. } => work.push(Node::Func(*target_pc)),
                Inst::ImmCode(t) if counts[i as usize] > 0 => work.push(Node::Func(*t)),
                Inst::ImmData(off) if counts[i as usize] > 0 => {
                    work.extend(graph.data(*off));
                }
                Inst::InlineAsm { asm, args } => {
                    graph.asm_names(&asm.template, work);
                    // A static operand's referent has no counted use.
                    for (op, &a) in asm.operands.iter().zip(args) {
                        if !op.static_arg {
                            continue;
                        }
                        let Some(crate::badc_codegen::asm::StaticOperand::Addr { base, .. }) =
                            crate::badc_codegen::asm::asm_operand_static(f, a)
                        else {
                            continue;
                        };
                        match f.insts.get(base as usize) {
                            Some(Inst::ImmCode(t)) => work.push(Node::Func(*t)),
                            Some(Inst::ImmData(off)) => work.extend(graph.data(*off)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let refs = (f.extern_imm_code_refs.iter()).chain(&f.extern_imm_data_refs);
    let used = refs.filter(|&&(v, _)| counts[v as usize] > 0);
    for &(_, sym) in f.extern_call_refs.iter().chain(used) {
        work.extend(graph.extern_symbol(sym));
    }
}

/// Push the nodes of internal symbols whose names appear as identifier
/// tokens in an asm template. Conservative in the keep direction, except
/// in a statement's leading position: that is a label, mnemonic or
/// directive, never an operand. Statements separate on newline and `;`;
/// `/* */` is skipped so a newline inside one does not open a statement.
fn push_asm_names(
    text: &[u8],
    named: &alloc::collections::BTreeMap<&str, Node>,
    format: crate::badc_codegen::target::BinaryFormat,
    work: &mut alloc::vec::Vec<Node>,
) {
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'$';
    let mut i = 0;
    let mut leading = true;
    while i < text.len() {
        if text[i] == b'/' && text.get(i + 1) == Some(&b'*') {
            i += 2;
            while i < text.len() && !(text[i] == b'*' && text.get(i + 1) == Some(&b'/')) {
                i += 1;
            }
            i = i.saturating_add(2).min(text.len());
            continue;
        }
        if text[i] == b'\n' || text[i] == b';' {
            leading = true;
            i += 1;
            continue;
        }
        if !is_ident(text[i]) {
            i += 1;
            continue;
        }
        let s = i;
        while i < text.len() && is_ident(text[i]) {
            i += 1;
        }
        if leading {
            // A label definition leaves the next token still leading.
            let mut j = i;
            while matches!(text.get(j), Some(b' ' | b'\t')) {
                j += 1;
            }
            leading = text.get(j) == Some(&b':');
            continue;
        }
        if text[s].is_ascii_digit() {
            continue;
        }
        if let Ok(tok) = core::str::from_utf8(&text[s..i])
            && let Some(node) = named.get(&*crate::badc_codegen::asm::asm_symbol_name(format, tok))
        {
            work.push(*node);
        }
    }
}

/// Where each data object landed in the packed image: the sorted object
/// `starts`, each object's packed base (`new_base[i] < 0` for a dropped
/// object) and length. Answers the compaction pass's offset surface.
struct PackedData<'a> {
    starts: &'a [i64],
    new_base: &'a [i64],
    obj_lens: &'a [i64],
    data_len: i64,
}

impl PackedData<'_> {
    fn interval_of(&self, off: i64) -> usize {
        match self.starts.binary_search(&off) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }
}

impl crate::badc_codegen::layout::DataRemap for PackedData<'_> {
    fn in_data(&self, off: i64) -> bool {
        (0..self.data_len).contains(&off)
    }

    fn remap(&self, off: i64, anchor: i64) -> Option<i64> {
        if !self.in_data(anchor) {
            // No object owns the offset; it passes through (the extern
            // `ImmData(0)` sentinel and out-of-image values both land here).
            return Some(remap_data_off(
                off,
                self.starts,
                self.new_base,
                self.data_len,
            ));
        }
        let i = self.interval_of(anchor);
        (self.new_base[i] >= 0).then(|| self.new_base[i] + (off - self.starts[i]))
    }

    fn remap_span(&self, lo: i64, hi: i64) -> Option<(i64, i64)> {
        if !self.in_data(lo) || hi <= lo || hi > self.data_len {
            return None;
        }
        let i = self.interval_of(lo);
        // A span crossing into the next object would not stay contiguous.
        if self.new_base[i] < 0 || hi > self.starts[i] + self.obj_lens[i] {
            return None;
        }
        let delta = self.new_base[i] - self.starts[i];
        Some((lo + delta, hi + delta))
    }
}

/// [`PackedData`] for offsets in `space`'s image, carried back to the input image first.
struct Through<'a> {
    space: &'a DataMap,
    packed: &'a PackedData<'a>,
}

impl crate::badc_codegen::layout::DataRemap for Through<'_> {
    fn in_data(&self, _off: i64) -> bool {
        true
    }

    fn remap(&self, off: i64, anchor: i64) -> Option<i64> {
        let off = self.space.to_input(off)?;
        self.packed.remap(off, self.space.to_input(anchor)?)
    }

    fn remap_span(&self, lo: i64, hi: i64) -> Option<(i64, i64)> {
        let lo_in = self.space.to_input(lo)?;
        self.packed.remap_span(lo_in, lo_in + (hi - lo))
    }
}

/// New packed offset for a data byte at `off`, given the sorted object
/// `starts` and each object's packed base (`new_base[i] < 0` for a
/// dropped object). An offset outside `[0, data_len)` passes through
/// (e.g. the extern-import `ImmData(0)` sentinel maps to 0). A live
/// reference always lands in a kept object by construction; a dropped
/// object is only named from unreferenced nodes and maps to 0.
fn remap_data_off(off: i64, starts: &[i64], new_base: &[i64], data_len: i64) -> i64 {
    if !(0..data_len).contains(&off) {
        return off;
    }
    let i = match starts.binary_search(&off) {
        Ok(i) => i,
        Err(i) => i.saturating_sub(1),
    };
    if new_base[i] < 0 {
        return 0;
    }
    new_base[i] + (off - starts[i])
}

/// Where each object of the input image landed in the packed one:
/// `(packed base, length, input offset)`, ascending by packed base, for
/// resolving a packed offset back.
pub struct DataMap {
    kept: Vec<(i64, i64, i64)>,
}

impl DataMap {
    fn new(starts: &[i64], new_base: &[i64], obj_len: &[i64]) -> DataMap {
        let mut kept: Vec<(i64, i64, i64)> = (0..starts.len())
            .filter(|&i| new_base[i] >= 0)
            .map(|i| (new_base[i], obj_len[i], starts[i]))
            .collect();
        kept.sort_unstable();
        DataMap { kept }
    }

    /// Input offset for a byte at packed offset `off`, `None` when no kept
    /// object covers it. `.bss` objects resolve too: their packed base is
    /// past the file image but still an offset in it.
    fn to_input(&self, off: i64) -> Option<i64> {
        let i = match self.kept.binary_search_by_key(&off, |&(base, _, _)| base) {
            Ok(i) => i,
            Err(0) => return None,
            Err(i) => i - 1,
        };
        let (base, len, start) = self.kept[i];
        (off < base + len).then_some(start + (off - base))
    }

    /// The map of an image whose packed layout is its own: every input
    /// offset is its packed offset. Pairs SSA built against an uncompacted
    /// program with a compaction of that program, so
    /// [`apply_data_liveness`] carries each body's `ImmData` offsets
    /// straight onto the new layout.
    pub fn identity(program: &Program) -> DataMap {
        let starts = data_object_starts(program);
        let data_len = program.image_len() as i64;
        let obj_lens: Vec<i64> = (0..starts.len())
            .map(|i| if i + 1 < starts.len() { starts[i + 1] } else { data_len } - starts[i])
            .collect();
        DataMap::new(&starts, &starts, &obj_lens)
    }
}

/// Whether `BADC_NO_DATA_DCE` keeps the unpruned `.data`; read only under `codegen_test`.
pub fn data_dce_disabled() -> bool {
    #[cfg(feature = "codegen_test")]
    {
        std::env::var("BADC_NO_DATA_DCE").is_ok()
    }
    #[cfg(not(feature = "codegen_test"))]
    {
        false
    }
}

/// What [`compact_program_data`] produced.
#[cfg(test)]
pub(crate) struct Compaction {
    pub program: Program,
    /// Size of the zero-fill region the packed layout moved past the
    /// file image. Read by the Mach-O writer's bss test; the other
    /// callers pack with `segregate` off, where it is 0.
    #[cfg_attr(not(all(test, target_os = "macos")), allow(dead_code))]
    pub bss_size: i64,
}

/// C99 6.2.2 / 6.7.8: return a copy of `program` whose `.data` holds only
/// the objects a surviving function or relocation can reach, every offset
/// surface rewritten to the packed layout. The static function prune has
/// already removed unreferenced functions; this drops the string literals
/// and `__func__` arrays that only those functions named. Live objects
/// keep their 8-byte alignment (the maximum badc lays `.data` out at) by
/// aligning each packed interval base. `tls_data` is a separate segment
/// and is left unchanged. The lowerings compact from their own liveness
/// probe; this entry serves the tests of the packing.
#[cfg(test)]
pub(crate) fn compact_program_data(
    program: &Program,
    target: Target,
    segregate: bool,
    optimize: bool,
) -> Result<Compaction, C5Error> {
    // Without segregation the image is one file-backed region.
    let unchanged = || {
        let mut program = program.clone();
        if !segregate {
            program.data.resize(program.image_len(), 0);
            program.zero_fill_len = 0;
        }
        let bss_size = program.zero_fill_len as i64;
        Compaction { program, bss_size }
    };
    let data_len = program.image_len() as i64;
    if data_len == 0 || data_dce_disabled() {
        return Ok(unchanged());
    }
    // Liveness is over program functions and data; the switch dispatch
    // form reaches the same set either way.
    // `[nested]`: inside `object::compact_program_data`, so the pass report
    // lists it without adding it to a phase total twice.
    let graph = ReachGraph::new(program, target);
    let funcs =
        super::emit_common::time_pass("object::compact_program_data ssa build [nested]", || {
            let options = BodyOptions {
                target,
                optimize,
                jump_tables: true,
                strict_align: false,
            };
            produce_ssa_funcs_on(&graph, options)
        })?;
    let live_func_pcs: alloc::collections::BTreeSet<usize> =
        funcs.iter().map(|f| f.ent_pc).collect();
    let sets = compute_live_sets(&funcs, &Default::default(), &graph, false, None);
    let (out, bss_size, _map) = apply_data_liveness(
        program.clone(),
        &sets,
        &live_func_pcs,
        if segregate {
            ZeroFill::All
        } else {
            ZeroFill::Off
        },
        true,
        1,
        None,
    );
    Ok(Compaction {
        program: out,
        bss_size,
    })
}

/// Whether every byte of `bytes` is zero, tested 64 bytes at a time.
fn all_zero(bytes: &[u8]) -> bool {
    let (chunks, rest) = bytes.as_chunks::<64>();
    chunks.iter().all(|c| c.iter().fold(0, |a, &b| a | b) == 0) && rest.iter().all(|&b| b == 0)
}

/// The image bytes `[lo, hi)`: the file-backed ones in `data`, and how many
/// zero-filled ones follow them past its end.
fn image_bytes(data: &[u8], lo: usize, hi: usize) -> (&[u8], usize) {
    let end = hi.min(data.len()).max(lo.min(data.len()));
    (&data[lo.min(end)..end], hi - end.max(lo))
}

/// Which wholly-zero objects take zero-fill storage (`.bss`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ZeroFill {
    /// None: every object is file-backed.
    Off,
    /// Those no initializer names (gcc `-fno-zero-initialized-in-bss`).
    Uninitialized,
    /// Every one.
    All,
}

/// Rewrite `out` in place to hold only the data objects `sets` marks live
/// and only the functions in `live_func_pcs`, packing `.data` and mapping
/// every offset surface -- symbol values, relocation slots, relocation
/// targets and their anchors, AST data references, recorded padding and
/// alignment marks, object starts -- onto the new layout. Split out of
/// `compact_program_data` so a caller holding a later, sharper live set
/// (post-inline reachability) applies it through the same code.
///
/// The program is taken by value: this is a whole-program rewrite, and
/// the symbol table and the AST bodies it copies dominate the cost of
/// producing one. A caller that still needs the original passes a clone.
///
/// `ssa` are bodies the caller lowers instead of re-walking the ASTs,
/// paired with the map of the image their offsets are in (itself produced
/// from the same program). Their `Inst::ImmData` offsets -- the only
/// `.data` offset the IR holds -- are carried back through that map and
/// forward through this one here, so no consumer is left on a stale
/// layout.
///
/// `granule` is a boundary the protected prefix (the read-only and relro
/// regions) ends on past the kept objects' own alignment: the JIT maps the
/// image at one base and protects the prefix a page at a time; the image
/// writers pass 1.
pub fn apply_data_liveness(
    mut out: Program,
    sets: &LiveSets,
    live_func_pcs: &alloc::collections::BTreeSet<usize>,
    zero_fill: ZeroFill,
    image: bool,
    granule: i64,
    ssa: Option<(&mut [FunctionSsa], &DataMap)>,
) -> (Program, i64, DataMap) {
    let data_len = out.image_len() as i64;
    let starts = &sets.starts;
    let live = &sets.data_live;
    debug_assert_eq!(*starts, data_object_starts(&out));
    debug_assert_eq!(starts.len(), live.len());
    let n = starts.len();

    // Each kept object moves to a new base congruent to its old start
    // modulo its own placement alignment, so every byte of it keeps its
    // original alignment residue. This holds even when adjacent objects
    // share an interval (an object whose start the parser did not record
    // glues onto its predecessor): the relative layout inside the copied
    // span is preserved, and the interval's alignment is the strictest
    // one recorded anywhere inside it. The section is placed at the
    // maximum over the objects it keeps, so an object needing A <= that
    // keeps its absolute alignment.
    let cap = crate::badc_codegen::layout::bss_image_align(out.data_align);
    let obj_align = crate::badc_codegen::layout::data_object_aligns(&out, starts, cap);
    // Region boundaries sit on the strictest alignment any kept object
    // needs, so every packed residue past one holds wherever the writers
    // place that region.
    let img_align: i64 = (0..n)
        .filter(|&i| live[i])
        .map(|i| obj_align[i])
        .max()
        .unwrap_or(0)
        .max(crate::badc_codegen::layout::BSS_ALIGN_MIN as i64);
    // An interval ends where the padding recorded ahead of the next start
    // begins, as each kept object is placed at its own residue; object 0 keeps the NULL guard.
    let pad_lo_by_hi: alloc::collections::BTreeMap<i64, i64> = {
        let mut pads = out.data_pad_ranges.clone();
        pads.sort_unstable();
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for (lo, hi) in pads.into_iter().filter(|&(lo, hi)| lo < hi) {
            match merged.last_mut() {
                Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                _ => merged.push((lo, hi)),
            }
        }
        merged.into_iter().map(|(lo, hi)| (hi, lo)).collect()
    };
    let obj_ends: Vec<i64> = (0..n)
        .map(|i| {
            let next = if i + 1 < n { starts[i + 1] } else { data_len };
            let floor = if i == 0 {
                next.min(crate::badc_codegen::layout::DATA_GUARD as i64)
            } else {
                starts[i]
            };
            pad_lo_by_hi.get(&next).map_or(next, |&lo| lo.max(floor))
        })
        .collect();
    let obj_end = |i: usize| -> i64 { obj_ends[i] };
    // A relocation writes a (generally non-zero) value into its slot at
    // link/write time, so the slot's object is initialized data even when
    // its bytes are zero in `program.data` (a function-pointer slot, or a
    // pointer whose stored placeholder is its target offset). Such objects
    // stay file-backed: the writer patches the slot in the file image.
    let interval_of = |off: i64| -> usize {
        match starts.binary_search(&off) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    };
    // Storage nothing writes belongs on a read-only page: `const`-qualified
    // objects (C99 6.7.3p5) and the anonymous immutable spans below. Only
    // file-backed objects reach the writer's `.rodata` carve, so a wholly-zero
    // one has to stay out of the zero-fill region and pay its file bytes.
    let mut is_readonly = alloc::vec![false; n];
    {
        use crate::badc_codegen::symbol::SymbolClass;
        for sym in &out.symbols {
            if sym.class == SymbolClass::Glo as i64
                && sym.defined_here
                && sym.storage_is_const
                && !sym.is_thread_local
                && (0..data_len).contains(&sym.val)
            {
                is_readonly[interval_of(sym.val)] = true;
            }
        }
        // The anonymous immutable spans -- string literals, `__func__`
        // arrays, staged initializer templates. No symbol names them, so
        // the loop above cannot see them.
        for &(lo, hi) in &out.const_data_ranges {
            if hi <= lo || !(0..data_len).contains(&lo) {
                continue;
            }
            let mut i = interval_of(lo);
            while i < n && starts[i] < hi {
                is_readonly[i] = true;
                i += 1;
            }
        }
    }
    let mut has_reloc_slot = alloc::vec![false; n];
    for off in out.data_reloc_offsets() {
        if (0..data_len).contains(&off) {
            has_reloc_slot[interval_of(off)] = true;
        }
    }
    // Object 0 spans the leading NULL guard and must stay file-backed at
    // offset 0 so `remap(0) == 0` (the extern `ImmData(0)` sentinel and
    // VM NULL-distinctness both depend on it). Every other live object
    // whose bytes are all zero is uninitialised data: it carries no file
    // bytes and moves to the `.bss` region past the file image, which the
    // loader zero-fills. A partly-non-zero object keeps its interior zeros
    // in the file -- only wholly-zero objects can move, and under
    // `ZeroFill::Uninitialized` only those no initializer names. With
    // `ZeroFill::Off` (the `BADC_NO_BSS_SEGREGATE` opt-out or a target
    // whose writer does not support it), every live object (zero or not)
    // is packed into the file image and `bss_size` stays 0. The caller
    // sets it.
    //
    // This predicate is the only place the question is decided. The
    // layout it produces records the answer as a position -- everything
    // at or past the file image is zero-fill -- and the object writer
    // reads it back through that watershed rather than re-deriving it.
    // In an image the objects of a section a link bounds stay together and
    // file-backed, so its start and end symbols bound them as in a link.
    // Each moves as its own bytes at its own alignment, as the relocatable
    // writer carves it into its section.
    let mut group: Vec<Option<alloc::string::String>> = alloc::vec![None; n];
    let (mut obj_len, mut align): (Vec<i64>, Vec<i64>) = (0..n)
        .map(|i| (obj_end(i) - starts[i], obj_align[i]))
        .unzip();
    if image {
        use crate::badc_codegen::symbol::SymbolClass;
        for sym in &out.symbols {
            let name = sym.section_name.as_deref();
            if sym.class == SymbolClass::Glo as i64
                && sym.defined_here
                && !sym.is_thread_local
                && (0..data_len).contains(&sym.val)
                && let Some(name) = name
                    .filter(|n| crate::badc_codegen::section_bound_names(n, out.target).is_some())
                && let Some(size) = crate::badc_codegen::layout::data_object_extent(sym)
            {
                let i = interval_of(sym.val);
                group[i] = Some(name.into());
                obj_len[i] = obj_len[i].min(size.copy as i64);
                align[i] = sym.data_align.max(1);
            }
        }
    }
    let mut initialized = alloc::vec![false; n];
    if zero_fill == ZeroFill::Uninitialized {
        for sym in &out.symbols {
            if sym.class == crate::badc_codegen::symbol::SymbolClass::Glo as i64
                && sym.defined_here
                && sym.has_initializer
                && !sym.implicit_zero
                && (0..data_len).contains(&sym.val)
            {
                initialized[interval_of(sym.val)] = true;
            }
        }
    }
    let bss: Vec<bool> = (0..n)
        .map(|i| {
            zero_fill != ZeroFill::Off
                && !initialized[i]
                && group[i].is_none()
                && i != 0
                && live[i]
                && !has_reloc_slot[i]
                && !is_readonly[i]
                && all_zero(image_bytes(&out.data, starts[i] as usize, obj_end(i) as usize).0)
        })
        .collect();
    let is_bss = |i: usize| bss[i];

    // File-backed objects pack in three regions -- read-only prefix,
    // relro, writable -- the same regions-then-boundary layout the
    // multi-object link produces, so both paths hand the writers one
    // shape. `const`-qualified storage with no relocated slot forms the
    // prefix the writers map without write permission
    // (`Program::data_ro_len`). `const` storage whose slot a relocation
    // writes cannot ride it -- the loader patches such slots after
    // mapping -- so it forms the relro region
    // (`Program::data_relro_len`), which the writers re-protect before
    // the entry point runs. Object 0 must stay at offset 0 (see above),
    // so it leads the first non-empty region, and a region exists at all
    // only when object 0's bytes past the NULL guard are recorded
    // alignment padding -- content glued onto it has no recorded start
    // and must stay writable.
    let guard_immutable = !has_reloc_slot[0] && {
        let end = obj_end(0);
        let mut covered = end.min(crate::badc_codegen::layout::DATA_GUARD as i64);
        for &(lo, hi) in &out.data_pad_ranges {
            if lo <= covered && hi > covered {
                covered = hi;
            }
        }
        covered >= end
    };
    const REGION_RO: u8 = 0;
    const REGION_RELRO: u8 = 1;
    const REGION_RW: u8 = 2;
    let protected = |i: usize, reloc: bool| {
        live[i] && !is_bss(i) && is_readonly[i] && has_reloc_slot[i] == reloc
    };
    let any_ro = (1..n).any(|i| protected(i, false));
    let any_relro = (1..n).any(|i| protected(i, true));
    let region_of = |i: usize| -> u8 {
        if !guard_immutable {
            return REGION_RW;
        }
        if i == 0 {
            return if any_ro {
                REGION_RO
            } else if any_relro {
                REGION_RELRO
            } else {
                REGION_RW
            };
        }
        if !is_readonly[i] {
            REGION_RW
        } else if has_reloc_slot[i] {
            REGION_RELRO
        } else {
            REGION_RO
        }
    };

    // A section takes the region the most writable of its objects needs, and
    // its objects follow the others in name order.
    let mut group_region: alloc::collections::BTreeMap<&str, u8> = Default::default();
    for i in (0..n).filter(|&i| live[i]) {
        if let Some(g) = group[i].as_deref() {
            let r = group_region.entry(g).or_insert(REGION_RO);
            *r = (*r).max(region_of(i));
        }
    }
    let region_of = |i: usize| {
        group[i]
            .as_deref()
            .map_or(region_of(i), |g| group_region[g])
    };
    let mut order: Vec<usize> = (0..n).filter(|&i| group[i].is_none()).collect();
    for g in group_region.keys() {
        order.extend((0..n).filter(|&i| group[i].as_deref() == Some(g)));
    }
    // The packed layout invalidates the parse-recorded padding ranges;
    // rebuild them from the gaps this pass itself creates.
    let mut new_pad_ranges: Vec<(i64, i64)> = Vec::new();
    let mut new_base = alloc::vec![-1i64; n];
    let mut new_data: Vec<u8> = Vec::with_capacity(out.data.len());
    let mut data_ro_len: i64 = 0;
    let mut data_relro_len: i64 = 0;
    for pass in [REGION_RO, REGION_RELRO, REGION_RW] {
        let mut ends_group = false;
        for &i in &order {
            if !live[i] || is_bss(i) || region_of(i) != pass {
                continue;
            }
            ends_group = group[i].is_some();
            let a = align[i];
            let want = starts[i].rem_euclid(a);
            let pad_start = new_data.len() as i64;
            while (new_data.len() as i64).rem_euclid(a) != want {
                new_data.push(0);
            }
            if (new_data.len() as i64) > pad_start {
                new_pad_ranges.push((pad_start, new_data.len() as i64));
            }
            new_base[i] = new_data.len() as i64;
            let at = starts[i] as usize;
            let (bytes, zeros) = image_bytes(&out.data, at, at + obj_len[i] as usize);
            new_data.extend_from_slice(bytes);
            new_data.resize(new_data.len() + zeros, 0);
        }
        // Each region ends on an `img_align` boundary so the next one's
        // packed residues hold at any aligned placement of it. A section
        // ending the region keeps a byte past it, so its `__stop_` is not the
        // next region's first byte, which the writers place on another page.
        if pass != REGION_RW && !new_data.is_empty() {
            let pad_start = new_data.len() as i64;
            if ends_group {
                new_data.push(0);
            }
            let boundary = match pass {
                REGION_RELRO => img_align.max(granule),
                _ => img_align,
            };
            while (new_data.len() as i64).rem_euclid(boundary) != 0 {
                new_data.push(0);
            }
            if (new_data.len() as i64) > pad_start {
                new_pad_ranges.push((pad_start, new_data.len() as i64));
            }
            if pass == REGION_RO {
                data_ro_len = new_data.len() as i64;
            }
            data_relro_len = new_data.len() as i64;
        }
    }
    // The `.bss` region begins immediately past the file image; an offset
    // into it is `>= new_data.len()`, which each writer maps to a vaddr the
    // loader zero-fills (p_memsz > p_filesz / VirtualSize > SizeOfRawData /
    // vmsize > filesize). Its base carries the strictest alignment the
    // zero-fill objects need: the linker and the per-format writers
    // address `.bss` relative to its own base, so each object's
    // bss-relative offset must carry the same alignment residue as its
    // `.data` offset, which only holds when the base is aligned.
    if (0..n).any(&is_bss) {
        let bss_align = (0..n)
            .filter(|&i| is_bss(i))
            .map(|i| obj_align[i])
            .max()
            .unwrap_or(0)
            .max(crate::badc_codegen::layout::BSS_ALIGN_MIN as i64);
        let pad_start = new_data.len() as i64;
        while (new_data.len() as i64).rem_euclid(bss_align) != 0 {
            new_data.push(0);
        }
        if (new_data.len() as i64) > pad_start {
            new_pad_ranges.push((pad_start, new_data.len() as i64));
        }
    }
    let bss_base = new_data.len() as i64;
    let mut bss_cursor = bss_base;
    for i in 0..n {
        if is_bss(i) {
            let a = obj_align[i];
            let want = starts[i].rem_euclid(a);
            let pad_start = bss_cursor;
            while bss_cursor.rem_euclid(a) != want {
                bss_cursor += 1;
            }
            if bss_cursor > pad_start {
                new_pad_ranges.push((pad_start, bss_cursor));
            }
            new_base[i] = bss_cursor;
            bss_cursor += obj_end(i) - starts[i];
        }
    }
    let bss_size = bss_cursor - bss_base;
    // The one description of where every object went. Every stored offset
    // -- symbol values, relocation slots and targets, AST references, IR
    // immediates, padding spans, alignment marks, object starts -- is
    // rewritten through it by `Program::remap_data_offsets`, whose
    // implementations destructure their types exhaustively.
    let obj_lens = obj_len;
    let map_to = PackedData {
        starts,
        new_base: &new_base,
        obj_lens: &obj_lens,
        data_len,
    };
    // A relocation whose slot lies in a dropped object drops with it:
    // emitting it would plant a reference -- for an extern target, an
    // undefined symbol -- from an object the unit cannot reach.
    let slot_live = |off: u64| {
        let off = off as i64;
        !(0..data_len).contains(&off) || live[interval_of(off)]
    };
    out.data_relocs.retain(|r| slot_live(r.data_offset));
    out.code_relocs.retain(|r| slot_live(r.data_offset));
    out.extern_data_relocs.retain(|r| slot_live(r.data_offset));
    out.bodies.retain(live_func_pcs, false);
    crate::badc_codegen::layout::DataOffsets::remap_data_offsets(&mut out, &map_to);
    out.data = new_data;
    // The section's alignment is the maximum over the objects it keeps;
    // one the prune dropped no longer holds the section on its boundary.
    out.data_align = (0..n)
        .filter(|&i| live[i])
        .map(|i| obj_align[i] as usize)
        .max()
        .unwrap_or(crate::badc_codegen::layout::DATA_ALIGN_MIN);
    out.data_ro_len = data_ro_len as usize;
    out.data_relro_len = data_relro_len.max(data_ro_len) as usize;
    // The gaps this pass opened join the parse-recorded padding the remap
    // above carried over.
    out.data_pad_ranges.extend(new_pad_ranges);
    out.data_pad_ranges.sort_unstable();
    out.data_align_marks.sort_unstable();
    if let Some((funcs, space)) = ssa {
        let through = Through {
            space,
            packed: &map_to,
        };
        for f in funcs {
            crate::badc_codegen::layout::DataOffsets::remap_data_offsets(f, &through);
        }
    }
    out.zero_fill_len = bss_size as usize;
    (out, bss_size, DataMap::new(starts, &new_base, &obj_lens))
}

/// Read-only measurement of statically-dead data objects (no mutation,
/// no effect on codegen). Emits one line per translation unit to the
/// path in `BADC_DATA_DCE_LOG` when that variable is set, validating the
/// object-boundary model and the achievable `.data` reduction. Read
/// under the `codegen_test` feature only, as every environment knob is.
#[cfg(feature = "codegen_test")]
fn measure_dead_data(funcs: &[FunctionSsa], graph: &ReachGraph) {
    use std::io::Write;
    let program = graph.program;

    let Ok(log_path) = std::env::var("BADC_DATA_DCE_LOG") else {
        return;
    };
    let data_len = program.image_len() as i64;
    if data_len == 0 {
        return;
    }
    let sets = compute_live_sets(funcs, &Default::default(), graph, false, None);
    let (starts, live) = (sets.starts, sets.data_live);
    let n = starts.len();

    let mut dead_bytes: i64 = 0;
    let mut dead_objs = 0usize;
    for i in 0..n {
        let end = if i + 1 < n { starts[i + 1] } else { data_len };
        if !live[i] {
            dead_bytes += end - starts[i];
            dead_objs += 1;
        }
    }
    let line = alloc::format!(
        "{} total={} dead={} objs={} dead_objs={}\n",
        program.source_path,
        data_len,
        dead_bytes,
        n,
        dead_objs,
    );
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        let _ = f.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Compiler;
    use crate::badc_codegen::program::Program;
    use crate::c5::tests::with_prelude;

    fn compile(src: &str, target: Target) -> Program {
        Compiler::with_target(with_prelude(src), target)
            .compile()
            .expect("compile")
    }

    #[test]
    fn a_nonzero_byte_anywhere_makes_the_span_initialized() {
        for len in [0usize, 1, 63, 64, 65, 128, 200] {
            let mut bytes = alloc::vec![0u8; len];
            assert!(all_zero(&bytes), "{len} zero bytes");
            for at in 0..len {
                bytes[at] = 0x80;
                assert!(!all_zero(&bytes), "byte {at} of {len}");
                bytes[at] = 0;
            }
        }
    }

    // A wholly-zero global referenced by a pointer initializer moves to
    // the `.bss` region under segregation, dropping its file bytes. The
    // region base (the file-image length) is ALIGN-aligned so each
    // object's bss-relative offset keeps the alignment residue of its
    // `.data` offset.
    #[test]
    fn segregate_moves_zero_global_to_aligned_bss() {
        let target = Target::LinuxX64;
        let src = "static long g[8]; long *const gp = &g[3]; \
                   int main(void) { return gp == &g[3] ? 0 : 1; }";
        let program = compile(src, target);

        let bss_off = compact_program_data(&program, target, false, false)
            .expect("compact")
            .bss_size;
        assert_eq!(bss_off, 0, "no bss region when segregation is off");

        let (compacted, bss_size) = {
            let c = compact_program_data(&program, target, true, false).expect("compact");
            (c.program, c.bss_size)
        };
        assert!(bss_size > 0, "the zero global must occupy the bss region");
        assert_eq!(
            compacted.data.len() % 16,
            0,
            "bss base (= file image length) must be 16-aligned"
        );
        let data_len = compacted.data.len() as u64;
        assert!(
            compacted
                .data_relocs
                .iter()
                .any(|r| r.target_offset >= data_len),
            "the &g[3] initializer must target a byte in the bss region"
        );
    }

    // A dropped label table's slots go with it rather than land on the NULL guard.
    #[test]
    fn a_dropped_label_table_takes_its_slots_along() {
        let target = Target::LinuxX64;
        let src = "static const char text[] = \"read only\";\n\
                   static int run(int x) {\n\
                       static void *const unread[] = { &&one, &&two };\n\
                       static void *const read[] = { &&one, &&two };\n\
                       goto *read[x != 0];\n\
                   one: return 1;\n\
                   two: return 2;\n\
                   }\n\
                   int main(void) { return run(1) + text[0]; }\n";
        let program = compile(src, target);
        assert_eq!(program.label_data_slots().count(), 4);
        let c = compact_program_data(&program, target, true, false).expect("compact");
        let slots: alloc::vec::Vec<(u64, usize)> = c.program.label_data_slots().collect();
        assert_eq!(
            slots.len(),
            2,
            "only the read table's slots remain: {slots:?}"
        );
        let ro = c.program.data_ro_len as i64;
        assert!(ro > 0, "the literal forms a read-only prefix");
        for off in c.program.data_reloc_offsets() {
            assert!(
                off >= ro,
                "relocated slot {off:#x} below the prefix {ro:#x}"
            );
        }
    }

    // File-backed objects pack into three regions bounded by
    // `Program::data_ro_len` and `Program::data_relro_len`: literals and
    // named const objects with no relocated slot form the prefix, a
    // const object holding a relocated slot forms the relro region, and
    // writable objects follow. Every recorded relocation slot sits past
    // the prefix.
    #[test]
    fn readonly_objects_pack_into_a_prefix() {
        let target = Target::LinuxX64;
        let src = "const int ck = 7; \
                   int wv = 3; \
                   char *msg = \"prefix-check\"; \
                   const char *const cp = \"demoted\"; \
                   int main(void) { return ck + wv + msg[0] + cp[0]; }";
        let compacted = compact_program_data(&compile(src, target), target, true, false)
            .expect("compact")
            .program;
        let ro = compacted.data_ro_len as i64;
        assert!(ro > 0, "const data must produce a read-only prefix");
        assert_eq!(ro % 16, 0, "prefix must end on the packing alignment");
        let lit = compacted
            .data
            .windows(12)
            .position(|w| w == b"prefix-check")
            .expect("literal") as i64;
        assert!(lit + 12 <= ro, "the literal must sit in the prefix");
        let sym = |name: &str| {
            compacted
                .symbols
                .iter()
                .find(|s| s.name == name)
                .unwrap_or_else(|| panic!("symbol {name}"))
                .val
        };
        let relro = compacted.data_relro_len as i64;
        assert!(relro > ro, "a relocated const must produce a relro region");
        assert_eq!(relro % 16, 0, "relro must end on the packing alignment");
        assert!(sym("ck") + 4 <= ro, "const object belongs to the prefix");
        assert!(sym("wv") >= relro, "writable object stays past relro");
        assert!(
            sym("cp") >= ro && sym("cp") + 8 <= relro,
            "a relocated const belongs to the relro region"
        );
        for off in compacted.data_reloc_offsets() {
            assert!(off >= ro, "relocated slot {off:#x} below the prefix");
        }
    }

    // A `_Thread_local` global's `val` is an offset into the TLS image, not
    // `.data`. When such an offset coincides with an interior byte of a real
    // `.data` object, the data-DCE interval model must not treat it as an
    // object boundary: doing so splits the object and lets the prune drop the
    // unreferenced tail, so a following literal is packed over it.
    #[test]
    fn thread_local_offset_does_not_split_data_object() {
        let target = Target::LinuxX64;
        // `tb` takes TLS offset 16, which lands inside `arr`'s 24-byte `.data`
        // span (`arr` is the first object past the 8-byte NULL guard).
        let src = "static _Thread_local char ta[16]; \
                   static _Thread_local long tb; \
                   long arr[3] = {1, 0, 0}; \
                   char *msg = \"abcdefgh\"; \
                   int main(void){ ta[0]=1; tb=2; \
                       return (int)arr[2] + msg[0] + (int)tb + ta[0]; }";
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let compacted = compact_program_data(&program, target, true, false)
            .expect("compact")
            .program;

        // `arr` has external linkage, so its symbol survives with its remapped
        // `.data` offset. It must keep all 24 bytes, disjoint from the literal.
        let arr = compacted
            .symbols
            .iter()
            .find(|s| s.name == "arr")
            .expect("arr symbol");
        let arr_lo = arr.val as usize;
        let arr_hi = arr_lo + 24;
        let msg = compacted
            .data
            .windows(9)
            .position(|w| w == b"abcdefgh\0")
            .expect("string literal kept intact");
        assert!(
            msg + 9 <= arr_lo || msg >= arr_hi,
            "literal at {msg:#x} overlaps arr [{arr_lo:#x}, {arr_hi:#x})"
        );

        // A thread-local offset must never pass through the `.data` remap.
        for s in &compacted.symbols {
            if s.is_thread_local && s.defined_here {
                let orig = program
                    .symbols
                    .iter()
                    .find(|p| p.name == s.name && p.is_thread_local)
                    .expect("original TLS symbol");
                assert_eq!(
                    s.val, orig.val,
                    "thread-local `{}` val was remapped as .data",
                    s.name
                );
            }
        }
    }

    /// Offsets of the defined `.data` objects, keyed by name.
    fn data_syms(program: &Program) -> alloc::vec::Vec<(&str, i64, i64)> {
        use crate::badc_codegen::symbol::SymbolClass;
        program
            .symbols
            .iter()
            .filter(|s| {
                s.class == SymbolClass::Glo as i64
                    && s.defined_here
                    && !s.is_thread_local
                    && !s.name.is_empty()
            })
            .map(|s| (s.name.as_str(), s.val, s.data_align.max(1)))
            .collect()
    }

    // Every kept object sits on its own boundary, and no object pays the
    // section's alignment as padding: a unit whose strictest object is
    // page-aligned packs the rest at 8 and 64 (C99 6.2.8, and the
    // placement every toolchain emits).
    #[test]
    fn packing_uses_each_object_own_alignment() {
        let target = Target::LinuxX64;
        let mut src = alloc::string::String::from(
            "_Alignas(4096) char page[4096] = {1};\n\
             _Alignas(64) long cache[8] = {2};\n\
             long plain[3] = {3};\n",
        );
        for i in 0..200 {
            src += &alloc::format!("static long dead{i}[8] = {{{i}}};\n");
        }
        src += "int main(void) { return page[0] + (int)cache[0] + (int)plain[0]; }\n";
        let program = compile(&src, target);
        let c = compact_program_data(&program, target, true, false).expect("compact");
        let compacted = &c.program;

        for (name, val, align) in data_syms(compacted) {
            assert_eq!(
                val % align,
                0,
                "`{name}` at {val:#x} is not {align}-aligned"
            );
        }
        for &(off, align) in &compacted.data_align_marks {
            assert_eq!(off % align, 0, "align mark {off:#x} not on its {align}");
        }
        assert_eq!(
            compacted.data_align, 4096,
            "the section keeps the maximum over the objects it holds"
        );
        // Live content is 4096 + 64 + 24 bytes plus the NULL guard; one
        // gap ahead of the page-aligned object is the only padding a
        // per-object rule can owe. Padding every object to 4096 instead
        // packs the same set into more than five pages.
        let total = compacted.data.len() as i64 + c.bss_size;
        assert!(
            total <= 2 * 4096 + 512,
            "packed image {total} exceeds the per-object bound"
        );
        assert!(
            total < program.data.len() as i64,
            "packing must not grow the image"
        );
    }

    // The section's alignment is the maximum over the objects that
    // survive: dropping the only over-aligned one drops the requirement
    // with it, so the writers stop placing the section at a page.
    #[test]
    fn dropping_the_strictest_object_lowers_the_section_alignment() {
        let target = Target::LinuxX64;
        let src = "_Alignas(4096) static char page[4096] = {1};\n\
                   _Alignas(64) long cache[8] = {2};\n\
                   int main(void) { return (int)cache[0]; }\n";
        let program = compile(src, target);
        assert_eq!(program.data_align, 4096, "the parse records the page");
        let c = compact_program_data(&program, target, true, false).expect("compact");
        assert_eq!(c.program.data_align, 64, "kept objects need 64, not 4096");
        let total = c.program.data.len() as i64 + c.bss_size;
        assert!(total <= 256, "packed image {total} still carries the page");
        for (name, val, align) in data_syms(&c.program) {
            assert_eq!(val % align, 0, "`{name}` at {val:#x} lost its {align}");
        }
    }

    // Zero-fill objects pack in the `.bss` region under the same rule,
    // and the region base carries the strictest alignment they need so
    // each bss-relative offset keeps its residue.
    #[test]
    fn bss_objects_pack_at_their_own_alignment() {
        let target = Target::LinuxX64;
        let mut src = alloc::string::String::from(
            "_Alignas(4096) char page[4096] = {1};\n\
             long live_a[4];\n\
             _Alignas(64) long live_b[4];\n",
        );
        for i in 0..64 {
            src += &alloc::format!("static long dead{i}[8];\n");
        }
        src += "int main(void) { return page[0] + (int)live_a[0] + (int)live_b[0]; }\n";
        let program = compile(&src, target);
        let c = compact_program_data(&program, target, true, false).expect("compact");
        let compacted = &c.program;
        let file_len = compacted.data.len() as i64;
        assert!(c.bss_size > 0, "the zero-init globals must reach .bss");
        assert!(
            c.bss_size <= 64 + 32 + 64,
            "bss region {} exceeds the per-object bound",
            c.bss_size
        );
        for (name, val, align) in data_syms(compacted) {
            assert_eq!(val % align, 0, "`{name}` at {val:#x} lost its {align}");
            if val >= file_len {
                assert_eq!(
                    (val - file_len) % align,
                    0,
                    "`{name}` is misaligned within .bss"
                );
            }
        }
    }

    // An `extern` declaration's fallback slot is an object of its own: when
    // the declaration binds to library data nothing references the slot, and
    // the image drops it rather than gluing it onto the object ahead of it.
    #[test]
    fn an_unreferenced_extern_slot_leaves_the_image() {
        let target = Target::LinuxX64;
        let src = "#pragma dylib(lib, \"libx.so\")\n\
                   #pragma binding(data lib::e1, \"e1\")\n\
                   #pragma binding(data lib::e2, \"e2\")\n\
                   extern long e1;\nextern char *e2[4];\nlong a8 = 1;\n\
                   int main(void) { return (int)a8; }\n";
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let c = compact_program_data(&program, target, true, false).expect("compact");
        let a8 = data_syms(&c.program)
            .iter()
            .find(|(n, ..)| *n == "a8")
            .map(|s| s.1);
        assert_eq!(a8, Some(8), "the first object follows the NULL guard");
        assert_eq!(c.program.data.len(), 16);
    }

    // The packed offsets themselves, for a unit whose objects span three
    // alignments. A narrower live set must not move a kept object further
    // out than its own boundary requires.
    #[test]
    fn packed_layout_offsets_are_stable() {
        let target = Target::LinuxX64;
        let src = "long a8 = 1;\n\
                   _Alignas(64) long a64 = 2;\n\
                   _Alignas(4096) long a4k = 3;\n\
                   static long dead[64] = {9};\n\
                   int main(void) { return (int)(a8 + a64 + a4k); }\n";
        let program = compile(src, target);
        let c = compact_program_data(&program, target, true, false).expect("compact");
        let at = |name: &str| -> i64 {
            data_syms(&c.program)
                .iter()
                .find(|(n, ..)| *n == name)
                .unwrap_or_else(|| panic!("symbol {name}"))
                .1
        };
        assert_eq!(at("a8"), 8, "the first object follows the NULL guard");
        // Each base is the first one past the preceding object at its own alignment.
        assert_eq!(at("a64"), 64);
        assert_eq!(at("a4k"), 4096);
        // The image ends with the last object, not on the 4096 the
        // section is placed at.
        assert_eq!(c.program.data.len(), 4104);
        assert_eq!(c.bss_size, 0);
    }
}
