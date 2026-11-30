//! Interprocedural Sparse Conditional Constant Propagation (IPSCCP) with a
//! purity lattice and memoized opportunistic CTFE run to a fixed point.
//!
//! Solves two coupled lattices over all defined `FunctionSsa` bodies in a
//! translation unit:
//!
//! 1. **Value lattice** (`Top > Int(i64) > Range(Range) > Bottom`) over every
//!    integer SSA value, formal parameter, and function return value, tracked
//!    optimistically over executable CFG edges so dead branches and
//!    unreachable call sites do not pollute live parameters or phis.
//! 2. **Purity lattice** (`Pure < ReadConstOnly < Impure`) over executable
//!    blocks of each function, propagated upward across call edges.
//!
//! At each executable `Inst::Call` to a non-interposable defined function
//! whose arguments are all `LatVal::Int(_)`, the solver opportunistically
//! evaluates the call through `vm::run_ctfe_call` (memoized per `(ent_pc, args)`
//! and bounded by per-call and per-TU step budgets). A trapping, impure, or
//! budget-exceeding call simply falls back to the standard IPSCCP summary
//! without emitting a diagnostic, preserving runtime behavior.

use crate::c5::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::const_global_fold::{AddrConst, ConstData, ConstValue};
use super::ipa_const_param::escaping_functions;
use super::value_range::{Range, UNIVERSE};
use crate::c5::codegen::Target;
use crate::c5::codegen::ssa::reg_alloc::produces_fp_result;
use crate::c5::codegen::ssa::tape::{self, At, Insertion};
use crate::c5::ir::{
    BinOp, BlockId, FunctionSsa, IndexExt, Inst, LoadKind, NO_VALUE, Terminator, ValueId,
};
use crate::c5::program::Program;
use crate::c5::token::Token;
use crate::c5::vm::{self, CtfeConfig, eval};

/// Per-call SSA step cap for opportunistic `-O` CTFE (much tighter than
/// explicit `constexpr` so compile time stays bounded).
const CTFE_PER_CALL_STEPS: u64 = 16_384;
/// Maximum recursion depth for opportunistic CTFE.
const CTFE_DEPTH_LIMIT: usize = 64;
/// Maximum distinct CTFE VM invocations per translation unit.
const CTFE_MAX_CALLS_PER_TU: usize = 256;
/// Maximum `Range -> Range` widenings on one lattice cell before widening to
/// `Bottom`, guaranteeing strictly finite lattice height on loop phis.
const MAX_RANGE_WIDENS: u8 = 4;

/// Bitwise abstract domain: bit `i` set in `zero` means bit `i` is proven 0;
/// bit `i` set in `one` means bit `i` is proven 1. Invariant: `zero & one == 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KnownBits {
    zero: u64,
    one: u64,
}

impl KnownBits {
    const UNKNOWN: Self = Self { zero: 0, one: 0 };

    fn exact(v: i64) -> Self {
        let u = v as u64;
        Self { zero: !u, one: u }
    }

    fn join(self, other: Self) -> Self {
        Self {
            zero: self.zero & other.zero,
            one: self.one & other.one,
        }
    }

    fn as_const(self) -> Option<i64> {
        ((self.zero | self.one) == u64::MAX).then_some(self.one as i64)
    }

    fn is_nonzero(self) -> bool {
        self.one != 0
    }

    fn is_unknown(self) -> bool {
        self.zero == 0 && self.one == 0
    }

    fn known_ne(self, other: Self) -> bool {
        (self.zero & other.one) != 0 || (self.one & other.zero) != 0
    }

    fn bit_and(self, other: Self) -> Self {
        Self {
            zero: self.zero | other.zero,
            one: self.one & other.one,
        }
    }

    fn bit_or(self, other: Self) -> Self {
        Self {
            zero: self.zero & other.zero,
            one: self.one | other.one,
        }
    }

    fn bit_xor(self, other: Self) -> Self {
        Self {
            zero: (self.zero & other.zero) | (self.one & other.one),
            one: (self.zero & other.one) | (self.one & other.zero),
        }
    }

    fn shl_const(self, k: u32) -> Self {
        if k == 0 {
            return self;
        }
        Self {
            zero: (self.zero << k) | ((1u64 << k) - 1),
            one: self.one << k,
        }
    }

    fn shru_const(self, k: u32) -> Self {
        if k == 0 {
            return self;
        }
        Self {
            zero: (self.zero >> k) | (!0u64 << (64 - k)),
            one: self.one >> k,
        }
    }

    fn shr_const(self, k: u32) -> Self {
        if k == 0 {
            return self;
        }
        Self {
            zero: ((self.zero as i64) >> k) as u64,
            one: ((self.one as i64) >> k) as u64,
        }
    }

    fn extend_kind(self, kind: LoadKind) -> Self {
        match kind {
            LoadKind::U8 => Self {
                zero: self.zero | !0xFFu64,
                one: self.one & 0xFFu64,
            },
            LoadKind::U16 => Self {
                zero: self.zero | !0xFFFFu64,
                one: self.one & 0xFFFFu64,
            },
            LoadKind::U32 => Self {
                zero: self.zero | !0xFFFF_FFFFu64,
                one: self.one & 0xFFFF_FFFFu64,
            },
            LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => {
                let bits = match kind {
                    LoadKind::I8 => 8u32,
                    LoadKind::I16 => 16u32,
                    _ => 32u32,
                };
                let mask = (1u64 << bits) - 1;
                let sign = 1u64 << (bits - 1);
                let high = !mask;
                if (self.zero & sign) != 0 {
                    Self {
                        zero: (self.zero & mask) | high,
                        one: self.one & mask,
                    }
                } else if (self.one & sign) != 0 {
                    Self {
                        zero: self.zero & mask,
                        one: (self.one & mask) | high,
                    }
                } else {
                    Self {
                        zero: self.zero & mask,
                        one: self.one & mask,
                    }
                }
            }
            _ => self,
        }
    }
}

/// Integer and address value lattice:
/// `Top > {Int(k), Addr(a)} > Bounded(Range, KnownBits) > Bottom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LatVal {
    /// Unreached / indeterminate.
    Top,
    /// Single known 64-bit integer register value.
    Int(i64),
    /// Known link-time address constant (non-null data/code/import symbol).
    Addr(AddrConst),
    /// Reduced product of inclusive integer range and bitwise known bits.
    Bounded(Range, KnownBits),
    /// Overdefined / varying.
    Bottom,
}

impl LatVal {
    fn from_product(r: Range, kb: KnownBits) -> Self {
        if let Some(k) = kb.as_const() {
            return LatVal::Int(k);
        }
        let (lo, hi) = r.bounds();
        if lo == hi {
            return LatVal::Int(lo as i64);
        }
        if r.is_universe() && kb.is_unknown() {
            LatVal::Bottom
        } else {
            LatVal::Bounded(r, kb)
        }
    }

    fn known_bits(self) -> KnownBits {
        match self {
            LatVal::Int(k) => KnownBits::exact(k),
            LatVal::Bounded(_, kb) => kb,
            LatVal::Top | LatVal::Addr(_) | LatVal::Bottom => KnownBits::UNKNOWN,
        }
    }

    fn is_definitely_nonzero(self) -> bool {
        match self {
            LatVal::Int(k) => k != 0,
            LatVal::Addr(_) => true,
            LatVal::Bounded(r, kb) => {
                let (lo, hi) = r.bounds();
                lo > 0 || hi < 0 || kb.is_nonzero()
            }
            LatVal::Top | LatVal::Bottom => false,
        }
    }

    fn join(self, other: LatVal, widens: &mut u8) -> LatVal {
        match (self, other) {
            (LatVal::Top, x) | (x, LatVal::Top) => x,
            (LatVal::Bottom, _) | (_, LatVal::Bottom) => LatVal::Bottom,
            (LatVal::Addr(a), LatVal::Addr(b)) if a == b => LatVal::Addr(a),
            (LatVal::Addr(_), _) | (_, LatVal::Addr(_)) => LatVal::Bottom,
            (LatVal::Int(a), LatVal::Int(b)) if a == b => LatVal::Int(a),
            (LatVal::Int(a), LatVal::Int(b)) => {
                let r = Range::exact(a).hull(Range::exact(b));
                let kb = KnownBits::exact(a).join(KnownBits::exact(b));
                Self::from_product(r, kb)
            }
            (LatVal::Bounded(r, kb), LatVal::Int(a)) | (LatVal::Int(a), LatVal::Bounded(r, kb)) => {
                let merged_kb = kb.join(KnownBits::exact(a));
                let merged_r = r.hull(Range::exact(a));
                let final_r = if merged_r == r {
                    r
                } else if merged_r.is_universe() || *widens >= MAX_RANGE_WIDENS {
                    UNIVERSE
                } else {
                    *widens += 1;
                    merged_r
                };
                Self::from_product(final_r, merged_kb)
            }
            (LatVal::Bounded(ra, kba), LatVal::Bounded(rb, kbb)) => {
                let merged_kb = kba.join(kbb);
                let merged_r = ra.hull(rb);
                let final_r = if merged_r == ra {
                    ra
                } else if merged_r.is_universe() || *widens >= MAX_RANGE_WIDENS {
                    UNIVERSE
                } else {
                    *widens += 1;
                    merged_r
                };
                Self::from_product(final_r, merged_kb)
            }
        }
    }

    fn as_range(self) -> Option<Range> {
        match self {
            LatVal::Int(k) => Some(Range::exact(k)),
            LatVal::Bounded(r, _) if !r.is_universe() => Some(r),
            _ => None,
        }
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

/// Function purity lattice over executable blocks: `Pure < ReadConstOnly < Impure`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Purity {
    Pure,
    ReadConstOnly,
    Impure,
}

impl Purity {
    fn join(self, other: Purity) -> Purity {
        if self >= other { self } else { other }
    }
}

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

fn range_fits_kind(r: Range, kind: LoadKind) -> bool {
    let (lo, hi) = r.bounds();
    match kind {
        LoadKind::I64 => true,
        LoadKind::I32 => lo >= i32::MIN as i128 && hi <= i32::MAX as i128,
        LoadKind::U32 => lo >= 0 && hi <= u32::MAX as i128,
        LoadKind::I16 => lo >= i16::MIN as i128 && hi <= i16::MAX as i128,
        LoadKind::U16 => lo >= 0 && hi <= u16::MAX as i128,
        LoadKind::I8 => lo >= i8::MIN as i128 && hi <= i8::MAX as i128,
        LoadKind::U8 => lo >= 0 && hi <= u8::MAX as i128,
        _ => false,
    }
}

fn is_int_value(func: &FunctionSsa, v: ValueId) -> bool {
    let idx = v as usize;
    let Some(inst) = func.insts.get(idx) else {
        return false;
    };
    !func.f32_values.get(idx).copied().unwrap_or(false) && !produces_fp_result(inst)
}

/// Per-function solver state.
struct FuncState {
    block_exec: Vec<bool>,
    edge_exec: BTreeSet<(BlockId, BlockId)>,
    values: Vec<LatVal>,
    value_widens: Vec<u8>,
    param_vals: Vec<LatVal>,
    param_widens: Vec<u8>,
    ret_val: LatVal,
    ret_widens: u8,
    purity: Purity,
    /// `ValueId` -> owning `BlockId`.
    inst_block: Vec<BlockId>,
    /// Intra-function def-use edges (`v` -> instructions that read `v`).
    val_users: Vec<Vec<ValueId>>,
    /// Blocks whose terminator reads `v`.
    term_users: Vec<Vec<BlockId>>,
    /// `param_idx` -> `Inst::ParamRef` instructions reading that parameter.
    param_refs: Vec<Vec<ValueId>>,
    /// Call sites in other functions whose result depends on this function's
    /// return value: `(caller_idx, call_val_id)`.
    ret_dependents: Vec<(usize, ValueId)>,
    /// Call sites whose caller purity depends on this function's purity.
    purity_dependents: Vec<usize>,
    /// Call sites in this function that were folded by opportunistic CTFE.
    ctfe_folded: BTreeSet<ValueId>,
    /// Bitmask of parameters read via `ParamRef { kind: LoadKind::I64 }`.
    raw_i64_params: u64,
    /// `Inst::ImmData` values that carry an external data relocation (not an
    /// in-unit data-segment offset).
    extern_data_vals: BTreeSet<ValueId>,
    /// True if all callers of this function are visible in `funcs`.
    closed_callers: bool,
    /// True if this function cannot be preempted at link/load time.
    non_interposable: bool,
}

impl FuncState {
    fn new(
        func: &FunctionSsa,
        closed_callers: bool,
        non_interposable: bool,
    ) -> Self {
        let n_insts = func.insts.len();
        let n_blocks = func.blocks.len();
        let mut inst_block = vec![0u32; n_insts];
        let mut val_users: Vec<Vec<ValueId>> = vec![Vec::new(); n_insts];
        let mut term_users: Vec<Vec<BlockId>> = vec![Vec::new(); n_insts];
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
                    if (op as usize) < n_insts {
                        val_users[op as usize].push(v);
                    }
                });
            }
            b.terminator.for_each_operand(|op| {
                if (op as usize) < n_insts {
                    term_users[op as usize].push(bid);
                }
            });
        }

        let initial_param = if closed_callers {
            LatVal::Top
        } else {
            LatVal::Bottom
        };
        let initial_purity = if func.fenv_access || func.is_naked || !non_interposable {
            Purity::Impure
        } else {
            Purity::Pure
        };

        let extern_data_vals: BTreeSet<ValueId> =
            func.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();

        Self {
            block_exec: vec![false; n_blocks],
            edge_exec: BTreeSet::new(),
            values: vec![LatVal::Top; n_insts],
            value_widens: vec![0; n_insts],
            param_vals: vec![initial_param; func.n_params],
            param_widens: vec![0; func.n_params],
            ret_val: LatVal::Top,
            ret_widens: 0,
            purity: initial_purity,
            inst_block,
            val_users,
            term_users,
            param_refs,
            ret_dependents: Vec::new(),
            purity_dependents: Vec::new(),
            ctfe_folded: BTreeSet::new(),
            raw_i64_params,
            extern_data_vals,
            closed_callers,
            non_interposable,
        }
    }
}

struct Solver<'a> {
    funcs: &'a [FunctionSsa],
    ent_pc_to_idx: BTreeMap<usize, usize>,
    states: Vec<FuncState>,
    cfg_worklist: Vec<(usize, BlockId)>,
    ssa_worklist: Vec<(usize, ValueId)>,
    ctfe_cache: BTreeMap<(usize, Vec<i64>), Option<i64>>,
    ctfe_calls_used: usize,
    data: &'a [u8],
    const_data: ConstData<'a>,
    mutable_ranges: Vec<(usize, usize)>,
    target: Target,
}

impl<'a> Solver<'a> {
    fn new(funcs: &'a [FunctionSsa], program: &'a Program, target: Target) -> Self {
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

        // Mutable global data ranges for CTFE read protection.
        let mut mutable_ranges = Vec::new();
        for s in &program.symbols {
            if s.class == Token::Glo as i64
                && s.defined_here
                && !s.storage_is_const
                && !s.is_constexpr
                && !s.is_compound_literal
                && !s.is_thread_local
                && !s.is_alias
            {
                let start = s.val.max(0) as usize;
                let size = s.data_byte_size.max(s.reserved_data_bytes).max(0) as usize;
                if size > 0 && start + size <= program.data.len() {
                    mutable_ranges.push((start, start + size));
                }
            }
        }
        // Reject CTFE reads of relocated slots in `program.data`, which hold
        // unpatched raw offsets rather than runtime addresses.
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

        let mut states = Vec::with_capacity(funcs.len());
        let mut cfg_worklist = Vec::new();
        for (fi, f) in funcs.iter().enumerate() {
            let closed = f.is_internal
                && !f.is_variadic
                && !f.is_naked
                && !escaping.contains(&f.ent_pc);
            let non_interposable = f.is_internal || !interposable.contains(&f.ent_pc);
            let st = FuncState::new(f, closed, non_interposable);
            states.push(st);
            if !closed && !f.blocks.is_empty() {
                cfg_worklist.push((fi, 0));
            }
        }

        Self {
            funcs,
            ent_pc_to_idx,
            states,
            cfg_worklist,
            ssa_worklist: Vec::new(),
            ctfe_cache: BTreeMap::new(),
            ctfe_calls_used: 0,
            data: &program.data,
            const_data: ConstData::build(program),
            mutable_ranges,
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
                let users = self.states[fi].val_users[v as usize].clone();
                for u in users {
                    let ub = self.states[fi].inst_block[u as usize];
                    if self.states[fi].block_exec[ub as usize] {
                        self.visit_inst(fi, u);
                    }
                }
                let tusers = self.states[fi].term_users[v as usize].clone();
                for bid in tusers {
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
                // Re-evaluate phis in `to` now that a new incoming edge is live.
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
        let old = self.states[fi].values[vi];
        let mut widens = self.states[fi].value_widens[vi];
        let joined = old.join(new_val, &mut widens);
        self.states[fi].value_widens[vi] = widens;
        if joined != old {
            self.states[fi].values[vi] = joined;
            self.ssa_worklist.push((fi, v));
        }
    }

    fn worsen_purity(&mut self, fi: usize, p: Purity) {
        let old = self.states[fi].purity;
        let next = old.join(p);
        if next != old {
            self.states[fi].purity = next;
            let deps = self.states[fi].purity_dependents.clone();
            for caller in deps {
                self.worsen_purity(caller, next);
            }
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
            let refs = self.states[callee].param_refs[idx].clone();
            for rv in refs {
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
            let deps = self.states[fi].ret_dependents.clone();
            for (caller, call_v) in deps {
                let cb = self.states[caller].inst_block[call_v as usize];
                if self.states[caller].block_exec[cb as usize] {
                    self.visit_inst(caller, call_v);
                }
            }
        }
    }

    fn try_ctfe(&mut self, callee_idx: usize, args: &[i64]) -> Option<i64> {
        let callee = &self.funcs[callee_idx];
        if callee.fenv_access
            || callee.is_naked
            || callee.is_variadic
            || !self.states[callee_idx].non_interposable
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
        };
        let res = vm::run_ctfe_call(
            self.funcs,
            self.data,
            callee.ent_pc,
            args,
            self.target,
            &cfg,
        )
        .ok();
        self.ctfe_cache.insert(key, res);
        res
    }

    fn visit_inst(&mut self, fi: usize, v: ValueId) {
        let func = &self.funcs[fi];
        let inst = &func.insts[v as usize];

        // Track purity effects of this executable instruction.
        match inst {
            Inst::Store { .. }
            | Inst::StoreIndexed { .. }
            | Inst::SegStore { .. }
            | Inst::CallExt { .. }
            | Inst::CallIndirect { .. }
            | Inst::InlineAsm { .. }
            | Inst::TlsAddr(_)
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. }
            | Inst::AtomicLoad { .. }
            | Inst::AtomicStore { .. } => {
                self.worsen_purity(fi, Purity::Impure);
            }
            Inst::Load { volatile: true, .. }
            | Inst::LoadLocal { volatile: true, .. }
            | Inst::StoreLocal { volatile: true, .. }
            | Inst::SegLoad { volatile: true, .. } => {
                self.worsen_purity(fi, Purity::Impure);
            }
            Inst::Load { .. } | Inst::LoadIndexed { .. } | Inst::SegLoad { .. } => {
                self.worsen_purity(fi, Purity::ReadConstOnly);
            }
            _ => {}
        }

        if !is_int_value(func, v) {
            self.update_value(fi, v, LatVal::Bottom);
            return;
        }

        let val = match inst {
            Inst::Imm(k) => LatVal::Int(*k),
            Inst::ImmData(off) => {
                if self.states[fi].extern_data_vals.contains(&v) {
                    LatVal::Bottom
                } else {
                    LatVal::Addr(AddrConst::Data {
                        base: *off,
                        disp: 0,
                    })
                }
            }
            Inst::ImmCode(pc) => LatVal::Addr(AddrConst::Code(*pc)),
            Inst::ImmExtCode(binding) => LatVal::Addr(AddrConst::Import(*binding)),
            Inst::Undef => LatVal::Top,
            Inst::Load {
                addr,
                disp,
                kind,
                volatile: false,
                ..
            } => {
                let av = self.states[fi].values[*addr as usize];
                match (av, int_load_width(*kind)) {
                    (LatVal::Top, _) => LatVal::Top,
                    (LatVal::Addr(AddrConst::Data { base, disp: d }), Some(w)) => {
                        let off = base.wrapping_add(d).wrapping_add(i64::from(*disp));
                        match self.const_data.read(off, w) {
                            Some(ConstValue::Bytes(raw)) => {
                                LatVal::Int(extend_const_bytes(raw, *kind))
                            }
                            Some(ConstValue::Addr(a)) => LatVal::Addr(a),
                            None => LatVal::Bottom,
                        }
                    }
                    _ => LatVal::Bottom,
                }
            }
            Inst::LoadIndexed {
                base,
                index,
                index_ext,
                scale,
                kind,
                ..
            } => {
                let bv = self.states[fi].values[*base as usize];
                let iv = self.states[fi].values[*index as usize];
                match (bv, iv, int_load_width(*kind)) {
                    (LatVal::Top, _, _) | (_, LatVal::Top, _) => LatVal::Top,
                    (
                        LatVal::Addr(AddrConst::Data { base: b, disp: d }),
                        LatVal::Int(idx),
                        Some(w),
                    ) => {
                        let scaled = eval_index_ext(idx, *index_ext).wrapping_mul(i64::from(*scale));
                        let off = b.wrapping_add(d).wrapping_add(scaled);
                        match self.const_data.read(off, w) {
                            Some(ConstValue::Bytes(raw)) => {
                                LatVal::Int(extend_const_bytes(raw, *kind))
                            }
                            Some(ConstValue::Addr(a)) => LatVal::Addr(a),
                            None => LatVal::Bottom,
                        }
                    }
                    _ => LatVal::Bottom,
                }
            }
            Inst::ParamRef { idx, kind } => {
                let p = self.states[fi]
                    .param_vals
                    .get(*idx as usize)
                    .copied()
                    .unwrap_or(LatVal::Bottom);
                match p {
                    LatVal::Int(k) => narrow_to_kind(k, *kind)
                        .map_or(LatVal::Bottom, LatVal::Int),
                    other => other,
                }
            }
            Inst::Copy { value, is_fp: false } => self.states[fi].values[*value as usize],
            Inst::Neg(x) => match self.states[fi].values[*x as usize] {
                LatVal::Top => LatVal::Top,
                LatVal::Int(k) => LatVal::Int(k.wrapping_neg()),
                _ => LatVal::Bottom,
            },
            Inst::Extend { value, kind, .. } => match self.states[fi].values[*value as usize] {
                LatVal::Top => LatVal::Top,
                LatVal::Int(k) => narrow_to_kind(k, *kind)
                    .map_or(LatVal::Bottom, LatVal::Int),
                LatVal::Bounded(r, kb) => {
                    let nr = if range_fits_kind(r, *kind) {
                        r
                    } else {
                        UNIVERSE
                    };
                    LatVal::from_product(nr, kb.extend_kind(*kind))
                }
                LatVal::Bottom => LatVal::from_product(UNIVERSE, KnownBits::UNKNOWN.extend_kind(*kind)),
                LatVal::Addr(_) => LatVal::Bottom,
            },
            Inst::Bswap { value, width } => match self.states[fi].values[*value as usize] {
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
                _ => LatVal::Bottom,
            },
            Inst::BitCount { op, value, width } => match self.states[fi].values[*value as usize] {
                LatVal::Top => LatVal::Top,
                LatVal::Int(k) => LatVal::Int(eval::eval_bit_count(*op, k, *width)),
                _ => LatVal::Bottom,
            },
            Inst::Binop { op, lhs, rhs } => {
                let lv = self.states[fi].values[*lhs as usize];
                let rv = self.states[fi].values[*rhs as usize];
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
                    _ => eval_range_compare(*op, lv, rv)
                        .or_else(|| eval_known_bits_binop(*op, lv, rv))
                        .unwrap_or(LatVal::Bottom),
                }
            }
            Inst::BinopI { op, lhs, rhs_imm } => {
                let lv = self.states[fi].values[*lhs as usize];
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
                    _ => eval_range_compare(*op, lv, LatVal::Int(*rhs_imm))
                        .or_else(|| eval_known_bits_binop(*op, lv, LatVal::Int(*rhs_imm)))
                        .unwrap_or(LatVal::Bottom),
                }
            }
            Inst::Select { cond, a, b, .. } => match self.states[fi].values[*cond as usize] {
                LatVal::Top => LatVal::Top,
                LatVal::Int(0) => self.states[fi].values[*b as usize],
                v if v.is_definitely_nonzero() => self.states[fi].values[*a as usize],
                _ => {
                    let mut w = 0;
                    self.states[fi].values[*a as usize]
                        .join(self.states[fi].values[*b as usize], &mut w)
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
                            self.states[fi].values[val_id as usize]
                        };
                        acc = acc.join(iv, &mut w);
                    }
                }
                acc
            }
            Inst::Call { target_pc, call } => {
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
                    self.worsen_purity(fi, Purity::Impure);
                    self.update_value(fi, v, LatVal::Bottom);
                    return;
                };
                if !self.states[callee_idx].purity_dependents.contains(&fi) {
                    self.states[callee_idx].purity_dependents.push(fi);
                }

                let simple_int_call = !*fp_return
                    && ret_agg.is_none()
                    && *ret_slot_local == 0
                    && fp_arg_mask.is_empty()
                    && arg_aggs.iter().all(|a| a.is_none());

                // Opportunistic CTFE: if all arguments are constant integers or
                // pointers into constant data, evaluate this specific call site
                // in the pure VM sandbox.
                if simple_int_call {
                    let mut const_args = Vec::with_capacity(args.len());
                    let mut all_const = true;
                    for &a in args {
                        if a == NO_VALUE {
                            all_const = false;
                            break;
                        }
                        match self.states[fi].values[a as usize] {
                            LatVal::Int(k) => const_args.push(k),
                            LatVal::Addr(AddrConst::Data { base, disp }) => {
                                let off = base.wrapping_add(disp);
                                if self.const_data.contains_offset(off) {
                                    const_args.push(off);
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
                    if all_const && let Some(res) = self.try_ctfe(callee_idx, &const_args) {
                        self.states[fi].ctfe_folded.insert(v);
                        self.update_value(fi, v, LatVal::Int(res));
                        return;
                    }
                }

                // Not CTFE-folded: propagate through the standard IPSCCP
                // call-graph summary.
                self.states[fi].ctfe_folded.remove(&v);
                let cp = self.states[callee_idx].purity;
                self.worsen_purity(fi, cp);

                if !self.funcs[callee_idx].blocks.is_empty()
                    && !self.states[callee_idx].block_exec[0]
                {
                    self.cfg_worklist.push((callee_idx, 0));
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
                            // System V / AAPCS64 leave the upper 32 bits of a
                            // narrow argument unspecified; keep the known low
                            // 32 bits so `& 0xFFFFFFFF` / `Extend(I32)` still
                            // fold to the exact 32-bit constant.
                            let kb = self.states[fi].values[a as usize].known_bits();
                            let low_kb = KnownBits {
                                zero: kb.zero & 0xFFFF_FFFF,
                                one: kb.one & 0xFFFF_FFFF,
                            };
                            LatVal::from_product(UNIVERSE, low_kb)
                        } else {
                            self.states[fi].values[a as usize]
                        };
                        self.update_param(callee_idx, pi, av);
                    }
                }

                if !self.states[callee_idx].ret_dependents.contains(&(fi, v)) {
                    self.states[callee_idx].ret_dependents.push((fi, v));
                }
                if simple_int_call && self.states[callee_idx].non_interposable {
                    self.states[callee_idx].ret_val
                } else {
                    LatVal::Bottom
                }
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
                    self.states[fi].values[cond as usize]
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
                    self.states[fi].values[cond as usize]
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
                        self.states[fi].values[v as usize]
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
                    self.states[fi].values[idx as usize]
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
                self.worsen_purity(fi, Purity::Impure);
                let targets = self.funcs[fi].jump_tables[table as usize].clone();
                for t in targets {
                    self.mark_edge(fi, bid, t);
                }
            }
            Terminator::GotoIndirect { .. } => {
                let targets = self.funcs[fi].computed_goto_targets.clone();
                for t in targets {
                    self.mark_edge(fi, bid, t);
                }
            }
            Terminator::TailExt(_) => {
                self.worsen_purity(fi, Purity::Impure);
            }
            Terminator::Unreachable => {}
        }
    }
}

/// Evaluate a comparison when at least one operand is a `Range` and the
/// result is settled for every value in the range(s).
fn eval_range_compare(op: BinOp, lhs: LatVal, rhs: LatVal) -> Option<LatVal> {
    let (lr, rr) = (lhs.as_range()?, rhs.as_range()?);
    let (llo, lhi) = lr.bounds();
    let (rlo, rhi) = rr.bounds();
    let ans = match op {
        BinOp::Eq => {
            if lhi < rlo || rhi < llo {
                Some(0)
            } else {
                None
            }
        }
        BinOp::Ne => {
            if lhi < rlo || rhi < llo {
                Some(1)
            } else {
                None
            }
        }
        BinOp::Lt => {
            if lhi < rlo {
                Some(1)
            } else if llo >= rhi {
                Some(0)
            } else {
                None
            }
        }
        BinOp::Le => {
            if lhi <= rlo {
                Some(1)
            } else if llo > rhi {
                Some(0)
            } else {
                None
            }
        }
        BinOp::Gt => {
            if llo > rhi {
                Some(1)
            } else if lhi <= rlo {
                Some(0)
            } else {
                None
            }
        }
        BinOp::Ge => {
            if llo >= rhi {
                Some(1)
            } else if lhi < rlo {
                Some(0)
            } else {
                None
            }
        }
        _ => None,
    };
    ans.map(LatVal::Int)
}

/// Bitwise transfer function over `KnownBits`. Collapses to `LatVal::Int`
/// whenever all 64 bits become known (e.g. `(x << 3) & 7 == 0`).
fn eval_known_bits_binop(op: BinOp, lhs: LatVal, rhs: LatVal) -> Option<LatVal> {
    let lk = lhs.known_bits();
    let rk = rhs.known_bits();
    match op {
        BinOp::And => {
            let kb = lk.bit_and(rk);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Or => {
            let kb = lk.bit_or(rk);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Xor => {
            let kb = lk.bit_xor(rk);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Shl => {
            let LatVal::Int(k) = rhs else {
                return None;
            };
            if !(0..64).contains(&k) {
                return None;
            }
            let kb = lk.shl_const(k as u32);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Shru => {
            let LatVal::Int(k) = rhs else {
                return None;
            };
            if !(0..64).contains(&k) {
                return None;
            }
            let kb = lk.shru_const(k as u32);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Shr => {
            let LatVal::Int(k) = rhs else {
                return None;
            };
            if !(0..64).contains(&k) {
                return None;
            }
            let kb = lk.shr_const(k as u32);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Eq => lk.known_ne(rk).then_some(LatVal::Int(0)),
        BinOp::Ne => lk.known_ne(rk).then_some(LatVal::Int(1)),
        _ => None,
    }
}

/// Result of running IPSCCP + opportunistic CTFE to a fixed point.
pub(crate) struct IpsccpResult {
    /// Settled entry parameter ranges for closed-caller internal functions,
    /// keyed by `ent_pc`.
    pub param_ranges: BTreeMap<usize, Vec<Range>>,
    /// Number of instructions or branches rewritten.
    pub rewrites: usize,
}

/// Run IPSCCP + purity lattice + opportunistic CTFE to a fixed point over
/// `funcs`, then materialize constant values, folded calls, and settled
/// conditional branches in place.
pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    program: &Program,
    target: Target,
) -> IpsccpResult {
    let states = {
        let mut solver = Solver::new(funcs, program, target);
        solver.run();
        solver.states
    };

    let mut rewrites = 0usize;
    let mut param_ranges: BTreeMap<usize, Vec<Range>> = BTreeMap::new();

    for (fi, func) in funcs.iter_mut().enumerate() {
        let st = &states[fi];
        if st.closed_callers && !st.param_vals.is_empty() {
            let ranges: Vec<Range> = st
                .param_vals
                .iter()
                .map(|v| v.as_range().unwrap_or(UNIVERSE))
                .collect();
            if ranges.iter().any(|r| !r.is_universe()) {
                param_ranges.insert(func.ent_pc, ranges);
            }
        }

        // Only rewrite functions that were actually reached; unreached internal
        // functions will be dropped by static DCE.
        if st.block_exec.is_empty() || !st.block_exec[0] {
            continue;
        }

        let mut const_ret_calls: Vec<(ValueId, i64)> = Vec::new();
        for bi in 0..func.blocks.len() {
            if !st.block_exec[bi] {
                continue;
            }
            let range = func.blocks[bi].inst_range.clone();
            for v in range {
                let vi = v as usize;
                let LatVal::Int(k) = st.values[vi] else {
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
                        // Replace a call with `Imm(k)` only if it was
                        // opportunistically evaluated via pure CTFE. For a
                        // side-effectful call whose return value is a known
                        // constant, keep the call and replace its uses below.
                        if st.ctfe_folded.contains(&v) {
                            true
                        } else {
                            if !st.val_users[vi].is_empty() || !st.term_users[vi].is_empty() {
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
                    | Inst::Neg(_)
                    | Inst::Extend { .. }
                    | Inst::Bswap { .. }
                    | Inst::BitCount { .. }
                    | Inst::Select { .. }
                    | Inst::Copy { is_fp: false, .. } => true,
                    _ => false,
                };
                if can_replace {
                    func.insts[vi] = Inst::Imm(k);
                    rewrites += 1;
                }
            }

            // Fold settled conditional terminators and drop the dead edge from
            // the skipped successor's phi nodes so SSA stays verified.
            let folded = match func.blocks[bi].terminator {
                Terminator::Bz {
                    cond,
                    target,
                    fall_through,
                } if cond != NO_VALUE => match st.values[cond as usize] {
                    LatVal::Int(0) => Some((target, fall_through)),
                    v if v.is_definitely_nonzero() => Some((fall_through, target)),
                    _ => None,
                },
                Terminator::Bnz {
                    cond,
                    target,
                    fall_through,
                } if cond != NO_VALUE => match st.values[cond as usize] {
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

        // Materialize `Imm(k)` after each constant-returning impure call and
        // redirect all uses of the call's return value to the immediate while
        // preserving the call's side effects.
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
    }

    IpsccpResult {
        param_ranges,
        rewrites,
    }
}
