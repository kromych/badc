//! Interprocedural Sparse Conditional Constant Propagation (IPSCCP) with
//! reduced-product `Range x KnownBits`, `AddrConst`/`ConstData` reads, and
//! memoized opportunistic CTFE run to a fixed point.

use crate::c5::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::const_global_fold::{AddrConst, ConstData, ConstValue};
use super::ipa_const_param::escaping_functions;
use super::narrow::is_cmp32;
use super::value_range::{Range, UNIVERSE, extend_range, range_neg, shift};
use crate::c5::codegen::Target;
use crate::c5::codegen::ssa::reg_alloc::produces_fp_result;
use crate::c5::codegen::ssa::tape::{self, At, Insertion};
use crate::c5::ir::{
    AsmConstraint, BinOp, BlockId, FunctionSsa, IndexExt, Inst, LoadKind, NO_VALUE, Terminator,
    ValueId, is_fp_op,
};
use crate::c5::op::Intrinsic;
use crate::c5::program::Program;
use crate::c5::vm::{self, CtfeConfig, eval};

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

/// Compact 16-byte representation of [`LatVal`] for per-instruction storage;
/// rare `Addr` and `Bounded` payloads live in per-function side tables.
#[derive(Clone, Copy)]
enum StoredVal {
    Top,
    Bottom,
    Int(i64),
    Addr(u32),
    Bounded(u32),
}

/// Immutable per-function def-use graph in flat CSR form, shared across the
/// solver without cloning adjacency lists during worklist propagation.
struct FuncGraph {
    inst_block: Vec<BlockId>,
    val_user_off: Vec<u32>,
    val_user_data: Vec<ValueId>,
    term_users: Vec<(ValueId, BlockId)>,
    param_refs: Vec<Vec<ValueId>>,
    extern_data_vals: Vec<ValueId>,
    raw_i64_params: u64,
    closed_callers: bool,
    /// The body here is all a call does: the definition is neither weak
    /// nor interposable, and its entry runs no hook.
    binds_here: bool,
}

impl FuncGraph {
    fn new(func: &FunctionSsa, closed_callers: bool, binds_here: bool) -> Self {
        let n_insts = func.insts.len();
        let mut inst_block = vec![0u32; n_insts];
        let mut deg = vec![0u32; n_insts];
        let mut last_user = vec![NO_VALUE; n_insts];
        let mut term_users: Vec<(ValueId, BlockId)> = Vec::new();
        let mut param_refs: Vec<Vec<ValueId>> = vec![Vec::new(); func.n_params];
        let mut raw_i64_params: u64 = 0;

        for (bi, b) in func.blocks.iter().enumerate() {
            let bid = bi as BlockId;
            for v in b.inst_range.clone() {
                let vi = v as usize;
                inst_block[vi] = bid;
                let inst = &func.insts[vi];
                if let Inst::ParamRef { idx, kind } = *inst {
                    if (idx as usize) < param_refs.len() {
                        param_refs[idx as usize].push(v);
                    }
                    if idx < 64 && matches!(kind, LoadKind::I64) {
                        raw_i64_params |= 1u64 << idx;
                    }
                }
                inst.for_each_operand(|op| {
                    let oi = op as usize;
                    if oi < n_insts && last_user[oi] != v {
                        last_user[oi] = v;
                        deg[oi] += 1;
                    }
                });
            }
            b.terminator.for_each_operand(|op| {
                if (op as usize) < n_insts && term_users.last() != Some(&(op, bid)) {
                    term_users.push((op, bid));
                }
            });
        }
        term_users.sort_unstable();
        term_users.dedup();
        term_users.shrink_to_fit();

        let mut val_user_off = Vec::with_capacity(n_insts + 1);
        let mut total = 0u32;
        for &d in &deg {
            val_user_off.push(total);
            total += d;
        }
        val_user_off.push(total);
        let mut cursor = deg;
        cursor.copy_from_slice(&val_user_off[..n_insts]);
        last_user.fill(NO_VALUE);
        let mut val_user_data = vec![0 as ValueId; total as usize];
        for b in &func.blocks {
            for v in b.inst_range.clone() {
                func.insts[v as usize].for_each_operand(|op| {
                    let oi = op as usize;
                    if oi < n_insts && last_user[oi] != v {
                        last_user[oi] = v;
                        let pos = cursor[oi] as usize;
                        val_user_data[pos] = v;
                        cursor[oi] = (pos + 1) as u32;
                    }
                });
            }
        }

        let mut extern_data_vals: Vec<ValueId> =
            func.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();
        extern_data_vals.sort_unstable();
        extern_data_vals.dedup();

        Self {
            inst_block,
            val_user_off,
            val_user_data,
            term_users,
            param_refs,
            extern_data_vals,
            raw_i64_params,
            closed_callers,
            binds_here,
        }
    }

    #[inline]
    fn val_users(&self, v: ValueId) -> &[ValueId] {
        let vi = v as usize;
        let start = self.val_user_off[vi] as usize;
        let end = self.val_user_off[vi + 1] as usize;
        &self.val_user_data[start..end]
    }

    #[inline]
    fn term_users(&self, v: ValueId) -> &[(ValueId, BlockId)] {
        if self.term_users.is_empty() {
            return &[];
        }
        let start = self.term_users.partition_point(|&(u, _)| u < v);
        let mut end = start;
        while end < self.term_users.len() && self.term_users[end].0 == v {
            end += 1;
        }
        &self.term_users[start..end]
    }

    #[inline]
    fn is_extern_data(&self, v: ValueId) -> bool {
        !self.extern_data_vals.is_empty() && self.extern_data_vals.binary_search(&v).is_ok()
    }
}

/// Per-function mutable solver state.
struct FuncState {
    block_exec: Vec<bool>,
    edge_exec: hashbrown::HashSet<(BlockId, BlockId)>,
    values: Vec<StoredVal>,
    addrs: Vec<AddrConst>,
    bounded: Vec<(Range, KnownBits)>,
    value_widens: Vec<u8>,
    param_vals: Vec<LatVal>,
    param_widens: Vec<u8>,
    ret_val: LatVal,
    ret_widens: u8,
    ret_dependents: BTreeSet<(usize, ValueId)>,
    ctfe_folded: hashbrown::HashSet<ValueId>,
}

impl FuncState {
    fn new(func: &FunctionSsa, closed_callers: bool) -> Self {
        let n_insts = func.insts.len();
        let n_blocks = func.blocks.len();
        let initial_param = if closed_callers {
            LatVal::Top
        } else {
            LatVal::Bottom
        };
        Self {
            block_exec: vec![false; n_blocks],
            edge_exec: hashbrown::HashSet::new(),
            values: vec![StoredVal::Top; n_insts],
            addrs: Vec::new(),
            bounded: Vec::new(),
            value_widens: vec![0; n_insts],
            param_vals: vec![initial_param; func.n_params],
            param_widens: vec![0; func.n_params],
            ret_val: LatVal::Top,
            ret_widens: 0,
            ret_dependents: BTreeSet::new(),
            ctfe_folded: hashbrown::HashSet::new(),
        }
    }

    #[inline]
    fn get_val(&self, v: ValueId) -> LatVal {
        match self.values[v as usize] {
            StoredVal::Top => LatVal::Top,
            StoredVal::Bottom => LatVal::Bottom,
            StoredVal::Int(k) => LatVal::Int(k),
            StoredVal::Addr(i) => LatVal::Addr(self.addrs[i as usize]),
            StoredVal::Bounded(i) => {
                let (r, kb) = self.bounded[i as usize];
                LatVal::Bounded(r, kb)
            }
        }
    }

    #[inline]
    fn set_val(&mut self, v: ValueId, val: LatVal) {
        let slot = &mut self.values[v as usize];
        *slot = match val {
            LatVal::Top => StoredVal::Top,
            LatVal::Bottom => StoredVal::Bottom,
            LatVal::Int(k) => StoredVal::Int(k),
            LatVal::Addr(a) => match *slot {
                StoredVal::Addr(i) => {
                    self.addrs[i as usize] = a;
                    StoredVal::Addr(i)
                }
                _ => {
                    let i = self.addrs.len() as u32;
                    self.addrs.push(a);
                    StoredVal::Addr(i)
                }
            },
            LatVal::Bounded(r, kb) => match *slot {
                StoredVal::Bounded(i) => {
                    self.bounded[i as usize] = (r, kb);
                    StoredVal::Bounded(i)
                }
                _ => {
                    let i = self.bounded.len() as u32;
                    self.bounded.push((r, kb));
                    StoredVal::Bounded(i)
                }
            },
        };
    }
}

struct Solver<'a> {
    funcs: &'a [FunctionSsa],
    graphs: &'a [FuncGraph],
    ent_pc_to_idx: &'a BTreeMap<usize, usize>,
    /// Which code addresses are not null: functions defined here, not weak.
    addr_facts: super::constfold::AddrFacts,
    opaque: BTreeSet<usize>,
    states: Vec<FuncState>,
    cfg_worklist: Vec<(usize, BlockId)>,
    ssa_worklist: Vec<(usize, ValueId)>,
    ctfe_cache: BTreeMap<(usize, Vec<i64>), Option<i64>>,
    ctfe_prog: Option<vm::CtfeProgram<'a>>,
    ctfe_calls_used: usize,
    data: &'a [u8],
    const_data: ConstData<'a>,
    mutable_ranges: Vec<(usize, usize)>,
    static_end: usize,
    target: Target,
}

impl<'a> Solver<'a> {
    fn build_graphs(
        funcs: &[FunctionSsa],
        program: &Program,
        target: Target,
        hooked: &BTreeSet<usize>,
    ) -> (Vec<FuncGraph>, BTreeSet<usize>) {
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
        let graphs = crate::c5::codegen::ssa::parallel::map_slice_weighted(
            funcs,
            |f| f.insts.len(),
            |f| {
                let closed =
                    f.is_internal && !f.is_variadic && !f.is_naked && !escaping.contains(&f.ent_pc);
                let binds_here = !opaque.contains(&f.ent_pc);
                FuncGraph::new(f, closed, binds_here)
            },
        );
        (graphs, opaque)
    }

    fn new(
        funcs: &'a [FunctionSsa],
        graphs: &'a [FuncGraph],
        opaque: BTreeSet<usize>,
        ent_pc_to_idx: &'a BTreeMap<usize, usize>,
        program: &'a Program,
        target: Target,
    ) -> Self {
        // Mutable static objects and relocated slots, which CTFE does not read.
        let static_end = program.image_len();
        let mut mutable_ranges = vm::ctfe_mutable_objects(&program.symbols, static_end, |s| {
            s.data_byte_size.max(s.reserved_data_bytes).max(0) as usize
        });
        for r in &program.data_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + 8));
        }
        for r in &program.extern_data_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + 8));
        }
        for r in &program.code_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + 8));
        }
        for (off, _) in program.label_data_slots() {
            let off = off as usize;
            mutable_ranges.push((off, off + 8));
        }

        let states: Vec<FuncState> = funcs
            .iter()
            .zip(graphs)
            .map(|(f, g)| FuncState::new(f, g.closed_callers))
            .collect();
        let mut cfg_worklist = Vec::new();
        for (fi, (f, g)) in funcs.iter().zip(graphs).enumerate() {
            if !g.closed_callers && !f.blocks.is_empty() {
                cfg_worklist.push((fi, 0));
            }
        }

        Self {
            funcs,
            graphs,
            ent_pc_to_idx,
            addr_facts: super::constfold::addr_facts(program),
            opaque,
            states,
            cfg_worklist,
            ssa_worklist: Vec::new(),
            ctfe_cache: BTreeMap::new(),
            ctfe_prog: None,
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
                for &u in self.graphs[fi].val_users(v) {
                    let ub = self.graphs[fi].inst_block[u as usize];
                    if self.states[fi].block_exec[ub as usize] {
                        self.visit_inst(fi, u);
                    }
                }
                for &(_, bid) in self.graphs[fi].term_users(v) {
                    if self.states[fi].block_exec[bid as usize] {
                        self.visit_terminator(fi, bid);
                    }
                }
            }
        }
    }

    fn mark_edge(&mut self, fi: usize, from: BlockId, to: BlockId) {
        if self.states[fi].edge_exec.insert((from, to)) {
            if !self.states[fi].block_exec[to as usize] {
                self.cfg_worklist.push((fi, to));
            } else {
                let range = self.funcs[fi].blocks[to as usize].inst_range.clone();
                for v in range {
                    if matches!(self.funcs[fi].insts[v as usize], Inst::Phi { .. }) {
                        self.visit_inst(fi, v);
                    } else {
                        break;
                    }
                }
            }
        }
    }

    fn update_value(&mut self, fi: usize, v: ValueId, new_val: LatVal) {
        let vi = v as usize;
        let old = self.states[fi].get_val(v);
        let mut widens = self.states[fi].value_widens[vi];
        let joined = old.join(new_val, &mut widens);
        self.states[fi].value_widens[vi] = widens;
        if joined != old {
            self.states[fi].set_val(v, joined);
            self.ssa_worklist.push((fi, v));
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
            for &rv in &self.graphs[callee].param_refs[idx] {
                let rb = self.graphs[callee].inst_block[rv as usize];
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
            if joined == LatVal::Bottom {
                let deps = core::mem::take(&mut self.states[fi].ret_dependents);
                for (caller, call_v) in deps {
                    let cb = self.graphs[caller].inst_block[call_v as usize];
                    if self.states[caller].block_exec[cb as usize] {
                        self.visit_inst(caller, call_v);
                    }
                }
            } else {
                let deps: Vec<(usize, ValueId)> =
                    self.states[fi].ret_dependents.iter().copied().collect();
                for (caller, call_v) in deps {
                    let cb = self.graphs[caller].inst_block[call_v as usize];
                    if self.states[caller].block_exec[cb as usize] {
                        self.visit_inst(caller, call_v);
                    }
                }
            }
        }
    }

    fn try_ctfe(&mut self, callee_idx: usize, args: &[i64], arg_is_addr: &[bool]) -> Option<i64> {
        let callee = &self.funcs[callee_idx];
        if callee.fenv_access
            || callee.is_naked
            || callee.is_variadic
            || !self.graphs[callee_idx].binds_here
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
        let cfg = CtfeConfig {
            step_limit: CTFE_PER_CALL_STEPS,
            call_depth_limit: CTFE_DEPTH_LIMIT,
            mutable_data_ranges: &self.mutable_ranges,
            arg_is_addr,
            opaque: &self.opaque,
            static_end: self.static_end,
        };
        let prog = self.ctfe_prog.get_or_insert_with(|| {
            vm::CtfeProgram::new(self.funcs, self.ent_pc_to_idx, self.target)
        });
        let res = prog.run_call(self.data, callee.ent_pc, args, &cfg).ok();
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
                match self.states[fi].get_val(a) {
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
                self.states[fi].ctfe_folded.insert(v);
                self.update_value(fi, v, LatVal::Int(res));
                return;
            }
        }

        // Falling back from a prior CTFE fold: widen to `Bottom` so a stale
        // CTFE result cannot survive if the callee never returns on the wider path.
        if self.states[fi].ctfe_folded.remove(&v) {
            self.update_value(fi, v, LatVal::Bottom);
        }

        if !self.funcs[callee_idx].blocks.is_empty() && !self.states[callee_idx].block_exec[0] {
            self.cfg_worklist.push((callee_idx, 0));
        }

        if self.graphs[callee_idx].closed_callers {
            let raw_mask = self.graphs[callee_idx].raw_i64_params;
            for (pi, &a) in args.iter().enumerate() {
                let low_word = pi < 64 && (low_word_args & (1u64 << pi)) != 0;
                let raw_read = pi < 64 && (raw_mask & (1u64 << pi)) != 0;
                let av = if a == NO_VALUE
                    || fp_arg_mask.has(pi)
                    || arg_aggs.get(pi).copied().flatten().is_some()
                {
                    LatVal::Bottom
                } else if low_word && raw_read {
                    let kb = self.states[fi].get_val(a).known_bits();
                    let low_kb = KnownBits {
                        zero: kb.zero & 0xFFFF_FFFF,
                        one: kb.one & 0xFFFF_FFFF,
                    };
                    LatVal::from_product(UNIVERSE, low_kb)
                } else {
                    self.states[fi].get_val(a)
                };
                self.update_param(callee_idx, pi, av);
            }
        }

        let val = if simple_int_call && self.graphs[callee_idx].binds_here {
            let rv = self.states[callee_idx].ret_val;
            if rv != LatVal::Bottom {
                self.states[callee_idx].ret_dependents.insert((fi, v));
            }
            rv
        } else {
            LatVal::Bottom
        };
        self.update_value(fi, v, val);
    }

    fn visit_inst(&mut self, fi: usize, v: ValueId) {
        let func = &self.funcs[fi];
        let inst = &func.insts[v as usize];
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
                if self.graphs[fi].is_extern_data(v) {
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
                let av = self.states[fi].get_val(*addr);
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
                let bv = self.states[fi].get_val(*base);
                let iv = self.states[fi].get_val(*index);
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
            Inst::Copy {
                value,
                is_fp: false,
            } => self.states[fi].get_val(*value),
            Inst::Neg(x) => match self.states[fi].get_val(*x) {
                LatVal::Top => LatVal::Top,
                LatVal::Int(k) => LatVal::Int(k.wrapping_neg()),
                LatVal::Bounded(r, _) => LatVal::from_product(range_neg(r), KnownBits::UNKNOWN),
                _ => LatVal::Bottom,
            },
            Inst::Extend { value, kind, .. } => extend_lat(self.states[fi].get_val(*value), *kind),
            Inst::Bswap { value, width } => match self.states[fi].get_val(*value) {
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
            Inst::BitCount { op, value, width } => match self.states[fi].get_val(*value) {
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
            } => match self.states[fi].get_val(*value) {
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
                let lv = self.states[fi].get_val(*lhs);
                let rv = self.states[fi].get_val(*rhs);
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
                match self.states[fi].get_val(args[0]) {
                    LatVal::Top => LatVal::Top,
                    LatVal::Int(_) => LatVal::Int(1),
                    _ => LatVal::Bottom,
                }
            }
            Inst::Intrinsic { kind, args }
                if (*kind == Intrinsic::SubobjectBound as i64
                    || *kind == Intrinsic::BuiltinArg as i64)
                    && !args.is_empty() =>
            {
                self.states[fi].get_val(args[0])
            }
            Inst::Binop { op, lhs, rhs } => {
                let lv = self.states[fi].get_val(*lhs);
                let rv = self.states[fi].get_val(*rhs);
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
                let lv = self.states[fi].get_val(*lhs);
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
            Inst::Select { cond, a, b, .. } => match self.states[fi].get_val(*cond) {
                LatVal::Top => LatVal::Top,
                LatVal::Int(0) => self.states[fi].get_val(*b),
                v if v.is_definitely_nonzero() => self.states[fi].get_val(*a),
                _ => {
                    let mut w = 0;
                    self.states[fi]
                        .get_val(*a)
                        .join(self.states[fi].get_val(*b), &mut w)
                }
            },
            Inst::Phi { incoming, .. } => {
                let bid = self.graphs[fi].inst_block[v as usize];
                let mut acc = LatVal::Top;
                let mut w = 0;
                for &(pred, val_id) in incoming {
                    if self.states[fi].edge_exec.contains(&(pred, bid)) {
                        let iv = if val_id == NO_VALUE {
                            LatVal::Bottom
                        } else {
                            self.states[fi].get_val(val_id)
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
                    self.states[fi].get_val(cond)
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
                    self.states[fi].get_val(cond)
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
                        self.states[fi].get_val(v)
                    };
                    self.update_return(fi, lv);
                } else {
                    self.update_return(fi, LatVal::Bottom);
                }
            }
            Terminator::JumpTable { idx, table } => {
                let targets = &self.funcs[fi].jump_tables[table as usize];
                let iv = if idx == NO_VALUE {
                    LatVal::Bottom
                } else {
                    self.states[fi].get_val(idx)
                };
                match iv {
                    LatVal::Top => {}
                    LatVal::Int(k) if k >= 0 && (k as usize) < targets.len() => {
                        self.mark_edge(fi, bid, targets[k as usize]);
                    }
                    _ => {
                        for &t in targets {
                            self.mark_edge(fi, bid, t);
                        }
                    }
                }
            }
            Terminator::AsmGoto { table } => {
                for &t in &self.funcs[fi].jump_tables[table as usize] {
                    self.mark_edge(fi, bid, t);
                }
            }
            Terminator::GotoIndirect { .. } => {
                for &t in &self.funcs[fi].computed_goto_targets {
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
}

fn materialize_func(func: &mut FunctionSsa, st: &FuncState, g: &FuncGraph) -> usize {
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
            let LatVal::Int(k) = st.get_val(v) else {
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
                Inst::Call { .. } => {
                    if st.ctfe_folded.contains(&v) {
                        true
                    } else {
                        if !g.val_users(v).is_empty() || !g.term_users(v).is_empty() {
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
            } if cond != NO_VALUE => match st.get_val(cond) {
                LatVal::Int(0) => Some((target, fall_through)),
                v if v.is_definitely_nonzero() => Some((fall_through, target)),
                _ => None,
            },
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } if cond != NO_VALUE => match st.get_val(cond) {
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
    funcs: &mut [FunctionSsa],
    program: &Program,
    target: Target,
    hooked: &BTreeSet<usize>,
) -> IpsccpResult {
    let (graphs, states) = {
        let (graphs, opaque) = Solver::build_graphs(funcs, program, target, hooked);
        let ent_pc_to_idx: BTreeMap<usize, usize> = funcs
            .iter()
            .enumerate()
            .map(|(i, f)| (f.ent_pc, i))
            .collect();
        let mut solver = Solver::new(funcs, &graphs, opaque, &ent_pc_to_idx, program, target);
        solver.run();
        let states = solver.states;
        (graphs, states)
    };

    let mut param_ranges: BTreeMap<usize, Vec<Range>> = BTreeMap::new();
    let mut touched: BTreeSet<usize> = BTreeSet::new();

    let mut triples: Vec<(&mut FunctionSsa, &FuncState, &FuncGraph)> = funcs
        .iter_mut()
        .zip(states.iter())
        .zip(graphs.iter())
        .map(|((f, st), g)| (f, st, g))
        .collect();
    let results: Vec<(usize, Option<Vec<Range>>, bool)> =
        crate::c5::codegen::ssa::parallel::map_mut(&mut triples, |&mut (ref mut func, st, g)| {
            let ranges = if g.closed_callers && !st.param_vals.is_empty() {
                let r: Vec<Range> = st
                    .param_vals
                    .iter()
                    .map(|v| v.as_range().unwrap_or(UNIVERSE))
                    .collect();
                r.iter().any(|x| !x.is_universe()).then_some(r)
            } else {
                None
            };
            let changed = materialize_func(func, st, g) > 0;
            (func.ent_pc, ranges, changed)
        });
    for (ent_pc, ranges, changed) in results {
        if let Some(r) = ranges {
            param_ranges.insert(ent_pc, r);
        }
        if changed {
            touched.insert(ent_pc);
        }
    }

    IpsccpResult {
        param_ranges,
        touched,
    }
}
