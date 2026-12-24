//! Scalable vector execution, predication and reductions.

use super::{C5Error, Frame, Memory, ToString, ValueId, Vec, format, host_index};

/// SVE value `v` of `frame`, as bytes.
fn sve_bytes<'f>(frame: &'f Frame<'_>, v: ValueId) -> Result<&'f [u8], C5Error> {
    (frame.sregs.get(&v).map(Vec::as_slice))
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: v{v} is not an SVE value")))
}

/// Whether lane `i` of `w` bytes is active in predicate `p`: the bit of its
/// first byte.
fn sve_active(p: &[u8], w: usize, i: usize) -> bool {
    p.get(i * w / 8).is_some_and(|b| b >> (i * w % 8) & 1 != 0)
}

/// A predicate of `bytes` bytes with lanes of `w` bytes active where `on`.
fn sve_pred(bytes: usize, w: usize, on: impl Fn(usize) -> bool) -> Vec<u8> {
    let mut p = alloc::vec![0u8; bytes];
    for i in (0..bytes * 8 / w).filter(|&i| on(i)) {
        p[i * w / 8] |= 1 << (i * w % 8);
    }
    p
}

/// The lane count a predicate pattern selects of `lanes` (Arm ARM
/// DecodePredCount).
fn sve_pattern_count(pattern: u8, lanes: usize) -> usize {
    let fixed = |n: usize| if n <= lanes { n } else { 0 };
    match pattern {
        0 => 1 << lanes.ilog2(),
        1..=8 => fixed(usize::from(pattern)),
        9..=13 => fixed(16 << (pattern - 9)),
        29 => lanes - lanes % 4,
        30 => lanes - lanes % 3,
        31 => lanes,
        _ => 0,
    }
}

/// [`simd::eval`](crate::badc_codegen::simd::eval) or its floating form over the run's vector length, 16
/// bytes at a time. A floating operation computes the `w`-byte lanes
/// `active` names alone, one at a time, so an inactive lane raises no
/// exception, as none does under a predicated instruction; the others are
/// zero.
fn sve_lanewise(
    mem: &mut Memory,
    (sem, w): (crate::badc_codegen::simd::Sem, usize),
    a: &[u8],
    b: &[u8],
    active: impl Fn(usize) -> bool,
) -> Vec<u8> {
    use crate::badc_codegen::simd;
    let mut out = alloc::vec![0u8; a.len()];
    if simd::floating(sem) {
        let lane = |v: &[u8], i: usize| {
            let mut x = [0u8; 16];
            x[..w].copy_from_slice(&v[i * w..i * w + w]);
            x
        };
        for i in (0..a.len() / w).filter(|&i| active(i)) {
            if let Some(r) = simd::eval_float_in(&mut mem.fp, sem, &lane(a, i), &lane(b, i), 0, w) {
                out[i * w..i * w + w].copy_from_slice(&r[..w]);
            }
        }
        return out;
    }
    for k in (0..a.len()).step_by(16) {
        let x: [u8; 16] = a[k..k + 16].try_into().unwrap_or([0; 16]);
        let y: [u8; 16] = b[k..k + 16].try_into().unwrap_or([0; 16]);
        let r = simd::eval_float_in(&mut mem.fp, sem, &x, &y, 0, 16)
            .unwrap_or_else(|| simd::eval(sem, &x, &y, 0, 0));
        out[k..k + 16].copy_from_slice(&r);
    }
    out
}

/// [`simd::eval`](crate::badc_codegen::simd::eval) of bitwise `sem` over predicates
/// of any length.
fn sve_bits(sem: crate::badc_codegen::simd::Sem, a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len());
    for (x, y) in a.chunks(16).zip(b.chunks(16)) {
        let (mut p, mut q) = ([0u8; 16], [0u8; 16]);
        p[..x.len()].copy_from_slice(x);
        q[..y.len()].copy_from_slice(y);
        out.extend_from_slice(&crate::badc_codegen::simd::eval(sem, &p, &q, 0, 0)[..x.len()]);
    }
    out
}

/// Lane `i` of `w` bytes of `v`, zero-extended.
fn sve_lane(v: &[u8], w: usize, i: usize) -> u64 {
    let mut b = [0u8; 8];
    b[..w].copy_from_slice(&v[i * w..i * w + w]);
    u64::from_le_bytes(b)
}

/// The floating reduction `op` of the lanes `lane` gives over a power of two
/// of them, each half reduced and then the two, an inactive or padding lane
/// the operation's identity: +0.0, -infinity for FMAXV, +infinity for FMINV
/// and the default NaN for FMAXNMV and FMINNMV (Arm ARM ReducePredicated).
fn sve_float_reduce(
    mem: &mut Memory,
    op: crate::badc_codegen::simd::FOp,
    w: usize,
    lane: impl Fn(usize) -> Option<u64>,
) -> u64 {
    use crate::badc_codegen::simd::FOp;
    let single = w == 4;
    let widen = |bits: u64| {
        if single {
            super::super::fenv::f32_to_reg(bits as u32)
        } else {
            bits
        }
    };
    let identity = match (op, single) {
        (FOp::Add, _) => 0,
        (FOp::MaxNan, true) => 0xFF80_0000,
        (FOp::MaxNan, false) => 0xFFF0_0000_0000_0000,
        (FOp::MinNan, true) => 0x7F80_0000,
        (FOp::MinNan, false) => 0x7FF0_0000_0000_0000,
        (_, true) => 0x7FC0_0000,
        (_, false) => 0x7FF8_0000_0000_0000,
    };
    let lanes = mem.sve_vl_bytes / w;
    let mut x: Vec<u64> = (0..lanes.next_power_of_two())
        .map(|i| widen(lane(i).unwrap_or(identity)))
        .collect();
    while x.len() > 1 {
        x = (x.chunks(2))
            .map(|c| crate::badc_codegen::simd::float_lane(&mut mem.fp, op, c[0], c[1], single))
            .collect();
    }
    x[0]
}

/// The integer reduction `op` of the active lanes `lanes`, of `w` bytes:
/// a sum into 64 bits, its lanes sign-extended when `signed`; any other
/// into the lane's width, extended as its type is.
fn sve_int_reduce(
    op: crate::badc_codegen::simd::AcrossOp,
    w: usize,
    signed: bool,
    lanes: impl Iterator<Item = u64>,
) -> i64 {
    use crate::badc_codegen::simd::AcrossOp;
    let shift = 64 - 8 * w as u32;
    let sext = |x: u64| ((x << shift) as i64) >> shift;
    let value = |x: u64| if signed { sext(x) } else { x as i64 };
    let r = match op {
        AcrossOp::Add | AcrossOp::AddLong => {
            return lanes.fold(0i64, |s, x| s.wrapping_add(value(x)));
        }
        AcrossOp::Max if signed => lanes.map(sext).fold(i64::MIN >> shift, i64::max),
        AcrossOp::Min if signed => lanes.map(sext).fold(i64::MAX >> shift, i64::min),
        AcrossOp::Max => lanes.fold(0, u64::max) as i64,
        AcrossOp::Min => lanes.fold(u64::MAX >> shift, u64::min) as i64,
        AcrossOp::And => lanes.fold(u64::MAX, |s, x| s & x) as i64,
        AcrossOp::Or => lanes.fold(0, |s, x| s | x) as i64,
        AcrossOp::Xor => lanes.fold(0, |s, x| s ^ x) as i64,
    };
    if signed {
        sext(r as u64)
    } else {
        (r as u64 & u64::MAX >> shift) as i64
    }
}

/// An SVE row (`crate::badc_codegen::aarch64_sve`) on the run's vector length.
pub(super) fn run_sve_row(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    v: ValueId,
    (op, imm): (u32, Option<u8>),
    args: &[ValueId],
) -> Result<(), C5Error> {
    use crate::badc_codegen::simd::{self, SveElems, SvePred, SveShape, SveTest};
    let row = simd::get(op);
    let simd::Form::Sve(form) = row.form else {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: {} is not an SVE row",
            row.name
        )));
    };
    let (n, w) = (mem.sve_vl_bytes, usize::from(row.int_width));
    let lanes = n / w;
    let pattern = imm.unwrap_or(31);
    match form.shape {
        SveShape::Binary(mode) | SveShape::Unary(mode) => {
            // A unary row's operand is its last; the merging forms keep
            // operand 1 in the inactive lanes.
            let pg = sve_bytes(frame, args[0])?.to_vec();
            let last = args.len() - 1;
            let a = sve_bytes(frame, args[1])?.to_vec();
            let (x, y) = match form.shape {
                SveShape::Binary(_) => (a.clone(), sve_bytes(frame, args[2])?.to_vec()),
                _ => (sve_bytes(frame, args[last])?.to_vec(), Vec::new()),
            };
            // A don't-care form may compute every lane, as an unpredicated
            // instruction does.
            let active = |i: usize| mode == SvePred::Any || sve_active(&pg, w, i);
            let y = if y.is_empty() { &x } else { &y };
            let r = sve_lanewise(mem, (row.sem, w), &x, y, active);
            let mut out = r.clone();
            for i in (0..lanes).filter(|&i| !sve_active(&pg, w, i)) {
                let keep = match mode {
                    SvePred::Merge => &a[i * w..i * w + w],
                    SvePred::Zero => &[0u8; 8][..w],
                    SvePred::Any => &r[i * w..i * w + w],
                };
                out[i * w..i * w + w].copy_from_slice(keep);
            }
            frame.sregs.insert(v, out);
        }
        SveShape::Compare => {
            let pg = sve_bytes(frame, args[0])?.to_vec();
            let a = sve_bytes(frame, args[1])?.to_vec();
            let b = sve_bytes(frame, args[2])?.to_vec();
            let r = sve_lanewise(mem, (row.sem, w), &a, &b, |i| sve_active(&pg, w, i));
            let p = sve_pred(n / 8, w, |i| {
                sve_active(&pg, w, i) && sve_lane(&r, w, i) != 0
            });
            frame.sregs.insert(v, p);
        }
        SveShape::Index => {
            let (a, b) = (frame.regs[args[0] as usize], frame.regs[args[1] as usize]);
            let lanes_of = (0..lanes as i64).flat_map(|i| {
                let x = a.wrapping_add(i.wrapping_mul(b)) as u64;
                x.to_le_bytes().into_iter().take(w)
            });
            frame.sregs.insert(v, lanes_of.collect());
        }
        SveShape::PFalse => {
            frame.sregs.insert(v, alloc::vec![0u8; n / 8]);
        }
        SveShape::PredPermute | SveShape::PredReverse => {
            // A bit per byte, each lane its `w` bits, permuted as vector
            // lanes are, then packed.
            let bits = |p: &[u8]| -> Vec<u8> { (0..n).map(|i| p[i / 8] >> (i % 8) & 1).collect() };
            let a = bits(sve_bytes(frame, args[0])?);
            let b = match args.get(1) {
                Some(&b) => bits(sve_bytes(frame, b)?),
                None => Vec::new(),
            };
            let r = sve_permute(row.sem, w, None, &a, &b);
            let mut p = alloc::vec![0u8; n / 8];
            for (i, &x) in r.iter().enumerate() {
                p[i / 8] |= x << (i % 8);
            }
            frame.sregs.insert(v, p);
        }
        SveShape::PTrue => {
            let count = sve_pattern_count(pattern, lanes);
            frame.sregs.insert(v, sve_pred(n / 8, w, |i| i < count));
        }
        SveShape::While { signed, bits } => {
            let value = |x: i64| -> i128 {
                match (signed, bits) {
                    (true, 32) => i128::from(x as i32),
                    (false, 32) => i128::from(x as u32),
                    (true, _) => i128::from(x),
                    (false, _) => i128::from(x as u64),
                }
            };
            let (a, b) = (
                value(frame.regs[args[0] as usize]),
                value(frame.regs[args[1] as usize]),
            );
            frame
                .sregs
                .insert(v, sve_pred(n / 8, w, |i| a + (i as i128) < b));
        }
        SveShape::Count => frame.regs[v as usize] = sve_pattern_count(pattern, lanes) as i64,
        SveShape::Reduce => {
            let pg = sve_bytes(frame, args[0])?.to_vec();
            let a = sve_bytes(frame, args[1])?.to_vec();
            let active = |i: usize| sve_active(&pg, w, i);
            frame.regs[v as usize] = match row.sem {
                simd::Sem::FloatAcross(op, _) => sve_float_reduce(mem, op, w, |i| {
                    (i < lanes && active(i)).then(|| sve_lane(&a, w, i))
                }) as i64,
                simd::Sem::Across(op, _, signed, _) => {
                    let lanes = (0..lanes).filter(|&i| active(i));
                    sve_int_reduce(op, w, signed, lanes.map(|i| sve_lane(&a, w, i)))
                }
                _ => {
                    return Err(C5Error::Runtime(format!(
                        "vm_ssa: {} is no reduction",
                        row.name
                    )));
                }
            };
        }
        SveShape::Dup => {
            let x = frame.regs[args[0] as usize] as u64;
            let x = if form.elems == SveElems::Float && w == 4 {
                u64::from(super::super::fenv::reg_to_f32(x))
            } else {
                x
            };
            let lane = x.to_le_bytes();
            frame.sregs.insert(v, (0..n).map(|k| lane[k % w]).collect());
        }
        SveShape::Select => {
            let pg = sve_bytes(frame, args[0])?.to_vec();
            let a = sve_bytes(frame, args[1])?.to_vec();
            let mut out = sve_bytes(frame, args[2])?.to_vec();
            for i in (0..lanes).filter(|&i| sve_active(&pg, w, i)) {
                out[i * w..i * w + w].copy_from_slice(&a[i * w..i * w + w]);
            }
            frame.sregs.insert(v, out);
        }
        SveShape::PredSelect | SveShape::PredLogic | SveShape::PredNot => {
            let pg = sve_bytes(frame, args[0])?.to_vec();
            let a = sve_bytes(frame, args[1])?.to_vec();
            let b = match form.shape {
                SveShape::PredNot => pg.clone(),
                _ => sve_bytes(frame, args[2])?.to_vec(),
            };
            let out = if form.shape == SveShape::PredSelect {
                (0..pg.len())
                    .map(|k| a[k] & pg[k] | b[k] & !pg[k])
                    .collect()
            } else {
                let r = sve_bits(row.sem, &a, &b);
                r.iter().zip(&pg).map(|(x, g)| x & g).collect()
            };
            frame.sregs.insert(v, out);
        }
        SveShape::Test(test) => {
            let pg = sve_bytes(frame, args[0])?;
            let p = sve_bytes(frame, args[1])?;
            let set = |i: usize| sve_active(p, 1, i);
            let mut active = (0..pg.len() * 8).filter(|&i| sve_active(pg, 1, i));
            let r = match test {
                SveTest::Any => active.any(set),
                SveTest::First => active.next().is_some_and(set),
                SveTest::Last => active.next_back().is_some_and(set),
            };
            frame.regs[v as usize] = i64::from(r);
        }
        SveShape::DupLane => {
            let a = sve_bytes(frame, args[0])?;
            let k = frame.regs[args[1] as usize] as u64 & (u64::MAX >> (64 - 8 * w));
            let lane = usize::try_from(k).ok().filter(|&k| k < lanes);
            let x = lane.map_or(alloc::vec![0; w], |k| a[k * w..k * w + w].to_vec());
            frame.sregs.insert(v, x.repeat(lanes));
        }
        SveShape::Reinterpret => {
            let a = sve_bytes(frame, args[0])?.to_vec();
            frame.sregs.insert(v, a);
        }
        SveShape::Ternary(mode, acc_last) => {
            let pg = sve_bytes(frame, args[0])?.to_vec();
            let x = (args[1..4].iter())
                .map(|&a| sve_bytes(frame, a).map(<[u8]>::to_vec))
                .collect::<Result<Vec<_>, _>>()?;
            let (acc, m, n) = match acc_last {
                true => (&x[2], &x[0], &x[1]),
                false => (&x[0], &x[1], &x[2]),
            };
            let active = |i: usize| sve_active(&pg, w, i);
            let mut out = match mode {
                SvePred::Zero => alloc::vec![0u8; x[0].len()],
                _ => x[0].clone(),
            };
            let chunk = |v: &[u8], k: usize| -> [u8; 16] {
                let mut x = [0u8; 16];
                let end = (k + 16).min(v.len());
                x[..end - k].copy_from_slice(&v[k..end]);
                x
            };
            // A floating lane is computed alone, active, as an inactive one
            // raises no exception.
            let step = if simd::floating(row.sem) { w } else { 16 };
            for k in (0..out.len()).step_by(step) {
                let (p, q, r) = (chunk(acc, k), chunk(m, k), chunk(n, k));
                let here: Vec<usize> = (k / w..(k + step) / w).filter(|&i| active(i)).collect();
                if here.is_empty() {
                    continue;
                }
                let y = match simd::eval_float_acc(&mut mem.fp, row.sem, (&p, &q, &r), step) {
                    Some(y) => y,
                    None => simd::eval_acc(row.sem, &p, &q, &r).unwrap_or([0; 16]),
                };
                for i in here {
                    let at = i * w - k;
                    out[i * w..i * w + w].copy_from_slice(&y[at..at + w]);
                }
            }
            frame.sregs.insert(v, out);
        }
        SveShape::Lanewise => {
            let a = sve_bytes(frame, args[0])?.to_vec();
            let b = sve_bytes(frame, args[1])?.to_vec();
            let r = sve_lanewise(mem, (row.sem, w), &a, &b, |_| true);
            frame.sregs.insert(v, r);
        }
        SveShape::Permute | SveShape::Reverse | SveShape::Extract => {
            let a = sve_bytes(frame, args[0])?.to_vec();
            let b = match args.get(1) {
                Some(&b) => sve_bytes(frame, b)?.to_vec(),
                None => Vec::new(),
            };
            frame.sregs.insert(v, sve_permute(row.sem, w, imm, &a, &b));
        }
        SveShape::Load | SveShape::Store => {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: {} is an intrinsic",
                row.name
            )));
        }
    }
    Ok(())
}

/// The lanes of `w` bytes of `a` and `b` as permutation `sem` orders them
/// over the whole vector (Arm ARM ZIP1 to TRN2, REV, EXT); EXT's `imm`
/// counts lanes, a byte offset past the vector taking `a` whole.
fn sve_permute(
    sem: crate::badc_codegen::simd::Sem,
    w: usize,
    imm: Option<u8>,
    a: &[u8],
    b: &[u8],
) -> Vec<u8> {
    use crate::badc_codegen::simd::{PermOp, Sem};
    let n = a.len();
    let lanes = n / w;
    let lane = |v: &[u8], i: usize| v[i * w..i * w + w].to_vec();
    let pick = |i: usize| {
        if i < lanes {
            lane(a, i)
        } else {
            lane(b, i - lanes)
        }
    };
    let order: Vec<usize> = match sem {
        Sem::Perm(op, _, second, _) => {
            let s = usize::from(second);
            (0..lanes)
                .map(|i| match op {
                    PermOp::Zip => (s * lanes / 2 + i / 2) + (i % 2) * lanes,
                    PermOp::Uzp => 2 * i + s,
                    PermOp::Trn => (i & !1) + s + (i % 2) * lanes,
                })
                .collect()
        }
        Sem::Rev(..) => (0..lanes).rev().collect(),
        _ => {
            let at = usize::from(imm.unwrap_or(0)) * w;
            let at = if at >= n { 0 } else { at / w };
            (at..at + lanes).collect()
        }
    };
    order.into_iter().flat_map(pick).collect()
}

/// A governed SVE load or store: the active lanes alone touch memory.
pub(super) fn run_sve_governed(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    v: ValueId,
    intr: crate::badc_codegen::op::Intrinsic,
    args: &[ValueId],
) -> Result<(), C5Error> {
    let Some((w, store)) = intr.sve_lanes() else {
        return Err(C5Error::Runtime(
            "vm_ssa: not a governed SVE access".to_string(),
        ));
    };
    let (n, w) = (mem.sve_vl_bytes, usize::from(w));
    let pg = sve_bytes(frame, args[0])?.to_vec();
    let base = host_index(frame.regs[args[1] as usize]);
    if store {
        let value = sve_bytes(frame, args[2])?.to_vec();
        for i in (0..n / w).filter(|&i| sve_active(&pg, w, i)) {
            mem.write_bytes(base + i * w, &value[i * w..i * w + w])?;
        }
        return Ok(());
    }
    let mut out = alloc::vec![0u8; n];
    for i in (0..n / w).filter(|&i| sve_active(&pg, w, i)) {
        out[i * w..i * w + w].copy_from_slice(mem.read_bytes(base + i * w, w)?);
    }
    frame.sregs.insert(v, out);
    Ok(())
}
