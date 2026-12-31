//! Interprocedural Sparse Conditional Constant Propagation (IPSCCP) with
//! reduced-product `Range x KnownBits`, `AddrConst`/`ConstData` reads, and
//! memoized opportunistic CTFE run to a fixed point.

use crate::badc_codegen::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::const_global_fold::{AddrConst, ConstData, ConstValue};
use super::ipa_const_param::escaping_functions;
use super::narrow::is_cmp32;
use super::value_range::{Range, UNIVERSE, extend_range, range_neg, shift};
use crate::badc_codegen::ir::eval;
use crate::badc_codegen::ir::{
    AsmConstraint, BinOp, BlockId, FunctionSsa, IndexExt, Inst, LoadKind, NO_VALUE, Terminator,
    ValueId, is_fp_op,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::reg_alloc::produces_fp_result;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};
use crate::badc_codegen::target::Target;

/// Execute a call with the same memory and step limits as the frontend.
pub(crate) type CtfeEvaluator = fn(
    &[FunctionSsa],
    &[u8],
    usize,
    &[i64],
    Target,
    &CtfeConfig<'_>,
) -> Result<i64, crate::badc_codegen::error::C5Error>;

/// Configuration for deterministic compile-time function execution (CTFE).
pub struct CtfeConfig<'a> {
    pub step_limit: u64,
    pub call_depth_limit: usize,
    pub mutable_data_ranges: &'a [(usize, usize)],
    pub arg_is_addr: &'a [bool],
    /// Entry pcs of the functions a call reaches with more than the body
    /// here: a definition the link may replace (a weak one, or an
    /// interposable one in a shared object), or an entry that runs a
    /// profiling hook or carries a patch site. The evaluation stops at a
    /// call to one.
    pub opaque: &'a alloc::collections::BTreeSet<usize>,
    /// The end of the static image: the zero-filled objects past the
    /// initialized bytes read as zeros inside it, not from the stack.
    pub static_end: usize,
    /// The functions a call names by symbol that have no body here yet: one
    /// of another unit or of the C library, or one this unit defines later.
    /// Their entries are placeholders until the link.
    pub undefined_callees: &'a alloc::collections::BTreeSet<u32>,
    /// Each function's index by its entry pc, if the caller has it.
    pub index: Option<&'a BTreeMap<usize, usize>>,
}

/// The static objects in an image of `image_end` bytes an evaluation must
/// not read, as `[lo, hi)` byte ranges. An object of static storage duration
/// that is neither `const` nor `constexpr` can change at run time (a
/// file-scope compound literal included, C17 6.5.2.5p5), so its
/// translation-time bytes are no constant. An object not yet placed in the
/// image lies past its end, where a read fails the evaluation.
pub fn ctfe_mutable_objects(
    symbols: &[crate::badc_codegen::symbol::Symbol],
    image_end: usize,
    size_of: impl Fn(&crate::badc_codegen::symbol::Symbol) -> usize,
) -> Vec<(usize, usize)> {
    use crate::badc_codegen::symbol::SymbolClass;
    symbols
        .iter()
        .filter(|s| {
            s.class == SymbolClass::Glo as i64
                && s.defined_here
                && !s.is_thread_local
                && !s.is_alias
                && !s.storage_is_const
                && !s.is_constexpr
        })
        .map(|s| {
            (
                usize::try_from(s.val.max(0)).unwrap_or(usize::MAX),
                size_of(s),
            )
        })
        .filter(|&(start, size)| size > 0 && start + size <= image_end)
        .map(|(start, size)| (start, start + size))
        .collect()
}

mod lattice;
use lattice::{KnownBits, LatVal, eval_binop, eval_known_bits_shift};

/// Per-call SSA step cap for opportunistic `-O` CTFE.
const CTFE_PER_CALL_STEPS: u64 = 16_384;
/// Maximum recursion depth for opportunistic CTFE.
const CTFE_DEPTH_LIMIT: usize = 64;
/// Maximum distinct CTFE VM invocations per translation unit.
const CTFE_MAX_CALLS_PER_TU: usize = 256;

fn narrow_to_kind(k: i64, kind: LoadKind) -> Option<i64> {
    match kind {
        LoadKind::I64 => Some(k),
        LoadKind::I32 => Some(k as i32 as i64),
        LoadKind::U32 => Some(k as u32 as i64),
        LoadKind::I16 => Some(k as i16 as i64),
        LoadKind::U16 => Some(k as u16 as i64),
        LoadKind::I8 => Some(k as i8 as i64),
        LoadKind::U8 => Some(k as u8 as i64),
        _ => None,
    }
}

fn kind_lat(kind: LoadKind) -> LatVal {
    let r = extend_range(kind).unwrap_or(UNIVERSE);
    let kb = KnownBits::UNKNOWN.extend_kind(kind);
    LatVal::from_product(r, kb)
}

fn extend_lat(v: LatVal, kind: LoadKind) -> LatVal {
    let w = extend_range(kind).unwrap_or(UNIVERSE);
    match v {
        LatVal::Top => LatVal::Top,
        LatVal::Int(k) => narrow_to_kind(k, kind).map_or(LatVal::Bottom, LatVal::Int),
        LatVal::Bounded(r, kb) => {
            let nr = if w.contains(r) { r } else { w };
            LatVal::from_product(nr, kb.extend_kind(kind))
        }
        LatVal::Bottom => LatVal::from_product(w, KnownBits::UNKNOWN.extend_kind(kind)),
        LatVal::Addr(_) if kind == LoadKind::I64 => v,
        LatVal::Addr(_) => LatVal::from_product(w, KnownBits::UNKNOWN.extend_kind(kind)),
    }
}

fn atomic_kind(width: u8) -> LoadKind {
    match width {
        1 => LoadKind::U8,
        2 => LoadKind::U16,
        4 => LoadKind::U32,
        _ => LoadKind::I64,
    }
}

fn int_load_width(kind: LoadKind) -> Option<i64> {
    match kind {
        LoadKind::I8 | LoadKind::U8 => Some(1),
        LoadKind::I16 | LoadKind::U16 => Some(2),
        LoadKind::I32 | LoadKind::U32 => Some(4),
        LoadKind::I64 => Some(8),
        _ => None,
    }
}

fn extend_const_bytes(raw: [u8; 8], kind: LoadKind) -> i64 {
    let u = u64::from_le_bytes(raw);
    match kind {
        LoadKind::I8 => u as u8 as i8 as i64,
        LoadKind::I16 => u as u16 as i16 as i64,
        LoadKind::I32 => u as u32 as i32 as i64,
        _ => u as i64,
    }
}

fn eval_index_ext(idx: i64, ext: IndexExt) -> i64 {
    match ext {
        IndexExt::None => idx,
        IndexExt::Sxtw => idx as i32 as i64,
        IndexExt::Uxtw => idx as u32 as i64,
    }
}

fn is_int_value(func: &FunctionSsa, v: ValueId) -> bool {
    let idx = v as usize;
    let Some(inst) = func.insts.get(idx) else {
        return false;
    };
    !func.is_f32(idx as ValueId) && !produces_fp_result(inst)
}

/// A value's lattice element in four bytes: a kind in the low three bits
/// over an integer that fits the other 29, or over the row of the function's
/// side table holding a wider integer, an address or a range.
#[derive(Clone, Copy)]
struct Stored(u32);

impl Stored {
    const TOP: u32 = 0;
    const BOTTOM: u32 = 1;
    const SMALL_INT: u32 = 2;
    const INT: u32 = 3;
    const ADDR: u32 = 4;
    const BOUNDED: u32 = 5;

    fn new(kind: u32, payload: u32) -> Self {
        debug_assert!(payload < 1 << 29);
        Stored(payload << 3 | kind)
    }

    fn kind(self) -> u32 {
        self.0 & 7
    }

    fn row(self) -> usize {
        (self.0 >> 3) as usize
    }
}

/// Writes `x` to row `at` of `table`, or to a new row; returns the row.
fn put<T>(table: &mut Vec<T>, at: Option<usize>, x: T) -> u32 {
    match at {
        Some(i) => {
            table[i] = x;
            i as u32
        }
        None => {
            table.push(x);
            table.len() as u32 - 1
        }
    }
}

/// Per-function solver state.
struct FuncState {
    block_exec: Vec<bool>,
    edge_exec: BTreeSet<(BlockId, BlockId)>,
    values: Vec<Stored>,
    ints: Vec<i64>,
    addrs: Vec<AddrConst>,
    bounded: Vec<(Range, KnownBits)>,
    value_widens: Vec<u8>,
    /// By parameter, and behind them by row of `parts`, as are the widenings
    /// and the reads.
    param_vals: Vec<LatVal>,
    param_widens: Vec<u8>,
    ret_val: LatVal,
    ret_widens: u8,
    inst_block: Vec<BlockId>,
    /// The readers of value `v` are `users[user_start[v]..user_start[v + 1]]`.
    user_start: Vec<u32>,
    users: Vec<ValueId>,
    /// `(value, block)` for each terminator reading the value, sorted.
    term_users: Vec<(ValueId, BlockId)>,
    param_refs: Vec<Vec<ValueId>>,
    /// The parts of aggregate parameters that the body reads, sorted: the
    /// parameter, and the register of it.
    parts: Vec<(u32, u8)>,
    ret_dependents: Vec<(usize, ValueId)>,
    /// One bit per value: the calls registered in their callee's
    /// `ret_dependents`.
    returns_tracked: Vec<u64>,
    ctfe_folded: BTreeSet<ValueId>,
    raw_i64_params: u64,
    /// Sorted.
    extern_data_vals: Vec<ValueId>,
    closed_callers: bool,
    /// The body here is all a call does: the definition is neither weak
    /// nor interposable, and its entry runs no hook.
    binds_here: bool,
}

/// Calls `f(operand, reader)` for each instruction reading a value, once per
/// run of reads by the same instruction.
fn each_read(func: &FunctionSsa, last: &mut [ValueId], mut f: impl FnMut(usize, ValueId)) {
    for b in &func.blocks {
        for v in b.inst_range.clone() {
            func.insts[v as usize].for_each_operand(|op| {
                let oi = op as usize;
                if oi < last.len() && last[oi] != v {
                    last[oi] = v;
                    f(oi, v);
                }
            });
        }
    }
}

impl FuncState {
    fn new(func: &FunctionSsa, closed_callers: bool, binds_here: bool) -> Self {
        let n_insts = func.insts.len();
        let n_blocks = func.blocks.len();
        let mut inst_block = vec![0u32; n_insts];
        let mut term_users: Vec<(ValueId, BlockId)> = Vec::new();
        let mut param_refs: Vec<Vec<ValueId>> = vec![Vec::new(); func.n_params];
        let mut part_reads: BTreeMap<(u32, u8), Vec<ValueId>> = BTreeMap::new();
        let mut raw_i64_params: u64 = 0;

        for (bi, b) in func.blocks.iter().enumerate() {
            let bid = bi as BlockId;
            for v in b.inst_range.clone() {
                let vi = v as usize;
                inst_block[vi] = bid;
                if let Inst::ParamRef { idx, kind } = func.insts[vi] {
                    if (idx as usize) < param_refs.len() {
                        param_refs[idx as usize].push(v);
                    }
                    if idx < 64 && matches!(kind, LoadKind::I64) {
                        raw_i64_params |= 1u64 << idx;
                    }
                }
                if let Inst::ParamPart { idx, part, .. } = func.insts[vi] {
                    part_reads.entry((idx, part)).or_default().push(v);
                }
            }
            b.terminator.for_each_operand(|op| {
                if (op as usize) < n_insts {
                    term_users.push((op, bid));
                }
            });
        }
        term_users.sort_unstable();
        term_users.dedup();
        let parts: Vec<(u32, u8)> = part_reads.keys().copied().collect();
        param_refs.extend(part_reads.into_values());

        let mut last = vec![NO_VALUE; n_insts];
        let mut user_start = vec![0u32; n_insts + 1];
        each_read(func, &mut last, |op, _| user_start[op + 1] += 1);
        for i in 0..n_insts {
            user_start[i + 1] += user_start[i];
        }
        let mut next = user_start[..n_insts].to_vec();
        let mut users = vec![0 as ValueId; user_start[n_insts] as usize];
        last.fill(NO_VALUE);
        each_read(func, &mut last, |op, v| {
            users[next[op] as usize] = v;
            next[op] += 1;
        });

        let initial_param = if closed_callers {
            LatVal::Top
        } else {
            LatVal::Bottom
        };
        let mut extern_data_vals: Vec<ValueId> =
            func.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();
        extern_data_vals.sort_unstable();
        extern_data_vals.dedup();

        Self {
            block_exec: vec![false; n_blocks],
            edge_exec: BTreeSet::new(),
            values: vec![Stored::new(Stored::TOP, 0); n_insts],
            ints: Vec::new(),
            addrs: Vec::new(),
            bounded: Vec::new(),
            value_widens: vec![0; n_insts],
            param_vals: vec![initial_param; param_refs.len()],
            param_widens: vec![0; param_refs.len()],
            ret_val: LatVal::Top,
            ret_widens: 0,
            inst_block,
            user_start,
            users,
            term_users,
            param_refs,
            parts,
            ret_dependents: Vec::new(),
            returns_tracked: vec![0; n_insts.div_ceil(64)],
            ctfe_folded: BTreeSet::new(),
            raw_i64_params,
            extern_data_vals,
            closed_callers,
            binds_here,
        }
    }

    fn value(&self, v: ValueId) -> LatVal {
        let s = self.values[v as usize];
        match s.kind() {
            Stored::TOP => LatVal::Top,
            Stored::BOTTOM => LatVal::Bottom,
            Stored::SMALL_INT => LatVal::Int(i64::from(s.0 as i32 >> 3)),
            Stored::INT => LatVal::Int(self.ints[s.row()]),
            Stored::ADDR => LatVal::Addr(self.addrs[s.row()]),
            _ => {
                let (r, kb) = self.bounded[s.row()];
                LatVal::Bounded(r, kb)
            }
        }
    }

    /// Stores `val` for `v`, reusing the side-table row `v` already holds.
    fn set_value(&mut self, v: ValueId, val: LatVal) {
        let held = self.values[v as usize];
        let at = |kind| (held.kind() == kind).then(|| held.row());
        self.values[v as usize] = match val {
            LatVal::Top => Stored::new(Stored::TOP, 0),
            LatVal::Bottom => Stored::new(Stored::BOTTOM, 0),
            LatVal::Int(k) if (-(1 << 28)..1 << 28).contains(&k) => {
                Stored(((k as i32) << 3) as u32 | Stored::SMALL_INT)
            }
            LatVal::Int(k) => Stored::new(Stored::INT, put(&mut self.ints, at(Stored::INT), k)),
            LatVal::Addr(a) => Stored::new(Stored::ADDR, put(&mut self.addrs, at(Stored::ADDR), a)),
            LatVal::Bounded(r, kb) => {
                let row = put(&mut self.bounded, at(Stored::BOUNDED), (r, kb));
                Stored::new(Stored::BOUNDED, row)
            }
        };
    }

    /// Marks call `v` as tracking its callee's return; false if it was.
    fn track_return(&mut self, v: ValueId) -> bool {
        let (word, bit) = (&mut self.returns_tracked[v as usize / 64], 1u64 << (v % 64));
        let fresh = *word & bit == 0;
        *word |= bit;
        fresh
    }

    /// The span of `users` reading `v`.
    fn user_span(&self, v: ValueId) -> core::ops::Range<usize> {
        self.user_start[v as usize] as usize..self.user_start[v as usize + 1] as usize
    }

    /// The span of `term_users` reading `v`.
    fn term_user_span(&self, v: ValueId) -> core::ops::Range<usize> {
        let lo = self.term_users.partition_point(|&(u, _)| u < v);
        let hi = self.term_users.partition_point(|&(u, _)| u <= v);
        lo..hi
    }
}

struct Solver<'a> {
    evaluate: CtfeEvaluator,
    funcs: &'a [FunctionSsa],
    ent_pc_to_idx: BTreeMap<usize, usize>,
    /// Which code addresses are not null: functions defined here, not weak.
    addr_facts: super::constfold::AddrFacts,
    opaque: BTreeSet<usize>,
    states: Vec<FuncState>,
    cfg_worklist: Vec<(u32, BlockId)>,
    ssa_worklist: Vec<(u32, ValueId)>,
    /// Wide phis whose inputs or executable edges changed this round.
    pending_phis: BTreeSet<(u32, ValueId)>,
    ctfe_cache: BTreeMap<(usize, Vec<i64>), Option<i64>>,
    recursive_bodies: BTreeMap<usize, FunctionSsa>,
    ctfe_calls_used: usize,
    data: &'a [u8],
    const_data: ConstData<'a>,
    mutable_ranges: Vec<(usize, usize)>,
    static_end: usize,
    target: Target,
}

impl<'a> Solver<'a> {
    fn new(
        evaluate: CtfeEvaluator,
        funcs: &'a [FunctionSsa],
        program: &'a Program,
        target: Target,
        hooked: &BTreeSet<usize>,
    ) -> Self {
        let ent_pc_to_idx: BTreeMap<usize, usize> = funcs
            .iter()
            .enumerate()
            .map(|(i, f)| (f.ent_pc, i))
            .collect();
        let escaping = escaping_functions(funcs, program, target);
        let interposable: BTreeSet<usize> = if program.interposable_refs {
            program
                .symbols
                .iter()
                .filter(|s| s.is_interposable_definition() && s.is_fun_entity())
                .map(|s| s.val as usize)
                .collect()
        } else {
            BTreeSet::new()
        };
        let opaque: BTreeSet<usize> = program
            .symbols
            .iter()
            .filter(|s| s.is_weak_definition() && s.is_fun_entity())
            .map(|s| s.val as usize)
            .chain(interposable)
            .chain(hooked.iter().copied())
            .collect();

        // Mutable static objects and relocated slots, which CTFE does not read.
        let static_end = program.image_len();
        let mut mutable_ranges = ctfe_mutable_objects(&program.symbols, static_end, |s| {
            s.data_byte_size.max(s.reserved_data_bytes).max(0) as usize
        });
        let pw = target.ptr_width_bytes();
        for r in &program.data_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + pw));
        }
        for r in &program.extern_data_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + pw));
        }
        for r in &program.code_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + pw));
        }
        for (off, _) in program.label_data_slots() {
            let off = off as usize;
            mutable_ranges.push((off, off + pw));
        }

        let mut items: Vec<&FunctionSsa> = funcs.iter().collect();
        let states = crate::badc_codegen::ssa::pool::map_mut(&mut items, |f| {
            let closed =
                f.is_internal && !f.is_variadic && !f.is_naked && !escaping.contains(&f.ent_pc);
            FuncState::new(f, closed, !opaque.contains(&f.ent_pc))
        });
        let open = (funcs.iter().zip(&states).enumerate())
            .filter(|(_, (f, st))| !st.closed_callers && !f.blocks.is_empty());
        let cfg_worklist = open.map(|(fi, _)| (fi as u32, 0)).collect();

        Self {
            evaluate,
            funcs,
            ent_pc_to_idx,
            addr_facts: super::constfold::addr_facts(program),
            opaque,
            states,
            cfg_worklist,
            ssa_worklist: Vec::new(),
            pending_phis: BTreeSet::new(),
            ctfe_cache: BTreeMap::new(),
            recursive_bodies: BTreeMap::new(),
            ctfe_calls_used: 0,
            data: &program.data,
            const_data: ConstData::build(program),
            mutable_ranges,
            static_end,
            target,
        }
    }

    fn run(&mut self) {
        while !self.cfg_worklist.is_empty() || !self.ssa_worklist.is_empty() {
            while let Some((fi, bid)) = self.cfg_worklist.pop() {
                let fi = fi as usize;
                if self.states[fi].block_exec[bid as usize] {
                    continue;
                }
                self.states[fi].block_exec[bid as usize] = true;
                let range = self.funcs[fi].blocks[bid as usize].inst_range.clone();
                for v in range {
                    self.visit_inst(fi, v);
                }
                self.visit_terminator(fi, bid);
            }
            while let Some((fi, v)) = self.ssa_worklist.pop() {
                let fi = fi as usize;
                for i in self.states[fi].user_span(v) {
                    let u = self.states[fi].users[i];
                    let ub = self.states[fi].inst_block[u as usize];
                    if self.states[fi].block_exec[ub as usize] {
                        self.revisit_inst(fi, u);
                    }
                }
                for i in self.states[fi].term_user_span(v) {
                    let bid = self.states[fi].term_users[i].1;
                    if self.states[fi].block_exec[bid as usize] {
                        self.visit_terminator(fi, bid);
                    }
                }
            }
            // Drain both sources of new inputs before rejoining a wide phi.
            // The join can enqueue further SSA work, including a back edge.
            while let Some((fi, v)) = self.pending_phis.pop_first() {
                self.visit_inst(fi as usize, v);
            }
        }
    }

    /// A switch can make thousands of edges to the same join executable
    /// in one round. Scanning all inputs once per edge and again per SSA
    /// update costs the square of the case count. Keep small joins eager.
    fn revisit_inst(&mut self, fi: usize, v: ValueId) {
        if matches!(&self.funcs[fi].insts[v as usize], Inst::Phi { incoming, .. } if incoming.len() > 8)
        {
            self.pending_phis.insert((fi as u32, v));
        } else {
            self.visit_inst(fi, v);
        }
    }

    fn mark_edge(&mut self, fi: usize, from: BlockId, to: BlockId) {
        if self.states[fi].edge_exec.insert((from, to)) {
            if !self.states[fi].block_exec[to as usize] {
                self.cfg_worklist.push((fi as u32, to));
            } else {
                let range = self.funcs[fi].blocks[to as usize].inst_range.clone();
                for v in range {
                    if matches!(self.funcs[fi].insts[v as usize], Inst::Phi { .. }) {
                        self.revisit_inst(fi, v);
                    } else {
                        break;
                    }
                }
            }
        }
    }

    fn update_value(&mut self, fi: usize, v: ValueId, new_val: LatVal) {
        let vi = v as usize;
        let old = self.states[fi].value(v);
        let mut widens = self.states[fi].value_widens[vi];
        let joined = old.join(new_val, &mut widens);
        self.states[fi].value_widens[vi] = widens;
        if joined != old {
            self.states[fi].set_value(v, joined);
            self.ssa_worklist.push((fi as u32, v));
        }
    }

    fn update_param(&mut self, callee: usize, idx: usize, arg_val: LatVal) {
        if idx >= self.states[callee].param_vals.len() {
            return;
        }
        let old = self.states[callee].param_vals[idx];
        let mut widens = self.states[callee].param_widens[idx];
        let joined = old.join(arg_val, &mut widens);
        self.states[callee].param_widens[idx] = widens;
        if joined != old {
            self.states[callee].param_vals[idx] = joined;
            for i in 0..self.states[callee].param_refs[idx].len() {
                let rv = self.states[callee].param_refs[idx][i];
                let rb = self.states[callee].inst_block[rv as usize];
                if self.states[callee].block_exec[rb as usize] {
                    self.visit_inst(callee, rv);
                }
            }
        }
    }

    fn update_return(&mut self, fi: usize, val: LatVal) {
        let old = self.states[fi].ret_val;
        let mut widens = self.states[fi].ret_widens;
        let joined = old.join(val, &mut widens);
        self.states[fi].ret_widens = widens;
        if joined != old {
            self.states[fi].ret_val = joined;
            for i in 0..self.states[fi].ret_dependents.len() {
                let (caller, call_v) = self.states[fi].ret_dependents[i];
                let cb = self.states[caller].inst_block[call_v as usize];
                if self.states[caller].block_exec[cb as usize] {
                    self.visit_inst(caller, call_v);
                }
            }
        }
    }

    fn try_ctfe(&mut self, callee_idx: usize, args: &[i64], arg_is_addr: &[bool]) -> Option<i64> {
        let callee = &self.funcs[callee_idx];
        if callee.fenv_access
            || callee.is_naked
            || callee.is_variadic
            || !self.states[callee_idx].binds_here
        {
            return None;
        }
        let key = (callee.ent_pc, args.to_vec());
        if let Some(&cached) = self.ctfe_cache.get(&key) {
            return cached;
        }
        if self.ctfe_calls_used >= CTFE_MAX_CALLS_PER_TU {
            return None;
        }
        self.ctfe_calls_used += 1;
        // Keep recursive calls as memoization boundaries. Charging every
        // spliced copy makes the step limit depend on the register bank.
        let own = self.recursive_bodies.get(&callee.ent_pc);
        let bodies = own.map_or(self.funcs, core::slice::from_ref);
        let cfg = CtfeConfig {
            step_limit: CTFE_PER_CALL_STEPS,
            call_depth_limit: CTFE_DEPTH_LIMIT,
            mutable_data_ranges: &self.mutable_ranges,
            arg_is_addr,
            opaque: &self.opaque,
            static_end: self.static_end,
            undefined_callees: &alloc::collections::BTreeSet::new(),
            index: own.is_none().then_some(&self.ent_pc_to_idx),
        };
        let res = (self.evaluate)(bodies, self.data, callee.ent_pc, args, self.target, &cfg).ok();
        self.ctfe_cache.insert(key, res);
        res
    }

    fn visit_call(&mut self, fi: usize, v: ValueId) {
        let Inst::Call { target_pc, call } = &self.funcs[fi].insts[v as usize] else {
            return;
        };
        let CallOperands {
            args,
            fp_return,
            fp_arg_mask,
            low_word_args,
            arg_aggs,
            ret_agg,
            ret_slot_local,
            ..
        } = &**call;

        let Some(&callee_idx) = self.ent_pc_to_idx.get(target_pc) else {
            self.update_value(fi, v, LatVal::Bottom);
            return;
        };

        let simple_int_call = !*fp_return
            && ret_agg.is_none()
            && *ret_slot_local == 0
            && fp_arg_mask.is_empty()
            && arg_aggs.iter().all(|a| a.is_none());

        if simple_int_call {
            let mut const_args = Vec::with_capacity(args.len());
            let mut arg_is_addr = Vec::with_capacity(args.len());
            let mut all_const = true;
            for &a in args {
                if a == NO_VALUE {
                    all_const = false;
                    break;
                }
                match self.states[fi].value(a) {
                    LatVal::Int(k) => {
                        const_args.push(k);
                        arg_is_addr.push(false);
                    }
                    LatVal::Addr(AddrConst::Data { base, disp }) => {
                        let off = base.wrapping_add(disp);
                        if self.const_data.contains_offset(off) {
                            const_args.push(off);
                            arg_is_addr.push(true);
                        } else {
                            all_const = false;
                            break;
                        }
                    }
                    _ => {
                        all_const = false;
                        break;
                    }
                }
            }
            if all_const && let Some(res) = self.try_ctfe(callee_idx, &const_args, &arg_is_addr) {
                self.update_value(fi, v, LatVal::Int(res));
                // Only a call its result replaces keeps its arguments out of
                // the callee's parameters: one an earlier visit lowered stays.
                if self.states[fi].value(v) == LatVal::Int(res) {
                    self.states[fi].ctfe_folded.insert(v);
                    return;
                }
            }
        }

        // Falling back from a prior CTFE fold: widen to `Bottom` so a stale
        // CTFE result cannot survive if the callee never returns on the wider path.
        if self.states[fi].ctfe_folded.remove(&v) {
            self.update_value(fi, v, LatVal::Bottom);
        }

        if !self.funcs[callee_idx].blocks.is_empty() && !self.states[callee_idx].block_exec[0] {
            self.cfg_worklist.push((callee_idx as u32, 0));
        }

        if self.states[callee_idx].closed_callers {
            let raw_mask = self.states[callee_idx].raw_i64_params;
            for (pi, &a) in args.iter().enumerate() {
                let low_word = pi < 64 && (low_word_args & (1u64 << pi)) != 0;
                let raw_read = pi < 64 && (raw_mask & (1u64 << pi)) != 0;
                let av = if a == NO_VALUE
                    || fp_arg_mask.has(pi)
                    || arg_aggs.get(pi).copied().flatten().is_some()
                {
                    LatVal::Bottom
                } else if low_word && raw_read {
                    let kb = self.states[fi].value(a).known_bits();
                    let low_kb = KnownBits {
                        zero: kb.zero & 0xFFFF_FFFF,
                        one: kb.one & 0xFFFF_FFFF,
                    };
                    LatVal::from_product(UNIVERSE, low_kb)
                } else {
                    self.states[fi].value(a)
                };
                self.update_param(callee_idx, pi, av);
            }
            for i in 0..self.states[callee_idx].parts.len() {
                let (idx, part) = self.states[callee_idx].parts[i];
                let (pi, part) = (idx as usize, usize::from(part));
                let arg = args.get(pi).copied().filter(|&a| a != NO_VALUE);
                let is_scalar = arg_aggs.get(pi).copied().flatten().is_none();
                let passed = arg.and_then(|a| match &self.funcs[fi].insts[a as usize] {
                    Inst::AggParts { parts, .. } => parts.get(part).copied(),
                    // The one register of an aggregate goes as a scalar.
                    _ => (is_scalar && part == 0).then_some(a),
                });
                let av = passed.map_or(LatVal::Bottom, |a| self.states[fi].value(a));
                let row = self.funcs[callee_idx].n_params + i;
                self.update_param(callee_idx, row, av);
            }
        }

        // Each direct call has one callee throughout the solve.
        if self.states[fi].track_return(v) {
            self.states[callee_idx].ret_dependents.push((fi, v));
        }
        let val = if simple_int_call && self.states[callee_idx].binds_here {
            self.states[callee_idx].ret_val
        } else {
            LatVal::Bottom
        };
        self.update_value(fi, v, val);
    }

    fn visit_inst(&mut self, fi: usize, v: ValueId) {
        let func = &self.funcs[fi];
        let inst = &func.insts[v as usize];
        // A call reaches its callee whatever its result; `visit_call` sets a
        // result that is not an integer to Bottom.
        if matches!(inst, Inst::Call { .. }) {
            self.visit_call(fi, v);
            return;
        }
        if !is_int_value(func, v) {
            self.update_value(fi, v, LatVal::Bottom);
            return;
        }

        let val = match inst {
            Inst::Imm(k) => LatVal::Int(*k),
            Inst::ImmData(off) => {
                if self.states[fi].extern_data_vals.binary_search(&v).is_ok() {
                    LatVal::Bottom
                } else {
                    LatVal::Addr(AddrConst::Data {
                        base: *off,
                        disp: 0,
                    })
                }
            }
            Inst::ImmCode(pc) => {
                if self.addr_facts.code_is_nonnull(*pc) {
                    LatVal::Addr(AddrConst::Code(*pc))
                } else {
                    LatVal::Bottom
                }
            }
            Inst::ImmExtCode(binding) => LatVal::Addr(AddrConst::Import(*binding)),
            // An indeterminate value is any value, and a use may see the bits
            // around it defined (a bit-field store into an uninitialized
            // word), so it is no constant the solver may pick.
            Inst::Undef => LatVal::Bottom,
            Inst::Load {
                addr,
                disp,
                kind,
                volatile,
                ..
            } => {
                let av = self.states[fi].value(*addr);
                match (av, *volatile, int_load_width(*kind)) {
                    (LatVal::Top, _, _) => LatVal::Top,
                    (LatVal::Addr(AddrConst::Data { base, disp: d }), false, Some(w)) => {
                        let off = base.wrapping_add(d).wrapping_add(i64::from(*disp));
                        match self.const_data.read(off, w) {
                            Some(ConstValue::Bytes(raw)) => {
                                LatVal::Int(extend_const_bytes(raw, *kind))
                            }
                            Some(ConstValue::Addr(a)) => LatVal::Addr(a),
                            None => kind_lat(*kind),
                        }
                    }
                    _ => kind_lat(*kind),
                }
            }
            Inst::LoadLocal { kind, .. } => kind_lat(*kind),
            Inst::LoadIndexed {
                base,
                index,
                index_ext,
                scale,
                disp,
                kind,
                ..
            } => {
                let bv = self.states[fi].value(*base);
                let iv = self.states[fi].value(*index);
                match (bv, iv, int_load_width(*kind)) {
                    (LatVal::Top, _, _) | (_, LatVal::Top, _) => LatVal::Top,
                    (
                        LatVal::Addr(AddrConst::Data { base: b, disp: d }),
                        LatVal::Int(idx),
                        Some(w),
                    ) => {
                        let scaled =
                            eval_index_ext(idx, *index_ext).wrapping_mul(i64::from(*scale));
                        let off = b
                            .wrapping_add(d)
                            .wrapping_add(scaled)
                            .wrapping_add(i64::from(*disp));
                        match self.const_data.read(off, w) {
                            Some(ConstValue::Bytes(raw)) => {
                                LatVal::Int(extend_const_bytes(raw, *kind))
                            }
                            Some(ConstValue::Addr(a)) => LatVal::Addr(a),
                            None => kind_lat(*kind),
                        }
                    }
                    _ => kind_lat(*kind),
                }
            }
            Inst::AtomicLoad { width, .. } | Inst::AtomicCas { width, .. } => {
                kind_lat(atomic_kind(*width))
            }
            Inst::AtomicCas16 { .. } => kind_lat(LoadKind::U8),
            Inst::ParamRef { idx, kind } => {
                let p = self.states[fi]
                    .param_vals
                    .get(*idx as usize)
                    .copied()
                    .unwrap_or(LatVal::Bottom);
                extend_lat(p, *kind)
            }
            Inst::ParamPart { idx, part, kind } => {
                let st = &self.states[fi];
                let row = st.parts.binary_search(&(*idx, *part));
                let part = row.map_or(LatVal::Bottom, |i| st.param_vals[func.n_params + i]);
                extend_lat(part, *kind)
            }
            Inst::Copy {
                value,
                is_fp: false,
            }
            | Inst::NonZero(value) => self.states[fi].value(*value),
            Inst::Neg(x) => match self.states[fi].value(*x) {
                LatVal::Top => LatVal::Top,
                LatVal::Int(k) => LatVal::Int(k.wrapping_neg()),
                LatVal::Bounded(r, _) => LatVal::from_product(range_neg(r), KnownBits::UNKNOWN),
                _ => LatVal::Bottom,
            },
            Inst::Extend { value, kind, .. } => extend_lat(self.states[fi].value(*value), *kind),
            Inst::Bswap { value, width } => match self.states[fi].value(*value) {
                LatVal::Top => LatVal::Top,
                LatVal::Int(k) => {
                    let r = match *width {
                        2 => i64::from((k as u16).swap_bytes()),
                        4 => i64::from((k as u32).swap_bytes()),
                        8 => (k as u64).swap_bytes() as i64,
                        _ => return self.update_value(fi, v, LatVal::Bottom),
                    };
                    LatVal::Int(r)
                }
                _ => match *width {
                    2 => kind_lat(LoadKind::U16),
                    4 => kind_lat(LoadKind::U32),
                    _ => LatVal::Bottom,
                },
            },
            Inst::BitCount { op, value, width } => match self.states[fi].value(*value) {
                LatVal::Top => LatVal::Top,
                LatVal::Int(k) => LatVal::Int(eval::eval_bit_count(*op, k, *width)),
                _ => LatVal::from_product(
                    Range::from_bounds(0, 8 * i128::from(*width)),
                    KnownBits::UNKNOWN,
                ),
            },
            Inst::BitField {
                value,
                width,
                signed,
                ..
            } => match self.states[fi].value(*value) {
                LatVal::Top => LatVal::Top,
                _ if *width > 0 && *width < 64 => {
                    let span = 1i128 << *width;
                    let r = if *signed {
                        Range::from_bounds(-(span / 2), span / 2 - 1)
                    } else {
                        Range::from_bounds(0, span - 1)
                    };
                    LatVal::from_product(r, KnownBits::UNKNOWN)
                }
                _ => LatVal::Bottom,
            },
            Inst::ShiftOp {
                op,
                lhs,
                rhs,
                shift: sh,
                amount,
            } => {
                let lv = self.states[fi].value(*lhs);
                let rv = self.states[fi].value(*rhs);
                match (lv, rv) {
                    (LatVal::Top, _) | (_, LatVal::Top) => LatVal::Top,
                    _ if !is_fp_op(*op) => {
                        let by = i64::from(*amount);
                        let shifted = LatVal::from_product(
                            shift(rv.range(), by, *sh),
                            eval_known_bits_shift(*sh, rv.known_bits(), by),
                        );
                        eval_binop(*op, lv, shifted, false)
                    }
                    _ => LatVal::Bottom,
                }
            }
            Inst::AsmOut { kind, .. } => kind_lat(*kind),
            Inst::InlineAsm { asm, .. } => {
                match asm.operands.iter().find(|o| o.value && o.is_output) {
                    Some(o) if matches!(o.constraint, AsmConstraint::Flags(_)) => {
                        LatVal::from_product(Range::from_bounds(0, 1), KnownBits::UNKNOWN)
                    }
                    _ => LatVal::Bottom,
                }
            }
            Inst::Intrinsic { kind, args }
                if *kind == Intrinsic::ConstantP as i64 && args.len() == 1 =>
            {
                match self.states[fi].value(args[0]) {
                    LatVal::Top => LatVal::Top,
                    LatVal::Int(_) => LatVal::Int(1),
                    _ => LatVal::Bottom,
                }
            }
            Inst::Intrinsic { kind, args }
                if (*kind == Intrinsic::SubobjectBound as i64
                    || Intrinsic::is_builtin_arg(*kind))
                    && !args.is_empty() =>
            {
                self.states[fi].value(args[0])
            }
            Inst::Binop { op, lhs, rhs } => {
                let lv = self.states[fi].value(*lhs);
                let rv = self.states[fi].value(*rhs);
                match (lv, rv) {
                    (LatVal::Top, _) | (_, LatVal::Top) => LatVal::Top,
                    (LatVal::Int(a), LatVal::Int(b)) => {
                        eval::fold_binop(*op, a, b).map_or(LatVal::Bottom, LatVal::Int)
                    }
                    (LatVal::Addr(a), LatVal::Int(k)) if *op == BinOp::Add => {
                        LatVal::Addr(a.displaced(k))
                    }
                    (LatVal::Int(k), LatVal::Addr(a)) if *op == BinOp::Add => {
                        LatVal::Addr(a.displaced(k))
                    }
                    (LatVal::Addr(a), LatVal::Int(k)) if *op == BinOp::Sub => {
                        LatVal::Addr(a.displaced(k.wrapping_neg()))
                    }
                    (
                        LatVal::Addr(AddrConst::Data { base: b1, disp: d1 }),
                        LatVal::Addr(AddrConst::Data { base: b2, disp: d2 }),
                    ) if *op == BinOp::Sub && b1 == b2 => LatVal::Int(d1.wrapping_sub(d2)),
                    (LatVal::Addr(_), LatVal::Int(0)) | (LatVal::Int(0), LatVal::Addr(_))
                        if *op == BinOp::Eq =>
                    {
                        LatVal::Int(0)
                    }
                    (LatVal::Addr(_), LatVal::Int(0)) | (LatVal::Int(0), LatVal::Addr(_))
                        if *op == BinOp::Ne =>
                    {
                        LatVal::Int(1)
                    }
                    _ if !is_fp_op(*op) => eval_binop(*op, lv, rv, is_cmp32(&func.cmp32, v)),
                    _ => LatVal::Bottom,
                }
            }
            Inst::BinopI { op, lhs, rhs_imm } => {
                let lv = self.states[fi].value(*lhs);
                match lv {
                    LatVal::Top => LatVal::Top,
                    LatVal::Int(a) => {
                        eval::fold_binop(*op, a, *rhs_imm).map_or(LatVal::Bottom, LatVal::Int)
                    }
                    LatVal::Addr(a) if *op == BinOp::Add => LatVal::Addr(a.displaced(*rhs_imm)),
                    LatVal::Addr(a) if *op == BinOp::Sub => {
                        LatVal::Addr(a.displaced(rhs_imm.wrapping_neg()))
                    }
                    LatVal::Addr(_) if *op == BinOp::Eq && *rhs_imm == 0 => LatVal::Int(0),
                    LatVal::Addr(_) if *op == BinOp::Ne && *rhs_imm == 0 => LatVal::Int(1),
                    _ if !is_fp_op(*op) => {
                        eval_binop(*op, lv, LatVal::Int(*rhs_imm), is_cmp32(&func.cmp32, v))
                    }
                    _ => LatVal::Bottom,
                }
            }
            Inst::Select { cond, a, b, .. } => match self.states[fi].value(*cond) {
                LatVal::Top => LatVal::Top,
                LatVal::Int(0) => self.states[fi].value(*b),
                v if v.is_definitely_nonzero() => self.states[fi].value(*a),
                _ => {
                    let mut w = 0;
                    self.states[fi]
                        .value(*a)
                        .join(self.states[fi].value(*b), &mut w)
                }
            },
            Inst::Phi { incoming, .. } => {
                let bid = self.states[fi].inst_block[v as usize];
                let mut acc = LatVal::Top;
                let mut w = 0;
                for &(pred, val_id) in incoming {
                    if self.states[fi].edge_exec.contains(&(pred, bid)) {
                        let iv = if val_id == NO_VALUE {
                            LatVal::Bottom
                        } else {
                            self.states[fi].value(val_id)
                        };
                        acc = acc.join(iv, &mut w);
                    }
                }
                acc
            }
            _ => LatVal::Bottom,
        };

        self.update_value(fi, v, val);
    }

    fn visit_terminator(&mut self, fi: usize, bid: BlockId) {
        let term = self.funcs[fi].blocks[bid as usize].terminator;
        match term {
            Terminator::Jmp(t) => self.mark_edge(fi, bid, t),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => {
                let cv = if cond == NO_VALUE {
                    LatVal::Bottom
                } else {
                    self.states[fi].value(cond)
                };
                match cv {
                    LatVal::Top => {}
                    LatVal::Int(0) => self.mark_edge(fi, bid, target),
                    v if v.is_definitely_nonzero() => self.mark_edge(fi, bid, fall_through),
                    _ => {
                        self.mark_edge(fi, bid, target);
                        self.mark_edge(fi, bid, fall_through);
                    }
                }
            }
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => {
                let cv = if cond == NO_VALUE {
                    LatVal::Bottom
                } else {
                    self.states[fi].value(cond)
                };
                match cv {
                    LatVal::Top => {}
                    LatVal::Int(0) => self.mark_edge(fi, bid, fall_through),
                    v if v.is_definitely_nonzero() => self.mark_edge(fi, bid, target),
                    _ => {
                        self.mark_edge(fi, bid, target);
                        self.mark_edge(fi, bid, fall_through);
                    }
                }
            }
            Terminator::Return(rv) => {
                if let Some(v) = rv {
                    let lv = if v == NO_VALUE {
                        LatVal::Bottom
                    } else {
                        self.states[fi].value(v)
                    };
                    self.update_return(fi, lv);
                } else {
                    self.update_return(fi, LatVal::Bottom);
                }
            }
            Terminator::JumpTable { idx, table } => {
                let targets = self.funcs[fi].jump_tables[table as usize].clone();
                let iv = if idx == NO_VALUE {
                    LatVal::Bottom
                } else {
                    self.states[fi].value(idx)
                };
                match iv {
                    LatVal::Top => {}
                    LatVal::Int(k) if k >= 0 && (k as usize) < targets.len() => {
                        self.mark_edge(fi, bid, targets[k as usize]);
                    }
                    _ => {
                        for t in targets {
                            self.mark_edge(fi, bid, t);
                        }
                    }
                }
            }
            Terminator::AsmGoto { table } => {
                let targets = self.funcs[fi].jump_tables[table as usize].clone();
                for t in targets {
                    self.mark_edge(fi, bid, t);
                }
            }
            Terminator::Invoke { normal, cleanup } => {
                self.mark_edge(fi, bid, normal);
                self.mark_edge(fi, bid, cleanup);
            }
            Terminator::GotoIndirect { .. } => {
                let targets = self.funcs[fi].computed_goto_targets.clone();
                for t in targets {
                    self.mark_edge(fi, bid, t);
                }
            }
            Terminator::TailExt(_) | Terminator::Unreachable => {}
        }
    }
}

/// Result of running IPSCCP + opportunistic CTFE to a fixed point.
pub(crate) struct IpsccpResult {
    pub param_ranges: BTreeMap<usize, Vec<Range>>,
    /// Entry PCs of functions `materialize_func` modified.
    pub touched: BTreeSet<usize>,
    /// Those to which every call gives one constant that they read.
    pub given_constants: BTreeSet<usize>,
}

fn materialize_func(func: &mut FunctionSsa, st: &FuncState) -> usize {
    let mut rewrites = 0usize;
    if st.block_exec.is_empty() || !st.block_exec[0] {
        return 0;
    }

    let mut const_ret_calls: Vec<(ValueId, i64)> = Vec::new();
    for bi in 0..func.blocks.len() {
        if !st.block_exec[bi] {
            continue;
        }
        let range = func.blocks[bi].inst_range.clone();
        for v in range {
            let vi = v as usize;
            let LatVal::Int(k) = st.value(v) else {
                continue;
            };
            if matches!(func.insts[vi], Inst::Imm(_)) {
                continue;
            }
            let can_replace = match &func.insts[vi] {
                Inst::ParamRef { idx, .. } => {
                    if *idx < 64 {
                        func.const_params |= 1u64 << *idx;
                    }
                    true
                }
                Inst::ParamPart { .. } => true,
                Inst::Call { .. } => {
                    if st.ctfe_folded.contains(&v) {
                        true
                    } else {
                        if !st.user_span(v).is_empty() || !st.term_user_span(v).is_empty() {
                            const_ret_calls.push((v, k));
                        }
                        false
                    }
                }
                Inst::Load {
                    volatile: false, ..
                }
                | Inst::LoadIndexed { .. }
                | Inst::Binop { .. }
                | Inst::BinopI { .. }
                | Inst::ShiftOp { .. }
                | Inst::Neg(_)
                | Inst::Extend { .. }
                | Inst::Bswap { .. }
                | Inst::BitCount { .. }
                | Inst::Select { .. }
                | Inst::Copy { is_fp: false, .. } => true,
                Inst::Intrinsic { kind, .. } if *kind == Intrinsic::ConstantP as i64 => true,
                _ => false,
            };
            if can_replace {
                func.insts[vi] = Inst::Imm(k);
                rewrites += 1;
            }
        }

        let folded = match func.blocks[bi].terminator {
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } if cond != NO_VALUE => match st.value(cond) {
                LatVal::Int(0) => Some((target, fall_through)),
                v if v.is_definitely_nonzero() => Some((fall_through, target)),
                _ => None,
            },
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } if cond != NO_VALUE => match st.value(cond) {
                LatVal::Int(0) => Some((fall_through, target)),
                v if v.is_definitely_nonzero() => Some((target, fall_through)),
                _ => None,
            },
            _ => None,
        };
        if let Some((kept, dropped)) = folded {
            func.blocks[bi].terminator = Terminator::Jmp(kept);
            if dropped != kept {
                let pred = bi as BlockId;
                let drange = func.blocks[dropped as usize].inst_range.clone();
                for pv in drange {
                    if let Inst::Phi { incoming, .. } = &mut func.insts[pv as usize] {
                        incoming.retain(|&(b, _)| b != pred);
                    } else {
                        break;
                    }
                }
            }
            rewrites += 1;
        }
    }

    if !const_ret_calls.is_empty() {
        let ins: Vec<Insertion> = const_ret_calls
            .iter()
            .map(|&(call_v, k)| Insertion {
                at: At::After(call_v),
                inst: Inst::Imm(k),
                is_f32: false,
                copy_of: None,
            })
            .collect();
        let rw = tape::insert(func, &ins);
        let repl: BTreeMap<ValueId, ValueId> = const_ret_calls
            .iter()
            .enumerate()
            .map(|(i, &(old_call, _))| (rw.remap[old_call as usize], rw.ids[i]))
            .collect();
        for inst in &mut func.insts {
            inst.for_each_operand_mut(|op| {
                if let Some(&imm_v) = repl.get(op) {
                    *op = imm_v;
                    rewrites += 1;
                }
            });
        }
        for b in &mut func.blocks {
            b.terminator.for_each_operand_mut(|op| {
                if let Some(&imm_v) = repl.get(op) {
                    *op = imm_v;
                    rewrites += 1;
                }
            });
        }
    }
    rewrites
}

/// Run IPSCCP + opportunistic CTFE to a fixed point over `funcs`, then
/// materialize constant values, folded calls, and settled conditional branches.
/// `hooked` names the functions whose entry runs a profiling hook or carries
/// a patch site, whose calls stay.
pub(crate) fn run(
    evaluate: CtfeEvaluator,
    funcs: &mut [FunctionSsa],
    program: &Program,
    target: Target,
    hooked: &BTreeSet<usize>,
    recursive_bodies: BTreeMap<usize, FunctionSsa>,
) -> IpsccpResult {
    let states = {
        let mut solver = Solver::new(evaluate, funcs, program, target, hooked);
        solver.recursive_bodies = recursive_bodies;
        solver.run();
        solver.states
    };

    let mut param_ranges: BTreeMap<usize, Vec<Range>> = BTreeMap::new();
    let mut touched: BTreeSet<usize> = BTreeSet::new();
    let mut work: Vec<(&mut FunctionSsa, &FuncState)> = funcs.iter_mut().zip(&states).collect();
    let done = crate::badc_codegen::ssa::pool::map_mut(&mut work, |(func, st)| {
        let ranges: Vec<Range> = if st.closed_callers {
            (st.param_vals.iter().take(func.n_params))
                .map(|v| v.as_range().unwrap_or(UNIVERSE))
                .collect()
        } else {
            Vec::new()
        };
        let is_given = (st.param_vals.iter().zip(&st.param_refs))
            .any(|(v, reads)| matches!(v, LatVal::Int(_)) && !reads.is_empty());
        let changed = materialize_func(func, st) > 0;
        (func.ent_pc, ranges, changed, is_given)
    });
    let mut given_constants = BTreeSet::new();
    for (ent_pc, ranges, changed, is_given) in done {
        if is_given {
            given_constants.insert(ent_pc);
        }
        if ranges.iter().any(|r| !r.is_universe()) {
            param_ranges.insert(ent_pc, ranges);
        }
        if changed {
            touched.insert(ent_pc);
        }
    }

    IpsccpResult {
        param_ranges,
        touched,
        given_constants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ssa::{mem2reg, shadow};

    #[test]
    fn a_value_reads_back_what_was_stored_at_every_width() {
        let mut st = FuncState::new(&FunctionSsa::default(), false, true);
        st.values = vec![Stored::new(Stored::TOP, 0); 4];
        let mut widens = 0;
        let range = LatVal::Int(-1).join(LatVal::Int(0), &mut widens);
        let vals = [
            LatVal::Top,
            LatVal::Bottom,
            LatVal::Int(0),
            LatVal::Int(-(1 << 28)),
            LatVal::Int((1 << 28) - 1),
            LatVal::Int(-(1 << 28) - 1),
            LatVal::Int(1 << 28),
            LatVal::Int(i64::MIN),
            LatVal::Int(i64::MAX),
            LatVal::Addr(AddrConst::Code(7)),
            range,
        ];
        for (i, &a) in vals.iter().enumerate() {
            for (j, &b) in vals.iter().enumerate() {
                let v = (i % 2 * 2 + j % 2) as ValueId;
                st.set_value(v, a);
                assert_eq!(st.value(v), a);
                st.set_value(v, b);
                assert_eq!(st.value(v), b);
            }
        }
        // A value moving between payloads of one kind keeps its row.
        let rows = st.ints.len();
        st.set_value(0, LatVal::Int(1 << 40));
        st.set_value(0, LatVal::Int(-(1 << 40)));
        assert_eq!(st.ints.len(), rows + 1);
    }

    #[test]
    fn readers_are_listed_in_body_order_once_per_reading_instruction() {
        let src = "int f(int a, int b) { int x = a * a; int y = x + b;
                                         if (y > a) return x + x; return y; }
                   int main(void) { return f(2, 3); }";
        let target = Target::host();
        let program = crate::Compiler::with_target(src.into(), target)
            .compile()
            .unwrap();
        let mut funcs = shadow::produce_ssa_funcs(&program, target, false, true).unwrap();
        for f in &mut funcs {
            mem2reg::run(f);
        }
        let mut shared = false;
        for f in &funcs {
            let st = FuncState::new(f, false, true);
            let n = f.insts.len();
            let mut users: Vec<Vec<ValueId>> = vec![Vec::new(); n];
            let mut terms: Vec<Vec<BlockId>> = vec![Vec::new(); n];
            for (bi, b) in f.blocks.iter().enumerate() {
                for v in b.inst_range.clone() {
                    f.insts[v as usize].for_each_operand(|op| {
                        let list = users.get_mut(op as usize);
                        if let Some(list) = list.filter(|l| l.last() != Some(&v)) {
                            list.push(v);
                        }
                    });
                }
                b.terminator.for_each_operand(|op| {
                    let list = terms.get_mut(op as usize);
                    if let Some(list) = list.filter(|l| l.last() != Some(&(bi as BlockId))) {
                        list.push(bi as BlockId);
                    }
                });
            }
            shared |= users.iter().any(|l| l.len() > 1) && terms.iter().any(|l| !l.is_empty());
            for v in 0..n {
                let span = st.term_user_span(v as ValueId);
                let blocks: Vec<BlockId> = st.term_users[span].iter().map(|&(_, b)| b).collect();
                assert_eq!(&st.users[st.user_span(v as ValueId)], &users[v][..]);
                assert_eq!(blocks, terms[v]);
            }
        }
        assert!(shared, "a value with two readers and a terminator reader");
    }

    #[test]
    fn repeated_visits_register_one_return_dependency_per_direct_call() {
        let src = "int f(int x) { return x + 1; }
                   int g(int x) { return f(x) + f(x + 1); }
                   int main(void) { return g(2); }";
        let target = Target::host();
        let program = crate::Compiler::with_target(src.into(), target)
            .compile()
            .unwrap();
        let mut funcs = shadow::produce_ssa_funcs(&program, target, false, true).unwrap();
        for f in &mut funcs {
            mem2reg::run(f);
        }
        let index = |name: &str| funcs.iter().position(|f| f.name == name).unwrap();
        let (f, g) = (index("f"), index("g"));
        let mut solver = Solver::new(
            crate::badc_backend::vm::run_ctfe_call,
            &funcs,
            &program,
            target,
            &BTreeSet::new(),
        );
        solver.run();
        let deps = solver.states[f].ret_dependents.clone();
        assert_eq!(deps.len(), 2);
        assert_ne!(deps[0], deps[1]);
        for &(caller, v) in &deps {
            assert_eq!(caller, g);
            solver.visit_call(caller, v);
            assert!(!solver.states[caller].track_return(v));
        }
        assert_eq!(solver.states[f].ret_dependents, deps);
    }
}
