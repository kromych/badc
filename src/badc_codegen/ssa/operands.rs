//! What the lowering reads: the operand walk the allocator and the passes
//! share, and the use counts taken over it.

use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;

use crate::badc_codegen::ir::{FunctionSsa, Inst, ValueId};

/// More bytes than any object has. Sums of a few numbers up to it do not
/// overflow.
pub(crate) const MAX_REACH: i64 = 1 << 60;

/// The bytes of an object that an access of `width` bytes takes, `disp` from
/// an address that is `offset` from the start of the object. `None` for bytes
/// that no object has. Code that does not run can add constants of any size to
/// an address, and `offset` is their sum modulo 2^64.
pub(crate) fn accessed(offset: i64, disp: i64, width: i64) -> Option<Range<i64>> {
    let start = offset.checked_add(disp)?;
    let end = start.checked_add(width)?;
    (-MAX_REACH <= start && start <= end && end <= MAX_REACH).then_some(start..end)
}

/// A rewrite can need all reader edges, including dead ones. Allocation
/// needs only the reads that will lower. Only the latter depend on the
/// floating-point environment. One revision of both is kept, and the
/// immutable vectors are shared across readers and cloned functions.
#[derive(Clone, Default)]
pub struct UseCounts {
    raw: Option<Arc<Vec<u32>>>,
    live: Option<Arc<Vec<u32>>>,
}

/// The state of the arrays that the counts are taken over.
pub type CountsKey = (u64, u64, bool);

#[cfg(feature = "codegen_test")]
impl UseCounts {
    pub(crate) fn bytes(&self) -> usize {
        let of = |c: &Option<Arc<Vec<u32>>>| c.as_ref().map_or(0, |c| c.capacity() * 4 + 40);
        of(&self.raw) + of(&self.live)
    }
}

#[cfg(feature = "codegen_test")]
fn profiling() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("BADC_OPERAND_STATS").is_some())
}

#[cfg(feature = "codegen_test")]
#[track_caller]
fn record(kind: &str, rows: usize) {
    if profiling() {
        let at = core::panic::Location::caller();
        std::eprintln!("operands {kind} {rows} {}:{}", at.file(), at.line());
    }
}

#[cfg(feature = "codegen_test")]
pub(crate) fn report(label: &str, funcs: &[FunctionSsa]) {
    if profiling() {
        let mut raw = 0;
        let mut live = 0;
        for f in funcs {
            let rows = |c: &Option<Arc<Vec<u32>>>| c.as_ref().map_or(0, |c| c.capacity());
            raw += f.use_counts.size(|c| rows(&c.raw));
            live += f.use_counts.size(|c| rows(&c.live));
        }
        std::eprintln!("operand-bytes {} {} {label}", 4 * raw, 4 * live);
    }
}

#[cfg_attr(feature = "codegen_test", track_caller)]
pub(crate) fn edit_counts(counts: &mut Arc<Vec<u32>>) -> &mut [u32] {
    #[cfg(feature = "codegen_test")]
    if Arc::strong_count(counts) > 1 {
        record("copy", counts.len());
    }
    Arc::make_mut(counts).as_mut_slice()
}

#[cfg_attr(feature = "codegen_test", track_caller)]
pub(crate) fn owned_counts(counts: Arc<Vec<u32>>) -> Vec<u32> {
    #[cfg(feature = "codegen_test")]
    if Arc::strong_count(&counts) > 1 {
        record("copy", counts.len());
    }
    Arc::unwrap_or_clone(counts)
}

/// Count the operands read by live instructions and terminators. The
/// emitter and static DCE must agree on which values need materializing.
#[cfg_attr(feature = "codegen_test", track_caller)]
pub(crate) fn compute_use_counts(func: &FunctionSsa) -> Arc<Vec<u32>> {
    let key = use_counts_key(func);
    if let Some(held) = func.use_counts.held(key, |c| c.live.clone()) {
        debug_assert!(
            *held == count_uses(func),
            "use counts held past a write to the body"
        );
        #[cfg(feature = "codegen_test")]
        record("live-hit", held.len());
        return held;
    }
    #[cfg(feature = "codegen_test")]
    record("live-miss", func.insts.len());
    let counts = Arc::new(count_uses(func));
    (func.use_counts).hold(key, |c| c.live = Some(counts.clone()));
    counts
}

fn use_counts_key(func: &FunctionSsa) -> CountsKey {
    (func.insts.stamp(), func.blocks.stamp(), func.fenv_access)
}

/// Under the SSA checks: the use counts `func` holds for its body as it
/// stands are the ones it counts afresh.
pub(crate) fn check_held_use_counts(func: &FunctionSsa) -> Result<(), alloc::string::String> {
    let key = use_counts_key(func);
    let held = func.use_counts.held(key, |c| Some(c.clone()));
    let UseCounts { raw, live } = held.unwrap_or_default();
    if live.is_some_and(|live| *live != count_uses(func)) {
        return Err("live use counts held past a write to the body".into());
    }
    if raw.is_some_and(|raw| *raw != count_operands(func)) {
        return Err("raw operand counts held past a write to the body".into());
    }
    Ok(())
}

/// Only the result of a phi or a pure operation can keep it alive.
fn removable(func: &FunctionSsa, inst: &Inst) -> bool {
    matches!(inst, Inst::Phi { .. }) || func.is_pure(inst)
}

/// A phi and its back-edge arithmetic can keep each other referenced
/// without reaching any observable use. Trace from effects and terminators
/// instead. Each incoming edge counts, but only a definition's first read
/// schedules a walk of its operands. Effectful instructions are roots even
/// when their own result is unused.
fn count_uses(func: &FunctionSsa) -> Vec<u32> {
    let mut counts = vec![0; func.insts.len()];
    let mut work = Vec::new();
    let mut read = |work: &mut Vec<ValueId>, v: ValueId| {
        let Some(c) = counts.get_mut(v as usize) else {
            return;
        };
        if *c == 0 && removable(func, &func.insts[v as usize]) {
            work.push(v);
        }
        *c += 1;
    };
    for inst in &func.insts {
        if !removable(func, inst) {
            for_each_operand(inst, |v| read(&mut work, v));
        }
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(|v| read(&mut work, v));
    }
    while let Some(v) = work.pop() {
        for_each_operand(&func.insts[v as usize], |op| read(&mut work, op));
    }
    counts
}

/// A value kept as a folded operand can still be inspected even if it
/// issues no instruction and therefore reads no operands of its own.
pub(crate) fn reads_operands(func: &FunctionSsa, uses: &[u32], v: usize) -> bool {
    uses.get(v).copied().unwrap_or(0) != 0 || !removable(func, &func.insts[v])
}

/// Per instruction: whether its lowering reads its operands. A dead pure
/// value ([`super::emit_common::is_dead_pure_counts`]) lowers to nothing,
/// and so does a phi nothing reads, whose predecessor-exit moves are
/// dropped, so the liveness and pressure walks skip its reads; the
/// instruction itself stays as it is, since a site that folds it reads
/// its contents.
pub(crate) fn operands_read(func: &FunctionSsa, use_counts: &[u32]) -> Vec<bool> {
    (0..func.insts.len())
        .map(|v| reads_operands(func, use_counts, v))
        .collect()
}

/// How many times each value is read by an instruction's operands and
/// the blocks' terminators, over the walk [`for_each_operand`] defines.
#[cfg_attr(feature = "codegen_test", track_caller)]
pub(crate) fn operand_reads(func: &FunctionSsa) -> Arc<Vec<u32>> {
    let key = use_counts_key(func);
    if let Some(raw) = func.use_counts.held(key, |c| c.raw.clone()) {
        debug_assert_eq!(*raw, count_operands(func));
        #[cfg(feature = "codegen_test")]
        record("raw-hit", raw.len());
        return raw;
    }
    #[cfg(feature = "codegen_test")]
    record("raw-miss", func.insts.len());
    let raw = Arc::new(count_operands(func));
    (func.use_counts).hold(key, |c| c.raw = Some(raw.clone()));
    raw
}

fn count_operands(func: &FunctionSsa) -> Vec<u32> {
    let mut counts: Vec<u32> = vec![0; func.insts.len()];
    let mut bump = |v: ValueId| {
        if let Some(c) = counts.get_mut(v as usize) {
            *c += 1;
        }
    };
    for inst in &func.insts {
        for_each_operand(inst, &mut bump);
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(&mut bump);
    }
    counts
}

/// The instructions that read each value, in the order of the tape, one that
/// reads it twice two times.
pub(crate) struct Readers {
    /// Where those of a value start in `by`, and at the end where all end.
    start: Vec<u32>,
    by: Vec<ValueId>,
}

impl Readers {
    pub(crate) fn of_function(func: &FunctionSsa) -> Self {
        let n = func.insts.len();
        let mut start = vec![0u32; n + 1];
        for inst in &func.insts {
            inst.for_each_operand(|v| {
                if (v as usize) < n {
                    start[v as usize + 1] += 1;
                }
            });
        }
        for v in 0..n {
            start[v + 1] += start[v];
        }
        let mut next = start.clone();
        let mut by = vec![0; start[n] as usize];
        for (reader, inst) in func.insts.iter().enumerate() {
            inst.for_each_operand(|v| {
                if (v as usize) < n {
                    let at = &mut next[v as usize];
                    by[*at as usize] = reader as ValueId;
                    *at += 1;
                }
            });
        }
        Self { start, by }
    }

    pub(crate) fn of(&self, v: ValueId) -> &[ValueId] {
        let v = v as usize;
        &self.by[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

/// The `AggParts` each call takes as an argument, by that call. A call
/// reads such an aggregate's parts at the call, in its own `parts`, which
/// name the `AggParts` operands in argument order: a pass that places reads
/// by position takes the call as their reader, and one that points a read
/// elsewhere points both lists ([`redirect_reads`]). A bundle shared by
/// distinct calls has no unique owner and cannot be redirected independently.
pub(crate) fn bundle_callers(func: &FunctionSsa) -> crate::hash::HashMap<ValueId, Option<ValueId>> {
    let mut out = crate::hash::HashMap::default();
    for (c, inst) in func.insts.iter().enumerate() {
        if let Some(call) = inst.call_operands() {
            for a in call.bundles(&func.insts) {
                let owner = out.entry(a).or_insert(Some(c as ValueId));
                if *owner != Some(c as ValueId) {
                    *owner = None;
                }
            }
        }
    }
    out
}

/// Follow each of `redirect` to its end, so that a reader takes one step. The
/// values of a cycle all lead to one of them, which leads nowhere.
pub(crate) fn follow_redirects(redirect: &mut [Option<ValueId>]) {
    let mut path: Vec<ValueId> = Vec::new();
    for start in 0..redirect.len() as ValueId {
        let mut v = start;
        while let Some(&Some(to)) = redirect.get(v as usize)
            && to != v
            && path.len() <= redirect.len()
        {
            path.push(v);
            v = to;
        }
        for p in path.drain(..) {
            redirect[p as usize] = (p != v).then_some(v);
        }
    }
}

/// Apply `f` to the operands of `reader` and, for a call, to those of its
/// `AggParts` arguments, which its `parts` repeat.
pub(crate) fn redirect_reads(
    func: &mut FunctionSsa,
    reader: ValueId,
    f: impl FnMut(&mut ValueId) + Copy,
) {
    let bundles: Vec<ValueId> = match func.insts[reader as usize].call_operands() {
        Some(call) => call.bundles(&func.insts).collect(),
        None => Vec::new(),
    };
    func.insts[reader as usize].for_each_operand_mut(f);
    for a in bundles {
        func.insts[a as usize].for_each_operand_mut(f);
    }
}

/// Invoke `f` for each operand `ValueId` referenced by `inst`, for the
/// allocator's use counting.
///
/// The traversal itself is `Inst::for_each_operand`, with these deviations:
/// the `VaArg` intrinsic's second operand, a compile-time packed type
/// descriptor (`VaArgDesc`) the per-target emit reads straight off the
/// constant `Inst::Imm`, the base of an indexed access carrying it as its
/// displacement (`abs_base`), and the address an access forms PC-relative
/// (`pc_rel`). None is a runtime value, so counting one would force it
/// into a register instead of letting it stay dead.
pub(crate) fn for_each_operand(inst: &Inst, mut f: impl FnMut(ValueId)) {
    match inst {
        Inst::Intrinsic { kind, args }
            if *kind == crate::badc_codegen::op::Intrinsic::VaArg as i64 =>
        {
            for (i, &a) in args.iter().enumerate() {
                if i != 1 {
                    f(a);
                }
            }
        }
        Inst::LoadIndexed {
            index,
            abs_base: true,
            ..
        } => f(*index),
        Inst::StoreIndexed {
            index,
            value,
            abs_base: true,
            ..
        } => {
            f(*index);
            f(*value);
        }
        Inst::Load { pc_rel: true, .. } | Inst::SegLoad { pc_rel: true, .. } => {}
        Inst::Store {
            value,
            pc_rel: true,
            ..
        }
        | Inst::SegStore {
            value,
            pc_rel: true,
            ..
        } => f(*value),
        _ => inst.for_each_operand(f),
    }
}

#[cfg(test)]
mod tests {
    use super::{check_held_use_counts, compute_use_counts};
    use crate::badc_codegen::ir::{BinOp, Block, FunctionSsa, Inst, Terminator};
    use alloc::vec;

    fn add_of_two() -> FunctionSsa {
        FunctionSsa {
            insts: vec![
                Inst::Imm(1),
                Inst::Imm(2),
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs: 1,
                },
            ]
            .into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..3,
                terminator: Terminator::Return(Some(2)),
            }]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_recurrence_needs_a_live_reader() {
        use crate::badc_codegen::ir::LoadKind;
        let mut f = add_of_two();
        f.insts[1] = Inst::Phi {
            incoming: vec![(0, 0), (1, 2)],
            kind: LoadKind::I64,
        };
        f.blocks[0].inst_range = 0..1;
        f.blocks[0].terminator = Terminator::Jmp(1);
        f.blocks.push(Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 1..3,
            terminator: Terminator::Bz {
                cond: 0,
                target: 1,
                fall_through: 2,
            },
        });
        f.blocks.push(Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: 3..3,
            terminator: Terminator::Return(None),
        });
        assert_eq!(*compute_use_counts(&f), [1, 0, 0]);
        f.blocks[2].terminator = Terminator::Return(Some(2));
        assert_eq!(*compute_use_counts(&f), [3, 1, 2]);
        f.blocks[2].terminator = Terminator::Return(None);
        f.insts[2] = Inst::Load {
            addr: 1,
            disp: 0,
            kind: LoadKind::I64,
            volatile: true,
            align: 0,
            pc_rel: false,
        };
        assert_eq!(*compute_use_counts(&f), [2, 1, 1]);
    }

    #[test]
    fn effectful_roots_keep_their_inputs_even_without_a_reader() {
        use crate::badc_codegen::ir::{AsmBlock, CallOperands, FpCastKind, MemOrder};
        let mut f = add_of_two();
        f.blocks[0].terminator = Terminator::Return(None);
        for inst in [
            Inst::AtomicLoad {
                addr: 0,
                width: 4,
                order: MemOrder::Relaxed,
            },
            Inst::Call {
                target_pc: 1,
                call: CallOperands {
                    args: vec![0],
                    ..Default::default()
                }
                .into(),
            },
            Inst::InlineAsm {
                args: vec![0],
                asm: AsmBlock {
                    template: vec![],
                    operands: vec![],
                    clobber_regs: 0,
                    clobber_fp_regs: 0,
                    late_clobbers: (0, 0),
                    clobber_memory: true,
                    basic: false,
                    volatile: true,
                }
                .into(),
            },
        ] {
            f.insts[2] = inst;
            let counts = compute_use_counts(&f);
            assert_eq!(*counts, [1, 0, 0]);
            assert!(super::reads_operands(&f, &counts, 2));
        }
        f.insts[2] = Inst::FpCast {
            kind: FpCastKind::FpToInt,
            value: 0,
        };
        assert_eq!(*compute_use_counts(&f), [0, 0, 0]);
        f.fenv_access = true;
        assert_eq!(*compute_use_counts(&f), [1, 0, 0]);
    }

    #[test]
    fn a_dead_phi_does_not_discount_another_read_of_its_literal() {
        let mut f = add_of_two();
        f.insts[2] = Inst::Phi {
            kind: crate::badc_codegen::ir::LoadKind::F64,
            incoming: vec![(0, 0)],
        };
        f.blocks[0].terminator = Terminator::Return(Some(0));
        let mut uses = compute_use_counts(&f);
        assert!(!super::reads_operands(&f, &uses, 2));
        super::super::reg_alloc::drop_unread_incomes(&f, &mut uses);
        assert_eq!(*uses, [1, 0, 0]);
        assert_eq!(*super::operand_reads(&f), [2, 0, 0]);
    }

    #[test]
    fn raw_and_live_counts_share_only_their_own_revision() {
        use super::{Arc, operand_reads};
        let mut f = add_of_two();
        f.blocks[0].terminator = Terminator::Return(Some(0));
        let raw = operand_reads(&f);
        let live = compute_use_counts(&f);
        assert_eq!(*raw, [2, 1, 0]);
        assert_eq!(*live, [1, 0, 0]);
        assert!(Arc::ptr_eq(&raw, &operand_reads(&f)));
        assert!(Arc::ptr_eq(&live, &compute_use_counts(&f)));
        f.fenv_access = true;
        assert_eq!(operand_reads(&f), raw);
        assert!(!Arc::ptr_eq(&live, &compute_use_counts(&f)));
        f.insts[2] = Inst::Neg(1);
        assert_eq!(*operand_reads(&f), [1, 1, 0]);
        f.blocks[0].terminator = Terminator::Return(Some(2));
        assert_eq!(*operand_reads(&f), [0, 1, 1]);
        assert_eq!(*compute_use_counts(&f), [0, 1, 1]);
        assert_eq!(*live, [1, 0, 0]);
        assert_eq!(*raw, [2, 1, 0]);
        assert_eq!(check_held_use_counts(&f), Ok(()));
    }

    /// The counts are held for the body they were taken over: a read
    /// keeps them, and a write to the instructions or to a terminator
    /// takes them afresh.
    #[test]
    fn cloned_functions_diverge_and_stale_tables_fail_verification() {
        use super::{Arc, operand_reads};
        let f = add_of_two();
        let live = compute_use_counts(&f);
        let raw = operand_reads(&f);
        let mut other = f.clone();
        assert!(Arc::ptr_eq(&live, &compute_use_counts(&other)));
        assert!(Arc::ptr_eq(&raw, &operand_reads(&other)));
        other.blocks[0].terminator = Terminator::Return(None);
        let key = super::use_counts_key(&other);
        other.use_counts.hold(key, |c| c.live = Some(live));
        assert!(
            check_held_use_counts(&other)
                .unwrap_err()
                .starts_with("live")
        );
        (other.use_counts).hold(key, |c| c.live = Some(Arc::new(vec![0; 3])));
        other.use_counts.hold(key, |c| c.raw = Some(raw));
        assert!(
            check_held_use_counts(&other)
                .unwrap_err()
                .starts_with("raw")
        );
        assert_eq!(check_held_use_counts(&f), Ok(()));
    }

    #[test]
    fn held_use_counts_follow_the_body() {
        let mut f = add_of_two();
        assert_eq!(*compute_use_counts(&f), [1, 1, 1]);
        let held = (f.use_counts).held(super::use_counts_key(&f), |c| c.live.clone());
        assert!(held.is_some());
        f.insts[2] = Inst::Binop {
            op: BinOp::Add,
            lhs: 0,
            rhs: 0,
        };
        assert_eq!(*compute_use_counts(&f), [2, 0, 1]);
        f.blocks[0].terminator = Terminator::Return(Some(0));
        assert_eq!(*compute_use_counts(&f), [1, 0, 0]);
        assert_eq!(check_held_use_counts(&f), Ok(()));
    }

    /// An operand map that moves nothing writes nothing, so the counts
    /// stay held; one that moves an operand writes only its instruction.
    #[test]
    fn an_operand_map_writes_only_what_it_moves() {
        let mut f = add_of_two();
        compute_use_counts(&f);
        let key = |f: &FunctionSsa| (f.insts.stamp(), f.blocks.stamp(), false);
        let before = key(&f);
        assert!(!f.map_operands(|v| v));
        assert_eq!(key(&f), before);
        assert!(f.map_operands(|v| if v == 1 { 0 } else { v }));
        assert_ne!(key(&f), before);
        assert_eq!(*compute_use_counts(&f), [2, 0, 1]);
    }
}
