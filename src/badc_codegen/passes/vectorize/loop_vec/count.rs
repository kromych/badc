//! The number of iterations in which a comparison holds.

use super::*;

/// `v` without the copies and the extensions around it, which `around` takes,
/// and the kind of the one that changes the value.
fn peel(
    func: &FunctionSsa,
    mut v: ValueId,
    around: &mut Vec<ValueId>,
) -> (ValueId, Option<LoadKind>) {
    let mut cuts = None;
    while let Inst::Copy { value, .. } | Inst::Extend { value, .. } = func.insts[v as usize] {
        match func.insts[v as usize] {
            Inst::Extend { nsw: true, .. } => {}
            Inst::Extend { kind, .. } if cuts.is_none() => cuts = Some(kind),
            Inst::Extend { .. } => break,
            _ => {}
        }
        around.push(v);
        v = value;
    }
    (v, cuts)
}

/// Whether the loop runs less than 2^32 times.
fn trips_fit_u32(func: &FunctionSsa, cand: &LoopCandidate) -> bool {
    cand.const_trip.is_some_and(|n| n <= u64::from(u32::MAX))
        || (fits_i32(func, cand.init) && bound_fits_i32(func, cand.bound))
        || (fits_u32(func, cand.init) && bound_fits_u32(func, cand.bound))
}

/// The reduction of `hr` by `core` if that adds 1 where a comparison of lanes
/// like `lane` holds: `c += a[i] > 3`, or the same with an `if`. `users` are
/// the instructions of the loop that read the phi.
pub(super) fn analyze(
    func: &FunctionSsa,
    hr: &HeaderReduction,
    cand: &LoopCandidate,
    readers: &Readers,
    (core, back_ext): (ValueId, Option<LoadKind>),
    users: &[ValueId],
    lane: VecLane,
) -> Option<ReductionKind> {
    let phi = hr.phi;
    let (cond, count_when_zero, sum, cuts) = match *cand.inst(func, core) {
        Inst::Select { cond, a, b, .. } if (a == phi) ^ (b == phi) => {
            let mut around = Vec::new();
            let (sum, cuts) = peel(func, if a == phi { b } else { a }, &mut around);
            let adds_one = match func.insts[sum as usize] {
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs,
                    rhs_imm: 1,
                } => lhs == phi,
                _ => false,
            };
            let is_private = (around.iter().chain([&sum]))
                .all(|&v| (readers.of(v).iter()).all(|&(_, r)| r == core || around.contains(&r)));
            if !adds_one || !is_private || users.iter().any(|&u| u != core && u != sum) {
                return None;
            }
            (cond, a == phi, sum, cuts)
        }
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } if (lhs == phi) ^ (rhs == phi) && users == [core] => {
            let cond = strip_copy_nsw(func, if lhs == phi { rhs } else { lhs });
            let (Inst::Binop { op, .. } | Inst::BinopI { op, .. }) = func.insts[cond as usize]
            else {
                return None;
            };
            if !is_int_comparison_op(op) && !is_fp_comparison_op(op) {
                return None;
            }
            (cond, false, core, None)
        }
        _ => return None,
    };
    // An extension of the sum alone leaves the initial value as it is.
    if let Some(kind) = cuts {
        let fits = match kind {
            LoadKind::I8 => is_signed_at_lane(func, hr.init, VecLane::I8, cand),
            LoadKind::I16 => is_signed_at_lane(func, hr.init, VecLane::I16, cand),
            LoadKind::I32 => is_signed_at_lane(func, hr.init, VecLane::I32, cand),
            LoadKind::U8 => is_unsigned_at_lane(func, hr.init, VecLane::I8, cand),
            LoadKind::U16 => is_unsigned_at_lane(func, hr.init, VecLane::I16, cand),
            LoadKind::U32 => is_unsigned_at_lane(func, hr.init, VecLane::I32, cand),
            _ => false,
        };
        if !fits || back_ext.is_some_and(|k| k != kind) {
            return None;
        }
    }
    let ext_kind = back_ext.or(cuts).unwrap_or(LoadKind::I64);
    let wraps_at_32 = || {
        let cannot_overflow = |v: ValueId| {
            func.insts.iter().any(|i| {
                matches!(*i, Inst::Extend { value, kind: LoadKind::I32, nsw: true } if value == v)
            })
        };
        ext_kind.bytes() <= 4
            || cannot_overflow(sum)
            || external_readers_truncate_to(func, phi, cand, readers, 4)
    };
    match lane.bytes() {
        1 => Some(ReductionKind::ByteWiden {
            src: ByteWidenSource::CondCount {
                cond,
                count_when_zero,
            },
            ext_kind,
        }),
        4 if !trips_fit_u32(func, cand) && !wraps_at_32() => None,
        4 | 8 => Some(ReductionKind::Count {
            cond,
            count_when_zero,
            ext_kind,
        }),
        _ => None,
    }
}
