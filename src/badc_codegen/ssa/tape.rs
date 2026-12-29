//! Placing and moving instructions in a function's instruction tape.
//!
//! An insertion or a move shifts the value id of other instructions, and
//! [`FunctionSsa`] keys several tables by value id: the tables parallel
//! to `insts`, and the cross-TU relocation lists. One left behind names
//! the wrong instructions, and nothing downstream can tell -- the ids
//! are still in range. The rewrite therefore lives here once, and the
//! destructure in [`keyed`] names every field of the struct, so a table
//! added later does not compile until it is classified.

use alloc::vec;
use alloc::vec::Vec;

use super::super::ir::{Block, BlockId, FunctionSsa, Inst, NO_VALUE, Rare, Terminator, ValueId};

/// The parts of a [`FunctionSsa`] keyed by value id.
struct Keyed<'a> {
    insts: &'a mut Vec<Inst>,
    inst_src: &'a mut Vec<crate::badc_codegen::ir::InstSrc>,
    f32_values: &'a mut Vec<bool>,
    cmp32: &'a mut Vec<bool>,
    div32: &'a mut Vec<bool>,
    blocks: &'a mut Vec<Block>,
    extern_call_refs: &'a mut Rare<(u32, u32)>,
    extern_imm_code_refs: &'a mut Rare<(u32, u32)>,
    extern_imm_data_refs: &'a mut Rare<(u32, u32)>,
    extern_tls_refs: &'a mut Rare<(u32, u32)>,
}

fn keyed(func: &mut FunctionSsa) -> Keyed<'_> {
    let FunctionSsa {
        name: _,
        ent_pc: _,
        end_pc: _,
        locals: _,
        ssp: _,
        seh_scopes: _,
        block_seh: _,
        predicted: _,
        funclet_slots: _,
        n_params: _,
        is_variadic: _,
        is_inline: _,
        is_always_inline: _,
        is_noinline: _,
        is_naked: _,
        on_frames: _,
        is_noreturn: _,
        conv: _,
        general_regs_only: _,
        tls_dynamic: _,
        is_weak: _,
        is_internal: _,
        section: _,
        patchable_entry: _,
        type_hash: _,
        no_instrument: _,
        no_stack_protector: _,
        const_params: _,
        restrict_params: _,
        param_objects: _,
        insts,
        inst_src,
        blocks,
        use_counts: _,
        settled: _,
        cfg: _,
        extern_call_refs,
        extern_imm_code_refs,
        extern_imm_data_refs,
        extern_tls_refs,
        f32_values,
        cmp32,
        div32,
        low_word_tests: _,
        param_fp_mask: _,
        param_widths: _,
        extra_param_widths: _,
        agg_descs: _,
        param_aggs: _,
        param_local_slots: _,
        ret_agg: _,
        sve_pcs: _,
        ret_is_fp: _,
        ret_type_tag: _,
        indirect_result_slot: _,
        computed_goto_targets: _,
        label_data_relocs: _,
        jump_tables: _,
        multi_cell_slots: _,
        array_slots: _,
        vector_objects: _,
        owned_params: _,
        synthetic_base: _,
        unshared: _,
        result_param: _,
        over_aligned: _,
        frame_align: _,
        realign_region_bytes: _,
        has_returns_twice_call: _,
        did_inline: _,
        frees_rbp: _,
        edges_split: _,
        fenv_access: _,
        ret_low_word: _,
        short_addresses: _,
    } = func;
    Keyed {
        insts,
        inst_src,
        f32_values,
        cmp32,
        div32,
        blocks,
        extern_call_refs,
        extern_imm_code_refs,
        extern_imm_data_refs,
        extern_tls_refs,
    }
}

/// Rewrite every recorded value id through `remap`, indexed by the old
/// id. The tape and its parallel tables are already in the new order.
fn renumber(k: &mut Keyed<'_>, remap: &[ValueId]) {
    let map = |op: &mut ValueId| {
        if *op != NO_VALUE && (*op as usize) < remap.len() {
            *op = remap[*op as usize];
        }
    };
    for inst in k.insts.iter_mut() {
        inst.for_each_operand_mut(map);
    }
    for block in k.blocks.iter_mut() {
        block.terminator.for_each_operand_mut(map);
    }
    rekey(k, remap);
}

fn rekey(k: &mut Keyed<'_>, remap: &[ValueId]) {
    for table in [
        &mut *k.extern_call_refs,
        &mut *k.extern_imm_code_refs,
        &mut *k.extern_imm_data_refs,
        &mut *k.extern_tls_refs,
    ] {
        table.retain_mut(|(v, _)| {
            *v = remap.get(*v as usize).copied().unwrap_or(NO_VALUE);
            *v != NO_VALUE
        });
    }
}

/// Drop the relocation entries of the instructions `erased` marks, which a
/// pass turned into `Undef` in place.
pub(crate) fn drop_refs(func: &mut FunctionSsa, erased: &[bool]) {
    let k = keyed(func);
    for table in [
        &mut *k.extern_call_refs,
        &mut *k.extern_imm_code_refs,
        &mut *k.extern_imm_data_refs,
        &mut *k.extern_tls_refs,
    ] {
        table.retain(|&(v, _)| !erased.get(v as usize).copied().unwrap_or(false));
    }
}

/// A tape built beside a function's own, an instruction at a time. Each
/// instruction names the old one it is, if any, so [`Rebuild::install`]
/// carries every table keyed by value id: a rebuild that fills the tape's
/// vectors itself leaves the ones it does not know keyed by old ids.
pub(crate) struct Rebuild {
    insts: Vec<Inst>,
    inst_src: Vec<crate::badc_codegen::ir::InstSrc>,
    f32_values: Vec<bool>,
    /// Per instruction: the old instruction it is, `NO_VALUE` for a new one.
    origin: Vec<ValueId>,
}

impl Rebuild {
    pub(crate) fn with_capacity(n: usize) -> Self {
        Rebuild {
            insts: Vec::with_capacity(n),
            inst_src: Vec::with_capacity(n),
            f32_values: Vec::with_capacity(n),
            origin: Vec::with_capacity(n),
        }
    }

    /// Empty the tape for another build into the same vectors.
    pub(crate) fn clear(&mut self) {
        self.insts.clear();
        self.inst_src.clear();
        self.f32_values.clear();
        self.origin.clear();
    }

    /// The id the next instruction takes.
    pub(crate) fn next(&self) -> ValueId {
        self.insts.len() as ValueId
    }

    /// The instructions so far, for a renumbering once every id is known.
    pub(crate) fn insts_mut(&mut self) -> &mut [Inst] {
        &mut self.insts
    }

    /// Append `func`'s instruction `old` as `inst`, its operands already in
    /// new ids: it keeps its source location and its marks. A copy of an
    /// instruction is that instruction too.
    pub(crate) fn keep(&mut self, func: &FunctionSsa, old: ValueId, inst: Inst) -> ValueId {
        let src = func.inst_src.get(old as usize).copied();
        let f32 = func.f32_values.get(old as usize).copied();
        self.push(inst, src.unwrap_or_default(), f32.unwrap_or(false), old)
    }

    /// Append an instruction the old tape does not have.
    pub(crate) fn add(
        &mut self,
        inst: Inst,
        src: crate::badc_codegen::ir::InstSrc,
        f32: bool,
    ) -> ValueId {
        self.push(inst, src, f32, NO_VALUE)
    }

    fn push(
        &mut self,
        inst: Inst,
        src: crate::badc_codegen::ir::InstSrc,
        f32: bool,
        origin: ValueId,
    ) -> ValueId {
        let id = self.next();
        self.insts.push(inst);
        self.inst_src.push(src);
        self.f32_values.push(f32);
        self.origin.push(origin);
        id
    }

    /// Make this `func`'s tape. The marks and the relocation entries of an
    /// old instruction go to each instruction that is it, and with it when
    /// none is. The caller sets the blocks' ranges and terminators.
    pub(crate) fn install(self, func: &mut FunctionSsa) {
        let k = keyed(func);
        for marks in [&mut *k.cmp32, &mut *k.div32] {
            if !marks.is_empty() {
                let old = core::mem::take(marks);
                let mark = |&o: &ValueId| old.get(o as usize).copied().unwrap_or(false);
                *marks = self.origin.iter().map(mark).collect();
            }
        }
        let tables = [
            &mut *k.extern_call_refs,
            &mut *k.extern_imm_code_refs,
            &mut *k.extern_imm_data_refs,
            &mut *k.extern_tls_refs,
        ];
        if tables.iter().any(|t| !t.is_empty()) {
            // The old id of each instruction that is an old one, by old id.
            let mut copies: Vec<(ValueId, ValueId)> = (self.origin.iter().enumerate())
                .filter(|&(_, &o)| o != NO_VALUE)
                .map(|(new, &o)| (o, new as ValueId))
                .collect();
            copies.sort_unstable();
            for table in tables {
                let old = core::mem::take(table);
                for (v, sym) in old {
                    let from = copies.partition_point(|&(o, _)| o < v);
                    let same = copies[from..].iter().take_while(|&&(o, _)| o == v);
                    table.extend(same.map(|&(_, new)| (new, sym)));
                }
            }
        }
        *k.insts = self.insts;
        *k.inst_src = self.inst_src;
        *k.f32_values = self.f32_values;
    }
}

/// Where an inserted instruction goes, in old tape indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum At {
    /// Ahead of the instruction at this index, which a block holds.
    Before(ValueId),
    /// After the instruction at this index: the end of its block when
    /// it is the block's last, which no `Before` names.
    After(ValueId),
    /// Into this block, which holds no instruction.
    Empty(BlockId),
}

impl At {
    /// Tape order of insertions: by the old index the instruction lands
    /// ahead of, and at one index -- a block boundary -- those after the
    /// preceding block's last instruction, then those of the empty
    /// blocks there by block id, then those ahead of the index.
    pub(crate) fn order(self, blocks: &[Block]) -> (ValueId, u8, BlockId) {
        match self {
            At::After(k) => (k + 1, 0, 0),
            At::Empty(b) => (blocks[b as usize].inst_range.start, 1, b),
            At::Before(k) => (k, 2, 0),
        }
    }
}

/// Where what all successors of block `b` can use goes at its end: ahead of a call that a panic
/// can leave for one of them.
pub(crate) fn at_end(func: &FunctionSsa, b: BlockId) -> At {
    let block = &func.blocks[b as usize];
    let has_cleanup = matches!(block.terminator, Terminator::Invoke { .. });
    let call = crate::badc_codegen::passes::invokes::last_call(func, block);
    match call.filter(|_| has_cleanup) {
        Some(call) => At::Before(call),
        None if block.inst_range.is_empty() => At::Empty(b),
        None => At::After(block.inst_range.end - 1),
    }
}

/// One instruction to place at `at`. Operands are old value ids, which
/// [`insert`] maps with the rest; one at or past the old tape's length
/// names the insertion that far past it in the slice [`insert`] takes,
/// so an insertion can read an earlier one.
#[derive(Clone)]
pub(crate) struct Insertion {
    pub at: At,
    pub inst: Inst,
    /// `FunctionSsa::f32_values` entry for the inserted value.
    pub is_f32: bool,
    /// The old value the inserted one copies, whose `cmp32` and `div32`
    /// marks it takes; a materialization has none.
    pub copy_of: Option<ValueId>,
}

/// Old-to-new value ids, and the id each insertion received.
pub(crate) struct Rewrite {
    pub remap: Vec<ValueId>,
    pub ids: Vec<ValueId>,
}

/// The parts of a [`FunctionSsa`] an insertion replaces, kept so a plan
/// that does not pay for itself can be undone exactly.
pub(crate) struct Undo {
    insts: Vec<Inst>,
    inst_src: Vec<crate::badc_codegen::ir::InstSrc>,
    f32_values: Vec<bool>,
    cmp32: Vec<bool>,
    div32: Vec<bool>,
    blocks: Vec<Block>,
    extern_call_refs: Rare<(u32, u32)>,
    extern_imm_code_refs: Rare<(u32, u32)>,
    extern_imm_data_refs: Rare<(u32, u32)>,
    extern_tls_refs: Rare<(u32, u32)>,
}

impl Undo {
    pub(crate) fn restore(self, func: &mut FunctionSsa) {
        func.insts = self.insts.into();
        func.inst_src = self.inst_src;
        func.f32_values = self.f32_values.into();
        func.cmp32 = self.cmp32.into();
        func.div32 = self.div32.into();
        func.blocks = self.blocks.into();
        func.extern_call_refs = self.extern_call_refs;
        func.extern_imm_code_refs = self.extern_imm_code_refs;
        func.extern_imm_data_refs = self.extern_imm_data_refs;
        func.extern_tls_refs = self.extern_tls_refs;
    }
}

/// Order `ins` ascending by [`At::order`], insertions at one place
/// keeping their order, and an operand naming an insertion pointed at
/// its new position. `n_old` is the tape's length. Returns each
/// insertion's new position.
fn sort(ins: &mut Vec<Insertion>, blocks: &[Block], n_old: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..ins.len()).collect();
    order.sort_by_key(|&j| ins[j].at.order(blocks));
    let mut new_pos = vec![0; ins.len()];
    for (p, &j) in order.iter().enumerate() {
        new_pos[j] = p;
    }
    let mut taken: Vec<Option<Insertion>> = ins.drain(..).map(Some).collect();
    for (p, &j) in order.iter().enumerate() {
        let mut i = taken[j].take().expect("each insertion once");
        i.inst.for_each_operand_mut(|op| {
            if *op != NO_VALUE && (*op as usize) >= n_old {
                let q = new_pos[*op as usize - n_old];
                debug_assert!(q < p, "an insertion reads a later one");
                *op = (n_old + q) as ValueId;
            }
        });
        ins.push(i);
    }
    new_pos
}

/// Place `ins` into the tape and move everything keyed by value id with
/// it: the parallel tables, every block range, every operand and
/// terminator, and the relocation tables. Insertions at one place
/// land in slice order, and `Rewrite::ids` follows the slice. An
/// inserted value takes the source position of the instruction it goes
/// ahead of or after, or of the one after an empty block.
pub(crate) fn insert(func: &mut FunctionSsa, ins: &[Insertion]) -> Rewrite {
    let rewrite = insert_keeping(func, ins, false).0;
    if ins.iter().any(|i| matches!(i.at, At::After(_))) {
        crate::badc_codegen::passes::invokes::run_one(func);
    }
    rewrite
}

/// [`insert`], and the [`Undo`] that restores the function as it was.
pub(crate) fn insert_undoable(func: &mut FunctionSsa, ins: &[Insertion]) -> (Rewrite, Undo) {
    let (rewrite, undo) = insert_keeping(func, ins, true);
    (rewrite, undo.expect("kept"))
}

/// Without `keep_undo` the old instructions move to their new places.
fn insert_keeping(
    func: &mut FunctionSsa,
    ins: &[Insertion],
    keep_undo: bool,
) -> (Rewrite, Option<Undo>) {
    let order = |i: &Insertion| i.at.order(&func.blocks);
    if ins.windows(2).any(|w| order(&w[0]) > order(&w[1])) {
        let mut sorted = ins.to_vec();
        let pos = sort(&mut sorted, &func.blocks, func.insts.len());
        let (mut rewrite, undo) = insert_keeping(func, &sorted, keep_undo);
        rewrite.ids = pos.iter().map(|&p| rewrite.ids[p]).collect();
        return (rewrite, undo);
    }
    let mut k = keyed(func);
    let Keyed {
        insts,
        inst_src,
        f32_values,
        cmp32,
        div32,
        blocks,
        extern_call_refs,
        extern_imm_code_refs,
        extern_imm_data_refs,
        extern_tls_refs,
    } = &mut k;
    let n_old = insts.len();
    let order = |i: &Insertion| i.at.order(blocks);
    debug_assert!(ins.windows(2).all(|w| order(&w[0]) <= order(&w[1])));
    debug_assert!(ins.iter().all(|i| match i.at {
        At::Before(k) | At::After(k) => (k as usize) < n_old,
        At::Empty(b) => {
            let r = &blocks[b as usize].inst_range;
            r.is_empty() && at_boundary(blocks, r.start)
        }
    }));
    let undo = keep_undo.then(|| Undo {
        insts: Vec::new(),
        inst_src: Vec::new(),
        f32_values: Vec::new(),
        cmp32: Vec::new(),
        div32: Vec::new(),
        blocks: blocks.clone(),
        extern_call_refs: extern_call_refs.clone(),
        extern_imm_code_refs: extern_imm_code_refs.clone(),
        extern_imm_data_refs: extern_imm_data_refs.clone(),
        extern_tls_refs: extern_tls_refs.clone(),
    });
    let mut moved = (!keep_undo).then(|| core::mem::take(*insts).into_iter());
    // Blocks holding no instruction, by the index they sit at; those
    // sharing an index follow each other by id. The tape order is
    // otherwise preserved: instructions covered by no block keep their
    // slots, and blocks stay laid out as the pipeline left them.
    let mut empties: Vec<(u32, BlockId)> = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.inst_range.is_empty())
        .map(|(b, block)| (block.inst_range.start, b as BlockId))
        .collect();
    empties.sort_unstable();
    let mut new_insts: Vec<Inst> = Vec::with_capacity(n_old + ins.len());
    let mut new_src: Vec<crate::badc_codegen::ir::InstSrc> = Vec::with_capacity(n_old + ins.len());
    let mut new_f32: Vec<bool> = Vec::with_capacity(n_old + ins.len());
    let mut new_cmp: Vec<bool> = Vec::with_capacity(n_old + ins.len());
    let mut new_div: Vec<bool> = Vec::with_capacity(n_old + ins.len());
    let mut remap: Vec<ValueId> = vec![NO_VALUE; n_old];
    let mut ids: Vec<ValueId> = vec![NO_VALUE; ins.len()];
    // Per old index: where a block ending there now ends, past the
    // insertions after its last instruction, and where one starting
    // there now starts, past the empty blocks at the index.
    let mut end_at: Vec<u32> = vec![0; n_old + 1];
    let mut start_at: Vec<u32> = vec![0; n_old + 1];
    let mut ranges: Vec<core::ops::Range<u32>> =
        blocks.iter().map(|b| b.inst_range.clone()).collect();
    let mut cur = 0usize;
    let mut next_empty = 0usize;
    for old in 0..=n_old {
        let src = inst_src.get(old).copied().unwrap_or_default();
        let mut take = |rank: u8, block: BlockId, new_insts: &mut Vec<Inst>| {
            while cur < ins.len() && order(&ins[cur]) == (old as u32, rank, block) {
                ids[cur] = new_insts.len() as ValueId;
                new_insts.push(ins[cur].inst.clone());
                new_src.push(match ins[cur].at {
                    At::Before(k) | At::After(k) => {
                        inst_src.get(k as usize).copied().unwrap_or_default()
                    }
                    At::Empty(_) => src,
                });
                new_f32.push(ins[cur].is_f32);
                let mark = |t: &[bool]| {
                    ins[cur]
                        .copy_of
                        .is_some_and(|v| t.get(v as usize) == Some(&true))
                };
                new_cmp.push(mark(cmp32));
                new_div.push(mark(div32));
                cur += 1;
            }
        };
        take(0, 0, &mut new_insts);
        end_at[old] = new_insts.len() as u32;
        while next_empty < empties.len() && empties[next_empty].0 as usize == old {
            let b = empties[next_empty].1;
            let start = new_insts.len() as u32;
            take(1, b, &mut new_insts);
            ranges[b as usize] = start..new_insts.len() as u32;
            next_empty += 1;
        }
        start_at[old] = new_insts.len() as u32;
        take(2, 0, &mut new_insts);
        if old == n_old {
            break;
        }
        remap[old] = new_insts.len() as ValueId;
        new_insts.push(match &mut moved {
            Some(it) => it.next().expect("one per old index"),
            None => insts[old].clone(),
        });
        new_src.push(src);
        new_f32.push(f32_values.get(old).copied().unwrap_or(false));
        new_cmp.push(cmp32.get(old).copied().unwrap_or(false));
        new_div.push(div32.get(old).copied().unwrap_or(false));
    }
    debug_assert_eq!(cur, ins.len());
    for (block, range) in blocks.iter_mut().zip(ranges) {
        let (s, e) = (block.inst_range.start, block.inst_range.end);
        block.inst_range = if s == e {
            range
        } else {
            start_at[s as usize]..end_at[e as usize]
        };
    }
    let undo = undo.map(|undo| Undo {
        insts: core::mem::take(*insts),
        inst_src: core::mem::take(*inst_src),
        f32_values: core::mem::take(*f32_values),
        cmp32: core::mem::take(*cmp32),
        div32: core::mem::take(*div32),
        ..undo
    });
    **insts = new_insts;
    **inst_src = new_src;
    **f32_values = new_f32;
    **cmp32 = new_cmp;
    **div32 = new_div;
    // An operand past the old tape names an insertion.
    let mut operands = remap.clone();
    operands.extend_from_slice(&ids);
    renumber(&mut k, &operands);
    (Rewrite { remap, ids }, undo)
}

/// Give the first block of each chain the instructions of the whole
/// chain, in chain order, and leave the other members empty. The chains
/// share no block. A chain's first non-empty member keeps its place and
/// the later ones move behind it; the rest of the tape keeps its order.
pub(crate) fn concat(func: &mut FunctionSsa, chains: &[Vec<BlockId>]) {
    let mut k = keyed(func);
    let n = k.insts.len();
    let old: Vec<core::ops::Range<u32>> = k.blocks.iter().map(|b| b.inst_range.clone()).collect();
    debug_assert!(ranges_are_disjoint(&old));
    const NONE: u32 = u32::MAX;
    let mut moved = vec![false; n];
    // The chain whose later members go behind this tape index.
    let mut tail_of = vec![NONE; n];
    for (c, chain) in chains.iter().enumerate() {
        let mut full = chain
            .iter()
            .map(|&b| &old[b as usize])
            .filter(|r| !r.is_empty());
        let Some(base) = full.next() else {
            continue;
        };
        tail_of[base.end as usize - 1] = c as u32;
        for r in full {
            moved[r.start as usize..r.end as usize].fill(true);
        }
    }
    let mut order: Vec<ValueId> = Vec::with_capacity(n);
    for at in 0..n {
        if moved[at] {
            continue;
        }
        order.push(at as ValueId);
        if tail_of[at] == NONE {
            continue;
        }
        for &b in &chains[tail_of[at] as usize] {
            let r = &old[b as usize];
            if !r.is_empty() && moved[r.start as usize] {
                order.extend(r.clone());
            }
        }
    }
    debug_assert_eq!(order.len(), n);
    let mut remap: Vec<ValueId> = vec![NO_VALUE; n];
    for (new, &at) in order.iter().enumerate() {
        remap[at as usize] = new as ValueId;
    }
    // A range moves with its first instruction. An empty one goes ahead of
    // the first instruction at or past its start that stays in place: one
    // that moved now sits inside its chain's head.
    let mut landing = vec![n as u32; n + 1];
    for at in (0..n).rev() {
        landing[at] = if moved[at] {
            landing[at + 1]
        } else {
            remap[at]
        };
    }
    let moved_to = |r: &core::ops::Range<u32>| {
        let at = r.start as usize;
        let start = if r.is_empty() {
            landing.get(at).copied().unwrap_or(n as u32)
        } else {
            remap.get(at).copied().unwrap_or(n as u32)
        };
        start..start + (r.end - r.start)
    };
    for (block, r) in k.blocks.iter_mut().zip(&old) {
        block.inst_range = moved_to(r);
    }
    for chain in chains {
        let len: u32 = chain
            .iter()
            .map(|&b| old[b as usize].end - old[b as usize].start)
            .sum();
        let start = chain
            .iter()
            .map(|&b| &old[b as usize])
            .find(|r| !r.is_empty())
            .map_or(k.blocks[chain[0] as usize].inst_range.start, |r| {
                moved_to(r).start
            });
        for &b in &chain[1..] {
            k.blocks[b as usize].inst_range = start + len..start + len;
        }
        k.blocks[chain[0] as usize].inst_range = start..start + len;
    }
    if order
        .iter()
        .enumerate()
        .all(|(new, &at)| new == at as usize)
    {
        return;
    }
    let mut from = core::mem::take(k.insts);
    *k.insts = order
        .iter()
        .map(|&at| core::mem::replace(&mut from[at as usize], Inst::Imm(0)))
        .collect();
    permute(k.inst_src, &order);
    permute(k.f32_values, &order);
    permute(k.cmp32, &order);
    permute(k.div32, &order);
    renumber(&mut k, &remap);
}

/// Put old instruction `order[i]` at tape index `i`, every instruction
/// staying inside its block's range, and move everything keyed by value id
/// with it.
pub(crate) fn reorder(func: &mut FunctionSsa, order: &[ValueId]) {
    let mut k = keyed(func);
    let n = k.insts.len();
    debug_assert_eq!(order.len(), n);
    let mut remap: Vec<ValueId> = vec![NO_VALUE; n];
    for (new, &at) in order.iter().enumerate() {
        remap[at as usize] = new as ValueId;
    }
    debug_assert!(
        remap.iter().all(|&v| v != NO_VALUE),
        "order is a permutation"
    );
    debug_assert!(k.blocks.iter().all(|b| {
        let r = b.inst_range.start as usize..b.inst_range.end as usize;
        r.clone().all(|at| r.contains(&(order[at] as usize)))
    }));
    let mut from = core::mem::take(k.insts);
    *k.insts = order
        .iter()
        .map(|&at| core::mem::replace(&mut from[at as usize], Inst::Imm(0)))
        .collect();
    permute(k.inst_src, order);
    permute(k.f32_values, order);
    permute(k.cmp32, order);
    permute(k.div32, order);
    renumber(&mut k, &remap);
    // A move within a block need not keep the relocation entries' order.
    for table in [
        &mut *k.extern_call_refs,
        &mut *k.extern_imm_code_refs,
        &mut *k.extern_imm_data_refs,
        &mut *k.extern_tls_refs,
    ] {
        table.sort_unstable();
    }
}

/// Take the phis that only phis read off the head of their blocks: such a
/// phi moves nothing, but interferes with every value live there.
pub(crate) fn drop_idle_phis(func: &mut FunctionSsa) {
    let is_phi = |v: ValueId| matches!(func.insts.get(v as usize), Some(Inst::Phi { .. }));
    let mut read = vec![false; func.insts.len()];
    let mut work: Vec<ValueId> = Vec::new();
    let mut reads = |v: ValueId, work: &mut Vec<ValueId>| {
        if is_phi(v) && !core::mem::replace(&mut read[v as usize], true) {
            work.push(v);
        }
    };
    for inst in (func.insts.iter()).filter(|i| !matches!(i, Inst::Phi { .. })) {
        inst.for_each_operand(|v| reads(v, &mut work));
    }
    for b in &func.blocks {
        b.terminator.for_each_operand(|v| reads(v, &mut work));
    }
    while let Some(v) = work.pop() {
        func.insts[v as usize].for_each_operand(|v| reads(v, &mut work));
    }
    let idle: Vec<ValueId> = (0..func.insts.len() as ValueId)
        .filter(|&v| is_phi(v) && !read[v as usize])
        .collect();
    if idle.is_empty() {
        return;
    }
    // A block starts with its phis.
    let mut order: Vec<ValueId> = (0..func.insts.len() as ValueId).collect();
    for b in &func.blocks {
        let end = b.inst_range.clone().find(|&v| !is_phi(v));
        let end = end.unwrap_or(b.inst_range.end);
        order[b.inst_range.start as usize..end as usize].sort_by_key(|&v| !read[v as usize]);
    }
    idle.iter().for_each(|&v| func.blank(v as usize));
    reorder(func, &order);
}

/// Erase only unused arithmetic and phis. Keep even a dead constant or
/// address that the emitter might look up as part of another encoding.
pub(crate) fn compact_dead(func: &mut FunctionSsa, force: bool) -> usize {
    // Rebuilding the parallel arrays only pays on substantial tapes.
    let n = func.insts.len();
    if !force && n < 128 {
        return 0;
    }
    let minimum = if force { 1 } else { n.div_ceil(8) };
    let counts = super::operands::compute_use_counts(func);
    let mut keep = super::operands::operands_read(func, &counts);
    for (i, inst) in func.insts.iter().enumerate() {
        keep[i] |= !matches!(
            inst,
            Inst::Binop { .. } | Inst::BinopI { .. } | Inst::Neg(_) | Inst::Phi { .. }
        );
    }
    if keep.iter().filter(|&&k| !k).take(minimum).count() < minimum {
        return 0;
    }
    // On smaller tapes an isolated deletion can shift the live-extent
    // density order enough to cost a spill. On very large tapes even
    // small blocks together account for much of the allocator's work.
    // Retain rows before closure so their inputs survive too.
    if !force && n < 4096 {
        const MIN_DEAD_PER_BLOCK: usize = 4;
        for block in func.blocks.iter() {
            let r = &block.inst_range;
            let rows = &mut keep[r.start as usize..r.end as usize];
            if rows
                .iter()
                .filter(|&&k| !k)
                .take(MIN_DEAD_PER_BLOCK)
                .count()
                < MIN_DEAD_PER_BLOCK
            {
                rows.fill(true);
            }
        }
    }
    // The IR visitor includes metadata operands absent from the runtime
    // read counts. Close the retained set over those edges as well.
    let mut work: Vec<_> = keep
        .iter()
        .enumerate()
        .filter_map(|(i, &k)| k.then_some(i))
        .collect();
    while let Some(i) = work.pop() {
        let require = |v: ValueId| {
            if let Some(k) = keep.get_mut(v as usize)
                && !*k
            {
                *k = true;
                work.push(v as usize);
            }
        };
        // Static assembly arguments leave the runtime operand walk but
        // their address expressions are read again during encoding.
        match &func.insts[i] {
            Inst::InlineAsm { args, .. } => args.iter().copied().for_each(require),
            inst => inst.for_each_operand(require),
        }
    }
    let mut order = Vec::new();
    let mut remap = Vec::with_capacity(keep.len() + 1);
    for (i, &k) in keep.iter().enumerate() {
        remap.push(order.len() as ValueId);
        if k {
            order.push(i as ValueId);
        }
    }
    let removed = keep.len() - order.len();
    if removed < minimum {
        return 0;
    }
    remap.push(order.len() as ValueId);
    let mut k = keyed(func);
    for block in k.blocks.iter_mut() {
        let r = &mut block.inst_range;
        *r = remap[r.start as usize]..remap[r.end as usize];
    }
    let mut i = 0;
    k.insts.retain(|_| {
        let stays = keep[i];
        if !stays {
            remap[i] = NO_VALUE;
        }
        i += 1;
        stays
    });
    permute(k.inst_src, &order);
    permute(k.f32_values, &order);
    permute(k.cmp32, &order);
    permute(k.div32, &order);
    renumber(&mut k, &remap[..keep.len()]);
    removed
}

/// Reorder a table parallel to the tape; an empty one stays empty.
fn permute<T: Copy + Default>(table: &mut Vec<T>, order: &[ValueId]) {
    if !table.is_empty() {
        *table = order
            .iter()
            .map(|&at| table.get(at as usize).copied().unwrap_or_default())
            .collect();
    }
}

/// Whether tape index `at` lies strictly inside no non-empty block range,
/// so an instruction placed there joins no other block.
fn at_boundary(blocks: &[Block], at: u32) -> bool {
    !blocks
        .iter()
        .any(|b| b.inst_range.start < at && at < b.inst_range.end)
}

/// Whether no two non-empty block ranges share an instruction.
fn ranges_are_disjoint(ranges: &[core::ops::Range<u32>]) -> bool {
    let mut full: Vec<&core::ops::Range<u32>> = ranges.iter().filter(|r| !r.is_empty()).collect();
    full.sort_by_key(|r| r.start);
    full.windows(2).all(|w| w[0].end <= w[1].start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{LoadKind, Terminator};

    fn func_with(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: vec![false; n].into(),
            insts: insts.into(),
            blocks: blocks.into(),
            ..Default::default()
        }
    }

    fn block(range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        }
    }

    #[test]
    fn preserve_isolated_holes_unless_compaction_is_forced() {
        // A long chain in the entry and a single dead instruction in
        // the successor. The latter keeps its input in the first block.
        let mut insts = vec![Inst::Imm(1)];
        insts.extend((0..126).map(Inst::Neg));
        insts.push(Inst::Neg(2));
        let mut f = func_with(
            insts,
            vec![
                block(0..127, Terminator::Jmp(1)),
                block(127..128, Terminator::Return(Some(0))),
            ],
        );
        assert_eq!(compact_dead(&mut f, false), 124);
        assert!(matches!(f.insts[3], Inst::Neg(2)));
        assert_eq!(compact_dead(&mut f, true), 3);

        let mut insts = vec![Inst::Imm(0); 128];
        for inst in &mut insts[1..16] {
            *inst = Inst::Neg(0);
        }
        let mut f = func_with(insts, vec![block(0..128, Terminator::Return(Some(0)))]);
        assert_eq!(compact_dead(&mut f, false), 0);
        assert_eq!(compact_dead(&mut f, true), 15);
    }

    #[test]
    fn many_small_blocks_together_warrant_compaction() {
        // One unused result in each four-instruction block.
        let mut insts = Vec::new();
        let mut blocks = Vec::new();
        for i in 0..1024 {
            let start = i * 4;
            insts.extend([Inst::Imm(0), Inst::Imm(1), Inst::Imm(2), Inst::Neg(start)]);
            let term = if i == 1023 {
                Terminator::Return(Some(start))
            } else {
                Terminator::Jmp(i + 1)
            };
            blocks.push(block(start..start + 4, term));
        }
        let mut f = func_with(insts, blocks);
        assert_eq!(compact_dead(&mut f, false), 1024);
        assert_eq!(f.blocks[1023].inst_range, 3069..3072);
        assert!(matches!(
            f.blocks[1023].terminator,
            Terminator::Return(Some(3069))
        ));
    }

    #[test]
    fn compact_dead_rekeys_a_long_chain_and_a_pc_relative_load() {
        let mut insts = vec![Inst::Imm(5)];
        insts.extend((0..4096).map(Inst::Neg));
        insts.push(Inst::ImmData(16));
        insts.push(Inst::Load {
            addr: 4097,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 8,
            pc_rel: true,
        });
        insts.push(add(4098, 0));
        let mut f = func_with(
            insts,
            vec![
                block(0..4097, Terminator::Jmp(1)),
                block(4097..4100, Terminator::Return(Some(4099))),
            ],
        );
        f.extern_imm_data_refs = vec![(4097, 7)].into();
        f.cmp32 = vec![false; 4100].into();
        f.cmp32[4099] = true;
        assert_eq!(compact_dead(&mut f, false), 4096);
        assert_eq!(f.blocks[0].inst_range, 0..1);
        assert_eq!(f.blocks[1].inst_range, 1..4);
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(3))
        ));
        assert_eq!(f.extern_imm_data_refs, vec![(1, 7)]);
        assert_eq!(f.inst_src.len(), 4);
        assert_eq!(*f.cmp32, vec![false, false, false, true]);
        assert!(matches!(f.insts[2], Inst::Load { addr: 1, .. }));
        assert!(matches!(f.insts[3], Inst::Binop { lhs: 2, rhs: 0, .. }));
        assert_eq!(compact_dead(&mut f, true), 0);
    }

    /// Two phis that read each other and nothing else does leave the head of
    /// their block, where the phi between them stays.
    #[test]
    fn phis_that_only_phis_read_are_dropped() {
        let phi = |entry, latch| Inst::Phi {
            incoming: vec![(0, entry), (1, latch)],
            kind: LoadKind::I64,
        };
        let mut f = func_with(
            vec![
                Inst::Imm(1),
                Inst::Imm(2),
                phi(0, 4),
                phi(1, 5),
                phi(0, 2),
                add(3, 0),
            ],
            vec![
                block(0..2, Terminator::Jmp(1)),
                block(2..6, Terminator::Jmp(1)),
            ],
        );
        drop_idle_phis(&mut f);
        let Inst::Phi { incoming, .. } = &f.insts[2] else {
            panic!("{:?}", f.insts);
        };
        assert_eq!(incoming[..], [(0, 1), (1, 5)]);
        assert!(matches!(f.insts[3..5], [Inst::Imm(0), Inst::Imm(0)]));
        assert!(matches!(f.insts[5], Inst::Binop { lhs: 2, rhs: 0, .. }));
    }

    /// One insertion renumbers the tape, the block ranges, the operands
    /// and the relocation table that names the moved instruction.
    #[test]
    fn an_insertion_moves_every_table_keyed_by_value_id() {
        let mut f = func_with(
            alloc::vec![
                Inst::ImmData(0x10),
                Inst::Load {
                    addr: 0,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 8,
                    pc_rel: false
                },
            ],
            alloc::vec![block(0..2, Terminator::Return(Some(1)))],
        );
        f.f32_values = alloc::vec![false, false].into();
        f.extern_imm_data_refs = alloc::vec![(0, 7)].into();
        let rw = insert(
            &mut f,
            &[Insertion {
                at: At::Before(0),
                inst: Inst::Imm(5),
                is_f32: true,
                copy_of: None,
            }],
        );
        assert_eq!(rw.ids, alloc::vec![0]);
        assert_eq!(rw.remap, alloc::vec![1, 2]);
        assert_eq!(f.blocks[0].inst_range, 0..3);
        assert!(matches!(f.insts[0], Inst::Imm(5)));
        assert_eq!(*f.f32_values, alloc::vec![true, false, false]);
        assert!(matches!(f.insts[2], Inst::Load { addr: 1, .. }));
        assert!(matches!(
            f.blocks[0].terminator,
            Terminator::Return(Some(2))
        ));
        assert_eq!(f.extern_imm_data_refs, alloc::vec![(1, 7)]);
    }

    /// A rebuild that drops one instruction, adds one, and writes another
    /// twice: the comparison mark, the division mark, and the relocation
    /// entry of an old instruction go to each instruction that is it, and
    /// those of the dropped one go with it.
    #[test]
    fn a_rebuild_carries_every_table_keyed_by_value_id() {
        let mut f = func_with(
            alloc::vec![Inst::ImmData(0x10), Inst::Imm(1), Inst::ImmData(0x20)],
            alloc::vec![block(0..3, Terminator::Return(Some(2)))],
        );
        f.f32_values = alloc::vec![false, true, false].into();
        f.cmp32 = alloc::vec![false, true, true].into();
        f.div32 = alloc::vec![true, false, true].into();
        f.extern_imm_data_refs = alloc::vec![(0, 7), (2, 9)].into();
        let mut tape = Rebuild::with_capacity(4);
        assert_eq!(tape.add(Inst::Imm(5), Default::default(), true), 0);
        for old in [2, 1, 2] {
            let inst = f.insts[old as usize].clone();
            tape.keep(&f, old, inst);
        }
        tape.install(&mut f);
        assert!(matches!(
            f.insts[..],
            [
                Inst::Imm(5),
                Inst::ImmData(0x20),
                Inst::Imm(1),
                Inst::ImmData(0x20)
            ]
        ));
        assert_eq!(f.inst_src.len(), 4);
        assert_eq!(*f.f32_values, alloc::vec![true, false, true, false]);
        assert_eq!(*f.cmp32, alloc::vec![false, true, true, true]);
        assert_eq!(*f.div32, alloc::vec![false, true, false, true]);
        assert_eq!(f.extern_imm_data_refs, alloc::vec![(1, 9), (3, 9)]);
    }

    /// The undo restores the tape and every table the rewrite replaced.
    #[test]
    fn the_undo_restores_the_function() {
        let mut f = func_with(
            alloc::vec![Inst::Imm(1), Inst::Imm(2)],
            alloc::vec![block(0..2, Terminator::Return(Some(1)))],
        );
        f.extern_imm_data_refs = alloc::vec![(1, 3)].into();
        let n_before = f.insts.len();
        let (_rw, undo) = insert_undoable(
            &mut f,
            &[Insertion {
                at: At::Before(1),
                inst: Inst::Imm(9),
                is_f32: false,
                copy_of: None,
            }],
        );
        assert_eq!(f.insts.len(), 3);
        undo.restore(&mut f);
        assert_eq!(f.insts.len(), n_before);
        assert!(matches!(f.insts[1], Inst::Imm(2)));
        assert_eq!(f.blocks[0].inst_range, 0..2);
        assert_eq!(f.extern_imm_data_refs, alloc::vec![(1, 3)]);
    }

    /// At a block boundary, an insertion after the first block's last
    /// instruction ends that block and one ahead of the second block's
    /// first instruction opens the second, in that tape order.
    #[test]
    fn an_insertion_after_a_block_s_last_instruction_stays_in_the_block() {
        let mut f = func_with(
            alloc::vec![Inst::Imm(1), Inst::Imm(2)],
            alloc::vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..2, Terminator::Return(Some(1))),
            ],
        );
        let rw = insert(
            &mut f,
            &[
                Insertion {
                    at: At::After(0),
                    inst: Inst::Imm(8),
                    is_f32: false,
                    copy_of: None,
                },
                Insertion {
                    at: At::Before(1),
                    inst: Inst::Imm(9),
                    is_f32: false,
                    copy_of: None,
                },
            ],
        );
        assert_eq!(rw.ids, alloc::vec![1, 2]);
        assert_eq!(rw.remap, alloc::vec![0, 3]);
        assert!(matches!(f.insts[1], Inst::Imm(8)));
        assert!(matches!(f.insts[2], Inst::Imm(9)));
        assert_eq!(f.blocks[0].inst_range, 0..2);
        assert_eq!(f.blocks[1].inst_range, 2..4);
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(3))
        ));
    }

    /// Two empty blocks at one index take their instructions in block
    /// order, between the block ending there and the one starting there;
    /// an empty block given nothing stays empty where it was.
    #[test]
    fn an_empty_block_takes_an_instruction_of_its_own() {
        let mut f = func_with(
            alloc::vec![Inst::Imm(1), Inst::Imm(2)],
            alloc::vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..1, Terminator::Jmp(3)),
                block(1..1, Terminator::Jmp(3)),
                block(1..2, Terminator::Return(Some(1))),
                block(2..2, Terminator::Return(None)),
            ],
        );
        let rw = insert(
            &mut f,
            &[
                Insertion {
                    at: At::After(0),
                    inst: Inst::Imm(7),
                    is_f32: false,
                    copy_of: None,
                },
                Insertion {
                    at: At::Empty(1),
                    inst: Inst::Imm(8),
                    is_f32: false,
                    copy_of: None,
                },
                Insertion {
                    at: At::Empty(2),
                    inst: Inst::Imm(9),
                    is_f32: false,
                    copy_of: None,
                },
                Insertion {
                    at: At::Before(1),
                    inst: Inst::Imm(6),
                    is_f32: false,
                    copy_of: None,
                },
            ],
        );
        assert_eq!(rw.ids, alloc::vec![1, 2, 3, 4]);
        assert_eq!(rw.remap, alloc::vec![0, 5]);
        let ranges: Vec<_> = f.blocks.iter().map(|b| b.inst_range.clone()).collect();
        assert_eq!(ranges, alloc::vec![0..2, 2..3, 3..4, 4..6, 6..6]);
        assert!(matches!(f.insts[2], Inst::Imm(8)));
        assert!(matches!(f.insts[3], Inst::Imm(9)));
        assert!(matches!(
            f.blocks[3].terminator,
            Terminator::Return(Some(5))
        ));
    }

    /// A plan given out of tape order keeps each insertion's reads of an
    /// earlier one once [`sort`] has ordered it: two at a block's end and
    /// two into an empty block, each second one reading the first.
    /// A plan out of tape order lands in tape order, its chained operands
    /// follow it, and the ids it receives follow the slice.
    #[test]
    fn an_unsorted_plan_keeps_its_chained_operands() {
        let mut f = func_with(
            alloc::vec![Inst::Imm(1), Inst::Imm(2)],
            alloc::vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..1, Terminator::Jmp(2)),
                block(1..2, Terminator::Return(Some(1))),
            ],
        );
        let put = |at, inst| Insertion {
            at,
            inst,
            is_f32: false,
            copy_of: None,
        };
        let ins = alloc::vec![
            put(At::After(1), Inst::Imm(5)),
            put(At::After(1), add(1, 2)),
            put(At::Empty(1), Inst::Imm(7)),
            put(At::Empty(1), add(0, 4)),
        ];
        let rw = insert(&mut f, &ins);
        assert_eq!(rw.ids, alloc::vec![4, 5, 1, 2]);
        assert_eq!(rw.remap, alloc::vec![0, 3]);
        let ranges: Vec<_> = f.blocks.iter().map(|b| b.inst_range.clone()).collect();
        assert_eq!(ranges, alloc::vec![0..1, 1..3, 3..6]);
        assert!(matches!(f.insts[2], Inst::Binop { lhs: 0, rhs: 1, .. }));
        assert!(matches!(f.insts[5], Inst::Binop { lhs: 3, rhs: 4, .. }));
        assert!(matches!(
            f.blocks[2].terminator,
            Terminator::Return(Some(3))
        ));
    }

    fn add(lhs: ValueId, rhs: ValueId) -> Inst {
        Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Add,
            lhs,
            rhs,
        }
    }

    /// Adjacent ranges join with no instruction renumbered.
    #[test]
    fn concat_of_adjacent_ranges_moves_nothing() {
        let mut f = func_with(
            alloc::vec![Inst::Imm(1), Inst::Imm(2), add(0, 1)],
            alloc::vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..3, Terminator::Return(Some(2))),
            ],
        );
        concat(&mut f, &[alloc::vec![0, 1]]);
        assert_eq!(f.blocks[0].inst_range, 0..3);
        assert!(f.blocks[1].inst_range.is_empty());
        assert!(matches!(f.insts[2], Inst::Binop { lhs: 0, rhs: 1, .. }));
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(2))
        ));
    }

    /// A member that sits elsewhere on the tape moves behind the head,
    /// and everything keyed by value id follows: operands, terminators,
    /// the parallel tables, the relocation table and the range of the block
    /// in between.
    #[test]
    fn concat_moves_a_distant_range_behind_the_head() {
        let mut f = func_with(
            alloc::vec![
                Inst::Imm(1),      // v0  b0
                Inst::Imm(7),      // v1  b1
                add(1, 1),         // v2  b1
                Inst::ImmData(16), // v3  b2
                add(0, 3),         // v4  b2
            ],
            alloc::vec![
                block(0..1, Terminator::Jmp(2)),
                block(1..3, Terminator::Return(Some(2))),
                block(
                    3..5,
                    Terminator::Bz {
                        cond: 4,
                        target: 1,
                        fall_through: 1,
                    },
                ),
            ],
        );
        let at = |line| crate::badc_codegen::ir::InstSrc {
            line,
            ..Default::default()
        };
        f.inst_src = alloc::vec![at(10), at(11), at(12), at(13), at(14)];
        f.f32_values = alloc::vec![false, true, false, false, false].into();
        f.cmp32 = alloc::vec![false, false, false, false, true].into();
        f.extern_imm_data_refs = alloc::vec![(3, 9)].into();
        concat(&mut f, &[alloc::vec![0, 2]]);
        // New order: v0, v3, v4, v1, v2.
        assert_eq!(f.blocks[0].inst_range, 0..3);
        assert_eq!(f.blocks[1].inst_range, 3..5);
        assert!(f.blocks[2].inst_range.is_empty());
        assert!(matches!(f.insts[1], Inst::ImmData(16)));
        assert!(matches!(f.insts[2], Inst::Binop { lhs: 0, rhs: 1, .. }));
        assert!(matches!(f.insts[4], Inst::Binop { lhs: 3, rhs: 3, .. }));
        assert!(matches!(
            f.blocks[1].terminator,
            Terminator::Return(Some(4))
        ));
        assert!(matches!(
            f.blocks[2].terminator,
            Terminator::Bz { cond: 2, .. }
        ));
        assert_eq!(
            f.inst_src,
            alloc::vec![at(10), at(13), at(14), at(11), at(12)]
        );
        assert_eq!(*f.f32_values, alloc::vec![false, false, false, true, false]);
        assert_eq!(*f.cmp32, alloc::vec![false, false, true, false, false]);
        assert_eq!(f.extern_imm_data_refs, alloc::vec![(1, 9)]);
    }

    /// An empty head takes over the first non-empty member where it
    /// stands; a member ahead of it on the tape moves back behind it, and
    /// an instruction no block covers keeps its relative place.
    #[test]
    fn concat_anchors_at_the_first_non_empty_member() {
        let mut f = func_with(
            alloc::vec![
                Inst::Imm(3), // v0  b3, the last of the chain
                Inst::Imm(0), // v1  covered by no block
                Inst::Imm(2), // v2  b2
            ],
            alloc::vec![
                block(0..0, Terminator::Jmp(1)),
                block(3..3, Terminator::Jmp(2)),
                block(2..3, Terminator::Jmp(3)),
                block(0..1, Terminator::Return(Some(0))),
            ],
        );
        concat(&mut f, &[alloc::vec![0, 1, 2, 3]]);
        // New order: v1, v2, v0.
        assert_eq!(f.blocks[0].inst_range, 1..3);
        assert!(f.blocks[1..].iter().all(|b| b.inst_range.is_empty()));
        assert!(matches!(f.insts[1], Inst::Imm(2)));
        assert!(matches!(f.insts[2], Inst::Imm(3)));
        assert!(matches!(
            f.blocks[3].terminator,
            Terminator::Return(Some(2))
        ));
    }

    /// An empty block standing ahead of a member that moves stays on a
    /// block boundary rather than following it into the head's range, so
    /// an instruction later placed in it joins no other block.
    #[test]
    fn concat_leaves_an_empty_block_on_a_boundary() {
        let mut f = func_with(
            alloc::vec![
                Inst::Imm(10), // v0  b0
                Inst::Imm(11), // v1  b1
                Inst::Imm(12), // v2  b2, behind the empty b3
            ],
            alloc::vec![
                block(0..1, Terminator::Jmp(2)),
                block(1..2, Terminator::Return(Some(1))),
                block(2..3, Terminator::Return(Some(2))),
                block(2..2, Terminator::Jmp(1)),
            ],
        );
        concat(&mut f, &[alloc::vec![0, 2]]);
        // New order: v0, v2, v1.
        assert_eq!(f.blocks[0].inst_range, 0..2);
        assert_eq!(f.blocks[1].inst_range, 2..3);
        assert_eq!(f.blocks[3].inst_range, 3..3);
        let rw = insert(
            &mut f,
            &[Insertion {
                at: At::Empty(3),
                inst: Inst::Imm(7),
                is_f32: false,
                copy_of: None,
            }],
        );
        assert_eq!(rw.ids, alloc::vec![3]);
        let ranges: Vec<_> = f.blocks.iter().map(|b| b.inst_range.clone()).collect();
        assert!(ranges_are_disjoint(&ranges), "{ranges:?}");
        assert_eq!(f.blocks[0].inst_range, 0..2);
        assert_eq!(f.blocks[3].inst_range, 3..4);
    }

    /// Two chains in one call, the second anchored inside the span the
    /// first one vacates.
    #[test]
    fn concat_handles_several_chains_at_once() {
        let mut f = func_with(
            alloc::vec![
                Inst::Imm(10), // v0  b0
                Inst::Imm(11), // v1  b1
                Inst::Imm(12), // v2  b2
                Inst::Imm(13), // v3  b3
            ],
            alloc::vec![
                block(0..1, Terminator::Jmp(2)),
                block(1..2, Terminator::Jmp(3)),
                block(2..3, Terminator::Return(Some(2))),
                block(3..4, Terminator::Return(Some(3))),
            ],
        );
        concat(&mut f, &[alloc::vec![0, 2], alloc::vec![1, 3]]);
        // New order: v0, v2, v1, v3.
        assert_eq!(f.blocks[0].inst_range, 0..2);
        assert_eq!(f.blocks[1].inst_range, 2..4);
        assert!(matches!(f.insts[1], Inst::Imm(12)));
        assert!(matches!(f.insts[2], Inst::Imm(11)));
        assert!(matches!(
            f.blocks[2].terminator,
            Terminator::Return(Some(1))
        ));
        assert!(matches!(
            f.blocks[3].terminator,
            Terminator::Return(Some(3))
        ));
    }
}
