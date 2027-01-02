//! The largest or the smallest integer of a loop, which keeps one of two values
//! in each iteration.

use super::*;

/// The comparison `cmp` of the value of an iteration, its left operand where
/// `feed_is_lhs` is set, with the one kept so far. Where it gives `when`, the
/// loop keeps the value of the iteration.
#[derive(Clone, Copy, Debug)]
pub(super) struct Choice {
    pub(super) cmp: ValueId,
    pub(super) feed_is_lhs: bool,
    pub(super) when: bool,
    /// Else it keeps the phi, or where this is set, the phi extended as the
    /// comparison reads it.
    pub(super) keeps_extended: bool,
}

/// `v` as an extension of the low bytes of `phi`.
fn extension_of(func: &FunctionSsa, v: ValueId, phi: ValueId) -> Option<LoadKind> {
    match *func.insts.get(v as usize)? {
        Inst::Extend { value, kind, .. } if value == phi => Some(kind),
        Inst::BinopI {
            op: BinOp::And,
            lhs,
            rhs_imm,
        } if lhs == phi => match rhs_imm {
            0xff => Some(LoadKind::U8),
            0xffff => Some(LoadKind::U16),
            0xffff_ffff => Some(LoadKind::U32),
            _ => None,
        },
        _ => None,
    }
}

/// The reduction of `hr` by `core`, a select of the value that the loop keeps
/// and of another one, if it is the largest or the smallest at `lane`. `users`
/// are the instructions of the loop that read the phi.
///
/// The lanes order the values of the iterations as the comparison does, and
/// equal ones are the same value, so they combine in any order. The vector
/// loop does without the initial value, which need not fit a lane: the
/// comparison chooses between it and the result behind the loop.
pub(super) fn analyze(
    func: &FunctionSsa,
    hr: &HeaderReduction,
    cand: &LoopCandidate,
    readers: &Readers,
    (core, back_ext): (ValueId, Option<LoadKind>),
    users: &[ValueId],
    lane: VecLane,
) -> Option<ReductionKind> {
    let Inst::Select { cond, a, b, .. } = *cand.inst(func, core) else {
        return None;
    };
    let is_kept = |v| v == hr.phi || extension_of(func, v, hr.phi).is_some();
    if is_kept(a) == is_kept(b) || lane.is_float() {
        return None;
    }
    let (cmp, is_inverted) = peel_bool_cond(func, cond)?;
    let (feed, when, chosen) = if is_kept(b) {
        (a, !is_inverted, b)
    } else {
        (b, is_inverted, a)
    };
    let Inst::Binop { op, lhs, rhs } = func.insts[cmp as usize] else {
        return None;
    };
    let feed_is_lhs = lhs == feed;
    let kept = if feed_is_lhs { rhs } else { lhs };
    let kept_ext = extension_of(func, kept, hr.phi);
    let keeps_extended = chosen != hr.phi;
    if (!feed_is_lhs && rhs != feed) || !is_kept(kept) || (keeps_extended && chosen != kept) {
        return None;
    }
    if (users.iter()).any(|&u| u != core && u != if kept == hr.phi { cmp } else { kept }) {
        return None;
    }
    let (is_gt, op_is_signed) = match op {
        BinOp::Gt | BinOp::Ge => (true, true),
        BinOp::Lt | BinOp::Le => (false, true),
        BinOp::Ugt | BinOp::Uge => (true, false),
        BinOp::Ult | BinOp::Ule => (false, false),
        _ => return None,
    };

    let bytes = lane.bytes();
    let is_32 = is_cmp32(&func.cmp32, cmp);
    let is_signed = is_signed_at_lane(func, feed, lane, cand);
    let is_unsigned = is_unsigned_at_lane(func, feed, lane, cand);
    // The comparison reads what the lane has of each value.
    let reads_lane = bytes == if is_32 { 4 } else { 8 };
    if (!reads_lane && !is_signed && !is_unsigned) || (is_32 && bytes > 4) {
        return None;
    }
    let signed = op_is_signed && (reads_lane || is_signed);
    let keeps = |ext: LoadKind, is_signed: bool, is_unsigned: bool| {
        let is_same = match ext {
            LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => is_signed,
            LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => is_unsigned,
            _ => false,
        };
        is_same && ext.bytes() >= bytes
    };
    if let Some(ext) = kept_ext
        && !keeps(ext, is_signed, is_unsigned)
        && (keeps_extended || !reads_lane || ext.bytes() < bytes)
    {
        return None;
    }
    if let Some(ext) = back_ext {
        let init_is_signed = is_signed_at_lane(func, hr.init, lane, cand);
        let init_is_unsigned = is_unsigned_at_lane(func, hr.init, lane, cand);
        if !keeps(
            ext,
            is_signed && init_is_signed,
            is_unsigned && init_is_unsigned,
        ) {
            return None;
        }
    }
    let ext_kind = match lane {
        VecLane::I8 if is_unsigned => LoadKind::U8,
        VecLane::I16 if is_unsigned => LoadKind::U16,
        VecLane::I32 if is_unsigned => LoadKind::U32,
        _ if is_signed
            || lane == VecLane::I64
            || external_readers_truncate_to(func, hr.phi, cand, readers, bytes) =>
        {
            lane.load_kind()
        }
        _ => return None,
    };
    Some(ReductionKind::IntAssoc {
        op: RedOp::Extremum {
            is_max: (is_gt == feed_is_lhs) == when,
            signed,
        },
        feed,
        ext_kind,
        choice: Some(Choice {
            cmp,
            feed_is_lhs,
            when,
            keeps_extended,
        }),
    })
}
