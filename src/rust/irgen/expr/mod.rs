//! Per-function Rust HIR -> SSA lowering onto `badc`'s `SsaBuilder`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::hash::HashSet;

use crate::badc_codegen::ir::{
    ArgWidths, AsmBlock, AsmConstraint, AsmOperand, AsmSeg, BinOp, BlockId, FpCastKind, FpMask,
    FunctionSsa, InstSrc, LoadKind, MemOrder, OwnedParam, StoreKind, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::{ArgAgg, ArgPlacement, plan_param_regs_aggs};

use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::abi::RustReturnAbi;
use super::context::FnContext;
use super::int128::*;
use super::unwind::Landings;
use super::{
    AbiSig, CSig, ModuleIrGen, VTABLE_ALIGN, load_int, load_kind_for, register_int, store_int,
    store_kind_for,
};

mod atomic;
mod control;
mod coroutine;
mod ops;
mod simd;
mod variant;
use control::{ControlTarget, Returns};
use variant::FieldValue;
pub(super) use variant::{Test, switch_key};

#[derive(Debug, Clone, Copy)]
pub(super) enum IrVal {
    Void,
    Scalar(ValueId),
    /// The address of the value, which has the alignment of its type.
    Addr(ValueId),
    /// One that can lack it.
    Unaligned(ValueId),
}

impl IrVal {
    /// The value at `addr`, a part of something packed or not.
    pub(super) fn at(addr: ValueId, is_packed: bool) -> Self {
        match is_packed {
            true => Self::Unaligned(addr),
            false => Self::Addr(addr),
        }
    }

    /// The alignment that an access to a part of the value states: 0 for that of its type.
    fn stated_align(self) -> u8 {
        matches!(self, Self::Unaligned(_)).into()
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum AggDst {
    FreshSlot(i64),
    FreshAddr(ValueId),
    AsyncStateOffset(i64),
}

/// A scope at whose end the storage of its slots ends.
struct OpenScope {
    slots: Vec<i64>,
    /// How many jumps there were before it.
    before: u32,
}

impl OpenScope {
    fn new(before: u32) -> Self {
        let slots = Vec::new();
        Self { slots, before }
    }
}

/// What a place behind a pointer is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    /// To read or write the value.
    Value,
    /// To make a reference to something with this alignment.
    Reference(u64),
    /// Only the address counts.
    Address,
}

pub(super) struct FnIrGen<'a, 'b> {
    pub(super) m: &'a mut FnContext<'b>,
    pub(super) f: &'a HirFn,
    pub(super) b: SsaBuilder,
    pub(super) local_slots: Vec<i64>,
    /// The state, if the function resumes a coroutine.
    pub(super) state: Option<State>,
    pub(super) ret_out_slot: Option<i64>,
    /// That of `result_memory`.
    result_slot: Option<i64>,
    abi: Arc<AbiSig>,
    pub(super) ret_ty: TypeId,
    targets: BTreeMap<LabelId, ControlTarget>,
    returns: Returns,
    pub(super) terminated: bool,
    pub(super) overflow_checks: bool,
    /// What the place that is evaluated is for.
    access: Access,
    scopes: Vec<OpenScope>,
    /// How many jumps there were that drop something.
    jumps: u32,
    /// The slots in the open scopes.
    open: HashSet<i64>,
    /// Those whose storage ends nowhere yet.
    endless: Vec<i64>,
    /// The place of the current expression.
    pub(super) span: Span,
    pub(super) landings: Landings,
}

/// The code of a naked function, which has no other body.
fn code_of_naked(f: &HirFn) -> Option<&str> {
    match &f.body.tail.as_ref()?.kind {
        HirExprKind::NakedAsm(na) => Some(na.template.as_str()),
        _ => None,
    }
}

pub(super) fn lower_fn(m: &mut FnContext<'_>, f: &HirFn) -> FunctionSsa {
    let ent_pc = m.entry_of(f.id);
    let abi = m.signature_of(f);

    if let Some(asm_text) = code_of_naked(f) {
        let mut b =
            SsaBuilder::with_movable_slots(ent_pc, abi.params.len(), f.head.call.is_variadic, 0);
        b.set_conv(abi.conv);
        b.set_name(f.symbol());
        let _ = b.inline_asm(
            alloc::boxed::Box::new(AsmBlock {
                template: asm_text.as_bytes().to_vec(),
                operands: Vec::new(),
                clobber_regs: 0,
                clobber_fp_regs: 0,
                late_clobbers: (0, 0),
                clobber_memory: true,
                basic: true,
                volatile: true,
            }),
            Vec::new(),
        );
        b.return_none();
        b.set_end_pc(ent_pc + 1);
        let mut ssa = b.finish();
        ssa.is_naked = true;
        return ssa;
    }

    let is_variadic = f.head.call.is_variadic;
    let mut b = SsaBuilder::with_movable_slots(ent_pc, abi.params.len(), is_variadic, 0);
    b.set_conv(abi.conv);
    b.set_name(f.symbol());
    b.set_param_widths(abi.widths);
    let is_int_only = is_variadic && m.target.abi_for(abi.conv).variadic_int_only;
    for (i, ap) in abi.params.iter().enumerate() {
        if ap.is_fp && !is_int_only {
            b.mark_param_fp(i);
        }
    }
    if let Some(desc) = abi.ret_abi.agg_desc() {
        let idx = b.intern_agg_desc(desc.clone());
        b.set_ret_agg(idx);
    }
    if abi.ret_abi.is_indirect() {
        let slot = b.alloc_synthetic_local();
        b.set_indirect_result_slot(slot);
    }
    b.set_ret_is_fp(abi.ret_is_fp);
    if let Some(tag) = abi.ret_c5_tag {
        b.set_ret_type_tag(tag, m.target);
    }
    let _ = b.alloca_init(0);

    let places = f.async_meta.as_ref();
    let places = places.map(|meta| StatePlaces::of(&m.hir.types, f, meta));
    let in_state = |id| places.as_ref().is_some_and(|p| p.local(id).is_some());
    let mut local_slots = Vec::with_capacity(f.locals.len());
    for loc in &f.locals {
        if in_state(loc.id) || m.hir.types.is_zero_sized(loc.ty) {
            local_slots.push(0);
        } else if m.hir.types.is_aggregate(loc.ty) {
            local_slots.push(alloc_object(&mut b, m, loc.ty));
        } else {
            local_slots.push(b.alloc_synthetic_local());
        }
    }

    let locals = f.locals.iter().zip(&local_slots);
    let variables =
        locals.filter(|(l, slot)| matches!(l.name, LocalName::Source(_)) && **slot != 0);
    b.set_unshared(variables.map(|(_, slot)| *slot).collect());

    let shift = usize::from(abi.ret_abi.is_out_ptr());
    let ret_out_slot = if abi.ret_abi.is_out_ptr() {
        b.set_result_param();
        Some(b.alloc_synthetic_local())
    } else {
        None
    };

    let mut param_agg_indices: Vec<Option<u32>> = vec![None; abi.params.len()];
    let mut param_local_slots: Vec<i64> = vec![0; abi.params.len()];
    let mut arg_aggs_for_plan: Vec<Option<ArgAgg>> = vec![None; abi.params.len()];
    let mut non_zst_params: Vec<(LocalId, TypeId, usize)> = Vec::new();
    let mut abi_idx = shift;
    for &(lid, pty) in &f.params {
        if m.hir.types.is_zero_sized(pty) {
            continue;
        }
        let pslot = local_slots[lid.0 as usize];
        if let Some(desc) = &abi.param_agg_descs[abi_idx] {
            arg_aggs_for_plan[abi_idx] = Some(ArgAgg::new(desc, m.target.abi_for(abi.conv)));
            param_agg_indices[abi_idx] = Some(b.intern_agg_desc(desc.clone()));
            param_local_slots[abi_idx] = pslot;
        }
        non_zst_params.push((lid, pty, abi_idx));
        abi_idx += 1;
    }
    if param_agg_indices.iter().any(Option::is_some) {
        b.set_param_aggs(param_agg_indices.clone(), param_local_slots);
    }

    let plan = plan_param_regs_aggs(
        abi.params.len(),
        &abi.fp_mask,
        m.target.abi_for(abi.conv),
        &arg_aggs_for_plan,
        abi.widths,
    );
    let mut incoming: Vec<Option<ValueId>> = Vec::with_capacity(abi.params.len());
    for (i, ap) in abi.params.iter().enumerate() {
        if param_agg_indices[i].is_some() {
            incoming.push(None);
            continue;
        }
        let val = match plan.placements.get(i) {
            // The prologue has saved the registers in the slots of the parameters.
            _ if is_variadic => {
                let v = b.load_local(2 + i as i64, ap.load);
                if ap.is_f32 { b.mark_f32(v) } else { v }
            }
            _ if m.target.is_wasm() => {
                let v = b.param_ref(i as u32, ap.load);
                if ap.is_f32 { b.mark_f32(v) } else { v }
            }
            Some(ArgPlacement::IntReg(_)) => {
                let rk = match ap.load {
                    k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                    _ => LoadKind::I64,
                };
                b.param_ref(i as u32, rk)
            }
            Some(ArgPlacement::FpReg(_)) => {
                let v = b.param_ref(i as u32, ap.load);
                if ap.is_f32 { b.mark_f32(v) } else { v }
            }
            _ => {
                let v = b.load_local(2 + i as i64, ap.load);
                if ap.is_f32 { b.mark_f32(v) } else { v }
            }
        };
        incoming.push(Some(val));
    }

    if let Some(ro_slot) = ret_out_slot
        && let Some(val) = incoming[0]
    {
        b.store_local(ro_slot, val, abi.params[0].store);
    }
    for (lid, pty, aidx) in non_zst_params {
        if param_agg_indices[aidx].is_some() {
            continue;
        }
        let val = incoming[aidx].expect("incoming param");
        let slot = local_slots[lid.0 as usize];
        let abi_pty = m.hir.types.unwrap_transparent_abi(pty);
        if m.hir.types.is_aggregate(pty) {
            let dst = b.local_addr(slot);
            if !m.hir.types.is_aggregate(abi_pty) {
                b.store(dst, val, abi.params[aidx].store);
            } else {
                let sz = m.hir.types.size_of(pty) as i64;
                let al = m.hir.types.align_of(pty).max(1) as u32;
                // The caller gives its memory away, which `owned_params` uses in place. One
                // of another compiler may give it less alignment than the type has.
                let any_caller = f.head.call.abi.is_c();
                if !any_caller || i64::from(al) <= m.target.by_reference_align(abi.conv) {
                    b.add_owned_param(OwnedParam {
                        base: slot,
                        cells: (sz + 7) / 8,
                        cell: 2 + aidx as i64,
                        align: if al < 8 { al as u8 } else { 0 },
                    });
                }
                b.mcpy(dst, val, sz, al);
            }
        } else {
            b.store_local(slot, val, abi.params[aidx].store);
        }
    }

    if m.debug_info {
        let mut variables = Vec::new();
        for (loc, &slot) in f.locals.iter().zip(&local_slots) {
            let LocalName::Source(name) = &loc.name else {
                continue;
            };
            if slot == 0 || m.hir.types.is_zero_sized(loc.ty) {
                continue;
            }
            let ot = m.dwarf.object_type(&m.hir.types, loc.ty);
            let name = names::written(name);
            let mut v = ot.variable(ent_pc, name, slot, loc.is_param);
            if let Some((file, at)) = m.place(loc.span) {
                (v.decl_file, v.decl_line) = (file, at.line);
            }
            variables.push(v);
        }
        m.variables.append(&mut variables);
    }

    let mut state = None;
    let mut async_start_and_poison = None;
    if let (Some(meta), Some(places)) = (&f.async_meta, places) {
        let self_slot = local_slots[meta.self_local.0 as usize];
        let self_pty = f.locals[meta.self_local.0 as usize].ty;
        let address = load_int(m.hir.types.word().unsigned());
        let sp = if m.hir.types.is_aggregate(self_pty) {
            let a = b.local_addr(self_slot);
            b.load(a, address)
        } else {
            b.load_local(self_slot, address)
        };
        let bb_start = b.new_block();
        let bb_poison = b.new_block();
        let polls = meta.await_points.iter().map(|_| b.new_block());
        let polls: Vec<BlockId> = polls.collect();
        let number = b.load(sp, load_int(places.number));
        let running = meta.running();
        let waits = b.binop_imm(BinOp::Ult, number, running);
        let bb_disp = b.new_block();
        b.branch_zero(waits, bb_poison, bb_disp);
        b.switch_to(bb_disp);
        // If a panic leaves the coroutine, this is its last state.
        let running = b.imm(running);
        b.store(sp, running, store_int(places.number));
        match polls.is_empty() {
            true => b.jmp(bb_start),
            false => b.jump_table(number, [&[bb_start], &polls[..]].concat()),
        }
        async_start_and_poison = Some((bb_start, bb_poison, number));
        state = Some(State {
            at: sp,
            places,
            polls,
        });
    }

    let overflow_checks = m.hir.overflow_checked.contains(&f.id);
    let mut ir = FnIrGen {
        m,
        f,
        b,
        local_slots,
        state,
        ret_out_slot,
        result_slot: None,
        abi,
        ret_ty: f.ret,
        targets: BTreeMap::new(),
        returns: Returns::default(),
        terminated: false,
        overflow_checks,
        access: Access::Value,
        scopes: vec![OpenScope::new(0)],
        jumps: 0,
        open: HashSet::default(),
        endless: Vec::new(),
        span: f.span,
        landings: Landings::default(),
    };

    ir.set_src(f.span);
    if let Some((bb_start, bb_poison, number)) = async_start_and_poison
        && let Some(meta) = &f.async_meta
    {
        ir.b.switch_to(bb_poison);
        let has_panicked = ir.b.binop_imm(BinOp::Eq, number, meta.running());
        ir.trap_if(has_panicked, Check::AsyncPanicked, &[]);
        ir.fail(Check::AsyncResumed, &[]);
        ir.terminated = false;
        ir.b.switch_to(bb_start);
        ir.emit_cancel(None, &meta.unresumed);
    }
    ir.return_block(&f.body);
    ir.emit_returns();
    ir.emit_landings();
    ir.b.close_dead_blocks();
    ir.b.place_region_members();
    ir.b.set_end_pc(ent_pc + 1);
    ir.b.finish()
}

/// The state of the coroutine that a function resumes.
pub(super) struct State {
    /// Its address.
    pub(super) at: ValueId,
    pub(super) places: StatePlaces,
    /// Where the function goes on, by the places where the coroutine waits.
    pub(super) polls: Vec<BlockId>,
}

/// Where the state of a coroutine has what it keeps.
pub(super) struct StatePlaces {
    /// The type of the number at its beginning.
    pub(super) number: FixedInt,
    /// By the variables, `None` for those outside of the state.
    locals: Vec<Option<u64>>,
    /// The places of the futures, by where it waits for them.
    pub(super) awaited: Vec<i64>,
}

impl StatePlaces {
    fn of(types: &TypeTable, f: &HirFn, meta: &HirAsyncMeta) -> Self {
        let (TypeKind::Struct(state), Some(frame)) =
            (types.get(meta.state_ty), types.frame(meta.state_ty))
        else {
            unreachable!("the state of a coroutine has a layout");
        };
        let Some(number) = types.fixed_int(state.fields[0].ty) else {
            unreachable!("the state of a coroutine begins with a number");
        };
        let mut locals = vec![None; f.locals.len()];
        let captures = meta.capture_locals.iter().map(|c| c.0);
        let captures = captures.zip(state.fields[1..].iter().map(|f| f.offset));
        let (of_kept, awaited) = frame.offsets.split_at(meta.kept.len());
        let kept = meta.kept.iter().map(|k| k.0).zip(of_kept.iter().copied());
        for (id, offset) in captures.chain(kept) {
            let i = id.0 as usize;
            let has_size = !types.is_zero_sized(f.locals[i].ty);
            locals[i] = has_size.then_some(offset);
        }
        Self {
            number,
            locals,
            awaited: awaited.iter().map(|&offset| offset as i64).collect(),
        }
    }

    fn local(&self, id: LocalId) -> Option<u64> {
        self.locals.get(id.0 as usize).copied().flatten()
    }
}

fn is_vector(types: &TypeTable, ty: TypeId) -> bool {
    matches!(types.get(ty), TypeKind::Struct(s) if s.repr.is_simd)
}

/// A slot for an aggregate of the type.
fn alloc_object(b: &mut SsaBuilder, m: &ModuleIrGen, ty: TypeId) -> i64 {
    let types = &m.hir.types;
    let (size, align) = (types.size_of(ty).max(1), types.align_of(ty).max(1));
    let slot = b.alloc_synthetic_struct(size as i64, align as i64);
    if is_vector(types, ty) && size <= u64::from(m.target.vector_register_bytes()) {
        b.add_vector_object(slot);
    }
    slot
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn types(&self) -> &TypeTable {
        &self.m.hir.types
    }

    /// The size of an address.
    pub(super) fn word(&self) -> u64 {
        self.types().word().bytes()
    }

    /// The widths of `count` arguments that are addresses or lengths.
    pub(super) fn word_widths(&self, count: usize) -> ArgWidths {
        let mut widths = ArgWidths::default();
        (0..count).for_each(|i| widths.set(i, self.word() as u32));
        widths
    }

    /// The address or the length at `at`.
    pub(super) fn load_word(&mut self, at: ValueId) -> ValueId {
        let kind = load_int(self.types().word().unsigned());
        self.b.load(at, kind)
    }

    pub(super) fn store_word(&mut self, at: ValueId, value: ValueId) {
        let kind = store_int(self.types().word().unsigned());
        self.b.store(at, value, kind);
    }

    /// The word number `index` of the vtable at `vtable`.
    pub(super) fn vtable_word(&mut self, vtable: ValueId, index: u64) -> ValueId {
        let at = self.after(vtable, index * self.word());
        self.load_word(at)
    }

    /// The address and the metadata of the wide pointer at `at`.
    pub(super) fn load_wide(&mut self, at: ValueId) -> (ValueId, ValueId) {
        let address = self.load_word(at);
        let metadata = self.after(at, self.word());
        (address, self.load_word(metadata))
    }

    pub(super) fn store_wide(&mut self, at: ValueId, address: ValueId, metadata: ValueId) {
        self.store_word(at, address);
        let at = self.after(at, self.word());
        self.store_word(at, metadata);
    }

    pub(super) fn set_src(&mut self, span: Span) {
        if span.start() == 0 && span.end() == 0 {
            return;
        }
        self.span = span;
        if !self.m.debug_info {
            return;
        }
        if let Some((file, at)) = self.m.place(span) {
            self.b.set_src(InstSrc {
                line: at.line,
                col: at.col,
                file,
                offset: span.start(),
            });
        }
    }

    /// Opens a scope: a block for its variables, or a statement for the values that its
    /// expressions pass on.
    pub(super) fn open_scope(&mut self) {
        self.scopes.push(OpenScope::new(self.jumps));
    }

    /// Closes the innermost scope, which ends the storage of its slots.
    pub(super) fn close_scope(&mut self) {
        let slots = self.take_scope();
        self.end_slots(&slots);
    }

    /// Closes the innermost scope, whose slots end at several places.
    pub(super) fn take_scope(&mut self) -> Vec<i64> {
        let Some(OpenScope { slots, before }) = self.scopes.pop() else {
            return Vec::new();
        };
        slots.iter().for_each(|slot| {
            self.open.remove(slot);
        });
        let ways = self.targets.values_mut().flat_map(ControlTarget::ways);
        let ways = ways.chain([&mut self.returns.ways]);
        ways.for_each(|w| w.leave(&slots, before));
        slots
    }

    pub(super) fn end_slots(&mut self, slots: &[i64]) {
        slots.iter().for_each(|&slot| self.end_storage(slot));
    }

    /// Notes that what is in `slot` is not used any more. Slots share memory where this is
    /// known.
    pub(super) fn end_storage(&mut self, slot: i64) {
        if !self.terminated {
            let _ = self.b.lifetime_end(slot);
        }
    }

    /// Ends the storage of the scopes that a jump to one with `depth` open scopes leaves.
    fn leave_scopes(&mut self, depth: usize) {
        for at in (depth..self.scopes.len()).rev() {
            for i in 0..self.scopes[at].slots.len() {
                self.end_storage(self.scopes[at].slots[i]);
            }
        }
    }

    /// Ends the storage where the function returns or does not go on. Nothing follows, so this
    /// only matters for slots that would end nowhere else.
    fn leave_function(&mut self) {
        for slot in core::mem::take(&mut self.endless) {
            self.end_storage(slot);
        }
    }

    /// Goes on in `block`. What follows is dead code if nothing jumps there.
    pub(super) fn enter(&mut self, block: BlockId) {
        self.terminated = !self.b.is_branch_target(block);
        if !self.terminated {
            self.b.switch_to(block);
        }
    }

    /// Ends code behind which nothing runs.
    pub(super) fn end_code(&mut self) {
        self.leave_function();
        self.b.unreachable();
        self.terminated = true;
    }

    /// Ends code that is not reached.
    pub(super) fn trap(&mut self) {
        let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.end_code();
    }

    /// Makes the innermost scope that of `slot`, unless an open one is already.
    pub(super) fn record_scope_slot(&mut self, slot: i64) {
        if slot < 0
            && self.open.insert(slot)
            && let Some(scope) = self.scopes.last_mut()
        {
            scope.slots.push(slot);
            self.endless.push(slot);
        }
    }

    /// The state of the coroutine, for code that only its function has.
    pub(super) fn state(&self) -> &State {
        self.state.as_ref().expect("the state of a coroutine")
    }

    pub(super) fn async_local_offset(&self, lid: LocalId) -> Option<u64> {
        self.state.as_ref()?.places.local(lid)
    }

    pub(super) fn local_has_storage(&self, lid: LocalId) -> bool {
        self.async_local_offset(lid).is_some() || self.local_slots[lid.0 as usize] != 0
    }

    /// The slot of a variable, or 0 without storage.
    fn slot_of(&self, id: LocalId) -> i64 {
        let slot = self.local_slots[id.0 as usize];
        // The code that a panic goes on with comes after the scopes in which it runs. On a way
        // out these count as open.
        let lives = || {
            let is_param = self.f.locals[id.0 as usize].is_param;
            is_param || self.landings.is_cleanup || self.open.contains(&slot)
        };
        debug_assert!(slot == 0 || lives(), "a variable is used after its scope");
        slot
    }

    /// The slot of the variable whose value `e` moves out of it.
    pub(super) fn moved_slot(&self, e: &HirExpr) -> Option<i64> {
        let HirExprKind::Move(place) = &e.kind else {
            return None;
        };
        let HirExprKind::Local(id) = place.kind else {
            return None;
        };
        let is_in_frame = self.async_local_offset(id).is_none();
        is_in_frame.then(|| self.slot_of(id)).filter(|&s| s < 0)
    }

    pub(super) fn local_addr_of(&mut self, lid: LocalId) -> ValueId {
        if let Some(off) = self.async_local_offset(lid)
            && let Some(State { at: sp, .. }) = self.state
        {
            return if off == 0 {
                sp
            } else {
                self.b.binop_imm(BinOp::Add, sp, off as i64)
            };
        }
        let slot = self.slot_of(lid);
        if slot == 0 {
            let al = self
                .types()
                .align_of(self.f.locals[lid.0 as usize].ty)
                .max(1) as i64;
            self.b.imm(al)
        } else {
            self.b.local_addr(slot)
        }
    }

    pub(super) fn load_local_val(&mut self, lid: LocalId, ty: TypeId) -> IrVal {
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.async_local_offset(lid).is_some() {
            let addr = self.local_addr_of(lid);
            self.load_irval_from_addr(addr, ty, false)
        } else {
            self.load_irval_from_slot(self.slot_of(lid), ty)
        }
    }

    pub(super) fn store_local_val(&mut self, lid: LocalId, val: IrVal, ty: TypeId) {
        if self.types().is_zero_sized(ty) {
            return;
        }
        if self.async_local_offset(lid).is_some() {
            let addr = self.local_addr_of(lid);
            self.store_irval_to_addr(addr, val, ty, false);
        } else {
            self.store_irval_to_slot(self.local_slots[lid.0 as usize], val, ty);
        }
    }

    /// Calls the function `drop_fn` for the value at `address`.
    pub(super) fn emit_drop_at(&mut self, address: ValueId, drop_fn: FnId) {
        let mut callee = self.callee(drop_fn);
        callee.first = Some(address);
        self.emit_call(callee, &[], TY_UNIT, None);
    }

    /// Makes the innermost scope that of the variables of `pat`, unless they are declared.
    pub(super) fn record_names(&mut self, pat: &HirPat) {
        for id in pat.variables() {
            self.record_scope_slot(self.local_slots[id.0 as usize]);
        }
    }

    pub(super) fn agg_dst_addr(&mut self, dst: AggDst) -> ValueId {
        match dst {
            AggDst::FreshSlot(s) => self.b.local_addr(s),
            AggDst::FreshAddr(a) => a,
            AggDst::AsyncStateOffset(off) => {
                let sp = self.state().at;
                if off == 0 {
                    sp
                } else {
                    self.b.binop_imm(BinOp::Add, sp, off)
                }
            }
        }
    }

    /// A slot for a value of the type, or 0 if that has no size.
    pub(super) fn alloc_slot(&mut self, ty: TypeId) -> i64 {
        if self.types().is_zero_sized(ty) {
            return 0;
        }
        if !self.types().is_aggregate(ty) {
            return self.b.alloc_synthetic_local();
        }
        alloc_object(&mut self.b, self.m, ty)
    }

    /// A slot for a value that the statement or the block of the innermost scope passes on.
    pub(super) fn alloc_temp_slot(&mut self, ty: TypeId) -> i64 {
        let slot = self.alloc_slot(ty);
        if self.types().is_aggregate(ty) {
            self.record_scope_slot(slot);
        }
        slot
    }

    /// Memory for a value of the type, if such values are in memory.
    pub(super) fn memory_for(&mut self, ty: TypeId) -> Option<AggDst> {
        let in_memory = self.types().is_aggregate(ty) && !self.types().is_zero_sized(ty);
        in_memory.then(|| AggDst::FreshSlot(self.alloc_temp_slot(ty)))
    }

    pub(super) fn alloc_temp_addr(&mut self, ty: TypeId) -> ValueId {
        let slot = self.alloc_temp_slot(ty);
        if slot == 0 {
            self.b.imm(self.types().align_of(ty).max(1) as i64)
        } else {
            self.b.local_addr(slot)
        }
    }

    /// Evaluates an operand. With `keep` its value is in memory of its own: an operand that is
    /// evaluated later may change a place, and a function what it gets by address.
    pub(super) fn eval_operand(&mut self, e: &HirExpr, keep: bool) -> IrVal {
        let val = self.eval_expr(e);
        let is_shared = matches!(val, IrVal::Addr(_) | IrVal::Unaligned(_))
            && e.source(self.types()) != Source::Own;
        if keep && !self.terminated && is_shared {
            IrVal::Addr(self.materialize_fresh_temp_addr(val, e.ty))
        } else {
            val
        }
    }

    pub(super) fn materialize_addr(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        match val {
            IrVal::Addr(a) => a,
            IrVal::Unaligned(_) => self.materialize_fresh_temp_addr(val, ty),
            IrVal::Scalar(v) => {
                let slot = self.alloc_temp_slot(ty);
                let sk = store_kind_for(self.types(), ty);
                self.b.store_local(slot, v, sk);
                self.b.local_addr(slot)
            }
            IrVal::Void => self.b.imm(self.types().align_of(ty).max(1) as i64),
        }
    }

    /// The address to copy the value from, and the alignment of that.
    fn source_addr(&mut self, val: IrVal, ty: TypeId) -> (ValueId, u32) {
        match val {
            IrVal::Unaligned(a) => (a, 1),
            _ => {
                let align = self.types().align_of(ty).max(1) as u32;
                (self.materialize_addr(val, ty), align)
            }
        }
    }

    pub(super) fn materialize_fresh_temp_addr(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        if self.types().is_zero_sized(ty) {
            return self.b.imm(self.types().align_of(ty).max(1) as i64);
        }
        let slot = self.alloc_temp_slot(ty);
        self.store_irval_to_slot(slot, val, ty);
        self.b.local_addr(slot)
    }

    pub(super) fn as_scalar(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        match val {
            IrVal::Scalar(v) => v,
            IrVal::Addr(a) | IrVal::Unaligned(a) => {
                let lk = load_kind_for(self.types(), ty);
                let v = self.b.load_at(a, lk, false, val.stated_align());
                if ty == TY_F32 { self.b.mark_f32(v) } else { v }
            }
            IrVal::Void => self.b.imm(0),
        }
    }

    pub(super) fn store_irval_to_slot(&mut self, slot: i64, val: IrVal, ty: TypeId) {
        if slot == 0 || self.types().is_zero_sized(ty) {
            return;
        }
        if self.types().is_aggregate(ty) {
            let (src, al) = self.source_addr(val, ty);
            let dst = self.b.local_addr(slot);
            let sz = self.types().size_of(ty) as i64;
            self.b.mcpy(dst, src, sz, al);
        } else {
            let v = self.as_scalar(val, ty);
            let sk = store_kind_for(self.types(), ty);
            self.b.store_local(slot, v, sk);
        }
    }

    pub(super) fn store_irval_to_addr(
        &mut self,
        dst: ValueId,
        val: IrVal,
        ty: TypeId,
        packed: bool,
    ) {
        if self.types().is_zero_sized(ty) {
            return;
        }
        if self.types().is_aggregate(ty) {
            let (src, al) = self.source_addr(val, ty);
            let sz = self.types().size_of(ty) as i64;
            self.b.mcpy(dst, src, sz, if packed { 1 } else { al });
        } else {
            let v = self.as_scalar(val, ty);
            let sk = store_kind_for(self.types(), ty);
            if packed {
                self.b.store_at(dst, v, sk, false, 1);
            } else {
                self.b.store(dst, v, sk);
            }
        }
    }

    /// [`Self::store_irval_to_addr`] of a value whose memory can overlap `dst` in part: all of it
    /// is read before a part is written.
    fn move_to_addr(&mut self, dst: ValueId, val: IrVal, ty: TypeId, packed: bool) {
        /// So many bytes can be in registers between the reads and the writes.
        const FEW: u64 = 64;
        let (IrVal::Addr(_) | IrVal::Unaligned(_)) = val else {
            return self.store_irval_to_addr(dst, val, ty, packed);
        };
        let (size, (src, src_align)) = (self.types().size_of(ty), self.source_addr(val, ty));
        if size > FEW && self.m.freestanding {
            let own = IrVal::Addr(self.materialize_fresh_temp_addr(val, ty));
            return self.store_irval_to_addr(dst, own, ty, packed);
        }
        if size > FEW {
            let sig = CSig {
                params: &[TY_USIZE; 3],
                ret: TY_USIZE,
                is_variadic: false,
            };
            let size = self.b.imm(size as i64);
            self.call_c("memmove", sig, vec![dst, src, size]);
            return;
        }
        let dst_align = if packed { 1 } else { self.types().align_of(ty) };
        // The alignment that an access states: 0 if it has all that it can use.
        let stated = |align: u64, width: u64| match 1 << align.trailing_zeros() {
            align if align >= width => 0,
            align => align as u8,
        };
        let mut parts = Vec::new();
        let mut at = 0;
        while at < size {
            let (width, load, store) = match size - at {
                8.. => (8, LoadKind::I64, StoreKind::I64),
                4.. => (4, LoadKind::U32, StoreKind::I32),
                2.. => (2, LoadKind::U16, StoreKind::I16),
                _ => (1, LoadKind::U8, StoreKind::I8),
            };
            let from = self.after(src, at);
            let align = stated(at | u64::from(src_align), width);
            let part = self.b.load_at(from, load, false, align);
            parts.push((at, part, store, stated(at | dst_align, width)));
            at += width;
        }
        for (at, part, store, align) in parts {
            let to = self.after(dst, at);
            self.b.store_at(to, part, store, false, align);
        }
    }

    pub(super) fn load_irval_from_slot(&mut self, slot: i64, ty: TypeId) -> IrVal {
        if slot == 0 || self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().is_aggregate(ty) {
            IrVal::Addr(self.b.local_addr(slot))
        } else {
            let lk = load_kind_for(self.types(), ty);
            let v = self.b.load_local(slot, lk);
            IrVal::Scalar(if ty == TY_F32 { self.b.mark_f32(v) } else { v })
        }
    }

    pub(super) fn load_irval_from_addr(
        &mut self,
        addr: ValueId,
        ty: TypeId,
        packed: bool,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().is_aggregate(ty) {
            IrVal::at(addr, packed && self.types().align_of(ty) > 1)
        } else {
            let lk = load_kind_for(self.types(), ty);
            let v = if packed {
                self.b.load_at(addr, lk, false, 1)
            } else {
                self.b.load(addr, lk)
            };
            IrVal::Scalar(if ty == TY_F32 { self.b.mark_f32(v) } else { v })
        }
    }

    /// The low bits of `v` as a value of the integer or pointer type `ty`, extended to the
    /// register.
    pub(super) fn normalize_int(&mut self, v: ValueId, ty: TypeId) -> ValueId {
        let kind = match self.types().get(ty) {
            TypeKind::Int(_) | TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_) => {
                register_int(self.types(), ty)
            }
            _ => return v,
        };
        match (kind.bits(), kind.signed()) {
            (64.., _) => v,
            (_, true) => self.b.extend(v, load_int(kind)),
            (_, false) => self.b.binop_imm(BinOp::And, v, kind.mask() as i64),
        }
    }

    fn emit_return(&mut self, val: IrVal) {
        if self.terminated {
            return;
        }
        if self.types().is_zero_sized(self.ret_ty) {
            self.leave_function();
            self.b.return_none();
            self.terminated = true;
            return;
        }
        match &self.abi.ret_abi {
            RustReturnAbi::Scalar => {
                let abi_ret = self.types().unwrap_transparent_abi(self.ret_ty);
                let s = self.as_scalar(val, abi_ret);
                self.leave_function();
                self.b.return_(s);
            }
            RustReturnAbi::OutPtr => {
                let out_slot = self.ret_out_slot.expect("out ptr slot");
                let address = load_int(self.types().word().unsigned());
                let dst = self.b.load_local(out_slot, address);
                let (src, al) = self.source_addr(val, self.ret_ty);
                let sz = self.types().size_of(self.ret_ty) as i64;
                self.b.mcpy(dst, src, sz, al);
                self.leave_function();
                self.b.return_(dst);
            }
            RustReturnAbi::Regs(_) | RustReturnAbi::Indirect(_) => {
                let addr = self.materialize_addr(val, self.ret_ty);
                self.leave_function();
                self.b.return_(addr);
            }
        }
        self.terminated = true;
    }

    pub(super) fn emit_freestanding_panic(&mut self, msg: &str) {
        if let Some(ph_fid) = self.m.hir.panic_handler
            && let Some(ph_pc) = self.m.fn_ent_pcs[ph_fid.0 as usize]
        {
            let word = self.word() as i64;
            let info_slot = self.b.alloc_synthetic_struct(2 * word, word);
            let info_addr = self.b.local_addr(info_slot);
            let msg_off = self.m.intern_bytes(msg.as_bytes(), false);
            let msg_ptr = self.b.imm_data(msg_off);
            let msg_len = self.b.imm(msg.len() as i64);
            self.store_wide(info_addr, msg_ptr, msg_len);
            let _ = self.b.call(
                ph_pc,
                vec![info_addr],
                1,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
        }
        self.trap();
    }

    /// Reports the failure `check`, which `args` describe, if `bad` is nonzero.
    pub(super) fn trap_if(&mut self, bad: ValueId, check: Check, args: &[ValueId]) {
        self.trap_if_with(bad, |ir| ir.fail(check, args));
    }

    fn trap_if_with(&mut self, bad: ValueId, trap: impl FnOnce(&mut Self)) {
        let (bb_fail, bb_ok) = (self.b.new_block(), self.b.new_block());
        self.b.expect(Some(false));
        self.b.branch_nonzero(bad, bb_fail, bb_ok);
        self.b.switch_to(bb_fail);
        trap(self);
        self.terminated = false;
        self.b.switch_to(bb_ok);
    }

    /// Calls the function of `core::panicking` for the failure.
    pub(super) fn fail(&mut self, check: Check, args: &[ValueId]) {
        let Some(pc) = self.m.hir.checks.get(&check).map(|&f| self.m.entry_of(f)) else {
            self.emit_trap_with_msg(check.function().1);
            return;
        };
        let mut args = args.to_vec();
        args.push(self.caller_location());
        let n = args.len();
        let conv = CallConv::Target;
        self.b.call(pc, args, n, false, FpMask::EMPTY, conv);
        if check.is_panic() {
            self.after_call();
        }
        self.end_code();
    }

    /// The value of `HirExprKind::CallerLocation` at the current expression.
    fn caller_location(&mut self) -> ValueId {
        if self.m.hir.tracked.contains(&self.f.id)
            && let Some(&(local, _)) = self.f.params.last()
        {
            let addr = self.local_addr_of(local);
            return self.load_word(addr);
        }
        let off = self.m.location(self.span);
        self.b.imm_data(off)
    }

    pub(super) fn emit_trap_with_msg(&mut self, msg: &str) {
        if self.terminated {
            return;
        }
        if self.m.freestanding || self.m.hir.panic_handler.is_some() {
            self.emit_freestanding_panic(msg);
            return;
        }
        let mut text = String::from("panicked: ");
        text.push_str(msg);
        text.push('\n');
        self.emit_write_stderr_bytes(text.as_bytes());
        let sig = CSig {
            params: &[],
            ret: TY_UNIT,
            is_variadic: false,
        };
        self.call_c("abort", sig, Vec::new());
        self.trap();
    }

    pub(super) fn emit_write_stderr_bytes(&mut self, bytes: &[u8]) {
        let off = self.m.intern_bytes(bytes, true);
        let ptr = self.b.imm_data(off);
        let len = self.b.imm(bytes.len() as i64);
        let write_name = if self.m.target.is_windows() {
            "_write"
        } else {
            "write"
        };
        let (count, written) = match self.m.target.is_windows() {
            true => (TY_U32, TY_I32),
            false => (TY_USIZE, TY_ISIZE),
        };
        let sig = CSig {
            params: &[TY_I32, TY_USIZE, count],
            ret: written,
            is_variadic: false,
        };
        let fd = self.b.imm(2);
        self.call_c(write_name, sig, vec![fd, ptr, len]);
    }

    pub(super) fn eval_stmt(&mut self, st: &HirStmt) {
        if self.terminated {
            return;
        }
        match st {
            HirStmt::Let { pat, init, span } => {
                self.set_src(*span);
                self.record_names(pat);
                let Some(init) = init else {
                    return;
                };
                self.open_scope();
                match self.memory_of(pat).filter(|_| !init.is_place()) {
                    Some(dst) => {
                        self.eval_expr_into(init, Some(dst));
                    }
                    None => {
                        // Nothing is read for `_`.
                        let access = match pat.kind {
                            HirPatKind::Wildcard => Access::Address,
                            _ => Access::Value,
                        };
                        self.for_access(access, |ir| ir.match_pat(init, pat, None));
                    }
                }
                self.close_scope();
            }
            HirStmt::LetElse(l) => {
                self.set_src(l.span);
                let (bb_else, bb_next) = (self.b.new_block(), self.b.new_block());
                self.record_names(&l.pat);
                self.open_scope();
                self.match_pat(&l.init, &l.pat, Some(bb_else));
                if !self.terminated {
                    self.leave_scopes(self.scopes.len() - 1);
                    self.b.jmp(bb_next);
                }
                self.enter(bb_else);
                self.close_scope();
                let around = self.landings.live;
                let _ = self.eval_block(&l.otherwise);
                self.landings.live = around;
                if !self.terminated {
                    self.trap();
                }
                self.enter(bb_next);
            }
            HirStmt::Expr { expr, span } => {
                self.set_src(*span);
                self.open_scope();
                let _ = self.eval_expr(expr);
                self.close_scope();
            }
            HirStmt::Cleanup(id) => self.enter_cleanup(*id),
        }
    }

    /// The memory of the variable that takes a whole value as `pat`.
    fn memory_of(&self, pat: &HirPat) -> Option<AggDst> {
        let HirPatKind::Binding {
            local,
            by: BindBy::Value,
            subpat: None,
        } = &pat.kind
        else {
            return None;
        };
        if !self.types().is_aggregate(pat.ty) || self.types().is_zero_sized(pat.ty) {
            return None;
        }
        Some(match self.async_local_offset(*local) {
            Some(offset) => AggDst::AsyncStateOffset(offset as i64),
            None => AggDst::FreshSlot(self.slot_of(*local)),
        })
    }

    /// The value of the condition `e`, which contains a pattern.
    fn eval_condition(&mut self, e: &HirExpr) -> IrVal {
        let slot = self.b.alloc_synthetic_local();
        let (bb_true, bb_false) = (self.b.new_block(), self.b.new_block());
        let bb_done = self.b.new_block();
        self.emit_branch_cond(e, bb_true, bb_false);
        for (bb, value) in [(bb_true, 1), (bb_false, 0)] {
            self.enter(bb);
            if !self.terminated {
                let value = self.b.imm(value);
                self.b.store_local(slot, value, StoreKind::I8);
                self.b.jmp(bb_done);
            }
        }
        self.enter(bb_done);
        match self.terminated {
            true => IrVal::Void,
            false => IrVal::Scalar(self.b.load_local(slot, LoadKind::U8)),
        }
    }

    pub(super) fn eval_block(&mut self, blk: &HirBlock) -> IrVal {
        self.eval_block_into(blk, None)
    }

    pub(super) fn eval_block_into(&mut self, blk: &HirBlock, dst: Option<AggDst>) -> IrVal {
        // The value leaves the storage of the block.
        let dst = dst.or_else(|| {
            let is_own = blk.source(self.types()) == Source::Own;
            let tail = blk.tail.as_ref().filter(|_| is_own)?;
            self.memory_for(tail.ty)
        });
        self.open_scope();
        blk.stmts.iter().for_each(|s| self.eval_stmt(s));
        let value = match &blk.tail {
            Some(e) => self.eval_expr_into(e, dst),
            None => IrVal::Void,
        };
        self.close_scope();
        value
    }

    /// Evaluates a value, into `dst` if it needs memory, and then the statements after it.
    fn eval_then(&mut self, t: &HirThen, dst: Option<AggDst>) -> IrVal {
        let value = self.eval_expr_into(&t.value, dst);
        match t.held {
            Some(held) if !self.terminated => self.hold(value, t.value.ty, held, &t.last),
            _ => {
                let _ = self.eval_block(&t.last);
            }
        }
        match self.terminated {
            true => IrVal::Void,
            false => value,
        }
    }

    /// Evaluates the block and returns its value from the function.
    fn return_block(&mut self, blk: &HirBlock) {
        self.open_scope();
        blk.stmts.iter().for_each(|s| self.eval_stmt(s));
        self.return_value(blk.tail.as_deref());
        self.close_scope();
    }

    /// Evaluates `e` and returns its value from the function.
    fn return_value(&mut self, e: Option<&HirExpr>) {
        if let Some(HirExpr {
            kind: HirExprKind::Block(block),
            ..
        }) = e
        {
            return self.return_block(block);
        }
        let value = match (&self.f.async_meta, e) {
            (Some(meta), _) => self.eval_ready(meta, e),
            (None, Some(e)) => {
                let dst = self.result_memory();
                self.eval_expr_into(e, dst)
            }
            (None, None) => IrVal::Void,
        };
        self.emit_return(value);
    }

    /// The memory in which the function builds its result, if it returns that in memory. All
    /// returns use the same, which `result_in_place` puts where the caller wants it.
    fn result_memory(&mut self) -> Option<AggDst> {
        if !matches!(
            self.abi.ret_abi,
            RustReturnAbi::OutPtr | RustReturnAbi::Indirect(_)
        ) {
            return None;
        }
        let slot = self.result_slot.unwrap_or_else(|| {
            let slot = self.alloc_slot(self.ret_ty);
            self.endless.push(slot);
            slot
        });
        self.result_slot = Some(slot);
        Some(AggDst::FreshSlot(slot))
    }

    /// The value `Poll::Ready(e)`, which ends the coroutine.
    fn eval_ready(&mut self, meta: &HirAsyncMeta, e: Option<&HirExpr>) -> IrVal {
        // An address is of no use after waiting.
        let waits = |e: &HirExpr| e.any(&mut |e| matches!(e.kind, HirExprKind::Await(_)));
        let output = match e {
            Some(e) if !waits(e) => FieldValue::Of(e),
            Some(e) => FieldValue::Is(self.eval_expr(e)),
            None => FieldValue::Is(IrVal::Void),
        };
        if self.terminated {
            return IrVal::Void;
        }
        self.ready(meta, output)
    }

    fn ready(&mut self, meta: &HirAsyncMeta, output: FieldValue<'_>) -> IrVal {
        let ready = meta.ready_variant_idx as usize;
        let dst = self.result_memory();
        let value = self.make_variant(meta.poll_enum_ty, ready, &[(0, output)], dst);
        if !self.terminated
            && let Some(state) = &self.state
        {
            let done = self.b.imm(meta.done());
            let number = store_int(state.places.number);
            self.b.store(state.at, done, number);
        }
        value
    }

    pub(super) fn eval_lvalue_addr(&mut self, expr: &HirExpr) -> ValueId {
        self.eval_lvalue_addr_impl(expr, true)
    }

    pub(super) fn eval_lvalue_addr_ro(&mut self, expr: &HirExpr) -> ValueId {
        self.eval_lvalue_addr_impl(expr, false)
    }

    fn eval_lvalue_addr_impl(&mut self, expr: &HirExpr, mutable: bool) -> ValueId {
        self.with_src(expr.span, |ir| ir.place_addr(expr, mutable))
    }

    fn place_addr(&mut self, expr: &HirExpr, mutable: bool) -> ValueId {
        match &expr.kind {
            HirExprKind::Value(object)
                if !mutable && !self.types().has_interior_mutability(expr.ty) =>
            {
                let off = self.m.place_of_object(object);
                self.b.imm_data(off)
            }
            HirExprKind::Local(lid) => self.local_addr_of(*lid),
            HirExprKind::Global(gid) => {
                let i = gid.0 as usize;
                let g = &self.m.hir.globals[i];
                if g.is_extern() {
                    let sym = self.m.global_sym_indices[i].expect("extern global sym");
                    if g.is_thread_local {
                        self.b.tls_addr_extern(sym)
                    } else {
                        self.b.imm_data_extern(sym)
                    }
                } else {
                    let off = self.m.global_offsets[i].unwrap_or(0);
                    if self.m.global_is_tls[i] {
                        self.b.tls_addr(off)
                    } else {
                        self.b.imm_data(off)
                    }
                }
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let ptr = self.eval_expr(inner);
                if self.types().is_fat_ptr(inner.ty) {
                    let a = self.materialize_addr(ptr, inner.ty);
                    return self.load_word(a);
                }
                let ptr = self.as_scalar(ptr, inner.ty);
                self.check_pointer(ptr, inner.ty);
                ptr
            }
            HirExprKind::Field { base, field_idx } => {
                let base_pack = self.types().packed_align(base.ty);
                let offset = self.types().field_offset(base.ty, *field_idx);
                if base_pack != Some(1)
                    && offset != 0
                    && self.types().unsized_tail_is_dyn(expr.ty)
                    && let Some((data, _meta)) = self.eval_fat_place_ptr(expr)
                {
                    return data;
                }
                let base = self.eval_lvalue_addr_impl(base, mutable);
                self.after(base, offset)
            }
            HirExprKind::UnionField { base, .. } => self.eval_lvalue_addr_impl(base, mutable),
            HirExprKind::Index { base, index } => {
                let (data_ptr, len) = self.elements(base, mutable);
                let idx_v = self.eval_expr(index);
                let idx = self.as_scalar(idx_v, TY_USIZE);
                if self.m.runtime_checks {
                    let is_out = self.b.binop(BinOp::Uge, idx, len);
                    self.trap_if(is_out, Check::Bounds, &[idx, len]);
                }
                let esz = self.types().size_of(expr.ty) as i64;
                let off = if esz == 1 {
                    idx
                } else {
                    self.b.binop_imm(BinOp::Mul, idx, esz)
                };
                self.b.binop(BinOp::Add, data_ptr, off)
            }
            _ => {
                let val = self.eval_expr(expr);
                self.materialize_fresh_temp_addr(val, expr.ty)
            }
        }
    }

    /// The address of the first element of an array or a slice, and the number of the elements.
    fn elements(&mut self, base: &HirExpr, mutable: bool) -> (ValueId, ValueId) {
        if let Some(found) = self.eval_fat_place_ptr(base) {
            return found;
        }
        let len = match *self.types().get(base.ty) {
            TypeKind::Array { len, .. } => len,
            _ => unreachable!("only arrays and slices have elements"),
        };
        let first = self.eval_lvalue_addr_impl(base, mutable);
        (first, self.b.imm(len as i64))
    }

    pub(super) fn eval_expr(&mut self, expr: &HirExpr) -> IrVal {
        self.eval_expr_into(expr, None)
    }

    pub(super) fn eval_expr_into(&mut self, expr: &HirExpr, dst: Option<AggDst>) -> IrVal {
        if self.terminated {
            return IrVal::Void;
        }
        let value = self.for_access(Access::Value, |ir| {
            let method = ir.m.method_place(expr);
            ir.with_src(method, |ir| ir.eval_expr_kind(expr, dst))
        });
        // There is no value of this type.
        if expr.ty == TY_NEVER && !self.terminated {
            self.end_code();
        }
        value
    }

    /// Runs `f` for a place that is there for `access`.
    pub(super) fn for_access<T>(&mut self, access: Access, f: impl FnOnce(&mut Self) -> T) -> T {
        let outer = core::mem::replace(&mut self.access, access);
        let result = f(self);
        self.access = outer;
        result
    }

    /// Ends a program with debug assertions if the raw pointer `ptr` of the type `ty` cannot be
    /// used for the present access.
    pub(super) fn check_pointer(&mut self, ptr: ValueId, ty: TypeId) {
        let TypeKind::Ptr { inner: to, .. } = *self.types().get(ty) else {
            return;
        };
        if !self.overflow_checks || self.access == Access::Address || self.types().is_unsized(to) {
            return;
        }
        let (size, mut align) = (self.types().size_of(to), self.types().align_of(to));
        if let Access::Reference(needed) = self.access {
            align = needed;
        }
        if align > 1 {
            let rest = self.b.binop_imm(BinOp::And, ptr, align as i64 - 1);
            let required = self.b.imm(align as i64);
            self.trap_if(rest, Check::Misaligned, &[required, ptr]);
        }
        let check = match self.access {
            Access::Reference(_) => Check::NullReference,
            _ if size == 0 => return,
            _ => Check::NullAccess,
        };
        let is_null = self.b.binop_imm(BinOp::Eq, ptr, 0);
        self.trap_if(is_null, check, &[]);
    }

    /// Runs `f` for the code of an expression at `span`. What that does with the values of its
    /// operands belongs to its own place.
    fn with_src<R>(&mut self, span: Span, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.span;
        self.set_src(span);
        let value = f(self);
        if self.span != outer {
            self.set_src(outer);
        }
        value
    }

    fn eval_expr_kind(&mut self, expr: &HirExpr, dst: Option<AggDst>) -> IrVal {
        let eff_dst = dst
            .filter(|_| !self.types().is_zero_sized(expr.ty) && self.types().is_aggregate(expr.ty));
        if let Some(d) = eff_dst {
            let ty = expr.ty;
            match &expr.kind {
                HirExprKind::Block(block) => return self.eval_block_into(block, Some(d)),
                HirExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => return self.eval_if(cond, then_blk, else_expr.as_deref(), ty, Some(d)),
                HirExprKind::Match(m) => {
                    return self.eval_match_into(&m.scrutinee, &m.arms, ty, Some(d));
                }
                HirExprKind::StructInit { fields } => {
                    return self.eval_struct_init(fields, ty, Some(d));
                }
                HirExprKind::TupleInit(elems) => {
                    return self.eval_tuple_init(elems, ty, Some(d));
                }
                HirExprKind::UnionInit(value) => {
                    return self.eval_union_init(value, ty, Some(d));
                }
                HirExprKind::Then(t) => return self.eval_then(t, Some(d)),
                HirExprKind::PtrRead {
                    src,
                    how: ReadBy::Volatile,
                } => return self.read_volatile(src, ty, Some(d)),
                HirExprKind::EnumInit(ei) => {
                    return self.eval_enum_init(ei, ty, Some(d));
                }
                HirExprKind::ArrayInit(elems) => {
                    return self.eval_array_init(elems, ty, Some(d));
                }
                HirExprKind::ArrayRepeat { value, len } => {
                    return self.eval_array_repeat(value, *len, ty, Some(d), 8);
                }
                HirExprKind::Simd(s) => return self.eval_simd(s, ty, Some(d)),
                HirExprKind::Value(object) if object.data.is_zero() => {
                    let to = self.agg_dst_addr(d);
                    return self.write_zero(to, ty);
                }
                HirExprKind::Transmute(inner) if self.has_room_for(inner.ty, ty) => {
                    return self.eval_as(inner, ty, Some(d));
                }
                _ => {}
            }
            if let Some(value) = self.eval_call(expr, Some(d)) {
                return value;
            }
            let val = self.eval_expr_default(expr);
            if self.terminated {
                return IrVal::Void;
            }
            let dst_addr = self.agg_dst_addr(d);
            self.store_irval_to_addr(dst_addr, val, expr.ty, false);
            if let Some(slot) = self.moved_slot(expr) {
                self.end_storage(slot);
            }
            return IrVal::Addr(dst_addr);
        }
        self.eval_expr_default(expr)
    }

    fn eval_expr_default(&mut self, expr: &HirExpr) -> IrVal {
        let ty = expr.ty;
        match &expr.kind {
            HirExprKind::Unit => IrVal::Void,
            HirExprKind::IntLit(v) => self.eval_int(*v, ty),
            HirExprKind::FloatLit(v) => IrVal::Scalar(self.float_constant(*v, ty)),
            HirExprKind::BoolLit(b) => IrVal::Scalar(self.b.imm(i64::from(*b))),
            HirExprKind::CharLit(c) => IrVal::Scalar(self.b.imm(i64::from(*c))),
            HirExprKind::SizeOf(t) => IrVal::Scalar(self.b.imm(self.types().size_of(*t) as i64)),
            HirExprKind::AlignOf(t) => {
                IrVal::Scalar(self.b.imm(self.types().align_of(*t).max(1) as i64))
            }
            HirExprKind::StrLit(s) => self.eval_bytes(s.as_bytes(), ty),
            HirExprKind::ByteStrLit(bytes) => self.eval_bytes(bytes, ty),
            HirExprKind::Local(lid) => self.load_local_val(*lid, ty),
            HirExprKind::Global(_) => {
                let addr = self.eval_lvalue_addr(expr);
                self.load_irval_from_addr(addr, ty, false)
            }
            HirExprKind::FnRef(fid) => {
                let pc = self.m.entry_of(*fid);
                IrVal::Scalar(self.b.imm_code(pc))
            }
            HirExprKind::ExternFnRef(eid) => {
                if let Some(&bidx) = self.m.extern_fn_bindings.get(eid) {
                    IrVal::Scalar(self.b.imm_ext_code(bidx))
                } else {
                    let pc = self.m.extern_fn_pcs[eid];
                    IrVal::Scalar(self.b.imm_code(pc))
                }
            }
            HirExprKind::Value(object) if object.data.is_zero() && self.is_vector(ty) => {
                let to = self.alloc_temp_addr(ty);
                self.write_zero(to, ty)
            }
            HirExprKind::Value(object) => {
                let off = self.m.place_of_object(object);
                let addr = self.b.imm_data(off);
                self.load_irval_from_addr(addr, ty, false)
            }
            HirExprKind::CallerLocation => IrVal::Scalar(self.caller_location()),
            HirExprKind::VaStart => self.va_start(ty),
            HirExprKind::VaArg(list) => self.va_arg(list, ty),
            HirExprKind::Block(block) => self.eval_block(block),
            HirExprKind::Labeled(l) => self.eval_labeled_block(l, ty),
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self.eval_if(cond, then_blk, else_expr.as_deref(), ty, None),
            HirExprKind::Match(m) => self.eval_match_into(&m.scrutinee, &m.arms, ty, None),
            HirExprKind::Loop(l) => self.eval_loop(l, ty),
            HirExprKind::Break { label, value, exit } => {
                self.eval_break(*label, value.as_deref(), *exit);
                IrVal::Void
            }
            HirExprKind::Continue { label, exit } => {
                self.eval_continue(*label, *exit);
                IrVal::Void
            }
            HirExprKind::Return { value, exit } => {
                match exit {
                    Some(exit) => self.return_by(value.as_deref(), *exit),
                    None => self.return_value(value.as_deref()),
                }
                IrVal::Void
            }
            HirExprKind::Unary { op, expr: inner } => self.eval_unary(*op, inner, ty),
            HirExprKind::Binary { op, lhs, rhs } => self.eval_binary(*op, lhs, rhs, ty),
            HirExprKind::Assign { lhs, rhs } => {
                let is_kept = lhs.may_write();
                let rv = self.eval_operand(rhs, is_kept);
                if self.terminated {
                    return IrVal::Void;
                }
                let (laddr, packed) = (self.eval_lvalue_addr(lhs), lhs.is_packed(self.types()));
                let (from, to) = (rhs.extent(self.types()), lhs.extent(self.types()));
                match is_kept || from.is_apart_from(to) {
                    true => self.store_irval_to_addr(laddr, rv, lhs.ty, packed),
                    false => self.move_to_addr(laddr, rv, lhs.ty, packed),
                }
                IrVal::Void
            }
            HirExprKind::CompoundAssign { op, lhs, rhs } => {
                // Both operands have primitive types: the value comes before the place.
                let rv = self.eval_operand(rhs, lhs.may_write());
                if self.terminated {
                    return IrVal::Void;
                }
                let (laddr, packed) = (self.eval_lvalue_addr(lhs), lhs.is_packed(self.types()));
                if self.terminated {
                    return IrVal::Void;
                }
                let cur = self.load_irval_from_addr(laddr, lhs.ty, packed);
                let res = self.eval_binary_values(*op, cur, lhs.ty, rv, rhs.ty, lhs.ty);
                self.store_irval_to_addr(laddr, res, lhs.ty, packed);
                IrVal::Void
            }
            HirExprKind::Cast { expr: inner } => self.eval_cast(inner, ty),
            HirExprKind::CallDirect { .. }
            | HirExprKind::CallExtern { .. }
            | HirExprKind::CallIndirect(_)
            | HirExprKind::DynMethodCall(_) => self.eval_call(expr, None).unwrap_or(IrVal::Void),
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                let vtable = self.m.vtable_offsets[vtable.0 as usize];
                self.eval_with_metadata(expr, |ir| ir.b.imm_data(vtable), ty)
            }
            HirExprKind::ArrayToSlice { array_ptr, len } => {
                self.eval_with_metadata(array_ptr, |ir| ir.b.imm(*len as i64), ty)
            }
            HirExprKind::DynUpcast { expr, vtable_slot } => {
                let v = self.eval_expr(expr);
                if self.terminated {
                    return IrVal::Void;
                }
                let from = self.materialize_addr(v, expr.ty);
                let (data, vtable) = self.load_wide(from);
                let vtable = self.vtable_word(vtable, *vtable_slot as u64);
                self.wide_pointer(data, vtable, ty)
            }
            HirExprKind::Transmute(inner) if self.has_room_for(inner.ty, ty) => {
                self.eval_as(inner, ty, None)
            }
            HirExprKind::Transmute(inner) => self.eval_transmute(inner, ty),
            HirExprKind::StructInit { fields } => self.eval_struct_init(fields, ty, None),
            HirExprKind::UnionInit(value) => self.eval_union_init(value, ty, None),
            HirExprKind::EnumInit(ei) => self.eval_enum_init(ei, ty, None),
            HirExprKind::TupleInit(elems) => self.eval_tuple_init(elems, ty, None),
            HirExprKind::ArrayInit(elems) => self.eval_array_init(elems, ty, None),
            HirExprKind::ArrayRepeat { value, len } => {
                self.eval_array_repeat(value, *len, ty, None, 8)
            }
            HirExprKind::Field { .. }
            | HirExprKind::UnionField { .. }
            | HirExprKind::Index { .. } => {
                let addr = self.eval_lvalue_addr_ro(expr);
                self.load_irval_from_addr(addr, ty, expr.is_packed(self.types()))
            }
            HirExprKind::MakeSlice { ptr, len } => {
                let data = self.eval_expr(ptr);
                if self.terminated {
                    return IrVal::Void;
                }
                let data = self.as_scalar(data, ptr.ty);
                let count = self.eval_expr(len);
                if self.terminated {
                    return IrVal::Void;
                }
                let count = self.as_scalar(count, TY_USIZE);
                let data = match self.types().get(ty) {
                    TypeKind::Ref { .. } => self.b.nonzero(data),
                    _ => data,
                };
                self.wide_pointer(data, count, ty)
            }
            HirExprKind::PtrWrite { dst, val, how } => {
                let at = self.eval_expr(dst);
                if self.terminated {
                    return IrVal::Void;
                }
                let at = self.as_scalar(at, dst.ty);
                if *how == WriteBy::Parts {
                    if self.eval_part(val, at, val.ty, false) {
                        self.end_moved([&**val]);
                    }
                    return IrVal::Void;
                }
                let value = self.eval_expr(val);
                if self.terminated {
                    return IrVal::Void;
                }
                if *how == WriteBy::Volatile {
                    self.write_volatile(at, value, val.ty);
                    return IrVal::Void;
                }
                let is_unaligned = *how == WriteBy::Unaligned;
                match val.extent(self.types()) {
                    Extent::Whole => self.store_irval_to_addr(at, value, val.ty, is_unaligned),
                    _ => self.move_to_addr(at, value, val.ty, is_unaligned),
                }
                IrVal::Void
            }
            HirExprKind::PtrRead {
                src,
                how: ReadBy::Volatile,
            } => self.read_volatile(src, ty, None),
            HirExprKind::PtrRead {
                src,
                how: ReadBy::Unaligned,
            } => {
                let at = self.eval_expr(src);
                if self.terminated {
                    return IrVal::Void;
                }
                let at = self.as_scalar(at, src.ty);
                self.load_irval_from_addr(at, ty, true)
            }
            HirExprKind::Atomic { kind, order } => self.atomic(kind, *order),
            HirExprKind::CompilerFence => {
                let fence = Intrinsic::AtomicSignalFence;
                self.b.intrinsic(fence as i64, Vec::new());
                IrVal::Void
            }
            HirExprKind::CompareBytes(args) => {
                let [left, right, len] = args.each_ref().map(|arg| {
                    let value = self.eval_expr(arg);
                    self.as_scalar(value, arg.ty)
                });
                IrVal::Scalar(self.emit_memcmp_call(left, right, len))
            }
            HirExprKind::Observe(pointer) => {
                let value = self.eval_expr(pointer);
                let pointer = self.as_scalar(value, pointer.ty);
                let operand = AsmOperand {
                    constraint: AsmConstraint::Reg,
                    is_output: false,
                    is_rw: false,
                    width: self.m.target.ptr_width_bytes() as u8,
                    seg: AsmSeg::None,
                    static_arg: false,
                    value: false,
                    volatile_object: false,
                    early_clobber: false,
                    regs: 0,
                };
                let asm = AsmBlock {
                    template: Vec::new(),
                    operands: alloc::vec![operand],
                    clobber_regs: 0,
                    clobber_fp_regs: 0,
                    late_clobbers: (0, 0),
                    clobber_memory: true,
                    basic: false,
                    volatile: true,
                };
                let args = alloc::vec![pointer];
                let _ = self.b.inline_asm(alloc::boxed::Box::new(asm), args);
                IrVal::Void
            }
            HirExprKind::SpinLoop => {
                self.b.intrinsic(Intrinsic::CpuRelax as i64, Vec::new());
                IrVal::Void
            }
            HirExprKind::MemoryPages(more) => {
                let mut args = alloc::vec![self.b.imm(0)];
                let op = match more {
                    None => Intrinsic::WasmMemorySize,
                    Some(more) => {
                        let pages = self.eval_expr(more);
                        args.push(self.as_scalar(pages, more.ty));
                        Intrinsic::WasmMemoryGrow
                    }
                };
                if self.terminated {
                    return IrVal::Void;
                }
                let pages = self.b.intrinsic(op as i64, args);
                IrVal::Scalar(self.normalize_int(pages, ty))
            }
            HirExprKind::DropDyn(ptr) => {
                self.eval_drop_dyn(ptr);
                IrVal::Void
            }
            HirExprKind::Catch(call) => self.eval_catch(call),
            HirExprKind::Discriminant(ptr) => {
                let v = self.eval_expr(ptr);
                if self.terminated {
                    return IrVal::Void;
                }
                let enum_ty = self.types().deref_inner(ptr.ty).unwrap_or(ptr.ty);
                let addr = self.as_scalar(v, ptr.ty);
                self.discriminant(IrVal::Addr(addr), enum_ty, ty)
            }
            HirExprKind::SliceLen(slice) => {
                let v = self.eval_expr(slice);
                let at = self.materialize_addr(v, slice.ty);
                IrVal::Scalar(self.load_wide(at).1)
            }
            HirExprKind::SlicePtr(slice) => {
                let v = self.eval_expr(slice);
                let at = self.materialize_addr(v, slice.ty);
                IrVal::Scalar(self.load_word(at))
            }
            HirExprKind::BuiltinInt { op, lhs, rhs } => {
                self.eval_builtin_int(*op, lhs, rhs.as_deref(), ty)
            }
            HirExprKind::BuiltinFloat { op, value } => self.eval_builtin_float(*op, value, ty),
            HirExprKind::Simd(s) => self.eval_simd(s, ty, None),
            HirExprKind::NakedAsm(na) => {
                let asm = AsmBlock {
                    template: na.template.as_bytes().to_vec(),
                    operands: Vec::new(),
                    clobber_regs: 0,
                    clobber_fp_regs: 0,
                    late_clobbers: (0, 0),
                    clobber_memory: true,
                    basic: true,
                    volatile: true,
                };
                let _ = self.b.inline_asm(alloc::boxed::Box::new(asm), Vec::new());
                IrVal::Void
            }
            HirExprKind::InlineAsm(asm) => self.eval_inline_asm(
                &asm.template,
                &asm.operands,
                &asm.labels,
                asm.clobber_regs,
                asm.clobber_fp_regs,
                asm.clobber_memory,
                asm.volatile,
                asm.noreturn,
            ),
            HirExprKind::Panic(message) => {
                self.emit_trap_with_msg(message);
                IrVal::Void
            }
            HirExprKind::Let(_) => self.eval_condition(expr),
            HirExprKind::Scope(e) | HirExprKind::Extended(e) | HirExprKind::Move(e) => {
                self.eval_expr(e)
            }
            HirExprKind::Then(t) => {
                let dst = self.memory_for(ty);
                self.eval_then(t, dst)
            }
            HirExprKind::Await(aw) => self.eval_await(aw, expr.span),
        }
    }

    /// The integer `v` as a value of the type `ty`, which has at most 64 bits.
    pub(super) fn int_constant(&mut self, v: i128, ty: TypeId) -> ValueId {
        let kind = self.types().fixed_int(ty);
        self.b.imm(kind.map_or(v, |kind| kind.wrap(v)) as i64)
    }

    pub(super) fn float_constant(&mut self, v: f64, ty: TypeId) -> ValueId {
        if ty == TY_F32 {
            return self.b.imm_f32((v as f32).to_bits());
        }
        let bits = self.b.imm(v.to_bits() as i64);
        self.b.fp_cast(FpCastKind::BitsFp, bits)
    }

    fn eval_int(&mut self, v: i128, ty: TypeId) -> IrVal {
        if !self.types().is_int128(ty) {
            return IrVal::Scalar(self.int_constant(v, ty));
        }
        let (low, high) = imm_i128(&mut self.b, v);
        self.pair(low, high, ty)
    }

    /// A pointer to bytes of the program, with their number if the type `ty` has it.
    fn eval_bytes(&mut self, bytes: &[u8], ty: TypeId) -> IrVal {
        let at = self.m.intern_bytes(bytes, true);
        let data = self.b.imm_data(at);
        if !self.types().is_fat_ptr(ty) {
            return IrVal::Scalar(data);
        }
        let len = self.b.imm(bytes.len() as i64);
        self.wide_pointer(data, len, ty)
    }

    /// A value of the type `ty`, an integer with these halves.
    pub(super) fn pair(&mut self, low: ValueId, high: ValueId, ty: TypeId) -> IrVal {
        let at = self.alloc_temp_addr(ty);
        store_pair(&mut self.b, at, low, high);
        IrVal::Addr(at)
    }

    /// The pointer to `address` with `metadata` as a value of the type `ty`.
    pub(super) fn wide_pointer(
        &mut self,
        address: ValueId,
        metadata: ValueId,
        ty: TypeId,
    ) -> IrVal {
        let at = self.alloc_temp_addr(ty);
        self.store_wide(at, address, metadata);
        IrVal::Addr(at)
    }

    /// The pointer `e` together with the metadata that makes it one of the type `ty`.
    fn eval_with_metadata(
        &mut self,
        e: &HirExpr,
        metadata: impl FnOnce(&mut Self) -> ValueId,
        ty: TypeId,
    ) -> IrVal {
        let data = self.eval_expr(e);
        if self.terminated {
            return IrVal::Void;
        }
        let data = self.as_scalar(data, e.ty);
        let metadata = metadata(self);
        self.wide_pointer(data, metadata, ty)
    }

    fn is_vector(&self, ty: TypeId) -> bool {
        is_vector(self.types(), ty)
    }

    /// The value of the type `ty` whose bytes are all zero, at `to`.
    pub(super) fn write_zero(&mut self, to: ValueId, ty: TypeId) -> IrVal {
        let types = self.types();
        let (size, align) = (types.size_of(ty) as i64, types.align_of(ty).max(1) as u32);
        self.b.mzero(to, size, align);
        IrVal::Addr(to)
    }

    /// Whether a value of the type `inner` can be made in the memory of a value of the type `ty`
    /// with the same size.
    fn has_room_for(&self, inner: TypeId, ty: TypeId) -> bool {
        let types = self.types();
        let is_object = |ty| types.is_aggregate(ty) && !types.is_zero_sized(ty);
        is_object(inner)
            && is_object(ty)
            && types.size_of(inner) == types.size_of(ty)
            && types.align_of(inner) <= types.align_of(ty)
    }

    /// The value of `inner` as one of the type `ty`, which has room for it.
    fn eval_as(&mut self, inner: &HirExpr, ty: TypeId, dst: Option<AggDst>) -> IrVal {
        let to = match dst {
            Some(d) => self.agg_dst_addr(d),
            None => self.alloc_temp_addr(ty),
        };
        match &inner.kind {
            // `ssa::vector_slots` makes one instruction of the stores of all lanes.
            HirExprKind::ArrayRepeat { value, len } if self.is_vector(ty) => {
                let to = Some(AggDst::FreshAddr(to));
                self.eval_array_repeat(value, *len, inner.ty, to, *len);
            }
            _ => {
                self.eval_part(inner, to, inner.ty, false);
            }
        }
        if self.terminated {
            return IrVal::Void;
        }
        if self.overflow_checks {
            self.check_tags(IrVal::Addr(to), ty);
        }
        IrVal::Addr(to)
    }

    /// The bytes of `inner` as a value of the type `ty`.
    fn eval_transmute(&mut self, inner: &HirExpr, ty: TypeId) -> IrVal {
        let v = self.eval_expr(inner);
        if self.terminated {
            return IrVal::Void;
        }
        if self.types().is_zero_sized(ty) {
            if self.overflow_checks {
                let nothing = self.b.imm(0);
                self.check_tags(IrVal::Addr(nothing), ty);
            }
            return IrVal::Void;
        }
        let types = self.types();
        let (size, room) = (types.size_of(inner.ty), types.size_of(ty));
        let is_number = |ty| !types.is_aggregate(ty) && matches!(types.size_of(ty), 1..=8);
        let at = if is_number(ty)
            && size >= room
            && let IrVal::Addr(from) | IrVal::Unaligned(from) = v
        {
            // The bytes are read where they are.
            let is_less_aligned = types.align_of(inner.ty) < types.align_of(ty);
            IrVal::at(from, v.stated_align() > 0 || is_less_aligned)
        } else if is_number(inner.ty) && size <= room {
            let slot = self.alloc_temp_slot(ty);
            let to = self.b.local_addr(slot);
            self.store_irval_to_addr(to, v, inner.ty, false);
            IrVal::Addr(to)
        } else {
            let align = types.align_of(ty).min(types.align_of(inner.ty)).max(1) as u32;
            let from = self.materialize_fresh_temp_addr(v, inner.ty);
            let to = self.alloc_temp_slot(ty);
            let to = self.b.local_addr(to);
            if size.min(room) > 0 {
                self.b.mcpy(to, from, size.min(room) as i64, align);
            }
            IrVal::Addr(to)
        };
        if self.overflow_checks {
            self.check_tags(at, ty);
        }
        if self.types().is_aggregate(ty) {
            return at;
        }
        IrVal::Scalar(self.as_scalar(at, ty))
    }

    /// Runs the destructor of the object to which `ptr` leads.
    fn eval_drop_dyn(&mut self, ptr: &HirExpr) {
        let object = self.eval_expr(ptr);
        if self.terminated {
            return;
        }
        let object = self.materialize_addr(object, ptr.ty);
        let (data, vtable) = self.load_wide(object);
        // The first word is null if there is nothing to drop.
        let drop_fn = self.load_word(vtable);
        let (bb_call, bb_done) = (self.b.new_block(), self.b.new_block());
        self.b.branch_nonzero(drop_fn, bb_call, bb_done);
        self.b.switch_to(bb_call);
        self.call_with_words(drop_fn, vec![data]);
        self.after_call();
        self.b.jmp(bb_done);
        self.b.switch_to(bb_done);
    }
}
