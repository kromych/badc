//! Available register banks, call preservation, and scratch requirements.

use super::*;
use crate::badc_codegen::ssa::{emit_common, liveness};

/// Floating-point scratch registers the emit pass needs: two operand
/// reloads, and on AArch64 a third for the fused multiply-add.
pub(crate) const FP_SCRATCH_COUNT: usize = 3;

/// The [`FP_SCRATCH_COUNT`] entries `target`'s lowering writes: x86-64
/// forms a spilled fused multiply-add in the second.
fn fp_scratch_count(target: Target) -> usize {
    if target.is_x86_64() {
        2
    } else {
        FP_SCRATCH_COUNT
    }
}
/// `RegBanks::fp_scratch` entry left when `-ffixed-` reserved every
/// candidate; a function that needs it is refused at the emit.
pub(crate) const NO_FP_SCRATCH: u8 = u8::MAX;

/// Registers the allocator may hand out for one compilation: the
/// target's banks minus the `-ffixed-` reservations. The emit pass keys
/// off this to map allocator indices to encoding bits.
#[derive(Debug, Clone)]
pub(crate) struct RegBanks {
    /// Callee-saved GPRs available for general use (excluding
    /// fp, lr, sp, scratch).
    pub callee_gprs: Vec<u8>,
    /// Caller-saved GPRs available. Live ranges that cross a
    /// call instruction must NOT be assigned here -- the
    /// allocator spills them to memory instead.
    pub caller_gprs: Vec<u8>,
    /// Callee-saved FP regs the allocator may use. AAPCS64 marks
    /// d8..d15 callee-saved; Win64 marks xmm6..xmm15 non-volatile and
    /// the x86_64 prologue/epilogue save and restore the full 128
    /// bits of each one the body uses. SysV AMD64 marks no xmm
    /// callee-saved.
    pub callee_fprs: Vec<u8>,
    /// Caller-saved FP regs (d0..d7 on aarch64; xmm0..xmm15 on
    /// x86_64).
    pub caller_fprs: Vec<u8>,
    /// FP registers the emit pass writes within one instruction's
    /// lowering, outside every bank; see [`FP_SCRATCH_COUNT`].
    pub fp_scratch: [u8; FP_SCRATCH_COUNT],
    /// A callee-saved FP register preserves only its low 64 bits
    /// across a call (AAPCS64 6.1.2), so a 128-bit value live across
    /// one cannot take the callee bank. False where the convention
    /// preserves the whole register, Win64 xmm6..xmm15 included.
    pub callee_fpr_low64_only: bool,
    /// What a callee-saved register costs in [`cost_weights`] units: the
    /// prologue's save and the epilogue's restore, once per call of the
    /// function. AArch64 saves the registers in pairs, so each costs half.
    pub open_cost: u64,
    /// The coloring is repeated with each callee-saved register whose
    /// holders' spills cost less than its opening withheld (x86-64), so a
    /// node may open one at no cost of its own.
    pub withholds: bool,
}

impl RegBanks {
    /// The banks with nothing reserved.
    pub fn for_target(target: Target) -> Self {
        Self::new(target, FixedRegs::NONE)
    }

    /// The target's banks minus `fixed`. The FP scratch takes the first
    /// unreserved candidates of the target's row, and the row's other
    /// volatile registers join the caller-saved bank; when fewer than
    /// [`FP_SCRATCH_COUNT`] remain it takes the callee-saved FP bank's
    /// tail out of the bank, and the prologue saves what the body
    /// touches ([`fp_scratch_demand`]). What is still missing is
    /// [`NO_FP_SCRATCH`].
    pub fn new(target: Target, fixed: FixedRegs) -> Self {
        Self::with_fp_saved(target, fixed, |r| fp_callee_saved(target, r))
    }

    /// With the frame pointer (`rbp` on x86-64, `x29` on Linux AArch64) as a
    /// callee-saved register where `func` keeps no frame pointer
    /// (`FunctionSsa::frees_rbp`) and `-ffixed-` leaves it.
    pub(crate) fn with_free_rbp(
        mut self,
        func: &FunctionSsa,
        target: Target,
        fixed: FixedRegs,
    ) -> Self {
        if !func.frees_rbp {
            return self;
        }
        if target.is_x86_64() {
            if !fixed.has_gpr(5) {
                let pos = self
                    .callee_gprs
                    .iter()
                    .position(|&r| r >= 8)
                    .unwrap_or(self.callee_gprs.len());
                self.callee_gprs.insert(pos, 5);
            }
        } else if matches!(target, Target::ElfAarch64(_)) && !fixed.has_gpr(29) {
            self.callee_gprs.push(29);
        }
        self
    }

    /// The banks of an SVE-PCS function that reaches no code of another
    /// standard: z16-z23 are callee-saved as z8-z15 are (AAPCS64 6.1.3), so
    /// z24-z31 come first after z0-z7. A base-PCS callee may change z16-z31.
    pub fn sve_pcs(target: Target, fixed: FixedRegs) -> Self {
        Self::with_fp_saved(target, fixed, |r| (8..=23).contains(&r))
    }

    /// The banks where `fp_saved` names the callee-saved FP registers.
    fn with_fp_saved(target: Target, fixed: FixedRegs, fp_saved: impl Fn(u8) -> bool) -> Self {
        let rows = Rows::for_target(target);
        let keep = |bank: &[u8], reserved: fn(FixedRegs, u8) -> bool| -> Vec<u8> {
            bank.iter()
                .copied()
                .filter(|&r| !reserved(fixed, r))
                .collect()
        };
        let mut callee_fprs = keep(rows.callee_fprs, FixedRegs::has_fpr);
        let mut caller_fprs = keep(rows.caller_fprs, FixedRegs::has_fpr);
        let mut fp_scratch = [NO_FP_SCRATCH; FP_SCRATCH_COUNT];
        let count = fp_scratch_count(target);
        let mut n = 0usize;
        for r in rows
            .fp_scratch
            .iter()
            .copied()
            .filter(|&r| !fixed.has_fpr(r))
        {
            if n < count {
                fp_scratch[n] = r;
                n += 1;
            } else if !fp_saved(r) {
                caller_fprs.push(r);
            } else if !callee_fprs.contains(&r) {
                callee_fprs.push(r);
            }
        }
        while n < count {
            let Some(r) = callee_fprs.pop() else { break };
            fp_scratch[n] = r;
            n += 1;
        }
        let mut caller_gprs = keep(rows.caller_gprs, FixedRegs::has_gpr);
        if target.is_x86_64() && scratch_pair_first() {
            caller_gprs.sort_by_key(|r| !X86_SCRATCH_PAIR.contains(r));
        }
        Self {
            callee_gprs: keep(rows.callee_gprs, FixedRegs::has_gpr),
            caller_gprs,
            callee_fprs,
            caller_fprs,
            fp_scratch,
            callee_fpr_low64_only: !target.is_x86_64(),
            open_cost: if target.is_aarch64() { 1 } else { 2 } * (FREQ_ONE + STATIC_COST),
            withholds: target.is_x86_64(),
        }
    }
}

/// True when the target's ABI requires a callee to preserve FP register
/// `r`: d8..d15 under AAPCS64, xmm6..xmm15 under Win64, none under
/// System V.
pub(crate) fn fp_callee_saved(target: Target, r: u8) -> bool {
    match target {
        Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_) => {
            (8..=15).contains(&r)
        }
        Target::PeX64(_) => (6..=15).contains(&r),
        Target::ElfX64(_)
        | Target::Wasm32
        | Target::Wasm32Wasi
        | Target::Wasm64
        | Target::Wasm64Wasi => false,
    }
}

/// Whether a callee-saved FP register of `target` keeps a value of `width`
/// across a call: Win64 saves the whole of xmm6..xmm15, AAPCS64 the low 64
/// bits of v8..v15, System V none, and no convention a wider register.
pub(crate) fn callee_saved_keeps(target: Target, width: VecWidth) -> bool {
    match width {
        VecWidth::Scalar => (0..32).any(|r| fp_callee_saved(target, r)),
        VecWidth::V128 => matches!(target, Target::PeX64(_)),
        _ => false,
    }
}

/// `row`'s callee-saved `(gpr, fpr)` masks less the `-ffixed-` registers.
fn preserved_regs(row: Target, fixed: FixedRegs) -> (u32, u32) {
    let gpr = Rows::for_target(row)
        .callee_gprs
        .iter()
        .fold(0u32, |m, &r| m | 1 << r);
    let fpr = (0..u32::BITS as u8)
        .filter(|&r| fp_callee_saved(row, r))
        .fold(0u32, |m, r| m | 1 << r);
    (gpr & !fixed.gpr, fpr & !fixed.fpr)
}

/// The `(gpr, fpr)` masks a naked function's code leaves alone: the
/// callee-saved ones, which no prologue saves, and those its arguments
/// arrive in, every one if variadic, with al (AMD64 psABI 3.5.7).
pub(crate) fn naked_kept_regs(func: &FunctionSsa, target: Target) -> (u32, u32) {
    use crate::badc_codegen::ArgPlacement as P;
    let row = target.abi_row(func.conv);
    let abi = row.abi();
    let (mut gpr, mut fpr) = preserved_regs(row, FixedRegs::NONE);
    let int_mask = |regs: &[u8]| regs.iter().fold(0u32, |m, &r| m | 1 << r);
    if func.is_variadic {
        gpr |= int_mask(abi.int_arg_regs) | u32::from(matches!(row, Target::ElfX64(_)));
        fpr |= (1u32 << if abi.position_indexed_args { 4 } else { 8 }) - 1;
    }
    if func.indirect_result_slot != 0 {
        gpr |= if target.is_aarch64() {
            1 << 8
        } else {
            int_mask(&abi.int_arg_regs[..1])
        };
    }
    for p in emit_common::param_placements_common(func, abi) {
        match p {
            P::IntReg(r) => gpr |= 1 << r,
            P::FpReg(r) => fpr |= 1 << r,
            P::StructRegs { regs, n, .. } => {
                for c in &regs[..n as usize] {
                    *if c.is_fp { &mut fpr } else { &mut gpr } |= 1 << c.reg;
                }
            }
            _ => {}
        }
    }
    (gpr, fpr)
}

/// The volatile integer bank and its subset used by this body before
/// removing the ABI result. Count both ends of incoming parameter moves:
/// an argument still lives in its source register after a copy or spill.
///
/// The allocator does not place every temporary. Calls and inline assembly
/// can clobber the entire volatile bank. Likewise, the copy and intrinsic
/// lowerings borrow free registers outside the allocation. For these paths
/// include every candidate, even if a particular encoding needs fewer.
pub(crate) fn used_volatile_gprs(
    func: &FunctionSsa,
    alloc: &Allocation,
    target: Target,
    fixed: FixedRegs,
    home_store_dead: &[bool],
) -> (u32, u32) {
    use crate::badc_codegen::ArgPlacement as P;
    let row = target.abi_row(func.conv);
    let mask = |regs: &[u8]| regs.iter().fold(0u32, |m, &r| m | 1 << r);
    // x16 and x17 are reserved for the AArch64 emitter. x18 belongs to
    // the platform (including the shadow call stack) and is never cleared.
    let arm = target.is_aarch64();
    let scratch = if arm { (1 << 16) | (1 << 17) } else { 0 };
    let volatile = (mask(Rows::for_target(row).caller_gprs) | scratch) & !fixed.gpr;
    let mut used = 0;
    let abi = row.abi();
    if func.is_variadic {
        used |= mask(abi.int_arg_regs) | u32::from(matches!(row, Target::ElfX64(_)));
    }
    if func.indirect_result_slot != 0 {
        used |= if arm {
            1 << 8
        } else {
            1 << abi.int_arg_regs[0]
        };
    }
    let params = emit_common::param_placements_common(func, abi);
    for (i, p) in params.iter().enumerate() {
        if home_store_dead.get(i) == Some(&true) {
            continue;
        }
        match p {
            P::IntReg(r) => used |= 1 << r,
            P::StructRegs { regs, n, .. } => {
                for c in &regs[..*n as usize] {
                    if !c.is_fp {
                        used |= 1 << c.reg;
                    }
                }
            }
            _ => {}
        }
    }
    for (i, inst) in func.insts.iter().enumerate() {
        if emit_common::is_dead_pure(func, i as ValueId, alloc) {
            continue;
        }
        if let Place::IntReg(r) = alloc.places[i] {
            used |= 1 << r;
        }
        if let Some((false, r)) = incoming_reg(&params, inst) {
            used |= 1 << r;
        }
        if !arm {
            used |= u32::from(x86_implicit_writes(inst));
        }
        if matches!(
            inst,
            Inst::Call { .. }
                | Inst::CallExt { .. }
                | Inst::CallIndirect { .. }
                | Inst::InlineAsm { .. }
                | Inst::Intrinsic { .. }
                | Inst::Mcpy { .. }
                | Inst::Mzero { .. }
                | Inst::AtomicCas16 { .. }
                | Inst::TlsAddr(_)
        ) {
            return (volatile, volatile);
        }
    }
    // The indirect AAPCS64 aggregate copy can stage through x0 and x1.
    if arm
        && func
            .ret_agg
            .is_some_and(|i| func.agg_descs[i as usize].size > 16)
    {
        used |= 3;
    }
    (volatile, used & volatile)
}

/// Integer result locations for a return already split into ABI parts.
pub(crate) fn part_result_gprs(fp_mask: u64, n: usize, target: Target) -> u32 {
    let (ints, _) = agg_return_regs(target);
    let count = (0..n).filter(|&i| fp_mask >> i & 1 == 0).count();
    ints.iter().take(count).fold(0, |m, &r| m | 1 << r)
}

/// The registers of `kept`'s preserved set that the call `inst` may change:
/// those its callee's convention leaves volatile (AMD64 psABI 3.2.1).
pub(crate) fn call_clobbers(
    inst: &Inst,
    target: Target,
    kept: Target,
    fixed: FixedRegs,
) -> (u32, u32) {
    let Some(conv) = inst.call_conv() else {
        return (0, 0);
    };
    let callee = target.abi_row(conv);
    if callee == kept {
        return (0, 0);
    }
    let (kg, kf) = preserved_regs(kept, fixed);
    let (cg, cf) = preserved_regs(callee, fixed);
    (kg & !cg, kf & !cf)
}

/// The registers of `kept`'s preserved set one of the calls may change; under
/// `general_regs_only`, of the vector registers only the marshal's.
pub(super) fn call_saves(
    func: &FunctionSsa,
    target: Target,
    kept: Target,
    fixed: FixedRegs,
) -> (u32, u32) {
    if func.is_naked {
        return (0, 0);
    }
    func.insts.iter().fold((0, 0), |(g, f), inst| {
        let (cg, mut cf) = call_clobbers(inst, target, kept, fixed);
        if func.general_regs_only {
            cf &= (1u32 << fp_arg_count(inst).min(8)) - 1;
        }
        (g | cg, f | cf)
    })
}

/// Per phi-class root, the [`call_clobbers`] of the calls the value lives
/// across.
pub(super) fn call_forbid_masks(
    func: &FunctionSsa,
    liveness: &liveness::Liveness,
    target: Target,
    fixed: FixedRegs,
    node_of: &[ValueId],
) -> Vec<(u32, u32)> {
    let clobbers = |inst: &Inst| call_clobbers(inst, target, target, fixed);
    let is_site = |inst: &Inst| clobbers(inst) != (0, 0);
    if !func.insts.iter().any(is_site) {
        return Vec::new();
    }
    let mut out = alloc::vec![(0u32, 0u32); func.insts.len()];
    for (site, live) in liveness.values_live_after(func, &is_site) {
        let (gpr, fpr) = clobbers(&func.insts[site as usize]);
        for v in live {
            let entry = &mut out[node_of[v as usize] as usize];
            entry.0 |= gpr;
            entry.1 |= fpr;
        }
    }
    out
}

/// The values in [`X86_SCRATCH_PAIR`] at the x86-64 sites whose lowering
/// would find fewer than two scratch registers ([`scratch_room`]): an
/// instruction's operands and result, the phi moves of an edge that stage
/// through scratch, the parameters an entry places. Kept off the pair,
/// they leave it to the site, which then borrows it at worst. With `broad`,
/// every integer value a starved instruction reads or writes, whatever its
/// place.
pub(super) fn x86_scratch_starved(
    func: &FunctionSsa,
    target: Target,
    alloc: &Allocation,
    sites: &ScratchSites,
    broad: bool,
) -> Vec<ValueId> {
    let in_pair = |v: ValueId| matches!(alloc.places.get(v as usize), Some(Place::IntReg(r)) if X86_SCRATCH_PAIR.contains(r));
    let starved = |order: &[u8], touched: u16| scratch_room(order, sites.writable, touched) < 2;
    let int = |u: ValueId| {
        (u as usize) < func.insts.len() && !alloc.is_fp_value(&func.insts[u as usize], u)
    };
    let kept = |u: ValueId| if broad { int(u) } else { in_pair(u) };
    let tls = tls_addr_is_call(target, func);
    let mut out = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        let v = v as ValueId;
        if matches!(inst, Inst::Phi { .. })
            || is_call_site(inst, tls)
            || emit_common::is_dead_pure(func, v, alloc)
            || !starved(&X86_SCRATCH_ORDER, sites.masks.touched[v as usize])
        {
            continue;
        }
        if produces_value(inst) && kept(v) {
            out.push(v);
        }
        for_each_operand(inst, |op| {
            if kept(op) {
                out.push(op);
            }
            if matches!(
                func.insts.get(op as usize),
                Some(Inst::Load { .. } | Inst::LoadIndexed { .. })
            ) && alloc.use_counts.get(op as usize) == Some(&1)
            {
                for_each_operand(&func.insts[op as usize], |w| {
                    if kept(w) {
                        out.push(w);
                    }
                });
            }
        });
    }
    let reg = |v: ValueId| match alloc.places.get(v as usize) {
        Some(&Place::IntReg(r)) => 1u16 << r,
        _ => 0,
    };
    for b in 0..func.blocks.len() {
        let b = b as crate::badc_codegen::ir::BlockId;
        let (staged, moved) = crate::badc_codegen::x86_64::emit::edge_moves_of(func, alloc, b);
        let touched = moved.iter().fold(0, |m, &v| m | reg(v));
        if staged && starved(&X86_MOVE_ORDER, touched) {
            out.extend(moved.into_iter().filter(|&v| in_pair(v)));
        }
    }
    let args = target.abi_for(func.conv).int_arg_regs;
    let params: Vec<ValueId> = (0..func.insts.len() as ValueId)
        .filter(|&v| {
            matches!(
                func.insts[v as usize],
                Inst::ParamRef { .. } | Inst::ParamPart { .. }
            )
        })
        .collect();
    let touched = params
        .iter()
        .fold(args.iter().fold(0u16, |m, &r| m | 1 << r), |m, &v| {
            m | reg(v)
        });
    if starved(&X86_MOVE_ORDER, touched) {
        out.extend(params.into_iter().filter(|&v| in_pair(v)));
    }
    out
}

/// The values in [`X86_SCRATCH_PAIR`] that an instruction inside a loop
/// would borrow the register of: one reading or writing a spill slot, which
/// stages through scratch, where no two scratch registers are free. A
/// borrow there stores and reloads on every iteration; kept off the pair,
/// the value leaves the pair to the staging, as with 13 registers. With
/// `broad`, every integer value living through such a site.
pub(super) fn x86_scratch_borrowed_in_loops(
    func: &FunctionSsa,
    target: Target,
    alloc: &Allocation,
    sites: &ScratchSites,
    broad: bool,
    depth: &[u32],
) -> Vec<ValueId> {
    let tls = tls_addr_is_call(target, func);
    let block_of = crate::badc_codegen::passes::constfold_branch::block_index(func);
    let spilled = |v: ValueId| matches!(alloc.places.get(v as usize), Some(Place::Spill(_)));
    let mut sites_in: Vec<(ValueId, u16)> = Vec::new();
    for (v, inst) in func.insts.iter().enumerate() {
        let looped = (block_of.get(v))
            .and_then(|&b| depth.get(b as usize))
            .is_some_and(|&d| d > 0);
        let through = sites.masks.through[v];
        if !looped
            || matches!(inst, Inst::Phi { .. })
            || is_call_site(inst, tls)
            || emit_common::is_dead_pure(func, v as ValueId, alloc)
            || scratch_room(
                &X86_SCRATCH_ORDER,
                sites.writable,
                sites.masks.touched[v] | through,
            ) >= 2
        {
            continue;
        }
        let mut stages = spilled(v as ValueId);
        for_each_operand(inst, |op| stages |= spilled(op));
        let pair = X86_SCRATCH_PAIR.iter().fold(0u16, |m, &r| m | 1 << r) & through;
        if stages && pair != 0 {
            sites_in.push((v as ValueId, pair));
        }
    }
    // A value lives over `[v, last_use[v]]` (`Allocation::last_use`).
    let mut out = Vec::new();
    for (u, inst) in func
        .insts
        .iter()
        .enumerate()
        .filter(|_| !sites_in.is_empty())
    {
        if !produces_value(inst) || alloc.is_fp_value(inst, u as ValueId) {
            continue;
        }
        let held = match alloc.places[u] {
            Place::IntReg(r) if X86_SCRATCH_PAIR.contains(&r) => 1u16 << r,
            _ if broad => u16::MAX,
            _ => continue,
        };
        let end = alloc.last_use.get(u).copied().unwrap_or(0);
        let next = sites_in.partition_point(|&(v, _)| v <= u as ValueId);
        if (sites_in[next..].iter())
            .take_while(|&&(v, _)| v <= end)
            .any(|&(_, pair)| pair & held != 0)
        {
            out.push(u as ValueId);
        }
    }
    out
}

/// How many registers of `order` an x86-64 site may take as scratch:
/// writable, and neither read nor written by the site.
pub(crate) fn scratch_room(order: &[u8], writable: u16, touched: u16) -> usize {
    order
        .iter()
        .filter(|&&r| writable >> r & 1 != 0 && touched >> r & 1 == 0)
        .count()
}

/// x86-64 values kept off [`X86_SCRATCH_PAIR`] where a lowering takes
/// that pair as scratch and cannot borrow it from a value: the operands of
/// a call, whose marshal moves rsp before it stages; the operands and
/// outputs of an inline-asm statement and the values live across it, whose
/// lowering stages through the pair; and the values live out of a block
/// whose terminator jumps through a register, and its operands, as no code
/// runs past the jump to give a borrowed register back.
pub(super) fn x86_scratch_pair_forbid(
    func: &FunctionSsa,
    liveness: &liveness::Liveness,
    target: Target,
) -> Vec<bool> {
    if !target.is_x86_64() {
        return Vec::new();
    }
    let n = func.insts.len();
    let tls = tls_addr_is_call(target, func);
    let mut out = vec![false; n];
    let mark = |v: ValueId, out: &mut Vec<bool>| {
        if (v as usize) < n {
            out[v as usize] = true;
        }
    };
    for (v, inst) in func.insts.iter().enumerate() {
        if is_call_site(inst, tls) || matches!(inst, Inst::InlineAsm { .. }) {
            for_each_operand(inst, |op| {
                mark(op, &mut out);
                // A call reads an aggregate argument's parts in place.
                if let Some(parts @ Inst::AggParts { .. }) = func.insts.get(op as usize) {
                    for_each_operand(parts, |p| mark(p, &mut out));
                }
            });
        }
        if matches!(inst, Inst::AsmOut { .. }) {
            mark(v as ValueId, &mut out);
        }
    }
    let asm = |inst: &Inst| matches!(inst, Inst::InlineAsm { .. });
    for (_, live) in liveness.values_live_after(func, &asm) {
        for u in live {
            mark(u, &mut out);
        }
    }
    for (b, blk) in func.blocks.iter().enumerate() {
        if matches!(
            blk.terminator,
            Terminator::JumpTable { .. } | Terminator::GotoIndirect { .. }
        ) {
            liveness
                .block_liveness()
                .for_each_live_out(b as crate::badc_codegen::ir::BlockId, |v| mark(v, &mut out));
            blk.terminator.for_each_operand(|v| mark(v, &mut out));
        }
    }
    out
}

/// Each call with the values live across it, for the saves around calls;
/// empty where the function may not save around one: it calls a
/// returns-twice function, has a `__try` region, or has no frame.
pub(super) fn call_crossings(
    func: &FunctionSsa,
    liveness: &liveness::Liveness,
    target: Target,
) -> Vec<(ValueId, Vec<ValueId>)> {
    if func.has_returns_twice_call || func.has_seh() || func.is_naked {
        return Vec::new();
    }
    let tls = tls_addr_is_call(target, func);
    liveness.values_live_after(func, &|inst: &Inst| is_call_site(inst, tls))
}

/// Per phi-class root, the result registers the `RetPart`s of a call it
/// lives across read: a save around that call is restored into its
/// register before they are read.
pub(super) fn ret_part_crossing_forbid(
    func: &FunctionSsa,
    target: Target,
    crossings: &[(ValueId, Vec<ValueId>)],
    node_of: &[ValueId],
) -> Vec<(u64, u64)> {
    let read = ret_part_reads(func, target);
    if read.is_empty() {
        return Vec::new();
    }
    let mut out = alloc::vec![(0u64, 0u64); func.insts.len()];
    for (site, live) in crossings {
        if let Some(&(gpr, fpr)) = read.get(site) {
            for &v in live {
                let entry = &mut out[node_of[v as usize] as usize];
                entry.0 |= gpr;
                entry.1 |= fpr;
            }
        }
    }
    out
}

/// Per call followed by `RetPart`s, the result registers they read, as
/// integer and floating-point masks.
pub(super) fn ret_part_reads(func: &FunctionSsa, target: Target) -> BTreeMap<ValueId, (u64, u64)> {
    let tls = tls_addr_is_call(target, func);
    let mut read: BTreeMap<ValueId, (u64, u64)> = BTreeMap::new();
    for block in &func.blocks {
        let mut site = None;
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if is_call_site(inst, tls) {
                site = Some(v);
            } else if let (Some(s), Some((fp, reg))) = (site, ret_part_reg(target, inst)) {
                let entry = read.entry(s).or_default();
                if fp {
                    entry.1 |= 1 << reg;
                } else {
                    entry.0 |= 1 << reg;
                }
            }
        }
    }
    read
}

/// Per phi-class root, what keeping it in a caller-saved register across
/// the calls it lives across ([`call_crossings`]) costs: a store and a
/// load at each, by the call block's `weights` ([`cost_weights`]).
pub(super) fn call_save_costs(
    func: &FunctionSsa,
    crossings: &[(ValueId, Vec<ValueId>)],
    node_of: &[ValueId],
    weights: &[u64],
) -> Vec<u64> {
    let mut cost = alloc::vec![0u64; func.insts.len()];
    if crossings.is_empty() {
        return cost;
    }
    let mut block_of = alloc::vec![0usize; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            block_of[v as usize] = b;
        }
    }
    for (site, live) in crossings {
        let b = block_of[*site as usize];
        let w = weights[b].saturating_mul(2);
        let mut roots: Vec<ValueId> = live.iter().map(|&v| node_of[v as usize]).collect();
        roots.sort_unstable();
        roots.dedup();
        for r in roots {
            cost[r as usize] = cost[r as usize].saturating_add(w);
        }
    }
    cost
}

/// The target's full register banks.
struct Rows {
    callee_gprs: &'static [u8],
    caller_gprs: &'static [u8],
    callee_fprs: &'static [u8],
    caller_fprs: &'static [u8],
    /// FP scratch candidates in preference order: the registers the
    /// default configuration uses, then the ones a reserved scratch
    /// moves to, which otherwise join the caller-saved bank when
    /// volatile.
    fp_scratch: &'static [u8],
}

impl Rows {
    /// Pick the register set for the target. Concrete register
    /// numbers match the per-arch encoders' Reg(N) constants;
    /// the allocator only needs the IDs to record placement
    /// decisions.
    fn for_target(target: Target) -> Self {
        match target {
            Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_) => Self {
                // AAPCS64 caller-saved (volatile) registers: x0..x7
                // are the arg / return regs, x8 is the indirect-return
                // slot, x9..x15 are general scratch. A single flat
                // caller-saved pool lets the coalescing-hint pass
                // place a call-argument value directly in its target
                // arg register so the `mov x0..x7, xN` setup
                // disappears. x16 / x17 are the encoder scratch
                // (large-immediate and adrp / add fixups), x18 is the
                // Windows platform register, x19 is the emit pass's third
                // scratch (`ScratchPool::third`); all stay reserved.
                // AAPCS64 callee-saved (non-volatile) GPRs are
                // x19..x28, so the bank starts at x20 and runs through
                // x28.
                callee_gprs: &[20, 21, 22, 23, 24, 25, 26, 27, 28],
                caller_gprs: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                callee_fprs: &[8, 9, 10, 11, 12, 13, 14, 15],
                caller_fprs: &[0, 1, 2, 3, 4, 5, 6, 7],
                // d16..d18 are the emit pass's scratch; d19..d31 join the
                // caller-saved bank (`RegBanks::new`).
                fp_scratch: &[
                    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
                ],
            },
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => Self {
                callee_gprs: &[],
                caller_gprs: &[],
                callee_fprs: &[],
                caller_fprs: &[],
                fp_scratch: &[],
            },
            Target::ElfX64(_) => Self {
                // System V x86_64. Callee-saved: rbx, r12, r13, r14,
                // r15. Caller-saved: rax, the argument registers rdi,
                // rsi, rdx, rcx, r8, r9, and r10 and r11 last, which a
                // lowering takes first as scratch when no value holds
                // them (`ScratchPlan`).
                callee_gprs: &[3, 14, 15, 13, 12],
                caller_gprs: &[0, 1, 2, 6, 7, 8, 9, 10, 11],
                callee_fprs: &[],
                caller_fprs: &[0, 1, 2, 3, 4, 5, 6, 7],
                // xmm14 / xmm15 are the emit pass's scratch; xmm8..xmm13
                // join the caller-saved bank (`RegBanks::new`).
                fp_scratch: &[14, 15, 8, 9, 10, 11, 12, 13],
            },
            Target::PeX64(_) => Self {
                // Win64 callee-saved GPRs: rbx, rsi, rdi, r12, r13, r14,
                // r15. Caller-saved: rax, the argument registers rcx,
                // rdx, r8, r9, and r10 and r11 last, as on System V.
                callee_gprs: &[3, 6, 7, 14, 15, 13, 12],
                caller_gprs: &[0, 1, 2, 8, 9, 10, 11],
                // Win64 marks xmm6..xmm15 non-volatile (callee-saved);
                // the prologue and every epilogue path save and restore
                // the full 128 bits of each one the body uses, so the
                // allocator may hold a live-across-call FP value there.
                callee_fprs: &[6, 7, 8, 9, 10, 11, 12, 13, 14],
                caller_fprs: &[0, 1, 2, 3],
                fp_scratch: &[4, 5, 15],
            },
        }
    }
}

/// The registers an x86-64 lowering takes as scratch, in order: the pair,
/// then r9 and r8, then r15 and r14. Each is one of r8-r15 other than r12
/// and r13, which an encoding names through REX bits with no SIB byte or
/// displacement.
pub(crate) const X86_SCRATCH_ORDER: [u8; 6] = [10, 11, 9, 8, 15, 14];

/// The registers an x86-64 parallel copy of places takes as scratch, in
/// order: its moves encode any general register, so every one other than
/// rsp and rbp serves.
pub(crate) const X86_MOVE_ORDER: [u8; 14] = [10, 11, 9, 8, 0, 1, 2, 6, 7, 3, 12, 13, 14, 15];

/// What the x86-64 emitter plans each site's scratch from
/// ([`Allocation::scratch_sites`]).
#[derive(Debug, Clone)]
pub struct ScratchSites {
    pub masks: liveness::RegisterMasks,
    /// The first of the two spill slots past the allocation's own that a
    /// borrowed scratch register keeps its value in, which the frame adds
    /// once a site borrows one.
    pub borrow_slot: u32,
    /// The general registers a lowering may write: the convention's
    /// caller-saved ones and the callee-saved ones the prologue saves.
    pub writable: u16,
}

impl ScratchSites {
    /// The registers no value holds that the site of `v` may write as its
    /// scratch: the first two of the order the emitter plans the site from.
    pub(super) fn unheld_scratch(&self, v: usize) -> u16 {
        let held = self.masks.touched[v] | self.masks.through[v];
        let unheld = (X86_SCRATCH_ORDER.iter()).filter(|&&r| (self.writable & !held) >> r & 1 != 0);
        unheld.take(2).fold(0, |m, &r| m | 1 << r)
    }
}

/// The x86-64 registers a lowering takes first as scratch
/// (`ScratchPlan`), which the caller-saved banks list last.
pub(crate) const X86_SCRATCH_PAIR: [u8; 2] = [10, 11];

/// General-purpose registers the allocator may use for `target`, after
/// the codegen-test bank caps (`BADC_MAX_GPR` / the per-thread override).
/// The scalar-promotion pass (`passes::sroa`) uses this as the ceiling on
/// how many array element slots it lifts to registers: promoting more
/// loop-carried values than the file holds spills them back to the frame
/// at a net loss, so an array whose element count would overflow the file
/// stays memory-resident.
pub(crate) fn usable_gpr_count(target: Target, fixed: FixedRegs) -> usize {
    if target.is_wasm() {
        return WASM_BANKS.total[0] as usize;
    }
    let banks = RegBanks::new(target, fixed);
    let (max_gpr, _) = pool_size_limits();
    (banks.caller_gprs.len() + banks.callee_gprs.len()).min(max_gpr)
}

/// The caller-saved part of [`usable_gpr_count`].
pub(crate) fn caller_gpr_count(target: Target, fixed: FixedRegs) -> usize {
    if target.is_wasm() {
        return (WASM_BANKS.total[0] - WASM_BANKS.callee[0]) as usize;
    }
    let banks = RegBanks::new(target, fixed);
    let (max_gpr, _) = pool_size_limits();
    banks.caller_gprs.len().min(max_gpr)
}

/// Registers `color_graph` may hand out, indexed `[integer, FP]`, after
/// the bank size caps. `callee` is the subset a value whose live range
/// spans a call must come from. `passes::cse` compares the live-value
/// counts a merge would raise against these.
#[derive(Clone, Copy)]
pub(crate) struct BankCapacity {
    pub total: [u32; 2],
    pub callee: [u32; 2],
}

/// A Wasm function's values are locals, which the engine assigns to its
/// target's registers; the profitability gates take a bank of 32 per class,
/// 16 of them kept across a call.
pub(crate) const WASM_BANKS: BankCapacity = BankCapacity {
    total: [32, 32],
    callee: [16, 16],
};

pub(crate) fn bank_capacity(target: Target, fixed: FixedRegs) -> BankCapacity {
    if target.is_wasm() {
        return WASM_BANKS;
    }
    let banks = RegBanks::new(target, fixed);
    let (max_gpr, max_fpr) = pool_size_limits();
    let cap = |bank: &[u8], max: usize| bank.len().min(max) as u32;
    BankCapacity {
        total: [
            cap(&banks.callee_gprs, max_gpr) + cap(&banks.caller_gprs, max_gpr),
            cap(&banks.callee_fprs, max_fpr) + cap(&banks.caller_fprs, max_fpr),
        ],
        callee: [
            cap(&banks.callee_gprs, max_gpr),
            cap(&banks.callee_fprs, max_fpr),
        ],
    }
}

/// Which entries of `RegBanks::fp_scratch` the body can write. The
/// handlers stage spilled FP destinations and materialized operands
/// through the first, break FP move cycles / build sign masks / narrow
/// f64->f32 through the second, and the FMA lowering uses the third as
/// its accumulator slot. Every use of the first two materializes or
/// produces an FP value, so any FP-classed value implies the demand.
/// A scratch the target's ABI marks callee-saved (the AAPCS64
/// d8..d15 tail taken under `-ffixed-`, or a Win64 fallback off a
/// reserved volatile scratch) then joins the prologue's save list, so
/// a foreign caller holding a live value there across a call into this
/// code does not see it corrupted. A zero fill or a population count
/// writes no scratch that owes a save ([`free_fp_register`]).
pub(crate) fn fp_scratch_demand(func: &FunctionSsa, target: Target) -> [bool; FP_SCRATCH_COUNT] {
    // Tail-call forwarders jmp out with no epilogue, so a saved register
    // could never be restored; they touch no FP scratch either.
    if func
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Terminator::TailExt(_)))
    {
        return [false; FP_SCRATCH_COUNT];
    }
    let simd = func.insts.iter().any(|i| matches!(i, Inst::Simd { .. }));
    let fp_work = simd || func.insts.iter().any(produces_fp_result);
    let fma = func.insts.iter().any(|i| matches!(i, Inst::Fma { .. }));
    [fp_work, fp_work, fma && fp_scratch_count(target) > 2]
}

/// Why `func` cannot be emitted with `fp_scratch`: an entry it needs
/// ([`fp_scratch_demand`]) is [`NO_FP_SCRATCH`]. `None` when it can.
pub(crate) fn fp_scratch_shortfall(
    func: &FunctionSsa,
    target: Target,
    fp_scratch: [u8; FP_SCRATCH_COUNT],
) -> Option<&'static str> {
    let demand = fp_scratch_demand(func, target);
    (0..FP_SCRATCH_COUNT)
        .any(|i| demand[i] && fp_scratch[i] == NO_FP_SCRATCH)
        .then_some(
            "`-ffixed-` leaves no floating-point scratch register for the \
             function's floating-point work",
        )
}

/// An FP register one instruction's lowering may write without a save: the scratch if
/// volatile or already saved, else a volatile bank register holding no value of the function.
pub(crate) fn free_fp_register(
    func: &FunctionSsa,
    alloc: &Allocation,
    target: Target,
    fixed: FixedRegs,
) -> Option<u8> {
    let conv_target = target.abi_row(func.conv);
    let volatile = |r: u8| !fp_callee_saved(target, r) && !fp_callee_saved(conv_target, r);
    let scratch = alloc.fp_scratch[0];
    if scratch != NO_FP_SCRATCH && (volatile(scratch) || alloc.fp_used.contains(&scratch)) {
        return Some(scratch);
    }
    // A tail-call forwarder passes its incoming FP arguments on in the bank.
    if func
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Terminator::TailExt(_)))
    {
        return None;
    }
    RegBanks::new(target, fixed)
        .caller_fprs
        .iter()
        .rev()
        .copied()
        .find(|&r| volatile(r) && !alloc.places.contains(&Place::FpReg(r)))
}
