//! Fold a scaled-index address computation into the load or store that
//! consumes it. Array subscript `a[i]` lowers to
//!
//! ```text
//!   s = BinopI(Shl, i, log2(width))     # i * element_size
//!   p = Binop(Add, base, s)             # base + i * element_size
//!   v = Load { addr=p, kind }           # (or Store { addr=p, .. })
//! ```
//!
//! Both targets can address `base + index * scale` directly -- x86-64
//! through a SIB byte, AArch64 through a register-offset load/store with
//! an `lsl` amount -- so the shift and add collapse into the access:
//!
//! ```text
//!   v = LoadIndexed { base, index=i, scale=width, kind }
//! ```
//!
//! The fold fires for an integer, single or double access when the shift
//! amount matches the access width (the per-arch emit requires `scale ==
//! width`) and the shift feeds only its address. A byte subscript has no shift: `Binop(Add, base, i)` folds at
//! scale 1. A shared `base + i*scale` (one address feeding both the load
//! and the store of a swapped element) folds into every use, provided
//! every use is a load or store of the matching width, so the shared
//! shift and add still drop out; an address that also feeds non-access
//! uses is left alone.
//!
//! The same pass folds a constant pointer offset (a struct field offset)
//! into the load/store displacement: a `BinopI(Add, base, c)` or
//! `BinopI(Sub, base, -c)` address with an in-range `c` becomes
//! `Load { addr=base, disp=c }`, added to the displacement the access
//! already has.
//! This covers the wider floating kinds as well.
//! As with the scaled-index case this fires for a shared address too --
//! the accesses of a read-modify-write, or of several members, fold the
//! offset into each, provided every use is an access the composed
//! displacement reaches.

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FunctionSsa, IndexExt, Inst, LoadKind, StoreKind, ValueId};

/// The transfer unit an emit's scaled displacement field is expressed
/// in. A 16-byte `long double` object moves as two 8-byte halves, so
/// its displacement scales by 8 and reaches half as far.
fn disp_unit(w: u8) -> i64 {
    if w == 16 { 8 } else { w as i64 }
}

/// Whether an access of `w` bytes at its natural alignment reaches byte
/// offset `disp` through its displacement: a multiple of the width inside
/// the scaled immediate-offset range of both targets, which AArch64
/// encodes as an unsigned 12-bit count of transfer units.
pub(crate) fn displacement_fits(disp: i64, w: u8) -> bool {
    disp >= 0 && disp % w as i64 == 0 && disp + w as i64 <= disp_unit(w) * 4096
}

/// [`LoadKind::bytes`](crate::badc_codegen::ir::LoadKind::bytes) restricted to the integer kinds, `None` for the
/// floating kinds.
fn int_load_width(kind: LoadKind) -> Option<u8> {
    match kind {
        LoadKind::F32 | LoadKind::F64 | LoadKind::F80 | LoadKind::F128 => None,
        k => Some(k.bytes()),
    }
}

/// [`StoreKind::bytes`](crate::badc_codegen::ir::StoreKind::bytes) restricted to the integer kinds; the scaled-index
/// emit and the narrowing-store rewrite apply to integer values only.
fn int_store_width(kind: StoreKind) -> Option<u8> {
    match kind {
        StoreKind::F32 | StoreKind::F64 | StoreKind::F80 | StoreKind::F128 => None,
        k => Some(k.object_bytes()),
    }
}

/// The widths the scaled-index fold takes: the integer kinds, a single and
/// a double.
fn scaled_load_width(kind: LoadKind) -> Option<u8> {
    match kind {
        LoadKind::F32 | LoadKind::F64 => Some(kind.bytes()),
        k => int_load_width(k),
    }
}

/// [`scaled_load_width`] for a store.
fn scaled_store_width(kind: StoreKind) -> Option<u8> {
    match kind {
        StoreKind::F32 | StoreKind::F64 => Some(kind.object_bytes()),
        k => int_store_width(k),
    }
}

/// Fold constant offsets on the base or index of an x86-64 `LoadIndexed` /
/// `StoreIndexed` (`(base +/- b) + (i +/- c) * scale`) into the SIB
/// displacement (`disp + (+/-b) + (+/-c) * scale`).
pub(crate) fn fold_indexed_disp(func: &mut FunctionSsa) {
    let const_off = |insts: &[Inst], v: ValueId| -> Option<(ValueId, i64)> {
        match insts.get(v as usize)? {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } if *rhs_imm != 0 => Some((*lhs, *rhs_imm)),
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } if *rhs_imm != 0 => rhs_imm.checked_neg().map(|c| (*lhs, c)),
            _ => None,
        }
    };
    for _ in 0..4 {
        let counts = crate::badc_codegen::ssa::operands::compute_use_counts(func);
        let mut base_uses: alloc::collections::BTreeMap<ValueId, u32> =
            alloc::collections::BTreeMap::new();
        for (i, inst) in func.insts.iter().enumerate() {
            if !crate::badc_codegen::ssa::operands::reads_operands(func, &counts, i) {
                continue;
            }
            if let Inst::LoadIndexed {
                base,
                index_ext: IndexExt::None,
                abs_base: false,
                ..
            }
            | Inst::StoreIndexed {
                base,
                index_ext: IndexExt::None,
                abs_base: false,
                ..
            } = *inst
                && const_off(&func.insts, base).is_some()
            {
                *base_uses.entry(base).or_default() += 1;
            }
        }
        let mut rewrites: Vec<(usize, ValueId, ValueId, i32)> = Vec::new();
        for (i, inst) in func.insts.iter().enumerate() {
            let (base, index, scale, disp) = match *inst {
                Inst::LoadIndexed {
                    base,
                    index,
                    index_ext: IndexExt::None,
                    scale,
                    disp,
                    abs_base: false,
                    ..
                }
                | Inst::StoreIndexed {
                    base,
                    index,
                    index_ext: IndexExt::None,
                    scale,
                    disp,
                    abs_base: false,
                    ..
                } => (base, index, scale, disp),
                _ => continue,
            };
            let mut new_base = base;
            let mut new_index = index;
            let mut new_disp = i64::from(disp);
            if let Some((orig_base, offset)) = const_off(&func.insts, base) {
                let free_base = matches!(
                    func.insts.get(orig_base as usize),
                    Some(Inst::ImmData(_) | Inst::LocalAddr(_))
                );
                let total = counts.get(base as usize).copied().unwrap_or(0);
                let all_indexed = base_uses.get(&base).copied().unwrap_or(0) == total;
                if (free_base || all_indexed)
                    && let Some(cand) = new_disp.checked_add(offset)
                    && cand.unsigned_abs() <= 0x0FFF_FFFF
                {
                    new_base = orig_base;
                    new_disp = cand;
                }
            }
            if let Some((lhs, offset)) = const_off(&func.insts, index)
                && let Some(delta) = offset.checked_mul(i64::from(scale))
                && let Some(cand) = new_disp.checked_add(delta)
                && cand.unsigned_abs() <= 0x0FFF_FFFF
            {
                new_index = lhs;
                new_disp = cand;
            }
            if new_base != base || new_index != index {
                rewrites.push((i, new_base, new_index, new_disp as i32));
            }
        }
        if rewrites.is_empty() {
            break;
        }
        for (i, new_base, new_index, new_disp) in rewrites {
            match &mut func.insts[i] {
                Inst::LoadIndexed {
                    base, index, disp, ..
                }
                | Inst::StoreIndexed {
                    base, index, disp, ..
                } => {
                    *base = new_base;
                    *index = new_index;
                    *disp = new_disp;
                }
                _ => {}
            }
        }
    }
}

/// Mark the indexed integer accesses whose base is a data address to carry
/// that address as their displacement (`abs_base`), for an x86-64 object
/// linked at fixed addresses
/// ([`crate::badc_codegen::NativeOptions::abs32_addrs`]). A base another
/// unit defines qualifies only with `extern_bases`: the kernel code model
/// addresses one absolutely, the small model through the GOT.
pub(crate) fn mark_abs_bases(func: &mut FunctionSsa, extern_bases: bool) {
    let foreign: alloc::collections::BTreeSet<ValueId> =
        func.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();
    let gpr = |w: Option<u8>| w.filter(|&w| w <= 8);
    let marks: Vec<usize> = func
        .insts
        .iter()
        .enumerate()
        .filter_map(|(i, inst)| {
            let (base, ext, scale, disp, width) = match inst {
                Inst::LoadIndexed {
                    base,
                    index_ext,
                    scale,
                    disp,
                    kind,
                    ..
                } => (*base, *index_ext, *scale, *disp, int_load_width(*kind)),
                Inst::StoreIndexed {
                    base,
                    index_ext,
                    scale,
                    disp,
                    kind,
                    ..
                } => (*base, *index_ext, *scale, *disp, int_store_width(*kind)),
                _ => return None,
            };
            let width = gpr(width)?;
            beside_symbol(disp.into())?;
            let data = matches!(func.insts.get(base as usize), Some(Inst::ImmData(_)));
            (ext == IndexExt::None
                && scale == width
                && data
                && (extern_bases || !foreign.contains(&base)))
            .then_some(i)
        })
        .collect();
    for i in marks {
        if let Inst::LoadIndexed { abs_base, .. } | Inst::StoreIndexed { abs_base, .. } =
            &mut func.insts[i]
        {
            *abs_base = true;
        }
    }
}

/// `disp` if the 32 bits that hold the address of a symbol in an x86-64
/// operand hold the sum as well: the small code model keeps 2^24 bytes at the
/// end of its 2 GiB free for that (psABI 3.5.1).
fn beside_symbol(disp: i64) -> Option<i32> {
    const ROOM: i64 = 1 << 24;
    let disp = i32::try_from(disp).ok()?;
    (-ROOM..ROOM).contains(&disp.into()).then_some(disp)
}

/// Resolve `v` plus `disp` through copies and constant offsets to an
/// `Inst::ImmData` value and a total displacement [`beside_symbol`].
pub(crate) fn pc_rel_data(
    func: &FunctionSsa,
    mut v: ValueId,
    mut disp: i64,
) -> Option<(ValueId, i32)> {
    for _ in 0..func.insts.len().min(16) {
        match func.insts.get(v as usize)? {
            Inst::ImmData(_) => return beside_symbol(disp).map(|d| (v, d)),
            Inst::Copy { value, .. } => v = *value,
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } => {
                disp = disp.checked_add(*rhs_imm)?;
                v = *lhs;
            }
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } => {
                disp = disp.checked_sub(*rhs_imm)?;
                v = *lhs;
            }
            _ => return None,
        }
    }
    None
}

/// Mark the loads and stores of an x86-64 function whose address is a data
/// address the unit places (or, under `extern_abs`, an external data symbol
/// within PC-relative range) to form it PC-relative (`pc_rel`). A wider float,
/// a vector and, under `strict_align`, an access of proven lower alignment,
/// which is split into pieces, keep the address in a register.
pub(crate) fn mark_pc_rel_accesses(func: &mut FunctionSsa, strict_align: bool, extern_abs: bool) {
    let foreign: alloc::collections::BTreeSet<ValueId> =
        func.extern_imm_data_refs.iter().map(|&(v, _)| v).collect();
    let data = |a: ValueId, disp: i32| {
        pc_rel_data(func, a, i64::from(disp))
            .is_some_and(|(d, _)| extern_abs || !foreign.contains(&d))
    };
    let marks: Vec<usize> = (func.insts.iter().enumerate())
        .filter(|(_, inst)| match inst {
            Inst::Load {
                addr,
                disp,
                kind,
                align,
                ..
            } => {
                data(*addr, *disp)
                    && (*align == 0 || !strict_align)
                    && !matches!(
                        kind,
                        LoadKind::F80
                            | LoadKind::F128
                            | LoadKind::V128
                            | LoadKind::V256
                            | LoadKind::V512
                    )
            }
            Inst::Store {
                addr,
                disp,
                kind,
                align,
                ..
            } => {
                data(*addr, *disp)
                    && (*align == 0 || !strict_align)
                    && !matches!(
                        kind,
                        StoreKind::F80
                            | StoreKind::F128
                            | StoreKind::V128
                            | StoreKind::V256
                            | StoreKind::V512
                    )
            }
            Inst::SegLoad { addr, kind, .. } => {
                data(*addr, 0)
                    && !matches!(
                        kind,
                        LoadKind::F80
                            | LoadKind::F128
                            | LoadKind::V128
                            | LoadKind::V256
                            | LoadKind::V512
                    )
            }
            Inst::SegStore { addr, kind, .. } => {
                data(*addr, 0)
                    && !matches!(
                        kind,
                        StoreKind::F80
                            | StoreKind::F128
                            | StoreKind::V128
                            | StoreKind::V256
                            | StoreKind::V512
                    )
            }
            _ => false,
        })
        .map(|(i, _)| i)
        .collect();
    for i in marks {
        if let Inst::Load { pc_rel, .. }
        | Inst::Store { pc_rel, .. }
        | Inst::SegLoad { pc_rel, .. }
        | Inst::SegStore { pc_rel, .. } = &mut func.insts[i]
        {
            *pc_rel = true;
        }
    }
}

/// `(base, index, shift)` of `lhs + rhs` read as `base + index * scale`.
/// Above scale 1 the index is the operand of `shift`, a `Shl` by
/// `log2(scale)`; at scale 1 an extension or a mask is the index, an
/// address constant the base, and there is no shift.
fn split_address(
    func: &FunctionSsa,
    lhs: ValueId,
    rhs: ValueId,
    scale: u8,
) -> Option<(ValueId, ValueId, Option<ValueId>)> {
    let inst = |v: ValueId| func.insts.get(v as usize);
    if scale == 1 {
        let index_like = |v: ValueId| {
            matches!(
                inst(v),
                Some(Inst::Extend { .. })
                    | Some(Inst::BinopI {
                        op: BinOp::And,
                        rhs_imm: 0xffff_ffff,
                        ..
                    })
            )
        };
        let address = |v: ValueId| {
            matches!(
                inst(v),
                Some(Inst::LocalAddr(_) | Inst::ImmData(_) | Inst::TlsAddr(_))
            )
        };
        let swap = (index_like(lhs) && !index_like(rhs)) || (address(rhs) && !address(lhs));
        return Some(if swap {
            (rhs, lhs, None)
        } else {
            (lhs, rhs, None)
        });
    }
    if !matches!(scale, 2 | 4 | 8) {
        return None;
    }
    let shift = scale.trailing_zeros() as i64;
    [(lhs, rhs), (rhs, lhs)]
        .into_iter()
        .find_map(|(base, scaled)| match inst(scaled) {
            Some(Inst::BinopI {
                op: BinOp::Shl,
                lhs: index,
                rhs_imm,
            }) if *rhs_imm == shift => Some((base, *index, Some(scaled))),
            _ => None,
        })
}

/// Addresses whose every use is a load or store of one width the fold
/// takes, mapped to `(base, index, scale)` with `scale` that width. A
/// shared address (the load and the store of a swapped element) folds into
/// every access, so the add drops out; a shift every reader of which is
/// such an address (`a[i] = b[i]`, the index scaled once for both arrays)
/// drops out with them.
fn foldable_scaled_addresses(
    func: &FunctionSsa,
    counts: &[u32],
) -> alloc::collections::BTreeMap<ValueId, (ValueId, ValueId, u8)> {
    const MIXED: u8 = 0xff;
    // Per `Add` address: the width of its qualifying accesses and their
    // count; any other use leaves the count short of the total.
    let mut seen: alloc::collections::BTreeMap<ValueId, (u8, u32)> =
        alloc::collections::BTreeMap::new();
    for (i, inst) in func.insts.iter().enumerate() {
        if !crate::badc_codegen::ssa::operands::reads_operands(func, counts, i) {
            continue;
        }
        let (addr, width) = match inst {
            Inst::Load {
                addr,
                disp: 0,
                kind,
                volatile: false,
                align: 0,
                ..
            } => (*addr, scaled_load_width(*kind)),
            Inst::Store {
                addr,
                disp: 0,
                kind,
                volatile: false,
                align: 0,
                ..
            } => (*addr, scaled_store_width(*kind)),
            _ => continue,
        };
        let is_add = matches!(
            func.insts.get(addr as usize),
            Some(Inst::Binop { op: BinOp::Add, .. })
        );
        if let (true, Some(w)) = (is_add, width) {
            let e = seen.entry(addr).or_insert((w, 0));
            e.0 = if e.0 == w { w } else { MIXED };
            e.1 += 1;
        }
    }
    // Per address: its `(base, index, scale)` and the shift it reads.
    type Split = ((ValueId, ValueId, u8), Option<ValueId>);
    let found: Vec<(ValueId, Split)> = seen
        .into_iter()
        .filter_map(|(p, (w, valid))| {
            let total = counts.get(p as usize).copied().unwrap_or(0);
            if w == MIXED || valid != total {
                return None;
            }
            let Some(Inst::Binop { lhs, rhs, .. }) = func.insts.get(p as usize) else {
                return None;
            };
            split_address(func, *lhs, *rhs, w)
                .map(|(base, index, shift)| (p, ((base, index, w), shift)))
        })
        .collect();
    let mut folding: alloc::collections::BTreeMap<ValueId, u32> =
        alloc::collections::BTreeMap::new();
    for (_, (_, shift)) in &found {
        if let Some(s) = shift {
            *folding.entry(*s).or_default() += 1;
        }
    }
    found
        .into_iter()
        .filter(|(_, (_, shift))| {
            shift.is_none_or(|s| counts.get(s as usize).copied() == folding.get(&s).copied())
        })
        .map(|(p, (t, _))| (p, t))
        .collect()
}

/// The displacement an access's addressing mode reaches.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DispMode {
    Aarch64,
    X86_64,
    Wasm,
}

impl DispMode {
    pub(crate) fn for_target(target: crate::badc_codegen::target::Target) -> Self {
        if target.is_x86_64() {
            Self::X86_64
        } else if target.is_wasm() {
            Self::Wasm
        } else {
            Self::Aarch64
        }
    }
}

/// `(base, c)` when `v` is `base + c`.
fn constant_step(func: &FunctionSsa, v: ValueId) -> Option<(ValueId, i64)> {
    match *func.insts.get(v as usize)? {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => Some((lhs, rhs_imm)),
        Inst::BinopI {
            op: BinOp::Sub,
            lhs,
            rhs_imm,
        } => Some((lhs, rhs_imm.checked_neg()?)),
        _ => None,
    }
}

/// What an address is once its constant is a displacement.
enum Rest {
    /// The other operand of `base + c`.
    Base(ValueId),
    /// The same value, with these operands in the sums that it is made of:
    /// `(b + c) + x` reads `b + x`.
    Sums(Vec<(ValueId, [ValueId; 2])>),
}

impl Rest {
    /// The operand that takes the place of `addr` in an access.
    fn of(&self, addr: ValueId) -> ValueId {
        match *self {
            Rest::Base(base) => base,
            Rest::Sums(_) => addr,
        }
    }
}

/// The depth to which the sums of an address are searched for constants.
const SUM_DEPTH: usize = 4;

/// The constants inside the sum at `v`, and the operands of its additions
/// without them. An addition below it is a part of it if nothing else reads it.
fn constants_in_sum(
    func: &FunctionSsa,
    counts: &[u32],
    v: ValueId,
    depth: usize,
    sums: &mut Vec<(ValueId, [ValueId; 2])>,
) -> Option<i64> {
    let Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    } = func.insts[v as usize]
    else {
        return Some(0);
    };
    let mut operands = [lhs, rhs];
    let mut total = 0i64;
    for operand in &mut operands {
        let c = if let Some((base, c)) = constant_step(func, *operand) {
            *operand = base;
            c
        } else if depth > 0 && counts[*operand as usize] == 1 {
            constants_in_sum(func, counts, *operand, depth - 1, sums)?
        } else {
            0
        };
        total = total.checked_add(c)?;
    }
    sums.push((v, operands));
    Some(total)
}

/// Constant-offset addresses `BinopI(Add, base, c)` whose every use is a
/// load or store of one consistent width with no existing displacement,
/// keyed by the address value id and mapping to `base` and `c`. A constant
/// inside a sum counts as well, as additions wrap: the accesses that differ
/// by it, as `a(1,j)` and `a(2,j)` do, then share the rest of the address.
/// WebAssembly adds a displacement without wrapping and keeps the sum. Mirrors
/// [`foldable_scaled_addresses`]: a shared address -- one `base + c`
/// feeding both the load and the store of a read-modify-write of the same
/// field -- folds into every access, so the add drops out, not only the
/// single-use case.
///
/// `c` must be a positive byte offset aligned to the access width and
/// within the scaled immediate-offset range of both targets, or below
/// 256: the AArch64 `ldr` / `str` immediate scales by the width, and an
/// unaligned offset -- a packed field's -- takes the unscaled 9-bit form.
/// The fold leaves the address itself unchanged, so
/// an access carrying a proven alignment keeps it. A volatile access
/// folds too: it stays one access of its width (C99 6.7.3p6), with its
/// flag; the indexed forms carry no such flag, so it takes this fold
/// only. A mix of access widths on one address, or any non-access use,
/// leaves the address alone.
fn foldable_displaced_addresses(
    func: &FunctionSsa,
    counts: &[u32],
    mode: DispMode,
    scaled: &alloc::collections::BTreeMap<ValueId, (ValueId, ValueId, u8)>,
) -> alloc::collections::BTreeMap<ValueId, (Rest, i64)> {
    let mut cand: alloc::collections::BTreeMap<ValueId, (Rest, i64)> =
        alloc::collections::BTreeMap::new();
    for p in 0..func.insts.len() as ValueId {
        let found = constant_step(func, p).map(|(base, c)| (Rest::Base(base), c));
        let found = found.or_else(|| {
            if mode == DispMode::Wasm || scaled.contains_key(&p) {
                return None;
            }
            let mut sums = Vec::new();
            let c = constants_in_sum(func, counts, p, SUM_DEPTH, &mut sums)?;
            Some((Rest::Sums(sums), c))
        });
        if let Some(found) = found.filter(|&(_, c)| c != 0) {
            cand.insert(p, found);
        }
    }
    // Per candidate, the width, displacement and alignment bound of each
    // load or store through it; a use of another kind drops the candidate
    // through the count below.
    let mut uses: alloc::collections::BTreeMap<ValueId, Vec<(u8, i64, bool)>> =
        alloc::collections::BTreeMap::new();
    for (i, inst) in func.insts.iter().enumerate() {
        if !crate::badc_codegen::ssa::operands::reads_operands(func, counts, i) {
            continue;
        }
        let (addr, w, disp, align) = match inst {
            Inst::Load {
                addr,
                disp,
                kind,
                align,
                pc_rel: false,
                ..
            } => (*addr, kind.bytes(), *disp, *align),
            Inst::Store {
                addr,
                disp,
                kind,
                align,
                pc_rel: false,
                ..
            } => (*addr, kind.object_bytes(), *disp, *align),
            _ => continue,
        };
        if cand.contains_key(&addr) {
            (uses.entry(addr).or_default()).push((w, i64::from(disp), align != 0));
        }
    }
    cand.into_iter()
        .filter(|(p, (_, c))| {
            let total = counts.get(*p as usize).copied().unwrap_or(0);
            uses.get(p).is_some_and(|u| {
                u.len() == total as usize
                    && u.iter().all(|&(w, d, bounded)| {
                        displacement_reaches(c.checked_add(d), w, bounded, mode)
                    })
            })
        })
        .collect()
}

/// Whether a `w`-byte access reaches byte offset `off` through its
/// displacement, which has 32 bits. Under `X86_64` (`disp32`), any signed
/// offset up to 1 GiB (leaving headroom for frame offsets and split widths)
/// fits. Under `Wasm`, `memarg.offset` adds as unsigned 33-bit (no wrapping),
/// so negative offsets are forbidden. Otherwise AArch64's unsigned 12-bit
/// scaled / signed 9-bit unscaled limits apply.
pub(crate) fn displacement_reaches(off: Option<i64>, w: u8, bounded: bool, mode: DispMode) -> bool {
    let Some(off) = off.filter(|&off| i32::try_from(off).is_ok()) else {
        return false;
    };
    match mode {
        DispMode::X86_64 => off.abs() <= 0x3FFF_FFFF && (off + i64::from(w)).abs() <= 0x3FFF_FFFF,
        DispMode::Wasm => off >= 0 && off + i64::from(w) <= 0x3FFF_FFFF,
        DispMode::Aarch64 => {
            if off < 0 {
                off >= -256 && off + (w as i64) <= 256
            } else if bounded {
                off + (w as i64) <= 4096
            } else {
                displacement_fits(off, w) || off < 256
            }
        }
    }
}

/// Fold `Load`/`Store` through `LocalAddr(off)` into `LoadLocal` /
/// `StoreLocal`, which the per-arch emit addresses off the frame base
/// with no register for the address. Runs after the value numbering, so
/// the duplicate `LocalAddr`s the builder emits per access -- it keeps
/// them out of its own cache -- are already merged. The address itself
/// is left in place for its other uses; the emit skips it once dead.
pub(crate) fn fold_slot_addresses(funcs: &mut [FunctionSsa], strict_align: bool) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        let mut rewrites: Vec<(usize, Inst)> = Vec::new();
        for (idx, inst) in func.insts.iter().enumerate() {
            let addr = match inst {
                Inst::Load { addr, .. } | Inst::Store { addr, .. } => *addr,
                _ => continue,
            };
            if let Some(Inst::LocalAddr(off)) = func.insts.get(addr as usize)
                && let Some(local) = local_form(inst, *off, strict_align)
            {
                rewrites.push((idx, local));
            }
        }
        for (idx, inst) in rewrites {
            func.insts[idx] = inst;
        }
    });
}

/// The `LoadLocal` / `StoreLocal` a `Load` / `Store` through `LocalAddr(off)`
/// is, or `None` for another instruction or, under `strict_align`, an access
/// bounded below its width: the local forms state no alignment bound, which
/// only the `strict_align` lowering reads.
pub(crate) fn local_form(inst: &Inst, off: i64, strict_align: bool) -> Option<Inst> {
    let under = |width: u8, align: u8| strict_align && align != 0 && align < width;
    match *inst {
        Inst::Load {
            disp,
            kind,
            volatile,
            align,
            ..
        } if !under(kind.bytes(), align) => Some(Inst::LoadLocal {
            off,
            disp,
            kind,
            volatile,
        }),
        Inst::Store {
            disp,
            value,
            kind,
            volatile,
            align,
            ..
        } if !under(kind.object_bytes(), align) => Some(Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            volatile,
            nsw: false,
        }),
        _ => None,
    }
}

/// Rewrite recognized scaled-index loads and stores in place.
/// When `v` is `Shr K` (arithmetic) or `Shru K` (logical) of `Shl K` of
/// some `w`, return `w` if a store of `store_width` bytes keeps only the
/// low bits the normalize leaves unchanged (`8 * store_width <= 64 - K`).
/// The `Shl K; Shr K` pair is the walker's narrowing sign/zero-extend;
/// the low `64 - K` bits of the result equal those of `w`, so a store
/// that writes no more than that many bits sees the same value.
fn pre_normalize(insts: &[Inst], v: ValueId, store_width: u8) -> Option<ValueId> {
    // The builder canonicalizes the signed `Shl K; Shr K` pair into
    // `Inst::Extend`; its low `kind`-width bits equal those of the
    // source, so a store no wider than that sees the same value.
    if let Some(Inst::Extend { value: w, kind, .. }) = insts.get(v as usize) {
        let kind_bits = match kind {
            LoadKind::I8 => 8i64,
            LoadKind::I16 => 16,
            LoadKind::I32 => 32,
            _ => return None,
        };
        if (store_width as i64) * 8 <= kind_bits {
            return Some(*w);
        }
        return None;
    }
    let Some(Inst::BinopI {
        op: BinOp::Shr | BinOp::Shru,
        lhs,
        rhs_imm: k,
    }) = insts.get(v as usize)
    else {
        return None;
    };
    if *k <= 0 || *k >= 64 || (store_width as i64) * 8 > 64 - *k {
        return None;
    }
    let Some(Inst::BinopI {
        op: BinOp::Shl,
        lhs: w,
        rhs_imm: shl_k,
    }) = insts.get(*lhs as usize)
    else {
        return None;
    };
    if *shl_k != *k {
        return None;
    }
    Some(*w)
}

/// Redirect each sub-word store past a dead narrowing normalize (see
/// [`pre_normalize`]). The normalize is left in place; it is dropped by
/// the emit's dead-pure skip once it has no remaining use.
fn narrow_store_values(func: &mut FunctionSsa) {
    let n = func.insts.len();
    for idx in 0..n {
        let (value, width) = match &func.insts[idx] {
            Inst::Store { value, kind, .. } => match int_store_width(*kind) {
                Some(w) => (*value, w),
                None => continue,
            },
            _ => continue,
        };
        if let Some(pre) = pre_normalize(&func.insts, value, width)
            && let Inst::Store { value, .. } = &mut func.insts[idx]
        {
            *value = pre;
        }
    }
}

pub(crate) fn run(funcs: &mut [FunctionSsa]) {
    run_with_mode(funcs, DispMode::Aarch64);
}

pub(crate) fn run_for_target(
    funcs: &mut [FunctionSsa],
    target: crate::badc_codegen::target::Target,
) {
    run_with_mode(funcs, DispMode::for_target(target));
}

fn run_with_mode(funcs: &mut [FunctionSsa], mode: DispMode) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        narrow_store_values(func);
        // An offset folded into its accesses leaves the address it was
        // added to read by accesses alone, which the next round folds.
        for _ in 0..4 {
            if !fold_round(func, mode) {
                break;
            }
        }
    });
}

/// Rebase an access through `p` that follows `q = p + k` in its block onto
/// `q`, its displacement less `k`, when `p` then dies at `q`: nothing else
/// reads `p` past `q` in the block and `p` is not live out of it. The two
/// then share a register, where a pointer stepped in a loop (`*p++`) took a
/// copy on the back edge. A value set again rather than kept live is not
/// rebased, nor onto a step nothing else reads.
pub(crate) fn rebase_on_steps_for_target(
    func: &mut FunctionSsa,
    target: crate::badc_codegen::target::Target,
) {
    rebase_on_steps_with_mode(func, DispMode::for_target(target));
}

fn rebase_on_steps_with_mode(func: &mut FunctionSsa, mode: DispMode) {
    use crate::badc_codegen::ir::BlockId;
    use crate::badc_codegen::ssa::liveness::{self, AT_END};
    use crate::badc_codegen::ssa::mem2reg::{predecessors, successors};
    let mut steps: Vec<(BlockId, ValueId, ValueId, i64)> = Vec::new();
    // The first step of a value in a block is the one taken.
    let mut stepped_in: crate::hash::HashSet<(BlockId, ValueId)> = crate::hash::HashSet::default();
    for (b, block) in func.blocks.iter().enumerate() {
        for q in block.inst_range.clone() {
            let (p, k) = match func.insts[q as usize] {
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs,
                    rhs_imm,
                } => (lhs, rhs_imm),
                Inst::BinopI {
                    op: BinOp::Sub,
                    lhs,
                    rhs_imm,
                } => match rhs_imm.checked_neg() {
                    Some(k) => (lhs, k),
                    None => continue,
                },
                _ => continue,
            };
            let set_again = |i: &Inst| crate::badc_codegen::ssa::remat::rematerializable(i, false);
            if k != 0
                && (p as usize) < func.insts.len()
                && !set_again(&func.insts[p as usize])
                && stepped_in.insert((b as BlockId, p))
            {
                steps.push((b as BlockId, q, p, k));
            }
        }
    }
    // A step nothing reads would be set only for the rebased accesses.
    let live = crate::badc_codegen::ssa::operands::compute_use_counts(func);
    steps.retain(|s| live[s.1 as usize] > 0);
    if steps.is_empty() {
        return;
    }
    let stepped: alloc::collections::BTreeSet<ValueId> = steps.iter().map(|s| s.2).collect();
    let (uses, def_block) = liveness::uses_of(func, &stepped);
    let preds = predecessors(func);
    let succs: Vec<Vec<BlockId>> = (func.blocks.iter())
        .map(|b| {
            successors(
                &b.terminator,
                &func.computed_goto_targets,
                &func.jump_tables,
            )
        })
        .collect();
    let mut rewrites: Vec<(usize, ValueId, i32)> = Vec::new();
    for &(b, q, p, k) in &steps {
        let Some(us) = uses.get(&p) else {
            continue;
        };
        let mut moved = Vec::new();
        let rebasable = us.iter().all(|&(ub, at)| {
            if ub != b || (at != AT_END && at <= q) {
                return true;
            }
            let access = match func.insts.get(at as usize) {
                Some(&Inst::Load {
                    addr,
                    disp,
                    kind,
                    align,
                    pc_rel: false,
                    ..
                }) if addr == p => Some((disp, kind.bytes(), align)),
                Some(&Inst::Store {
                    addr,
                    disp,
                    value,
                    kind,
                    align,
                    pc_rel: false,
                    ..
                }) if addr == p && value != p => Some((disp, kind.object_bytes(), align)),
                _ => None,
            };
            access.is_some_and(|(disp, w, align)| {
                let off = i64::from(disp).checked_sub(k);
                let ok = displacement_reaches(off, w, align != 0, mode);
                if let Some(off) = off.filter(|_| ok) {
                    moved.push((at as usize, q, off as i32));
                }
                ok
            })
        });
        if !rebasable || moved.is_empty() {
            continue;
        }
        let live = liveness::value_live_in(&preds, def_block[p as usize], us);
        if succs[b as usize].iter().any(|&s| live[s as usize]) {
            continue;
        }
        rewrites.extend(moved);
    }
    for (at, q, off) in rewrites {
        match &mut func.insts[at] {
            Inst::Load { addr, disp, .. } | Inst::Store { addr, disp, .. } => {
                *addr = q;
                *disp = off;
            }
            _ => unreachable!("an access"),
        }
    }
}

/// One round of the scaled-index and displacement folds; whether any
/// access was rewritten.
fn fold_round(func: &mut FunctionSsa, mode: DispMode) -> bool {
    {
        let counts = crate::badc_codegen::ssa::operands::compute_use_counts(func);
        let scaled = if mode == DispMode::Wasm {
            alloc::collections::BTreeMap::new()
        } else {
            foldable_scaled_addresses(func, &counts)
        };
        let mut displaced = foldable_displaced_addresses(func, &counts, mode, &scaled);
        let mut rewrites: Vec<(usize, Inst)> = Vec::new();
        for (idx, inst) in func.insts.iter().enumerate() {
            match inst {
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile,
                    align,
                    ..
                } => {
                    if let (0, Some(width), Some(&(base, index, scale))) = (
                        *disp,
                        scaled_load_width(*kind),
                        scaled.get(addr).filter(|_| *align == 0 && !*volatile),
                    ) {
                        debug_assert_eq!(scale, width);
                        rewrites.push((
                            idx,
                            Inst::LoadIndexed {
                                base,
                                index,
                                index_ext: IndexExt::None,
                                scale,
                                disp: 0,
                                kind: *kind,
                                abs_base: false,
                            },
                        ));
                    } else if let Some((rest, c)) = displaced.get(addr) {
                        rewrites.push((
                            idx,
                            Inst::Load {
                                addr: rest.of(*addr),
                                disp: (i64::from(*disp) + c) as i32,
                                kind: *kind,
                                volatile: *volatile,
                                align: *align,
                                pc_rel: false,
                            },
                        ));
                    }
                }
                Inst::Store {
                    addr,
                    disp,
                    value,
                    kind,
                    volatile,
                    align,
                    ..
                } => {
                    if let (0, Some(width), Some(&(base, index, scale))) = (
                        *disp,
                        scaled_store_width(*kind),
                        scaled.get(addr).filter(|_| *align == 0 && !*volatile),
                    ) {
                        debug_assert_eq!(scale, width);
                        rewrites.push((
                            idx,
                            Inst::StoreIndexed {
                                base,
                                index,
                                index_ext: IndexExt::None,
                                scale,
                                disp: 0,
                                value: *value,
                                kind: *kind,
                                abs_base: false,
                            },
                        ));
                    } else if let Some((rest, c)) = displaced.get(addr) {
                        rewrites.push((
                            idx,
                            Inst::Store {
                                addr: rest.of(*addr),
                                disp: (i64::from(*disp) + c) as i32,
                                value: *value,
                                kind: *kind,
                                volatile: *volatile,
                                align: *align,
                                pc_rel: false,
                            },
                        ));
                    }
                }
                _ => {}
            }
        }
        let changed = !rewrites.is_empty();
        for (idx, inst) in rewrites {
            func.insts[idx] = inst;
        }
        for (rest, _) in displaced.values_mut() {
            if let Rest::Sums(sums) = rest {
                for (sum, [lhs, rhs]) in sums.drain(..) {
                    let op = BinOp::Add;
                    func.insts[sum as usize] = Inst::Binop { op, lhs, rhs };
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::Terminator;
    use alloc::vec;

    // v0 = Imm (the pre-normalize w); v1 = Shl(v0, k); v2 = Shr(v1, k).
    fn shl_shr(k: i64) -> alloc::vec::Vec<Inst> {
        vec![
            Inst::Imm(0),
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 0,
                rhs_imm: k,
            },
            Inst::BinopI {
                op: BinOp::Shr,
                lhs: 1,
                rhs_imm: k,
            },
        ]
    }

    #[test]
    fn pre_normalize_k32_drops_for_i32_store_not_i64() {
        let insts = shl_shr(32);
        assert_eq!(pre_normalize(&insts, 2, 4), Some(0)); // I32: 32 <= 64-32
        assert_eq!(pre_normalize(&insts, 2, 8), None); // I64: 64 > 32
    }

    #[test]
    fn pre_normalize_k48_only_drops_for_i16_or_narrower() {
        let insts = shl_shr(48);
        assert_eq!(pre_normalize(&insts, 2, 2), Some(0)); // I16: 16 <= 64-48
        assert_eq!(pre_normalize(&insts, 2, 4), None); // I32: 32 > 16
    }

    #[test]
    fn pre_normalize_requires_matching_shift_amounts() {
        let insts = vec![
            Inst::Imm(0),
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 0,
                rhs_imm: 32,
            },
            Inst::BinopI {
                op: BinOp::Shr,
                lhs: 1,
                rhs_imm: 16,
            },
        ];
        assert_eq!(pre_normalize(&insts, 2, 4), None);
    }

    use crate::badc_codegen::ir::Block;

    /// One block over `insts` returning its last value.
    fn block_of(insts: alloc::vec::Vec<Inst>) -> FunctionSsa {
        let n = insts.len() as u32;
        FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: vec![false; insts.len()].into(),
            insts: insts.into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(n - 1)),
            }]
            .into(),
            ..Default::default()
        }
    }

    /// [`block_of`] after the fold.
    fn folded(insts: alloc::vec::Vec<Inst>) -> alloc::vec::Vec<Inst> {
        folded_for(DispMode::Aarch64, insts)
    }

    fn folded_for(mode: DispMode, insts: alloc::vec::Vec<Inst>) -> alloc::vec::Vec<Inst> {
        let mut funcs = vec![block_of(insts)];
        run_with_mode(&mut funcs, mode);
        funcs.pop().unwrap().insts.to_vec()
    }

    fn param(idx: u8, kind: LoadKind) -> Inst {
        Inst::ParamRef {
            idx: idx.into(),
            kind,
        }
    }

    fn add(lhs: ValueId, rhs: ValueId) -> Inst {
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        }
    }

    fn load(addr: ValueId, kind: LoadKind) -> Inst {
        Inst::Load {
            addr,
            disp: 0,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    fn store(addr: ValueId, value: ValueId, kind: StoreKind) -> Inst {
        Inst::Store {
            addr,
            disp: 0,
            value,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    /// v0 = pointer, v1 = int, v2 = its extension.
    fn pointer_and_index() -> alloc::vec::Vec<Inst> {
        vec![
            param(0, LoadKind::I64),
            param(1, LoadKind::I32),
            Inst::Extend {
                value: 1,
                kind: LoadKind::I32,
                nsw: false,
            },
        ]
    }

    #[test]
    fn byte_accesses_of_a_shared_add_fold_at_scale_1() {
        let mut insts = pointer_and_index();
        insts.extend([
            add(0, 2),
            load(3, LoadKind::U8),
            store(3, 4, StoreKind::I8),
            load(3, LoadKind::I8),
        ]);
        let out = folded(insts);
        assert!(matches!(
            out[4],
            Inst::LoadIndexed {
                base: 0,
                index: 2,
                index_ext: IndexExt::None,
                scale: 1,
                kind: LoadKind::U8,
                ..
            }
        ));
        assert!(matches!(
            out[5],
            Inst::StoreIndexed {
                base: 0,
                index: 2,
                index_ext: IndexExt::None,
                scale: 1,
                value: 4,
                kind: StoreKind::I8,
                ..
            }
        ));
        assert!(matches!(
            out[6],
            Inst::LoadIndexed {
                base: 0,
                index: 2,
                index_ext: IndexExt::None,
                scale: 1,
                kind: LoadKind::I8,
                ..
            }
        ));
    }

    /// A volatile access takes a constant offset as its displacement and
    /// keeps its flag; a scaled index stays an address computation, since
    /// the indexed forms carry no volatile flag.
    #[test]
    fn volatile_access_folds_a_displacement_only() {
        let volatile = |mut i: Inst| {
            if let Inst::Load { volatile, .. } | Inst::Store { volatile, .. } = &mut i {
                *volatile = true;
            }
            i
        };
        let out = folded(vec![
            param(0, LoadKind::I64),
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 0,
                rhs_imm: 16,
            },
            volatile(load(1, LoadKind::U32)),
            volatile(store(1, 2, StoreKind::I32)),
        ]);
        for i in [2, 3] {
            assert!(
                matches!(
                    out[i],
                    Inst::Load {
                        addr: 0,
                        disp: 16,
                        volatile: true,
                        ..
                    } | Inst::Store {
                        addr: 0,
                        disp: 16,
                        volatile: true,
                        ..
                    }
                ),
                "{:?}",
                out[i]
            );
        }
        let mut insts = pointer_and_index();
        insts.extend([
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 2,
                rhs_imm: 2,
            },
            add(0, 3),
            volatile(load(4, LoadKind::U32)),
        ]);
        let out = folded(insts);
        assert!(
            matches!(
                out[5],
                Inst::Load {
                    addr: 4,
                    disp: 0,
                    volatile: true,
                    ..
                }
            ),
            "{:?}",
            out[5]
        );
    }

    /// The constants inside a sum are in the displacements if only accesses
    /// read it, so two of them that differ by a constant share the sum. One
    /// that something else reads keeps its constant, as do the sums of
    /// WebAssembly, which adds a displacement without wrapping.
    #[test]
    fn constants_inside_a_sum_are_displacements() {
        let with = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
        let sum = |lhs, rhs| move |i: &Inst| matches!(*i, Inst::Binop { op: BinOp::Add, lhs: l, rhs: r } if (l, r) == (lhs, rhs));
        let access = |at, by| move |i: &Inst| matches!(*i, Inst::Load { addr, disp, .. } if (addr, disp) == (at, by));
        // The doubles at `p + 8 + 24 * i` and at `24 * i + (p + 16) - 24`.
        let mut insts = pointer_and_index();
        insts.extend([
            with(BinOp::Mul, 2, 24),
            with(BinOp::Add, 0, 8),
            add(4, 3),
            load(5, LoadKind::F64),
            with(BinOp::Add, 0, 16),
            add(3, 7),
            with(BinOp::Sub, 8, 24),
            load(9, LoadKind::F64),
            Inst::Binop {
                op: BinOp::Fadd,
                lhs: 6,
                rhs: 10,
            },
        ]);
        let out = folded(insts.clone());
        assert!(sum(0, 3)(&out[5]) && access(5, 8)(&out[6]), "{out:?}");
        assert!(sum(3, 0)(&out[8]) && access(8, -8)(&out[10]), "{out:?}");
        let out = folded_for(DispMode::Wasm, insts.clone());
        assert!(sum(4, 3)(&out[5]) && access(5, 0)(&out[6]), "{out:?}");

        insts.insert(11, store(0, 5, StoreKind::I64));
        let out = folded(insts);
        assert!(sum(4, 3)(&out[5]) && access(5, 0)(&out[6]), "{out:?}");
        assert!(sum(3, 0)(&out[8]) && access(8, -8)(&out[10]), "{out:?}");
    }

    /// An offset the access width does not divide folds below 256, where
    /// the unscaled form takes it, and for an access with a proven
    /// alignment wherever its pieces reach; a farther one stays an add.
    #[test]
    fn unaligned_offset_folds_where_an_encoding_takes_it() {
        let run = |off: i64, align: u8| {
            let mut ld = load(1, LoadKind::I32);
            if let Inst::Load { align: a, .. } = &mut ld {
                *a = align;
            }
            let out = folded(vec![
                param(0, LoadKind::I64),
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs_imm: off,
                },
                ld,
            ]);
            matches!(out[2], Inst::Load { addr: 0, disp, .. } if disp as i64 == off)
        };
        assert!(run(1, 0), "unscaled reach");
        assert!(!run(257, 0), "past the unscaled reach");
        assert!(run(257, 1), "a split access's byte pieces reach it");
        assert!(!run(4093, 1), "past the pieces' reach");
    }

    /// The extension is the index and an address constant the base,
    /// whichever side of the add they sit on.
    #[test]
    fn unscaled_operands_take_their_roles() {
        let mut insts = pointer_and_index();
        insts.extend([add(2, 0), load(3, LoadKind::U8)]);
        assert!(matches!(
            folded(insts)[4],
            Inst::LoadIndexed {
                base: 0,
                index: 2,
                ..
            }
        ));
        let insts = vec![
            param(0, LoadKind::I64),
            Inst::ImmData(16),
            add(0, 1),
            load(2, LoadKind::U8),
        ];
        assert!(matches!(
            folded(insts)[3],
            Inst::LoadIndexed {
                base: 1,
                index: 0,
                ..
            }
        ));
    }

    /// A byte read of `base + (i << 2)` has no scale to take from the
    /// shift: the shifted value is the index.
    #[test]
    fn byte_access_of_a_shifted_index_keeps_the_shift() {
        let mut insts = pointer_and_index();
        insts.extend([
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 2,
                rhs_imm: 2,
            },
            add(0, 3),
            load(4, LoadKind::U8),
        ]);
        assert!(matches!(
            folded(insts)[5],
            Inst::LoadIndexed {
                base: 0,
                index: 3,
                scale: 1,
                ..
            }
        ));
    }

    #[test]
    fn word_access_takes_its_scale_from_a_single_use_shift() {
        let shifted = |extra_use: bool| {
            let mut insts = pointer_and_index();
            insts.extend([
                Inst::BinopI {
                    op: BinOp::Shl,
                    lhs: 2,
                    rhs_imm: 2,
                },
                add(0, 3),
                load(4, LoadKind::I32),
            ]);
            if extra_use {
                insts.push(add(3, 5));
            }
            folded(insts)
        };
        assert!(matches!(
            shifted(false)[5],
            Inst::LoadIndexed {
                base: 0,
                index: 2,
                index_ext: IndexExt::None,
                scale: 4,
                kind: LoadKind::I32,
                ..
            }
        ));
        assert!(matches!(shifted(true)[5], Inst::Load { addr: 4, .. }));
    }

    /// `a[i] = b[i]` over doubles scales the index once for both arrays:
    /// every reader of the shift is an address that folds, so both accesses
    /// take the scaled-index form and the shift drops out with them.
    #[test]
    fn a_shift_every_reader_of_which_folds_drops_out() {
        let mut insts = pointer_and_index();
        insts.extend([
            param(2, LoadKind::I64),
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: 2,
                rhs_imm: 3,
            },
            add(0, 4),
            add(3, 4),
            load(6, LoadKind::F64),
            store(5, 7, StoreKind::F64),
        ]);
        let out = folded(insts);
        assert!(
            matches!(
                out[7],
                Inst::LoadIndexed {
                    base: 3,
                    index: 2,
                    scale: 8,
                    kind: LoadKind::F64,
                    ..
                }
            ),
            "{:?}",
            out[7]
        );
        assert!(
            matches!(
                out[8],
                Inst::StoreIndexed {
                    base: 0,
                    index: 2,
                    scale: 8,
                    value: 7,
                    kind: StoreKind::F64,
                    ..
                }
            ),
            "{:?}",
            out[8]
        );
    }

    /// The address stays when a use is not a plain one-byte access or the
    /// access is wider than a byte and no shift supplies its scale.
    #[test]
    fn unscaled_fold_needs_every_use_to_be_a_byte_access() {
        let with = |uses: alloc::vec::Vec<Inst>| {
            let mut insts = pointer_and_index();
            insts.push(add(0, 2));
            insts.extend(uses);
            folded(insts)
        };
        let kept = |out: &[Inst], at: usize| {
            matches!(
                out[at],
                Inst::Load { addr: 3, .. } | Inst::Store { addr: 3, .. }
            )
        };
        // The address itself is returned.
        let out = with(vec![load(3, LoadKind::U8), add(3, 3)]);
        assert!(kept(&out, 4));
        // A second access of another width.
        let out = with(vec![load(3, LoadKind::U8), load(3, LoadKind::I32)]);
        assert!(kept(&out, 4) && kept(&out, 5));
        // A word access without a shift.
        let out = with(vec![load(3, LoadKind::I32)]);
        assert!(kept(&out, 4));
        // A floating access.
        let out = with(vec![load(3, LoadKind::F32)]);
        assert!(kept(&out, 4));
        // A volatile access, a displaced one and an aligned one.
        for odd in [
            Inst::Load {
                addr: 3,
                disp: 0,
                kind: LoadKind::U8,
                volatile: true,
                align: 0,
                pc_rel: false,
            },
            Inst::Load {
                addr: 3,
                disp: 1,
                kind: LoadKind::U8,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::Load {
                addr: 3,
                disp: 0,
                kind: LoadKind::U8,
                volatile: false,
                align: 1,
                pc_rel: false,
            },
        ] {
            let out = with(vec![load(3, LoadKind::U8), odd.clone()]);
            assert!(kept(&out, 4), "folded beside {odd:?}");
        }
        // The stored value is the address: a use that is not the access's
        // address operand.
        let out = with(vec![store(3, 3, StoreKind::I8)]);
        assert!(kept(&out, 4));
    }

    /// The local forms carry the displacement and no alignment bound, so
    /// under `strict_align` an access with one keeps its address.
    #[test]
    fn a_local_address_folds_at_any_offset_and_natural_alignment() {
        let load = |disp, align| Inst::Load {
            addr: 0,
            disp,
            kind: LoadKind::I64,
            volatile: false,
            align,
            pc_rel: false,
        };
        let local = |disp| {
            alloc::format!(
                "{:?}",
                Some(Inst::LoadLocal {
                    off: -3,
                    disp,
                    kind: LoadKind::I64,
                    volatile: false,
                })
            )
        };
        let form = |inst: &Inst, strict| alloc::format!("{:?}", local_form(inst, -3, strict));
        assert_eq!(form(&load(0, 0), true), local(0));
        assert_eq!(form(&load(8, 0), true), local(8));
        assert_eq!(form(&load(0, 8), true), local(0));
        assert_eq!(form(&load(0, 1), true), "None");
        assert_eq!(form(&load(0, 1), false), local(0));
        assert_eq!(form(&Inst::Imm(0), false), "None");
    }

    /// A displacement takes the constant of an index if it reaches that far.
    /// The most negative constant, which has no opposite, stays as well.
    #[test]
    fn a_displacement_takes_what_it_reaches_from_an_index() {
        let access = |rhs_imm| {
            let index = Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm,
            };
            let load = Inst::LoadIndexed {
                base: 0,
                index: 2,
                index_ext: IndexExt::None,
                scale: 1,
                disp: 0,
                kind: LoadKind::U8,
                abs_base: false,
            };
            let pointer = |idx| param(idx, LoadKind::I64);
            let mut func = block_of(vec![pointer(0), pointer(1), index, load]);
            fold_indexed_disp(&mut func);
            match func.insts[3] {
                Inst::LoadIndexed { index, disp, .. } => (index, disp),
                ref other => panic!("{other:?}"),
            }
        };
        assert_eq!(access(24), (1, 24));
        for far in [i64::MIN, i64::MIN + 1, i64::MAX, 1 << 40] {
            assert_eq!(access(far), (2, 0), "{far:#x}");
        }
    }
}
