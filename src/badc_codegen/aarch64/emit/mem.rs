use super::encode::{
    LDR_D, LDR_Q, LDR_S, LDR_W, LDR_X, LDRB, LDRH, LDRSB, LDRSH, LDRSW, MemOff, MemOp, STR_D,
    STR_Q, STR_S, STR_W, STR_X, STRB, STRH, enc_mem,
};
use super::*;

/// SP-relative byte offset of allocator spill `slot`.
pub(super) fn spill_off(frame: Frame, slot: u32) -> u32 {
    super::ssa::emit_common::spill_slot_sp_offset(frame.frame_bytes, frame.alloc_spill_base, slot)
}

/// A 128-bit spill occupies its slot and the one below, addressed at the lower.
pub(super) fn v128_spill_off(frame: Frame, slot: u32) -> u32 {
    spill_off(frame, slot + 1)
}

/// An `ADD` / `SUB` (immediate) encoder: `(rd, rn, imm)`.
type AddSubImm = fn(Reg, Reg, u32) -> Insn;

/// `dst = base + disp`; past 24 bits `dst` must differ from `base`.
pub(crate) fn emit_reg_disp(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i64) {
    let (off, sub) = (disp.unsigned_abs(), disp < 0);
    if off >= 1 << 24 {
        assert_ne!(dst, base, "address scratch aliases its base");
        super::encode::load_imm64(code, dst, off);
        let word = match (sub, base.0 == 31) {
            (false, false) => super::encode::enc_add_reg(dst, base, dst),
            (false, true) => super::encode::enc_add_ext_reg(dst, base, dst),
            (true, false) => super::encode::enc_sub_reg(dst, base, dst),
            (true, true) => super::encode::enc_sub_ext_reg(dst, base, dst),
        };
        emit(code, word);
        return;
    }
    let (imm, imm_lsl12): (AddSubImm, AddSubImm) = if sub {
        (enc_sub_imm, super::encode::enc_sub_imm_lsl12)
    } else {
        (enc_add_imm, super::encode::enc_add_imm_lsl12)
    };
    let (hi, lo) = ((off >> 12) as u32, (off & 0xfff) as u32);
    if hi == 0 {
        emit(code, imm(dst, base, lo));
        return;
    }
    emit(code, imm_lsl12(dst, base, hi));
    if lo != 0 {
        emit(code, imm(dst, dst, lo));
    }
}

/// Materialize `sp + off` into `dst`.
pub(super) fn emit_sp_plus_off(code: &mut CodeBuf, dst: Reg, off: u32) {
    emit_reg_disp(code, dst, Reg(31), off.into());
}

/// Materialize `fp + off` into `dst`.
pub(super) fn emit_fp_plus_off(code: &mut CodeBuf, dst: Reg, off: u32) {
    emit_reg_disp(code, dst, Reg(29), off.into());
}

/// Materialize `fp - delta` into `dst`.
pub(super) fn emit_fp_minus_off(code: &mut CodeBuf, dst: Reg, delta: u32) {
    emit_reg_disp(code, dst, Reg(29), -i64::from(delta));
}

/// The rest of `disp` that `fits` accepts once one ADD / SUB of the nearer
/// 4 KiB multiple forms the base, where building all of `disp` takes two.
fn split_disp(disp: i64, fits: impl Fn(i64) -> bool) -> Option<i64> {
    let whole = disp.unsigned_abs();
    if whole < 4096 || whole.is_multiple_of(4096) || whole >= 1 << 24 {
        return None;
    }
    let lo = disp & 0xfff;
    [lo, lo - 4096]
        .into_iter()
        .filter(|&rest| fits(rest) && (disp - rest).unsigned_abs() < 1 << 24)
        .min_by_key(|&rest| (disp - rest).unsigned_abs())
}

/// Instructions [`emit_reg_disp`] takes for `disp`, the wide form as three.
fn reg_disp_len(disp: i64) -> u32 {
    match disp.unsigned_abs() {
        whole if whole >= 1 << 24 => 3,
        whole if whole < 4096 || whole.is_multiple_of(4096) => 1,
        _ => 2,
    }
}

/// Instructions building a base for accesses at `disp` whose offsets `fits` accepts.
fn base_len(disp: i64, fits: impl Fn(i64) -> bool) -> u32 {
    if fits(disp) {
        0
    } else if split_disp(disp, &fits).is_some() {
        1
    } else {
        reg_disp_len(disp)
    }
}

/// Base and offset of an `op` access at `[base + disp]`; `t` differs from `base`.
fn mem_base(code: &mut CodeBuf, op: MemOp, base: Reg, disp: i64, t: Reg) -> (Reg, MemOff) {
    if let Some(off) = op.offset(disp) {
        return (base, off);
    }
    if let Some(rest) = split_disp(disp, |d| op.offset(d).is_some())
        && let Some(off) = op.offset(rest)
    {
        emit_reg_disp(code, t, base, disp - rest);
        return (t, off);
    }
    emit_reg_disp(code, t, base, disp);
    (t, op.scaled(0))
}

/// `op` between `rt` and `[base + disp]`, and the offset of that instruction;
/// a store's `t` also differs from `rt`.
pub(crate) fn emit_mem(
    code: &mut CodeBuf,
    op: MemOp,
    rt: u8,
    base: Reg,
    disp: i64,
    t: Reg,
) -> usize {
    let (base, off) = mem_base(code, op, base, disp, t);
    let at = code.len();
    emit(code, enc_mem(op, rt, base, off));
    at
}

/// Base and offset of a strict-alignment transfer at `[base + disp]`: a
/// rebase moves by a multiple of `align`, which keeps each piece's width.
pub(crate) fn bound_base(
    code: &mut CodeBuf,
    base: Reg,
    disp: i64,
    width: u32,
    word: u32,
    align: u32,
    t: Reg,
) -> (Reg, u32) {
    let scaled = |off: u32| {
        (0..width).step_by(word as usize).all(|k| {
            super::super::access_pieces(off + k, word, align, true).all(|(o, w)| o / w < 4096)
        })
    };
    if let Ok(off) = u32::try_from(disp)
        && scaled(off)
    {
        return (base, off);
    }
    let low = disp.rem_euclid(i64::from(super::super::offset_align(align, 0)));
    emit_reg_disp(code, t, base, disp - low);
    (t, low as u32)
}

pub(super) fn other_ip(r: Reg) -> Reg {
    if r.0 == 16 { Reg(17) } else { Reg(16) }
}

/// SP-relative 8-byte load, addressing through `rt` past the offset forms.
pub(super) fn emit_sp_ldr_x(code: &mut CodeBuf, rt: Reg, off: u32) {
    emit_mem(code, LDR_X, rt.0, Reg(31), off.into(), rt);
}

/// SP-relative 8-byte store where neither IP scratch is live.
pub(super) fn emit_sp_str_x_auto(code: &mut CodeBuf, rt: Reg, off: u32) {
    emit_mem(code, STR_X, rt.0, Reg(31), off.into(), other_ip(rt));
}

/// Base and displacement of the spill byte `sp_off` bytes above the static sp.
fn spill_base(frame: Frame, sp_off: u32) -> (Reg, i64) {
    if frame.local_base {
        (Reg(19), sp_off.into())
    } else if frame.dynamic_sp {
        (Reg(29), i64::from(sp_off) - i64::from(frame.frame_bytes))
    } else {
        (Reg(31), sp_off.into())
    }
}

pub(super) fn emit_spill_ldr_x(code: &mut CodeBuf, frame: Frame, rt: Reg, sp_off: u32) {
    let (base, disp) = spill_base(frame, sp_off);
    emit_mem(code, LDR_X, rt.0, base, disp, rt);
}

/// Spill-slot 8-byte store of `rt`; `addr_scratch` differs from `rt`.
pub(super) fn emit_spill_str_x(
    code: &mut CodeBuf,
    frame: Frame,
    rt: Reg,
    sp_off: u32,
    addr_scratch: Reg,
) {
    let (base, disp) = spill_base(frame, sp_off);
    emit_mem(code, STR_X, rt.0, base, disp, addr_scratch);
}

/// `emit_spill_str_x` with the IP-pool scratch that differs from `rt`.
pub(super) fn emit_spill_str_x_auto(code: &mut CodeBuf, frame: Frame, rt: Reg, sp_off: u32) {
    emit_spill_str_x(code, frame, rt, sp_off, other_ip(rt));
}

/// Spill-slot 8-byte store where only `borrow`, a live register pushed around
/// the store, can carry the address (both IP scratches hold cycle values).
pub(super) fn emit_spill_str_x_borrow(
    code: &mut CodeBuf,
    frame: Frame,
    rt: Reg,
    sp_off: u32,
    borrow: Reg,
) {
    let (base, disp) = spill_base(frame, sp_off);
    if let Some(off) = STR_X.offset(disp) {
        emit(code, enc_mem(STR_X, rt.0, base, off));
        return;
    }
    debug_assert_ne!(rt, borrow, "spill str borrow: borrow aliases data");
    emit(code, super::encode::enc_str_pre(borrow, Reg(31), -16));
    let shift = if base.0 == 31 { 16 } else { 0 };
    emit_mem(code, STR_X, rt.0, base, disp + shift, borrow);
    emit(code, super::encode::enc_ldr_post(borrow, Reg(31), 16));
}

/// Spill-slot 8-byte FP load into d-reg `dt`; `addr_scratch` is a GPR.
fn emit_spill_ldr_d(code: &mut CodeBuf, frame: Frame, dt: u8, sp_off: u32, addr_scratch: Reg) {
    let (base, disp) = spill_base(frame, sp_off);
    emit_mem(code, LDR_D, dt, base, disp, addr_scratch);
}

/// Spill-slot FP store / load with x16 as the address scratch.
pub(super) fn emit_spill_str_d_auto(code: &mut CodeBuf, frame: Frame, dt: u8, sp_off: u32) {
    let (base, disp) = spill_base(frame, sp_off);
    emit_mem(code, STR_D, dt, base, disp, Reg(16));
}

pub(super) fn emit_spill_ldr_d_auto(code: &mut CodeBuf, frame: Frame, dt: u8, sp_off: u32) {
    emit_spill_ldr_d(code, frame, dt, sp_off, Reg(16));
}

pub(super) fn emit_spill_ldr_q(
    code: &mut CodeBuf,
    frame: Frame,
    qt: u8,
    sp_off: u32,
    addr_scratch: Reg,
) {
    let (base, disp) = spill_base(frame, sp_off);
    emit_mem(code, LDR_Q, qt, base, disp, addr_scratch);
}

pub(super) fn emit_spill_str_q(
    code: &mut CodeBuf,
    frame: Frame,
    qt: u8,
    sp_off: u32,
    addr_scratch: Reg,
) {
    let (base, disp) = spill_base(frame, sp_off);
    emit_mem(code, STR_Q, qt, base, disp, addr_scratch);
}

/// The d-register an FP result lands in: the allocator's, or a scratch
/// outside its pool when the value spills.
pub(super) fn fp_or_spill_dst(dst: Place, frame: Frame) -> Option<u8> {
    match dst {
        Place::FpReg(r) => Some(r),
        Place::Spill(_) => Some(frame.fp_scratch[0]),
        _ => None,
    }
}

/// `Inst::TlsAddr`: the per-target TLS access -- Linux variant 1
/// (TPIDR_EL0 + TCB + offset), Windows through the TEB's TLS array and
/// `_tls_index`, macOS through the TLV descriptor and its getter. The
/// 12-bit add immediate bounds the per-variable offset as on the pool
/// path; a `_Thread_local` beyond it is rejected.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_tls_addr(
    code: &mut CodeBuf,
    dst: Place,
    frame: Frame,
    offset: i64,
    (target, dynamic): (Target, bool),
    tls_index_fixups: &mut Vec<super::TlsIndexFixup>,
    macho_tlv_fixups: &mut Vec<super::MachoTlvFixup>,
    macho_tlv_descriptors: &mut Vec<super::MachoTlvDescriptor>,
    elf_tpoff_fixups: &mut Vec<super::ElfTpoffFixup>,
    // An access by symbol carries the variable's name; its descriptor is
    // keyed by symbol, not by the placeholder offset.
    tls_sym: Option<&crate::badc_codegen::TlsSymbolRef>,
    tls_align: usize,
) -> Emit {
    let tls_extern_sym = tls_sym.map(|r| r.name.as_str());
    use super::encode::{enc_add_imm_lsl12, enc_blr, enc_ldr_reg_lsl3, enc_mrs_tpidr_el0};
    // A spilled destination materializes in x16; the sequences read `rd`
    // only after their last use of x16, and x17 stays free for the store.
    let rd = match dst {
        Place::IntReg(r) => Reg(r),
        Place::Spill(_) => Reg(16),
        _ => {
            return fail("TlsAddr: dst not int reg / spill");
        }
    };
    let emitted = match target {
        Target::ElfAarch64(_) if dynamic => {
            // The TLS descriptor form (AAELF64): x0 comes back as the offset
            // from the thread pointer of the named variable or of the
            // module's block, which `:dtprel:` then advances to the variable.
            let start = code.len();
            emit(code, enc_adrp(Reg(0), 0));
            emit(code, enc_ldr_imm(Reg(1), Reg(0), 0));
            emit(code, enc_add_imm(Reg(0), Reg(0), 0));
            emit(code, enc_blr(Reg(1)));
            emit(code, enc_mrs_tpidr_el0(Reg(1)));
            emit(code, enc_add_reg(rd, Reg(1), Reg(0)));
            let target = match tls_sym {
                Some(r) => super::ElfTpoffTarget::Descriptor(r.name.clone()),
                None => {
                    emit(code, enc_add_imm_lsl12(rd, rd, 0));
                    emit(code, enc_add_imm(rd, rd, 0));
                    super::ElfTpoffTarget::ModuleDescriptor(offset as u64)
                }
            };
            elf_tpoff_fixups.push(super::ElfTpoffFixup {
                imm_offset: start,
                target,
            });
            Ok(())
        }
        Target::ElfAarch64(_) => {
            // Variant 1: the static TLS block sits above the thread pointer past
            // the 16-byte TCB rounded up to the block's alignment, so the
            // local-exec form is `tp + tprel_hi12 + tprel_lo12` (24-bit TPOFF,
            // two linker-patchable immediates). A unit-local access bakes its
            // TPOFF and records an `elf_tpoff_fixups` entry at the first add for
            // the linker to rebase against the merged TLS layout.
            let tcb_reserve = 16usize.next_multiple_of(tls_align.max(1)) as i64;
            let tpoff = if tls_sym.is_some() {
                0
            } else {
                (offset + tcb_reserve) as u32
            };
            if tls_extern_sym.is_none() && tpoff >= (1 << 24) {
                return fail("TlsAddr: tpoff exceeds the hi12/lo12 range");
            }
            emit(code, enc_mrs_tpidr_el0(rd));
            let field = code.len();
            let target = match tls_sym {
                // A cross-unit `extern _Thread_local` may live in a shared
                // library, whose block the loader places, so its offset comes
                // from the GOT (initial-exec); x17 holds the slot's address,
                // then its value.
                Some(r) if !r.defined_here => {
                    emit(code, enc_adrp(Reg(17), 0));
                    emit(code, enc_ldr_imm(Reg(17), Reg(17), 0));
                    emit(code, enc_add_reg(rd, rd, Reg(17)));
                    super::ElfTpoffTarget::InitialExec(r.name.clone())
                }
                _ => {
                    emit(code, enc_add_imm_lsl12(rd, rd, tpoff >> 12));
                    emit(code, enc_add_imm(rd, rd, tpoff & 0xFFF));
                    match tls_sym {
                        Some(r) => super::ElfTpoffTarget::Extern(r.name.clone()),
                        None => super::ElfTpoffTarget::Local(offset as u64),
                    }
                }
            };
            elf_tpoff_fixups.push(super::ElfTpoffFixup {
                imm_offset: field,
                target,
            });
            Ok(())
        }
        Target::PeAarch64(_) => {
            // x18 is the TEB pointer; TEB+0x58 holds the per-thread TLS array,
            // indexed by `_tls_index` (loaded into x17) to the module's block base
            // in x16. A unit-local access bakes the variable's offset within its
            // own block into the final `add` pair, a cross-unit one a 0
            // placeholder; the linker resolves both against the merged layout
            // through the `elf_tpoff_fixups` entry, telling this module-relative
            // form from the variant-1 one by the `_tls_index` fixup.
            if tls_extern_sym.is_none() && offset >= (1 << 24) {
                return fail("TlsAddr: offset exceeds the hi12/lo12 range");
            }
            emit(code, enc_ldr_imm(Reg(16), Reg(18), 0x58));
            let pair_off = code.len();
            tls_index_fixups.push(super::TlsIndexFixup {
                instr_offset: pair_off,
            });
            emit(code, enc_adrp(Reg(17), 0));
            emit(code, enc_ldr32_imm(Reg(17), Reg(17), 0));
            emit(
                code,
                enc_ldr_reg_lsl3(Reg(16), Reg(16), Reg(17), IndexExt::None),
            );
            let add_off = code.len();
            let imm = if tls_extern_sym.is_some() {
                0
            } else {
                offset as u32
            };
            emit(code, enc_add_imm_lsl12(rd, Reg(16), imm >> 12));
            emit(code, enc_add_imm(rd, rd, imm & 0xFFF));
            elf_tpoff_fixups.push(super::ElfTpoffFixup {
                imm_offset: add_off,
                target: match tls_extern_sym {
                    Some(name) => super::ElfTpoffTarget::Extern(name.into()),
                    None => super::ElfTpoffTarget::Local(offset as u64),
                },
            });
            Ok(())
        }
        Target::MacOSAarch64 => {
            // One descriptor per variable: a unit-local access dedups by offset, a
            // cross-unit one by symbol (its offset is a linker placeholder).
            let descriptor_index = match tls_extern_sym {
                Some(name) => match macho_tlv_descriptors
                    .iter()
                    .position(|d| d.symbol.as_deref() == Some(name))
                {
                    Some(i) => i,
                    None => {
                        macho_tlv_descriptors.push(super::MachoTlvDescriptor {
                            offset_in_block: 0,
                            symbol: Some(name.into()),
                        });
                        macho_tlv_descriptors.len() - 1
                    }
                },
                None => match macho_tlv_descriptors
                    .iter()
                    .position(|d| d.symbol.is_none() && d.offset_in_block == offset as u64)
                {
                    Some(i) => i,
                    None => {
                        macho_tlv_descriptors.push(super::MachoTlvDescriptor {
                            offset_in_block: offset as u64,
                            symbol: None,
                        });
                        macho_tlv_descriptors.len() - 1
                    }
                },
            };
            let adrp_off = code.len();
            macho_tlv_fixups.push(super::MachoTlvFixup {
                offset: adrp_off,
                part: super::patch::AddrPart::Whole,
                descriptor_index,
            });
            emit(code, enc_adrp(Reg(0), 0));
            emit(code, enc_add_imm(Reg(0), Reg(0), 0));
            emit(code, enc_ldr_imm(Reg(16), Reg(0), 0));
            emit(code, enc_blr(Reg(16)));
            if rd.0 != 0 {
                emit_mov_reg(code, rd, Reg(0));
            }
            Ok(())
        }
        _ => fail("TlsAddr: target not aarch64"),
    };
    emitted?;
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// The zero-extending load and the store of a `width`-byte integer access.
pub(super) fn int_unit_ops(width: u32) -> (MemOp, MemOp) {
    match width {
        8 => (LDR_X, STR_X),
        4 => (LDR_W, STR_W),
        2 => (LDRH, STRH),
        _ => (LDRB, STRB),
    }
}

/// One load / store pair of `width` bytes (8, 4, 2 or 1) moving
/// `[sbase + soff]` to `[dbase + doff]` through `temp`; an offset the
/// width does not divide takes the unscaled form, which the caller has
/// checked reaches it.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_copy_unit(
    code: &mut CodeBuf,
    width: u32,
    temp: Reg,
    sbase: Reg,
    soff: u32,
    dbase: Reg,
    doff: u32,
) {
    let (ld, st) = int_unit_ops(width);
    let at = |op: MemOp, off: u32| op.offset(off.into()).unwrap_or_else(|| op.scaled(off));
    emit(code, enc_mem(ld, temp.0, sbase, at(ld, soff)));
    emit(code, enc_mem(st, temp.0, dbase, at(st, doff)));
}

/// Bytes one window of [`emit_block_copy`] spans through single units:
/// 8-aligned and below 4096, the reach of the `add` that advances a base.
pub(super) const COPY_WINDOW: u32 = 4088;

/// The bytes a load or store pair of `unit`-byte registers moves; the pair
/// forms take words and doublewords only.
pub(super) fn pair_bytes(unit: u32) -> Option<u32> {
    (unit >= 4).then_some(2 * unit)
}

/// The widest access of a copy at `unit` through `temps` registers: a pair
/// when two are given and the pair forms take the unit, else the unit.
pub(super) fn copy_widest(unit: u32, temps: usize) -> u32 {
    match pair_bytes(unit) {
        Some(bytes) if temps >= 2 => bytes,
        _ => unit,
    }
}

/// Copy `size` bytes from `[sbase]` to `[dbase]` through `temps`: a pair
/// per [`copy_widest`] access when two are given, else one unit per access,
/// the tail through halving widths. Past one window the bases advance,
/// which the result reports.
pub(super) fn emit_block_copy(
    code: &mut CodeBuf,
    unit: u32,
    temps: &[Reg],
    sbase: Reg,
    dbase: Reg,
    size: u32,
) -> bool {
    let widest = copy_widest(unit, temps.len());
    // A pair's scaled offset reaches 63 units, so 32 pairs stay inside it.
    let window = if widest > unit {
        32 * widest
    } else {
        COPY_WINDOW
    };
    let mut pos = 0u32;
    let mut advanced = false;
    while pos < size {
        let run = (size - pos).min(window);
        let mut off = 0u32;
        while off < run {
            let mut w = widest;
            while w > run - off {
                w /= 2;
            }
            if w > unit {
                let (t1, t2) = (temps[0], temps[1]);
                emit(code, enc_ldp_unit_off(unit, t1, t2, sbase, off as i32));
                emit(code, enc_stp_unit_off(unit, t1, t2, dbase, off as i32));
            } else {
                emit_copy_unit(code, w, temps[0], sbase, off, dbase, off);
            }
            off += w;
        }
        pos += run;
        if pos < size {
            emit(code, enc_add_imm(sbase, sbase, run));
            emit(code, enc_add_imm(dbase, dbase, run));
            advanced = true;
        }
    }
    advanced
}

/// Registers a lowering borrows at one site: the free ones of its
/// candidate list (`site_registers`) first, then ones holding a live
/// value, each saved below sp and restored by [`Self::restore`].
pub(super) struct SiteRegs {
    free: Vec<u8>,
    held: Vec<u8>,
    next_free: usize,
    saved: Vec<Reg>,
}

impl SiteRegs {
    pub(super) fn new(
        alloc: &Allocation,
        v: super::super::ir::ValueId,
        candidates: &[u8],
        taken: &[u8],
        fixed: super::FixedRegs,
    ) -> Self {
        let (free, held) =
            super::ssa::emit_common::site_registers(alloc, v, candidates, taken, fixed);
        Self {
            free,
            held,
            next_free: 0,
            saved: Vec::new(),
        }
    }

    /// The next free register, if any.
    pub(super) fn free(&mut self) -> Option<Reg> {
        let r = self.free.get(self.next_free).copied()?;
        self.next_free += 1;
        Some(Reg(r))
    }

    /// The next free register, else one saved on the stack; none once the
    /// candidates are exhausted.
    pub(super) fn take(&mut self, code: &mut CodeBuf) -> Option<Reg> {
        if let Some(r) = self.free() {
            return Some(r);
        }
        let r = Reg(self.held.get(self.saved.len()).copied()?);
        emit(code, enc_str_pre(r, Reg(31), -16));
        self.saved.push(r);
        Some(r)
    }

    /// Restore the saved registers, the last saved first.
    pub(super) fn restore(&self, code: &mut CodeBuf) {
        for &r in self.saved.iter().rev() {
            emit(code, enc_ldr_post(r, Reg(31), 16));
        }
    }

    /// Whether `r` is a saved register, which the restore overwrites.
    pub(super) fn borrowed(&self, r: Reg) -> bool {
        self.saved.contains(&r)
    }

    /// The bytes the saves moved sp down by.
    pub(super) fn saved_bytes(&self) -> u32 {
        16 * self.saved.len() as u32
    }
}

pub(super) fn enc_load_unit(width: u32, rt: Reg, base: Reg, off: u32) -> Insn {
    let (ld, _) = int_unit_ops(width);
    enc_mem(ld, rt.0, base, ld.scaled(off))
}

/// Load `width` bytes at `[base + off]` into `dst` with no access wider
/// than `align` proves at that address (`access_pieces`). `tmp` holds
/// each narrow piece and must differ from `base` and `dst`; it stays
/// untouched when one access suffices, the only case in which `dst` may
/// alias `base`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_agg_load_int(
    code: &mut CodeBuf,
    dst: Reg,
    base: Reg,
    off: u32,
    width: u32,
    align: u32,
    strict_align: bool,
    tmp: Reg,
) {
    for (i, (o, w)) in super::super::access_pieces(off, width, align, strict_align).enumerate() {
        if i == 0 {
            emit(code, enc_load_unit(w, dst, base, o));
            continue;
        }
        debug_assert!(dst.0 != base.0 && tmp.0 != base.0 && tmp.0 != dst.0);
        emit(code, enc_load_unit(w, tmp, base, o));
        let lsl = super::encode::RegShift::Lsl;
        let orr = super::encode::ORR_REG;
        emit(
            code,
            super::encode::enc_rrr_shifted(orr, dst, dst, tmp, lsl, (o - off) * 8),
        );
    }
}

/// `emit_agg_load_int` for an FP destination: `width` 16 for a whole
/// `q` register (a Short Vector), 8 for a `d`, 4 for an `s`, 2 for an `h`
/// and 1 for a `b`. Below the natural access the first piece arrives
/// through `fmov` and the rest through element inserts, so `tmp` is the
/// only extra register.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_agg_load_fp(
    code: &mut CodeBuf,
    dst: u8,
    base: Reg,
    off: u32,
    width: u32,
    align: u32,
    strict_align: bool,
    tmp: Reg,
) {
    if super::super::access_unit(off, width, align, strict_align) == width {
        emit(
            code,
            match width {
                16 => super::encode::enc_ldr_q_imm(dst, base, off),
                8 => super::encode::enc_ldr_d_imm(dst, base, off),
                1 | 2 => super::encode::enc_ldr_bh_imm(width, dst, base, off),
                _ => super::encode::enc_ldr_s_imm(dst, base, off),
            },
        );
        return;
    }
    for (i, (o, w)) in super::super::access_pieces(off, width, align, strict_align).enumerate() {
        emit(code, enc_load_unit(w, tmp, base, o));
        if i == 0 {
            emit(
                code,
                if width == 4 {
                    super::encode::enc_fmov_w_to_s(dst, tmp)
                } else {
                    super::encode::enc_fmov_x_to_d(dst, tmp)
                },
            );
        } else {
            emit(code, super::encode::enc_ins_gen(dst, w, i as u32, tmp));
        }
    }
}

/// The partner of [`emit_agg_load_fp`]: store an FP register's low
/// `width` bytes to `[base + off]`, narrowing to element extracts when
/// the destination's alignment does not admit the whole access.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_agg_store_fp(
    code: &mut CodeBuf,
    src: u8,
    base: Reg,
    off: u32,
    width: u32,
    align: u32,
    strict_align: bool,
    tmp: Reg,
) {
    if super::super::access_unit(off, width, align, strict_align) == width {
        emit(
            code,
            match width {
                16 => super::encode::enc_str_q_imm(src, base, off),
                8 => super::encode::enc_str_d_imm(src, base, off),
                1 | 2 => super::encode::enc_str_bh_imm(width, src, base, off),
                _ => super::encode::enc_str_s_imm(src, base, off),
            },
        );
        return;
    }
    for (i, (o, w)) in super::super::access_pieces(off, width, align, strict_align).enumerate() {
        emit(code, super::encode::enc_umov_gen(tmp, src, w, i as u32));
        emit(code, enc_store_unit(w, tmp, base, o));
    }
}

/// The alignment a scalar access must respect, or `None` for its
/// natural width: only a bound the walker proved, and only under
/// `-mstrict-align`.
pub(super) fn narrow_bound(align: u8, abi: super::Abi) -> Option<u32> {
    (abi.strict_align && align != 0).then_some(align as u32)
}

/// Zero-extending store of the low `width` bytes (8, 4, 2 or 1) of
/// `rt` to `[base + off]`.
pub(crate) fn enc_store_unit(width: u32, rt: Reg, base: Reg, off: u32) -> Insn {
    let (_, st) = int_unit_ops(width);
    enc_mem(st, rt.0, base, st.scaled(off))
}

/// Registers a sequence borrows, in the order taken: the AAPCS64
/// temporaries, then the argument registers. A sequence that continues
/// into the code after it saves each below sp and restores it. All are
/// caller-saved, so no unwinder restores a caller's value from a borrow.
const BORROW_ORDER: [u8; 16] = [9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8];

/// The first `N` registers of [`BORROW_ORDER`] outside `avoid` and the
/// `-ffixed-` set; `what` names the borrowing sequence in the refusal.
pub(crate) fn borrow_regs<const N: usize>(
    avoid: &[u8],
    fixed: super::FixedRegs,
    what: &str,
) -> Emit<[Reg; N]> {
    let mut free = BORROW_ORDER
        .into_iter()
        .filter(|r| !avoid.contains(r) && !fixed.has_gpr(*r));
    let mut out = [Reg(0); N];
    for r in &mut out {
        let Some(n) = free.next() else {
            return fail(alloc::format!(
                "{what} needs {N} of x0..x15 besides its operands; `-ffixed-` leaves fewer"
            ));
        };
        *r = Reg(n);
    }
    Ok(out)
}

/// Lower an integer load at `[rn + disp]` whose address is proven only
/// `align`-aligned into accesses no wider than that, into `rd`. The
/// pieces compose zero-extended; a signed kind is sign-extended after.
fn emit_narrow_load(
    code: &mut CodeBuf,
    rd: Reg,
    rn: Reg,
    disp: u32,
    kind: LoadKind,
    align: u32,
    fixed: super::FixedRegs,
) -> Emit {
    let (width, signed) = kind.int_shape();
    let [acc, tmp] = borrow_regs::<2>(&[rn.0, rd.0], fixed, "a load split to its alignment")?;
    emit(code, enc_str_pre(acc, Reg(31), -16));
    emit(code, enc_str_pre(tmp, Reg(31), -16));
    emit_agg_load_int(code, acc, rn, disp, width, align, true, tmp);
    match (signed, width) {
        (true, 4) => emit(code, super::encode::enc_sxtw(rd, acc)),
        (true, 2) => emit(code, super::encode::enc_sxth(rd, acc)),
        (true, 1) => emit(code, super::encode::enc_sxtb(rd, acc)),
        _ => emit_mov_reg(code, rd, acc),
    }
    emit(code, enc_ldr_post(tmp, Reg(31), 16));
    emit(code, enc_ldr_post(acc, Reg(31), 16));
    Ok(())
}

/// Store companion to [`emit_narrow_load`]: write the low `width`
/// bytes of `rs` to `[rn + disp]` in `align`-wide pieces, most
/// significant last.
fn emit_narrow_store(
    code: &mut CodeBuf,
    rs: Reg,
    rn: Reg,
    disp: u32,
    width: u32,
    align: u32,
    fixed: super::FixedRegs,
) -> Emit {
    let [tmp] = borrow_regs::<1>(&[rn.0, rs.0], fixed, "a store split to its alignment")?;
    emit(code, enc_str_pre(tmp, Reg(31), -16));
    for (i, (o, w)) in super::super::access_pieces(disp, width, align, true).enumerate() {
        let src = if i == 0 {
            rs
        } else {
            emit(
                code,
                super::encode::enc_lsr_imm(tmp, rs, ((o - disp) * 8) as u8),
            );
            tmp
        };
        emit(code, enc_store_unit(w, src, rn, o));
    }
    emit(code, enc_ldr_post(tmp, Reg(31), 16));
    Ok(())
}

use super::ssa::emit_common::c5_slot_to_fp_offset;

/// fp-relative byte offset of c5 slot `off`: parameter `off - 2`'s home
/// ([`param_home_off`]) for `off >= 2`, the local at `[fp + off*8]` below
/// the canary region otherwise.
pub(super) fn local_slot_off(off: i64, func: &FunctionSsa, frame: Frame) -> i64 {
    if off >= 2 {
        param_home_off((off - 2) as usize, func, frame)
    } else {
        c5_slot_to_fp_offset(off, 16, frame.locals_shift())
    }
}

/// Region offset of an over-aligned automatic object's storage (C11
/// 6.7.5), or None for an ordinary slot. The region base is sp after a
/// realignment and `fp + align_region_off` for the static 16-aligned
/// placement.
fn over_aligned_region_off(off: i64, func: &FunctionSsa, frame: Frame) -> Option<i64> {
    if off >= 0 || (frame.realign_align == 0 && frame.align_region_off == 0) {
        return None;
    }
    func.over_aligned
        .iter()
        .find(|m| m.slot == off)
        .map(|m| m.off)
}

pub(super) fn fp_store_op(width: u32) -> MemOp {
    match width {
        16 => STR_Q,
        8 => STR_D,
        2 => super::encode::STR_H,
        1 => super::encode::STR_B,
        _ => STR_S,
    }
}

/// Base and displacement of the object at `base + disp`: `t` loaded with its
/// address unless every `(op, offset)` access encodes in one instruction.
pub(crate) fn object_base(
    code: &mut CodeBuf,
    base: Reg,
    disp: i64,
    accesses: impl Iterator<Item = (MemOp, u32)> + Clone,
    t: Reg,
) -> (Reg, i64) {
    let fits = |d: i64| {
        accesses
            .clone()
            .all(|(op, off)| op.offset(d + i64::from(off)).is_some())
    };
    if fits(disp) {
        return (base, disp);
    }
    let rest = split_disp(disp, fits).unwrap_or(0);
    emit_reg_disp(code, t, base, disp - rest);
    (t, rest)
}

/// [`emit_agg_store_fp`] into the object at `base + disp`.
pub(super) fn emit_agg_store_fp_at(
    code: &mut CodeBuf,
    src: u8,
    (base, disp): (Reg, i64),
    off: u32,
    width: u32,
    align: u32,
    strict_align: bool,
    t: Reg,
    tmp: Reg,
) {
    if super::super::access_unit(off, width, align, strict_align) == width {
        emit_mem(
            code,
            fp_store_op(width),
            src,
            base,
            disp + i64::from(off),
            t,
        );
        return;
    }
    let base = if disp == 0 {
        base
    } else {
        emit_reg_disp(code, t, base, disp);
        t
    };
    emit_agg_store_fp(code, src, base, off, width, align, strict_align, tmp);
}

/// A frame byte's displacements from fp in the static layout, from a base
/// register ([`Frame::local_base`], [`Frame::region_base`]), and from sp
/// where sp keeps its prologue value (not `Frame::dynamic_sp`). An object
/// in the realigned region (C11 6.7.5) has no fp form.
#[derive(Clone, Copy, Debug)]
pub(super) struct FrameLoc {
    fp: Option<i64>,
    base: Option<(Reg, i64)>,
    sp: Option<i64>,
}

impl FrameLoc {
    /// The byte at `fp + disp` in the static layout.
    pub(super) fn at_fp(frame: Frame, disp: i64) -> Self {
        let sp = (!frame.dynamic_sp).then(|| disp + i64::from(frame.frame_bytes));
        let base = frame
            .local_base
            .then(|| (Reg(19), disp + i64::from(frame.frame_bytes)));
        Self {
            fp: (!frame.omit_fp).then_some(disp),
            base,
            sp,
        }
    }

    /// The byte's displacement from fp, `None` off the static layout.
    pub(super) fn fp_disp(&self) -> Option<i64> {
        self.fp
    }

    /// The same byte while sp stands `bytes` below the prologue's value
    /// ([`Frame::sp_lowering`]).
    pub(super) fn sp_lowered(self, bytes: u32) -> Self {
        Self {
            sp: self.sp.map(|d| d + i64::from(bytes)),
            ..self
        }
    }

    /// The byte `disp` past the object at `self`.
    pub(super) fn shifted(self, disp: i32) -> Self {
        let d = i64::from(disp);
        Self {
            fp: self.fp.map(|x| x + d),
            base: self.base.map(|(r, x)| (r, x + d)),
            sp: self.sp.map(|x| x + d),
        }
    }

    /// The form whose base costs the fewest instructions ([`base_len`]),
    /// preferring non-negative offsets (scaled unsigned `ldr` / `str` off `sp`
    /// over negative unscaled `ldur` / `stur` off `x29`) on a tie.
    fn pick(self, fits: impl Fn(i64) -> bool) -> (Reg, i64) {
        let (fp, sp) = (self.fp.map(|d| (Reg(29), d)), self.sp.map(|d| (Reg(31), d)));
        [self.base, fp, sp]
            .into_iter()
            .flatten()
            .min_by_key(|&(_, disp)| (base_len(disp, &fits), disp < 0))
            .expect("a frame location has an address")
    }
}

/// Element kind of an AArch64 paired load or store (`ldp` / `ldpsw` / `stp`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PairKind {
    Int64,
    Uint32,
    Int32Signed,
    Fp64,
    Fp32,
    Vector,
}

impl PairKind {
    fn width(self) -> i64 {
        match self {
            Self::Vector => 16,
            Self::Int64 | Self::Fp64 => 8,
            Self::Uint32 | Self::Int32Signed | Self::Fp32 => 4,
        }
    }
}

/// Pair-combining plan for an instruction (`memory_pairs`).
#[derive(Clone, Copy)]
pub(super) enum MemPair {
    Emit {
        is_load: bool,
        kind: PairKind,
        base: Reg,
        off: i32,
        r1: u8,
        r2: u8,
    },
    IndexedQ {
        load: bool,
        base: Reg,
        index: Reg,
        reg: u8,
    },
    Folded,
}

/// An ADD used only by the immediately following vector transfer. The
/// original operands are still in their registers at that point if the
/// ADD is omitted, even when its result would have reused one of them.
fn indexed_q(addr: u32, func: &FunctionSsa, alloc: &Allocation) -> Option<MemPair> {
    let Inst::Binop {
        op: BinOp::Add,
        lhs,
        rhs,
    } = func.insts[addr as usize]
    else {
        return None;
    };
    if alloc.use_counts.get(addr as usize) != Some(&1)
        || alloc.high_dead(addr)
        || alloc.arm_forms().and_then(|f| f.index(rhs)).is_some()
    {
        return None;
    }
    let (Place::IntReg(base), Place::IntReg(index)) = (place_of(alloc, lhs), place_of(alloc, rhs))
    else {
        return None;
    };
    if base == 31 || index == 31 {
        return None;
    }
    let access = addr + 1;
    let (load, value) = match func.insts[access as usize] {
        Inst::Load {
            addr: a,
            disp: 0,
            kind: LoadKind::V128,
            volatile: false,
            pc_rel: false,
            ..
        } if a == addr => (true, access),
        Inst::Store {
            addr: a,
            disp: 0,
            kind: StoreKind::V128,
            volatile: false,
            pc_rel: false,
            value,
            ..
        } if a == addr && place_of(alloc, access) == Place::None => (false, value),
        _ => return None,
    };
    let Place::FpReg(reg) = place_of(alloc, value) else {
        return None;
    };
    Some(MemPair::IndexedQ {
        load,
        base: Reg(base),
        index: Reg(index),
        reg,
    })
}

struct PairAccess {
    is_load: bool,
    kind: PairKind,
    base: Reg,
    off: i64,
    reg: u8,
    reg_place: Place,
}

fn pair_access(
    v: u32,
    func: &FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
) -> Option<PairAccess> {
    let pick_local = |off: i64, disp: i32, w: i64| -> (Reg, i64) {
        local_slot(off, func, frame)
            .shifted(disp)
            .pick(|d| d % w == 0 && (-64..64).contains(&(d / w)))
    };
    let load_kind_reg = |kind: LoadKind| -> Option<(PairKind, u8)> {
        match (kind, place_of(alloc, v)) {
            (LoadKind::I64, Place::IntReg(r)) => Some((PairKind::Int64, r)),
            (LoadKind::U32, Place::IntReg(r)) => Some((PairKind::Uint32, r)),
            (LoadKind::I32, Place::IntReg(r)) => Some((PairKind::Int32Signed, r)),
            (LoadKind::F64, Place::FpReg(r)) => Some((PairKind::Fp64, r)),
            (LoadKind::F32, Place::FpReg(r)) if func.is_f32(v) => Some((PairKind::Fp32, r)),
            (LoadKind::V128, Place::FpReg(r)) => Some((PairKind::Vector, r)),
            _ => None,
        }
    };
    let store_kind_reg = |kind: StoreKind, value: u32| -> Option<(PairKind, u8, Place)> {
        if place_of(alloc, v) != Place::None {
            return None;
        }
        let imm_zero = alloc.folded.imm_store.get(v as usize) == Some(&true);
        let vp = place_of(alloc, value);
        match kind {
            StoreKind::I64 if imm_zero => Some((PairKind::Int64, 31, Place::None)),
            StoreKind::I64 => match vp {
                Place::IntReg(r) => Some((PairKind::Int64, r, vp)),
                _ => None,
            },
            StoreKind::I32 if imm_zero => Some((PairKind::Uint32, 31, Place::None)),
            StoreKind::I32 => match vp {
                Place::IntReg(r) => Some((PairKind::Uint32, r, vp)),
                _ => None,
            },
            StoreKind::F64 => match vp {
                Place::FpReg(r) => Some((PairKind::Fp64, r, vp)),
                _ => None,
            },
            StoreKind::F32 if func.is_f32(value) => match vp {
                Place::FpReg(r) => Some((PairKind::Fp32, r, vp)),
                _ => None,
            },
            StoreKind::V128 => match vp {
                Place::FpReg(r) => Some((PairKind::Vector, r, vp)),
                _ => None,
            },
            _ => None,
        }
    };
    match func.insts[v as usize] {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            align,
            pc_rel: false,
        } if !abi.strict_align && (align == 0 || kind.bytes() == 16) => {
            let Place::IntReg(br) = place_of(alloc, addr) else {
                return None;
            };
            let (pk, r) = load_kind_reg(kind)?;
            Some(PairAccess {
                is_load: true,
                kind: pk,
                base: Reg(br),
                off: i64::from(disp),
                reg: r,
                reg_place: place_of(alloc, v),
            })
        }
        Inst::LoadLocal {
            off,
            disp,
            kind,
            volatile: false,
        } => {
            let (pk, r) = load_kind_reg(kind)?;
            let (base, base_off) = pick_local(off, disp, pk.width());
            Some(PairAccess {
                is_load: true,
                kind: pk,
                base,
                off: base_off,
                reg: r,
                reg_place: place_of(alloc, v),
            })
        }
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            volatile: false,
            align,
            pc_rel: false,
        } if !abi.strict_align && (align == 0 || kind.bytes() == 16) => {
            let Place::IntReg(br) = place_of(alloc, addr) else {
                return None;
            };
            let (pk, r, vp) = store_kind_reg(kind, value)?;
            Some(PairAccess {
                is_load: false,
                kind: pk,
                base: Reg(br),
                off: i64::from(disp),
                reg: r,
                reg_place: vp,
            })
        }
        Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            volatile: false,
            ..
        } => {
            let (pk, r, vp) = store_kind_reg(kind, value)?;
            let (base, base_off) = pick_local(off, disp, pk.width());
            Some(PairAccess {
                is_load: false,
                kind: pk,
                base,
                off: base_off,
                reg: r,
                reg_place: vp,
            })
        }
        _ => None,
    }
}

fn is_reg_only_pure(inst: &Inst) -> bool {
    match inst {
        Inst::Imm(_)
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::LocalAddr(_)
        | Inst::Copy { .. }
        | Inst::Extend { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::BitField { .. }
        | Inst::ShiftOp { .. }
        | Inst::MulAdd { .. }
        | Inst::Fma { .. }
        | Inst::Select { .. } => true,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            !matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
        }
        _ => false,
    }
}

/// Combine adjacent AArch64 loads or stores off the same base into `ldp` /
/// `ldpsw` / `stp`. Stores may sink across a short run of pure register-only
/// instructions that clobber neither the base nor the stored register.
/// Also combine an address add and one Q-register access into a register
/// offset transfer where the ABI allows unaligned vector memory accesses.
pub(super) fn memory_pairs(
    func: &FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
    plan: &super::ssa::block_plan::BlockPlan,
    lane_mem: &[bool],
    post_index: &[Option<super::inst::PostIndex>],
) -> Vec<Option<MemPair>> {
    let mut out = alloc::vec![None; func.insts.len()];
    let eligible = |v: u32| {
        let vi = v as usize;
        !super::ssa::emit_common::inst_emits_nothing(func, v, alloc)
            && !lane_mem[vi]
            && post_index[vi].is_none()
            && !plan.is_test_only(v)
    };
    for block in &func.blocks {
        let end = block.inst_range.end;
        for v1 in block.inst_range.clone() {
            if out[v1 as usize].is_some() || !eligible(v1) {
                continue;
            }
            if !abi.strict_align
                && v1 + 1 < end
                && let Some(indexed) = indexed_q(v1, func, alloc)
                && out[v1 as usize + 1].is_none()
                && eligible(v1 + 1)
            {
                out[v1 as usize] = Some(MemPair::Folded);
                out[v1 as usize + 1] = Some(indexed);
                continue;
            }
            let Some(a1) = pair_access(v1, func, alloc, frame, abi) else {
                continue;
            };
            let w = a1.kind.width();
            if a1.is_load {
                let Some(v2) = (v1 + 1..end)
                    .find(|&u| !super::ssa::emit_common::inst_emits_nothing(func, u, alloc))
                else {
                    continue;
                };
                if out[v2 as usize].is_some() || !eligible(v2) {
                    continue;
                }
                let Some(a2) = pair_access(v2, func, alloc, frame, abi) else {
                    continue;
                };
                if !a2.is_load || a2.kind != a1.kind || a2.base != a1.base || a1.reg == a2.reg {
                    continue;
                }
                let is_int = !matches!(a1.kind, PairKind::Fp64 | PairKind::Fp32 | PairKind::Vector);
                if is_int && a1.reg == a1.base.0 {
                    continue;
                }
                let (off, r1, r2) = if a2.off == a1.off + w {
                    (a1.off, a1.reg, a2.reg)
                } else if a1.off == a2.off + w {
                    (a2.off, a2.reg, a1.reg)
                } else {
                    continue;
                };
                if off % w != 0 || !(-64..64).contains(&(off / w)) {
                    continue;
                }
                out[v1 as usize] = Some(MemPair::Emit {
                    is_load: true,
                    kind: a1.kind,
                    base: a1.base,
                    off: off as i32,
                    r1,
                    r2,
                });
                out[v2 as usize] = Some(MemPair::Folded);
            } else {
                let limit = end.min(v1 + 7);
                for v2 in (v1 + 1)..limit {
                    if super::ssa::emit_common::inst_emits_nothing(func, v2, alloc) {
                        continue;
                    }
                    if out[v2 as usize].is_none()
                        && eligible(v2)
                        && let Some(a2) = pair_access(v2, func, alloc, frame, abi)
                        && !a2.is_load
                        && a2.kind == a1.kind
                        && a2.base == a1.base
                    {
                        let (off, r1, r2) = if a2.off == a1.off + w {
                            (a1.off, a1.reg, a2.reg)
                        } else if a1.off == a2.off + w {
                            (a2.off, a2.reg, a1.reg)
                        } else {
                            break;
                        };
                        if off % w == 0 && (-64..64).contains(&(off / w)) {
                            out[v1 as usize] = Some(MemPair::Folded);
                            out[v2 as usize] = Some(MemPair::Emit {
                                is_load: false,
                                kind: a1.kind,
                                base: a1.base,
                                off: off as i32,
                                r1,
                                r2,
                            });
                        }
                        break;
                    }
                    if out[v2 as usize].is_some()
                        || lane_mem[v2 as usize]
                        || post_index[v2 as usize].is_some()
                        || !is_reg_only_pure(&func.insts[v2 as usize])
                    {
                        break;
                    }
                    let dp = place_of(alloc, v2);
                    if dp == Place::IntReg(a1.base.0)
                        || (a1.reg_place != Place::None && dp == a1.reg_place)
                    {
                        break;
                    }
                }
            }
        }
    }
    out
}

/// Emit a paired load or store marked by [`memory_pairs`].
pub(super) fn emit_memory_pair(
    code: &mut CodeBuf,
    v: u32,
    pairs: &[Option<MemPair>],
) -> Option<Emit> {
    let pair = pairs.get(v as usize).copied().flatten()?;
    match pair {
        MemPair::Folded => Some(Ok(())),
        MemPair::IndexedQ {
            load,
            base,
            index,
            reg,
        } => {
            emit(code, super::encode::enc_q_reg(load, reg, base, index));
            Some(Ok(()))
        }
        MemPair::Emit {
            is_load,
            kind,
            base,
            off,
            r1,
            r2,
        } => {
            let insn = match (is_load, kind) {
                (_, PairKind::Vector) => super::encode::enc_q_pair_off(is_load, r1, r2, base, off),
                (true, PairKind::Int64) => super::encode::enc_ldp_off(Reg(r1), Reg(r2), base, off),
                (true, PairKind::Uint32) => {
                    super::encode::enc_ldp_unit_off(4, Reg(r1), Reg(r2), base, off)
                }
                (true, PairKind::Int32Signed) => {
                    super::encode::enc_ldpsw_off(Reg(r1), Reg(r2), base, off)
                }
                (true, PairKind::Fp64) => super::encode::enc_ldp_d_off(r1, r2, base, off),
                (true, PairKind::Fp32) => super::encode::enc_ldp_s_off(r1, r2, base, off),
                (false, PairKind::Int64) => super::encode::enc_stp_off(Reg(r1), Reg(r2), base, off),
                (false, PairKind::Uint32 | PairKind::Int32Signed) => {
                    super::encode::enc_stp_unit_off(4, Reg(r1), Reg(r2), base, off)
                }
                (false, PairKind::Fp64) => super::encode::enc_stp_d_off(r1, r2, base, off),
                (false, PairKind::Fp32) => super::encode::enc_stp_s_off(r1, r2, base, off),
            };
            emit(code, insn);
            Some(Ok(()))
        }
    }
}

/// `op` between `rt` and the frame byte `loc`; `t` as for [`emit_mem`].
pub(super) fn emit_frame_mem(code: &mut CodeBuf, op: MemOp, rt: u8, loc: FrameLoc, t: Reg) {
    let (base, disp) = loc.pick(|d| op.offset(d).is_some());
    emit_mem(code, op, rt, base, disp, t);
}

/// [`object_base`] of the object at `loc`.
pub(super) fn frame_object_base(
    code: &mut CodeBuf,
    loc: FrameLoc,
    accesses: impl Iterator<Item = (MemOp, u32)> + Clone,
    t: Reg,
) -> (Reg, i64) {
    let (base, disp) = loc.pick(|d| {
        accesses
            .clone()
            .all(|(op, off)| op.offset(d + i64::from(off)).is_some())
    });
    object_base(code, base, disp, accesses, t)
}

/// Local slot `off`, an over-aligned object redirected to its region (C11
/// 6.7.5).
pub(super) fn local_slot(off: i64, func: &FunctionSsa, frame: Frame) -> FrameLoc {
    match over_aligned_region_off(off, func, frame) {
        None => FrameLoc::at_fp(frame, local_slot_off(off, func, frame)),
        Some(region_off) if frame.align_region_off != 0 => {
            FrameLoc::at_fp(frame, frame.align_region_off + region_off)
        }
        Some(region_off) => match frame.region_base {
            Some(r) => FrameLoc {
                fp: None,
                base: Some((Reg(r), region_off)),
                sp: None,
            },
            None => FrameLoc {
                fp: None,
                base: None,
                sp: Some(region_off.max(0)),
            },
        },
    }
}

/// The address of local slot `off` into `dst`.
pub(super) fn emit_local_addr(
    code: &mut CodeBuf,
    dst: Place,
    off: i64,
    func: &FunctionSsa,
    frame: Frame,
) -> Emit {
    emit_frame_addr(code, dst, local_slot(off, func, frame), frame)
}

/// The address of `loc` into `dst`.
pub(super) fn emit_frame_addr(code: &mut CodeBuf, dst: Place, loc: FrameLoc, frame: Frame) -> Emit {
    let rd = match dst {
        Place::IntReg(r) => Reg(r),
        Place::Spill(_) => Reg(16),
        _ => {
            return fail("LocalAddr: dst not int reg / spill");
        }
    };
    let (base, disp) = loc.pick(|_| false);
    emit_reg_disp(code, rd, base, disp);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// The working register of a single-result integer lowering: the
/// allocator's, or `scratch.primary` for a spilled result; `None` for an
/// FP or absent destination.
pub(super) fn int_or_spill_scratch(dst: Place, scratch: &ScratchPool) -> Option<Reg> {
    match dst {
        Place::IntReg(r) => Some(Reg(r)),
        Place::Spill(_) => Some(scratch.primary),
        Place::FpReg(_) | Place::None => None,
    }
}

/// Store an integer result into its spill slot when the allocator placed
/// the value there; a register place already holds it.
pub(super) fn store_spilled_int(code: &mut CodeBuf, frame: Frame, dst: Place, src: Reg) {
    if let Place::Spill(slot) = dst {
        let (start, off) = (code.len(), spill_off(frame, slot));
        emit_spill_str_x_auto(code, frame, src, off);
        note_spill_store(code, start, frame, off, src.0, SpillWidth::Int);
    }
}

/// The cells past the first of the spill slot of an integer value as wide
/// as `w`, written from `src`: a zero read as a vector keeps all of them
/// (`reg_alloc::widen_vector_zeros`). Nothing for a scalar or a register.
pub(super) fn store_spilled_int_rest(
    code: &mut CodeBuf,
    frame: Frame,
    w: super::ssa::reg_alloc::VecWidth,
    dst: Place,
    src: Reg,
) {
    if let Place::Spill(slot) = dst {
        for k in 1..w.units() {
            let (start, off) = (code.len(), spill_off(frame, slot + k));
            emit_spill_str_x_auto(code, frame, src, off);
            note_spill_store(code, start, frame, off, src.0, SpillWidth::Int);
        }
    }
}

/// Record the spill store the bytes from `start` hold. A word of the
/// branch, exception and system class (bits 28:26 = 101) earlier in the
/// instruction may be a branch landing after it.
pub(super) fn note_spill_store(
    code: &mut CodeBuf,
    start: usize,
    frame: Frame,
    off: u32,
    reg: u8,
    width: SpillWidth,
) {
    if code
        .instruction_words(start)
        .any(|w| (w >> 26) & 0b111 == 0b101)
    {
        code.note_branch();
    }
    let pure_store = code.len() - start == 4;
    code.spill_stored_with_chain(
        start,
        frame.dynamic_sp as u8,
        off as i32,
        reg,
        width,
        pure_store,
    );
}

/// The register the bytes end storing spill slot offset `off` from.
fn spill_held(code: &CodeBuf, frame: Frame, off: u32, width: SpillWidth) -> Option<u8> {
    code.holding(frame.dynamic_sp as u8, off as i32, width)
}

/// The floating-point counterpart of [`store_spilled_int`].
pub(super) fn store_spilled_fp(code: &mut CodeBuf, frame: Frame, dst: Place, src: u8) {
    if let Place::Spill(slot) = dst {
        let (start, off) = (code.len(), spill_off(frame, slot));
        emit_spill_str_d_auto(code, frame, src, off);
        note_spill_store(code, start, frame, off, src, SpillWidth::Scalar);
    }
}

pub(super) fn materialize_v128(
    code: &mut CodeBuf,
    place: Place,
    scratch_q: u8,
    frame: Frame,
    addr_scratch: Reg,
) -> Option<u8> {
    materialize_v128_shifted(code, place, scratch_q, frame, 0, addr_scratch)
}

/// An `IntReg` source is the zero a fill stores; `fmov d, x` clears the upper
/// half with it. `sp_shift` is as for [`materialize_fp_shifted`].
pub(super) fn materialize_v128_shifted(
    code: &mut CodeBuf,
    place: Place,
    scratch_q: u8,
    frame: Frame,
    sp_shift: u32,
    addr_scratch: Reg,
) -> Option<u8> {
    match place {
        Place::FpReg(r) => Some(r),
        Place::Spill(slot) => {
            let shift = if frame.dynamic_sp { 0 } else { sp_shift };
            let off = v128_spill_off(frame, slot) + shift;
            emit_spill_ldr_q(code, frame, scratch_q, off, addr_scratch);
            Some(scratch_q)
        }
        Place::IntReg(r) => {
            emit(code, enc_fmov_x_to_d(scratch_q, Reg(r)));
            Some(scratch_q)
        }
        Place::None => None,
    }
}

pub(super) fn propagate_v128(
    code: &mut CodeBuf,
    frame: Frame,
    dst: Place,
    src: u8,
    addr_scratch: Reg,
) {
    match dst {
        Place::FpReg(r) if r != src => emit(code, super::encode::enc_mov_v16b(r, src)),
        Place::Spill(slot) => {
            emit_spill_str_q(code, frame, src, v128_spill_off(frame, slot), addr_scratch)
        }
        _ => {}
    }
}

fn scratch_other(scratch: &ScratchPool, r: Reg) -> Reg {
    if r == scratch.secondary {
        scratch.primary
    } else {
        scratch.secondary
    }
}

pub(super) fn int_load_op(kind: LoadKind) -> Option<MemOp> {
    Some(match kind {
        LoadKind::I64 => LDR_X,
        LoadKind::I32 => LDRSW,
        LoadKind::U32 => LDR_W,
        LoadKind::I16 => LDRSH,
        LoadKind::U16 => LDRH,
        LoadKind::I8 => LDRSB,
        LoadKind::U8 => LDRB,
        LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            return None;
        }
    })
}

pub(super) fn int_store_op(kind: StoreKind) -> Option<MemOp> {
    Some(match kind {
        StoreKind::I64 => STR_X,
        StoreKind::I32 => STR_W,
        StoreKind::I16 => STRH,
        StoreKind::I8 => STRB,
        StoreKind::F32
        | StoreKind::F64
        | StoreKind::F80
        | StoreKind::F128
        | StoreKind::V128
        | StoreKind::V256
        | StoreKind::V512 => {
            return None;
        }
    })
}

/// [`int_store_op`] at a floating kind's width: the general-register form
/// that writes the same bytes.
fn int_store_op_any_kind(kind: StoreKind) -> Option<MemOp> {
    match kind {
        StoreKind::F64 => Some(STR_X),
        StoreKind::F32 => Some(STR_W),
        k => int_store_op(k),
    }
}

/// The general register a store issues from in place of its value's own
/// place, with the form that writes the value's width.
///
/// Zero comes out of xzr / wzr: the allocator marks such a store and
/// leaves the constant unmaterialized (`Allocation::imm_store`), so this
/// is the only source it has. A floating store whose value already sits
/// in the general bank issues from it too -- `str x` / `str w` writes the
/// bit pattern that `fmov` into a V register and `str d` / `str s` would
/// -- unless the store's own result is read, which wants the value in an
/// FP register anyway (C99 6.5.16p3), or the value is a `double` the
/// store narrows to `float`.
fn int_store_source(
    v: super::super::ir::ValueId,
    kind: StoreKind,
    value: u32,
    dst: Place,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
) -> Option<(MemOp, Reg)> {
    let op = int_store_op_any_kind(kind)?;
    if alloc
        .folded
        .imm_store
        .get(v as usize)
        .copied()
        .unwrap_or(false)
    {
        return Some((op, Reg(31)));
    }
    if dst != Place::None {
        return None;
    }
    match (kind, place_of(alloc, value)) {
        (StoreKind::F64, Place::IntReg(r)) => Some((op, Reg(r))),
        (StoreKind::F32, Place::IntReg(r)) if func.is_f32(value) => Some((op, Reg(r))),
        _ => None,
    }
}

/// Store the low bytes of `rs` at `[rn + disp]` through `op`, in aligned
/// pieces under `bound`.
#[allow(clippy::too_many_arguments)]
fn emit_int_store(
    code: &mut CodeBuf,
    op: MemOp,
    rs: Reg,
    rn: Reg,
    disp: i64,
    bound: Option<u32>,
    scratch: &ScratchPool,
    fixed: super::FixedRegs,
) -> Emit<AccessAt> {
    let t = scratch_other(scratch, rn);
    match bound {
        Some(a) => {
            let (base, off) = bound_base(code, rn, disp, op.size(), op.size(), a, t);
            emit_narrow_store(code, rs, base, off, op.size(), a, fixed)?;
            Ok(None)
        }
        None => Ok(Some(emit_mem(code, op, rs.0, rn, disp, t))),
    }
}

/// The offset of the instruction that makes the access of a load or store,
/// apart from those that reload and spill its operands. `None` for an access
/// in pieces.
pub(super) type AccessAt = Option<usize>;

/// `Inst::Load`; `bound` is the address alignment proven under `-mstrict-align`.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_load(
    code: &mut CodeBuf,
    dst: Place,
    addr: u32,
    disp: i32,
    kind: LoadKind,
    keep_f32: bool,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
    bound: Option<u32>,
    calls: &mut super::binary128::HelperCalls,
) -> Emit<AccessAt> {
    let disp = i64::from(disp);
    let Some(rn) = materialize_int(code, place_of(alloc, addr), scratch.primary, frame) else {
        return fail("Load: addr not int reg / spill");
    };
    let t = scratch_other(scratch, rn);
    // F32 loads read the s-view; a single-precision value (C99 6.3.1.8)
    // stays f32, the untagged archive-reload value widens through
    // `fcvt Dd, Sn`.
    if let LoadKind::F32 | LoadKind::F64 = kind {
        let (op, what) = if let LoadKind::F32 = kind {
            (LDR_S, "Load F32: dst not fp reg / spill")
        } else {
            (LDR_D, "Load F64: dst not fp reg / spill")
        };
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail(what);
        };
        let at = match bound {
            Some(a) => {
                let (base, off) = bound_base(code, rn, disp, op.size(), op.size(), a, t);
                let tmp = scratch_other(scratch, base);
                emit_agg_load_fp(code, dd, base, off, op.size(), a, true, tmp);
                None
            }
            None => Some(emit_mem(code, op, dd, rn, disp, t)),
        };
        if let LoadKind::F32 = kind
            && !keep_f32
        {
            emit(code, enc_fcvt_d_s(dd, dd));
        }
        store_spilled_fp(code, frame, dst, dd);
        return Ok(at);
    }
    if let LoadKind::F128 = kind {
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("Load F128: dst not fp reg / spill");
        };
        super::binary128::emit_narrow_load(code, dd, rn, disp, bound, frame, calls)?;
        store_spilled_fp(code, frame, dst, dd);
        return Ok(None);
    }
    if let LoadKind::V128 = kind {
        let Some(qd) = fp_or_spill_dst(dst, frame) else {
            return fail("Load V128: dst not fp reg / spill");
        };
        let at = match bound {
            Some(a) => {
                let (base, off) = bound_base(code, rn, disp, 16, 16, a, t);
                let tmp = scratch_other(scratch, base);
                emit_agg_load_fp(code, qd, base, off, 16, a, true, tmp);
                None
            }
            None => Some(emit_mem(code, LDR_Q, qd, rn, disp, t)),
        };
        propagate_v128(code, frame, dst, qd, scratch.primary);
        return Ok(at);
    }
    let rd = match dst {
        Place::IntReg(r) => Reg(r),
        Place::Spill(_) => scratch.secondary,
        Place::FpReg(_) | Place::None => return fail("Load: dst not int reg / spill"),
    };
    let Some(op) = int_load_op(kind) else {
        return fail("Load: no aarch64 access for the kind");
    };
    let at = match bound {
        Some(a) => {
            let (base, off) = bound_base(code, rn, disp, op.size(), op.size(), a, t);
            emit_narrow_load(code, rd, base, off, kind, a, frame.fixed_regs)?;
            None
        }
        None => Some(emit_mem(code, op, rd.0, rn, disp, t)),
    };
    store_spilled_int(code, frame, dst, rd);
    Ok(at)
}

/// Per value: an `ImmData` every emitted reader of which is a naturally
/// aligned integer, `float` or `double` load or store at the address
/// itself. Such a value is the `adrp` page alone, and each access takes the
/// low 12 bits of the same address in its offset, as compilers pair `adrp`
/// with `ldr` / `str`; another reader, or a displacement, needs the whole
/// address, since the page of `sym + disp` need not be that of `sym`. The
/// scaled offset holds only a multiple of the access width, so an address
/// the data layout keeps off that alignment -- in a packed object -- needs
/// the whole address too, and so does an access in `lane_mem`, as `ld1` and
/// `st1` of a lane have no offset. `data_aligns` is the unit's
/// [`crate::badc_codegen::layout::data_start_aligns`].
pub(super) fn page_only_data(
    func: &FunctionSsa,
    alloc: &Allocation,
    extern_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    data_aligns: &[(i64, i64)],
    lane_mem: &[bool],
) -> Vec<bool> {
    let n = func.insts.len();
    let (mut folded, mut whole) = (alloc::vec![false; n], alloc::vec![false; n]);
    let scalar_load = |k: LoadKind| !matches!(k, LoadKind::F80 | LoadKind::F128 | LoadKind::V128);
    let scalar_store =
        |k: StoreKind| !matches!(k, StoreKind::F80 | StoreKind::F128 | StoreKind::V128);
    let placed = |addr: u32, bytes: u8| match func.insts.get(addr as usize) {
        Some(&Inst::ImmData(off)) => {
            let width = i64::from(bytes.max(1));
            off.rem_euclid(width) == 0
                && crate::badc_codegen::layout::data_offset_align(data_aligns, off) >= width
        }
        _ => true,
    };
    for (v, inst) in func.insts.iter().enumerate() {
        if super::ssa::emit_common::is_dead_pure(func, v as u32, alloc) {
            continue;
        }
        match inst {
            Inst::Load {
                addr,
                disp: 0,
                align: 0,
                kind,
                ..
            } if scalar_load(*kind) && placed(*addr, kind.bytes()) && !lane_mem[v] => {
                folded[*addr as usize] = true;
            }
            Inst::Store {
                addr,
                value,
                disp: 0,
                align: 0,
                kind,
                ..
            } if scalar_store(*kind)
                && placed(*addr, kind.bytes())
                && !lane_mem[*value as usize] =>
            {
                folded[*addr as usize] = true;
                whole[*value as usize] = true;
            }
            _ => super::ssa::operands::for_each_operand(inst, |op| whole[op as usize] = true),
        }
    }
    for block in &func.blocks {
        block
            .terminator
            .for_each_operand(|op| whole[op as usize] = true);
    }
    (0..n)
        .map(|v| {
            matches!(func.insts[v], Inst::ImmData(_))
                && folded[v]
                && !whole[v]
                && !extern_names.contains_key(&(v as u32))
        })
        .collect()
}

/// `Inst::LoadLocal`. A single-precision value stays f32 (C99 6.3.1.8); the
/// untagged archive-reload value widens.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_load_local(
    code: &mut CodeBuf,
    dst: Place,
    off: i64,
    disp: i32,
    kind: LoadKind,
    keep_f32: bool,
    func: &FunctionSsa,
    frame: Frame,
    scratch: &ScratchPool,
    calls: &mut super::binary128::HelperCalls,
) -> Emit {
    let loc = local_slot(off, func, frame).shifted(disp);
    let t = scratch.primary;
    if let LoadKind::F32 | LoadKind::F64 | LoadKind::V128 = kind {
        let (op, what) = match kind {
            LoadKind::F32 => (LDR_S, "LoadLocal F32: dst not fp reg / spill"),
            LoadKind::F64 => (LDR_D, "LoadLocal F64: dst not fp reg / spill"),
            _ => (LDR_Q, "LoadLocal V128: dst not fp reg / spill"),
        };
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail(what);
        };
        emit_frame_mem(code, op, dd, loc, t);
        if let LoadKind::V128 = kind {
            propagate_v128(code, frame, dst, dd, scratch.primary);
            return Ok(());
        }
        if let LoadKind::F32 = kind
            && !keep_f32
        {
            emit(code, super::encode::enc_fcvt_d_s(dd, dd));
        }
        store_spilled_fp(code, frame, dst, dd);
        return Ok(());
    }
    if let LoadKind::F128 = kind {
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("LoadLocal F128: dst not fp reg / spill");
        };
        let (base, disp) = loc.pick(|d| (0..4096).contains(&d));
        super::binary128::emit_narrow_load(code, dd, base, disp, None, frame, calls)?;
        store_spilled_fp(code, frame, dst, dd);
        return Ok(());
    }
    let rd = match dst {
        Place::IntReg(r) => Reg(r),
        Place::Spill(_) => scratch.secondary,
        Place::FpReg(_) | Place::None => return fail("LoadLocal: dst not int reg / spill"),
    };
    let Some(op) = int_load_op(kind) else {
        return fail("LoadLocal: no aarch64 access for the kind");
    };
    emit_frame_mem(code, op, rd.0, loc, t);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// `Inst::StoreLocal`; mirrors [`emit_load_local`]. The c5 store ops leave
/// the stored value in the accumulator, so the value is propagated to `dst`
/// when the allocator parked it elsewhere.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_store_local(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    dst: Place,
    off: i64,
    disp: i32,
    value: u32,
    kind: StoreKind,
    alloc: &Allocation,
    func: &FunctionSsa,
    frame: Frame,
    scratch: &ScratchPool,
    calls: &mut super::binary128::HelperCalls,
) -> Emit {
    let loc = local_slot(off, func, frame).shifted(disp);
    let t = scratch.secondary;
    let value_place = place_of(alloc, value);
    if let Some((op, rs)) = int_store_source(v, kind, value, dst, func, alloc) {
        emit_frame_mem(code, op, rs.0, loc, t);
        return propagate_int(code, frame, dst, rs);
    }
    if matches!(kind, StoreKind::F32) {
        return emit_store_local_f32(code, dst, loc, value, value_place, func, frame, scratch);
    }
    if matches!(kind, StoreKind::V128) {
        let Some(qn) = materialize_v128(
            code,
            value_place,
            frame.fp_scratch[0],
            frame,
            scratch.primary,
        ) else {
            return fail("StoreLocal V128: value not fp reg / spill / int reg");
        };
        emit_frame_mem(code, STR_Q, qn, loc, t);
        propagate_v128(code, frame, dst, qn, scratch.primary);
        return Ok(());
    }
    if let StoreKind::F64 | StoreKind::F128 = kind {
        let Some(dn) = materialize_fp(code, value_place, frame.fp_scratch[0], frame) else {
            return fail(if let StoreKind::F64 = kind {
                "StoreLocal F64: value not fp reg / spill / int reg"
            } else {
                "StoreLocal F128: value not fp reg / spill / int reg"
            });
        };
        if let StoreKind::F64 = kind {
            emit_frame_mem(code, STR_D, dn, loc, t);
        } else {
            let (base, disp) = loc.pick(|d| (0..4096).contains(&d));
            super::binary128::emit_widen_store(code, dn, base, disp, None, frame, calls)?;
        }
        propagate_fp(code, frame, dst, dn);
        return Ok(());
    }
    let Some(op) = int_store_op(kind) else {
        return fail("StoreLocal: no aarch64 access for the kind");
    };
    // An FpReg value (an FP-typed accumulator spilled to a local temp)
    // bridges through `fmov x, d`.
    let rv = if let Place::FpReg(dr) = value_place {
        emit(code, super::encode::enc_fmov_d_to_x(scratch.primary, dr));
        scratch.primary
    } else {
        match materialize_int(code, value_place, scratch.primary, frame) {
            Some(r) => r,
            None => return fail("StoreLocal: value not int reg / spill"),
        }
    };
    // The accumulator keeps the full source value: an assignment yields
    // the stored value before any re-narrowing on read-back (C99 6.5.16p3).
    emit_frame_mem(code, op, rv.0, loc, t);
    propagate_int(code, frame, dst, rv)
}

/// The `float` half of `emit_store_local`. A single-precision value (C99
/// 6.3.1.8) stores as is; a wider value narrows through `fcvt Sd, Dn`
/// into the second FP scratch, since the S-view write zeroes the rest of
/// a V register the allocator may still hold live. Mirrors the `Store`
/// F32 path so a promoted slot round-trips like the address-taken one.
#[allow(clippy::too_many_arguments)]
fn emit_store_local_f32(
    code: &mut CodeBuf,
    dst: Place,
    loc: FrameLoc,
    value: u32,
    value_place: Place,
    func: &super::super::ir::FunctionSsa,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let t = scratch.secondary;
    if func.is_f32(value) {
        let Some(sn) = materialize_fp_f32(code, value_place, frame.fp_scratch[0], frame) else {
            return fail("StoreLocal F32: value not fp reg / spill");
        };
        emit_frame_mem(code, STR_S, sn, loc, t);
        if let Some(rd) = fp_reg(dst) {
            if rd != sn {
                emit(code, super::encode::enc_fmov_s_s(rd, sn));
            }
        } else {
            store_spilled_fp(code, frame, dst, sn);
        }
        return Ok(());
    }
    let dn = match value_place {
        Place::FpReg(r) => r,
        Place::IntReg(_) | Place::Spill(_) => {
            let Some(rs) = materialize_int(code, value_place, scratch.secondary, frame) else {
                return fail("StoreLocal F32: value not int reg / spill");
            };
            emit(code, enc_fmov_x_to_d(frame.fp_scratch[0], rs));
            frame.fp_scratch[0]
        }
        Place::None => {
            return fail("StoreLocal F32: value None");
        }
    };
    emit(code, super::encode::enc_fcvt_s_d(frame.fp_scratch[1], dn));
    emit_frame_mem(code, STR_S, frame.fp_scratch[1], loc, t);
    if let Some(rd) = fp_reg(dst) {
        if rd != dn {
            emit(code, enc_fmov_d_to_x(scratch.primary, dn));
            emit(code, enc_fmov_x_to_d(rd, scratch.primary));
        }
    } else {
        store_spilled_fp(code, frame, dst, dn);
    }
    Ok(())
}

/// Propagate a stored integer value, the c5 accumulator, to `dst` when the
/// allocator parked it elsewhere; `Err` for an FP destination.
pub(super) fn propagate_int(code: &mut CodeBuf, frame: Frame, dst: Place, rv: Reg) -> Emit {
    match dst {
        Place::IntReg(r) if r != rv.0 => emit_mov_reg(code, Reg(r), rv),
        Place::IntReg(_) | Place::None => {}
        Place::Spill(slot) => emit_spill_str_x_auto(code, frame, rv, spill_off(frame, slot)),
        Place::FpReg(_) => return fail("Store / StoreLocal: dst not int reg / spill"),
    }
    Ok(())
}

/// Propagate a stored d-register value to `dst` when the allocator parked
/// the accumulator elsewhere.
fn propagate_fp(code: &mut CodeBuf, frame: Frame, dst: Place, dn: u8) {
    match dst {
        Place::FpReg(r) if r != dn => emit(code, super::encode::enc_fmov_d_d(r, dn)),
        Place::Spill(slot) => emit_spill_str_d_auto(code, frame, dn, spill_off(frame, slot)),
        _ => {}
    }
}

/// `Inst::LoadIndexed`: one scaled-indexed load
/// (`ldr Xt, [Xn, Rm, <ext> #N]`) when `scale` is the natural width of
/// `kind`; `index` carries the value and how much of it is read. TODO:
/// the FP forms; the walker's indexed fold does not produce them.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_load_indexed(
    code: &mut CodeBuf,
    dst: Place,
    base: u32,
    (index, ext): (u32, IndexExt),
    scale: u8,
    kind: LoadKind,
    keep_f32: bool,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let base_place = place_of(alloc, base);
    let index_place = place_of(alloc, index);
    // A single or double off the register-offset form, a single widened
    // where the value is carried as a double.
    if let LoadKind::F32 | LoadKind::F64 = kind
        && scale == if kind == LoadKind::F32 { 4 } else { 8 }
    {
        let (Some(rn), Some(rm)) = (
            materialize_int(code, base_place, scratch.primary, frame),
            materialize_int(code, index_place, scratch.secondary, frame),
        ) else {
            return fail("LoadIndexed: base / index not int reg / spill");
        };
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("LoadIndexed: dst not fp reg / spill");
        };
        let single = kind == LoadKind::F32;
        emit(code, super::encode::enc_ldr_fp_reg(single, dd, rn, rm, ext));
        if single && !keep_f32 {
            emit(code, super::encode::enc_fcvt_d_s(dd, dd));
        }
        store_spilled_fp(code, frame, dst, dd);
        return Ok(());
    }
    if matches!(
        kind,
        LoadKind::F32 | LoadKind::F64 | LoadKind::F80 | LoadKind::F128 | LoadKind::V128
    ) {
        return fail("LoadIndexed: FP not implemented");
    }
    let rn = match materialize_int(code, base_place, scratch.primary, frame) {
        Some(r) => r,
        None => return fail("LoadIndexed: base not int reg / spill"),
    };
    let rm = match materialize_int(code, index_place, scratch.secondary, frame) {
        Some(r) => r,
        None => return fail("LoadIndexed: index not int reg / spill"),
    };
    let rd = match dst {
        Place::IntReg(r) => Reg(r),
        Place::Spill(_) => scratch.secondary,
        Place::FpReg(_) | Place::None => return fail("LoadIndexed: dst not int reg / spill"),
    };
    let expected_scale: u8 = match kind {
        LoadKind::I64 => 8,
        LoadKind::I32 | LoadKind::U32 => 4,
        LoadKind::I16 | LoadKind::U16 => 2,
        LoadKind::I8 | LoadKind::U8 => 1,
        LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            unreachable!()
        }
    };
    if scale != expected_scale {
        return fail("LoadIndexed: scale doesn't match access width");
    }
    let word = match kind {
        LoadKind::I64 => super::encode::enc_ldr_reg_lsl3(rd, rn, rm, ext),
        LoadKind::I32 => super::encode::enc_ldrsw_reg_lsl2(rd, rn, rm, ext),
        LoadKind::U32 => super::encode::enc_ldr32_reg_lsl2(rd, rn, rm, ext),
        LoadKind::I16 => super::encode::enc_ldrsh_reg_lsl1(rd, rn, rm, ext),
        LoadKind::U16 => super::encode::enc_ldrh_reg_lsl1(rd, rn, rm, ext),
        LoadKind::I8 => super::encode::enc_ldrsb_reg(rd, rn, rm, ext),
        LoadKind::U8 => super::encode::enc_ldrb_reg(rd, rn, rm, ext),
        LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            unreachable!()
        }
    };
    emit(code, word);
    store_spilled_int(code, frame, dst, rd);
    Ok(())
}

/// Lower `Inst::StoreIndexed`: `*(kind*)(base + index * scale) = value`.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_store_indexed(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    dst: Place,
    base: u32,
    (index, ext): (u32, IndexExt),
    scale: u8,
    value: u32,
    kind: StoreKind,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    // A floating zero the allocator left to the store (`Allocation::imm_store`)
    // comes out of xzr / wzr, the general store of its width writing it.
    let kind = match kind {
        StoreKind::F64 if alloc.folded.imm_store.get(v as usize) == Some(&true) => StoreKind::I64,
        StoreKind::F32 if alloc.folded.imm_store.get(v as usize) == Some(&true) => StoreKind::I32,
        kind => kind,
    };
    let base_place = place_of(alloc, base);
    let index_place = place_of(alloc, index);
    let value_place = place_of(alloc, value);
    // A single or double through the register-offset form, a value carried
    // as a double narrowed first. The value is reloaded ahead of the base
    // and index, as its reload may take an address scratch.
    if let StoreKind::F32 | StoreKind::F64 = kind
        && scale == if kind == StoreKind::F32 { 4 } else { 8 }
    {
        let Some(dn) = materialize_fp(code, value_place, frame.fp_scratch[0], frame) else {
            return fail("StoreIndexed: value not fp reg / spill / int reg");
        };
        let single = kind == StoreKind::F32;
        let src = if single && !func.is_f32(value) {
            emit(code, super::encode::enc_fcvt_s_d(frame.fp_scratch[1], dn));
            frame.fp_scratch[1]
        } else {
            dn
        };
        let (Some(rn), Some(rm)) = (
            materialize_int(code, base_place, scratch.primary, frame),
            materialize_int(code, index_place, scratch.secondary, frame),
        ) else {
            return fail("StoreIndexed: base / index not int reg / spill");
        };
        emit(
            code,
            super::encode::enc_str_fp_reg(single, src, rn, rm, ext),
        );
        propagate_fp(code, frame, dst, dn);
        return Ok(());
    }
    if matches!(
        kind,
        StoreKind::F32 | StoreKind::F64 | StoreKind::F80 | StoreKind::F128 | StoreKind::V128
    ) {
        return fail("StoreIndexed: FP not implemented");
    }
    let rn = match materialize_int(code, base_place, scratch.primary, frame) {
        Some(r) => r,
        None => return fail("StoreIndexed: base not int reg / spill"),
    };
    let rm = match materialize_int(code, index_place, scratch.secondary, frame) {
        Some(r) => r,
        None => return fail("StoreIndexed: index not int reg / spill"),
    };
    let expected_scale: u8 = match kind {
        StoreKind::I64 => 8,
        StoreKind::I32 => 4,
        StoreKind::I16 => 2,
        StoreKind::I8 => 1,
        StoreKind::F32
        | StoreKind::F64
        | StoreKind::F80
        | StoreKind::F128
        | StoreKind::V128
        | StoreKind::V256
        | StoreKind::V512 => {
            unreachable!()
        }
    };
    if scale != expected_scale {
        return fail("StoreIndexed: scale doesn't match access width");
    }
    // The store needs base, index and value in three registers with two
    // scratches: when a spilled base and index take both, the index folds
    // into the base and the plain `[addr]` form frees a scratch.
    let vscratch;
    let addr_reg; // Some(addr) selects the plain `[addr]` store.
    if scratch.primary != rn && scratch.primary != rm {
        vscratch = scratch.primary;
        addr_reg = None;
    } else if scratch.secondary != rn && scratch.secondary != rm {
        vscratch = scratch.secondary;
        addr_reg = None;
    } else {
        let shift = scale.trailing_zeros();
        emit(
            code,
            super::encode::enc_add_index(scratch.primary, rn, rm, ext, shift),
        );
        addr_reg = Some(scratch.primary);
        vscratch = scratch.secondary;
    }
    let rv = if let Some((_, rs)) = int_store_source(v, kind, value, dst, func, alloc) {
        rs
    } else if let StoreKind::I64 = kind
        && let Place::FpReg(dr) = value_place
    {
        emit(code, super::encode::enc_fmov_d_to_x(vscratch, dr));
        vscratch
    } else {
        match materialize_int(code, value_place, vscratch, frame) {
            Some(r) => r,
            None => return fail("StoreIndexed: value not int reg / spill"),
        }
    };
    let word = match (kind, addr_reg) {
        (StoreKind::I64, None) => super::encode::enc_str_reg_lsl3(rv, rn, rm, ext),
        (StoreKind::I32, None) => super::encode::enc_str32_reg_lsl2(rv, rn, rm, ext),
        (StoreKind::I16, None) => super::encode::enc_strh_reg_lsl1(rv, rn, rm, ext),
        (StoreKind::I8, None) => super::encode::enc_strb_reg(rv, rn, rm, ext),
        (StoreKind::I64, Some(a)) => super::encode::enc_str_imm(rv, a, 0),
        (StoreKind::I32, Some(a)) => super::encode::enc_str32_imm(rv, a, 0),
        (StoreKind::I16, Some(a)) => super::encode::enc_strh_imm(rv, a, 0),
        (StoreKind::I8, Some(a)) => super::encode::enc_strb_imm(rv, a, 0),
        (
            StoreKind::F32
            | StoreKind::F64
            | StoreKind::F80
            | StoreKind::F128
            | StoreKind::V128
            | StoreKind::V256
            | StoreKind::V512,
            _,
        ) => unreachable!(),
    };
    emit(code, word);
    propagate_int(code, frame, dst, rv)
}

/// `Inst::Store`, `bound` as for [`emit_load`]. The address reloads into x16
/// first, so a spilled FP value reloads through x17.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_store(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    dst: Place,
    addr: u32,
    disp: i32,
    value: u32,
    kind: StoreKind,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
    bound: Option<u32>,
    calls: &mut super::binary128::HelperCalls,
) -> Emit<AccessAt> {
    let disp = i64::from(disp);
    // The c5 store ops leave the stored value in the accumulator, which
    // `dst` may want in a register or spill slot.
    let value_place = place_of(alloc, value);
    let Some(rn) = materialize_int(code, place_of(alloc, addr), scratch.primary, frame) else {
        return fail("Store: addr not int reg / spill");
    };
    if let Some((op, rs)) = int_store_source(v, kind, value, dst, func, alloc) {
        let at = emit_int_store(code, op, rs, rn, disp, bound, scratch, frame.fixed_regs)?;
        propagate_int(code, frame, dst, rs)?;
        return Ok(at);
    }
    let fp_value = |code: &mut CodeBuf, single: bool| {
        reload_fp(
            code,
            value_place,
            frame.fp_scratch[0],
            frame,
            0,
            single,
            scratch.secondary,
        )
    };
    if let StoreKind::F32 = kind {
        // A single-precision value stores as is (C99 6.3.1.8); a double (the
        // archive-reload boundary, or an un-narrowed `double` assigned to a
        // `float` lvalue) narrows through `fcvt Sd, Dn`.
        if func.is_f32(value) {
            let Some(sn) = fp_value(code, true) else {
                return fail("Store F32: value not fp reg / spill");
            };
            let at = emit_fp_store(code, STR_S, sn, rn, disp, bound, scratch, frame.fixed_regs)?;
            // Propagate the f32 accumulator to `dst` if parked elsewhere.
            if let Some(rd) = fp_reg(dst) {
                if rd != sn {
                    emit(code, super::encode::enc_fmov_s_s(rd, sn));
                }
            } else {
                store_spilled_fp(code, frame, dst, sn);
            }
            return Ok(at);
        }
        // An IntReg / Spill source holds the f64 bit pattern (c5's `Imm`);
        // `fmov d, x` reinterprets it.
        let dn = match value_place {
            Place::FpReg(r) => r,
            Place::IntReg(_) | Place::Spill(_) => {
                let Some(rs) = materialize_int(code, value_place, scratch.secondary, frame) else {
                    return fail("Store F32: value not int reg / spill");
                };
                emit(code, enc_fmov_x_to_d(frame.fp_scratch[0], rs));
                frame.fp_scratch[0]
            }
            Place::None => return fail("Store F32: value None"),
        };
        // The narrowing writes the S view and zeroes the rest of the V
        // register, so it targets the second FP scratch, not an allocator-held
        // `dn`.
        emit(code, enc_fcvt_s_d(frame.fp_scratch[1], dn));
        let at = emit_fp_store(
            code,
            STR_S,
            frame.fp_scratch[1],
            rn,
            disp,
            bound,
            scratch,
            frame.fixed_regs,
        )?;
        if let Some(rd) = fp_reg(dst) {
            if rd != dn {
                emit(code, enc_fmov_d_to_x(scratch.primary, dn));
                emit(code, enc_fmov_x_to_d(rd, scratch.primary));
            }
        } else {
            store_spilled_fp(code, frame, dst, dn);
        }
        return Ok(at);
    }
    if let StoreKind::V128 = kind {
        let Some(qn) = materialize_v128(
            code,
            value_place,
            frame.fp_scratch[0],
            frame,
            scratch.secondary,
        ) else {
            return fail("Store V128: value not fp reg / spill / int reg");
        };
        let t = scratch_other(scratch, rn);
        let at = match bound {
            Some(a) => {
                let (base, off) = bound_base(code, rn, disp, 16, 16, a, t);
                let tmp = scratch_other(scratch, base);
                emit_agg_store_fp(code, qn, base, off, 16, a, true, tmp);
                None
            }
            None => Some(emit_mem(code, STR_Q, qn, rn, disp, t)),
        };
        propagate_v128(code, frame, dst, qn, scratch.secondary);
        return Ok(at);
    }
    if let StoreKind::F64 | StoreKind::F128 = kind {
        let Some(dn) = fp_value(code, false) else {
            return fail(if let StoreKind::F64 = kind {
                "Store F64: value not fp reg / spill"
            } else {
                "Store F128: value not fp reg / spill / int reg"
            });
        };
        let at = if let StoreKind::F64 = kind {
            emit_fp_store(code, STR_D, dn, rn, disp, bound, scratch, frame.fixed_regs)?
        } else {
            super::binary128::emit_widen_store(code, dn, rn, disp, bound, frame, calls)?;
            None
        };
        if let Some(rd) = fp_reg(dst) {
            if rd != dn {
                emit(code, super::encode::enc_fmov_d_d(rd, dn));
            }
        } else {
            store_spilled_fp(code, frame, dst, dn);
        }
        return Ok(at);
    }
    let Some(op) = int_store_op(kind) else {
        return fail("Store: no aarch64 access for the kind");
    };
    // The address settles before the value reloads.
    let t = scratch_other(scratch, rn);
    let (rs, at) = match bound {
        Some(a) => {
            let (base, off) = bound_base(code, rn, disp, op.size(), op.size(), a, t);
            let vs = scratch_other(scratch, base);
            let Some(rs) = int_store_value(code, kind, value_place, vs, frame) else {
                return fail("Store: value not int reg / spill");
            };
            emit_narrow_store(code, rs, base, off, op.size(), a, frame.fixed_regs)?;
            (rs, None)
        }
        None => {
            let (base, off) = mem_base(code, op, rn, disp, t);
            let vs = scratch_other(scratch, base);
            let Some(rs) = int_store_value(code, kind, value_place, vs, frame) else {
                return fail("Store: value not int reg / spill");
            };
            let at = code.len();
            emit(code, enc_mem(op, rs.0, base, off));
            (rs, Some(at))
        }
    };
    if let Some(rd) = int_reg(dst) {
        if rd.0 != rs.0 {
            emit_mov_reg(code, rd, rs);
        }
    } else {
        store_spilled_int(code, frame, dst, rs);
    }
    Ok(at)
}

/// An integer store's value register. c5's f64 store path writes 8 raw bytes
/// as `StoreKind::I64`, so an FpReg value bridges through `fmov x, d`.
fn int_store_value(
    code: &mut CodeBuf,
    kind: StoreKind,
    place: Place,
    vs: Reg,
    frame: Frame,
) -> Option<Reg> {
    if let (StoreKind::I64, Place::FpReg(dr)) = (kind, place) {
        emit(code, enc_fmov_d_to_x(vs, dr));
        return Some(vs);
    }
    materialize_int(code, place, vs, frame)
}

/// Store FP register `vt`; under `bound` its bit pattern goes in GPR pieces.
#[allow(clippy::too_many_arguments)]
fn emit_fp_store(
    code: &mut CodeBuf,
    op: MemOp,
    vt: u8,
    rn: Reg,
    disp: i64,
    bound: Option<u32>,
    scratch: &ScratchPool,
    fixed: super::FixedRegs,
) -> Emit<AccessAt> {
    let t = scratch_other(scratch, rn);
    let Some(a) = bound else {
        return Ok(Some(emit_mem(code, op, vt, rn, disp, t)));
    };
    let (base, off) = bound_base(code, rn, disp, op.size(), op.size(), a, t);
    let vs = scratch_other(scratch, base);
    emit(code, enc_fmov_d_to_x(vs, vt));
    emit_narrow_store(code, vs, base, off, op.size(), a, fixed)?;
    Ok(None)
}

/// A value's `Place` as a register operand: a spill reloads into
/// `scratch`. `sp_shift` is an amount the caller has temporarily moved
/// sp down by (a borrowed register's push), added to the slot offset.
pub(super) fn materialize_int(
    code: &mut CodeBuf,
    place: Place,
    scratch: Reg,
    frame: Frame,
) -> Option<Reg> {
    materialize_int_shifted(code, place, scratch, frame, 0)
}

pub(super) fn materialize_int_shifted(
    code: &mut CodeBuf,
    place: Place,
    scratch: Reg,
    frame: Frame,
    sp_shift: u32,
) -> Option<Reg> {
    let reg = int_operand_reg(place, scratch)?;
    if let Place::Spill(slot) = place {
        // The shift compensates a temporary sp move; the fp-based
        // dynamic-sp form is immune to it.
        let shift = if frame.dynamic_sp { 0 } else { sp_shift };
        let sp_off = spill_off(frame, slot) + shift;
        match spill_held(code, frame, sp_off, SpillWidth::Int) {
            Some(r) if r == scratch.0 => {}
            Some(r) => emit(code, enc_mov_reg(scratch, Reg(r))),
            None => emit_spill_ldr_x(code, frame, scratch, sp_off),
        }
    }
    Some(reg)
}

/// The register [`materialize_int`] leaves `place` in: its own, or `scratch`
/// for a spill.
pub(super) fn int_operand_reg(place: Place, scratch: Reg) -> Option<Reg> {
    match place {
        Place::IntReg(r) => Some(Reg(r)),
        Place::Spill(_) => Some(scratch),
        Place::FpReg(_) | Place::None => None,
    }
}

/// A floating-point value's `Place` as a d-register: a spill reloads
/// the 64-bit slot, an IntReg (a folded constant's bit pattern)
/// reinterprets through `fmov d, x`.
pub(super) fn materialize_fp(
    code: &mut CodeBuf,
    place: Place,
    scratch_d: u8,
    frame: Frame,
) -> Option<u8> {
    reload_fp(code, place, scratch_d, frame, 0, false, Reg(16))
}

/// [`materialize_fp`] at a site that moved sp down by `sp_shift`. x16 holds
/// no operand during an FP lowering.
pub(super) fn materialize_fp_shifted(
    code: &mut CodeBuf,
    place: Place,
    scratch_d: u8,
    frame: Frame,
    sp_shift: u32,
) -> Option<u8> {
    reload_fp(code, place, scratch_d, frame, sp_shift, false, Reg(16))
}

/// A single-precision value's `Place` as the s-view of a V register: an
/// IntReg holds the f32 bit pattern in its low 32 bits and reinterprets
/// through `fmov s, w`.
pub(super) fn materialize_fp_f32(
    code: &mut CodeBuf,
    place: Place,
    scratch_d: u8,
    frame: Frame,
) -> Option<u8> {
    reload_fp(code, place, scratch_d, frame, 0, true, Reg(16))
}

/// The `materialize_fp*` reload; `single` moves an f32 bit pattern.
fn reload_fp(
    code: &mut CodeBuf,
    place: Place,
    scratch_d: u8,
    frame: Frame,
    sp_shift: u32,
    single: bool,
    addr_scratch: Reg,
) -> Option<u8> {
    match place {
        Place::FpReg(r) => Some(r),
        Place::Spill(slot) => {
            // The shift compensates a temporary sp move; the fp-based
            // dynamic-sp form is immune to it.
            let shift = if frame.dynamic_sp { 0 } else { sp_shift };
            let sp_off = spill_off(frame, slot) + shift;
            match spill_held(code, frame, sp_off, SpillWidth::Scalar) {
                Some(r) if r == scratch_d => {}
                Some(r) => emit(code, enc_fmov_d_d(scratch_d, r)),
                None => emit_spill_ldr_d(code, frame, scratch_d, sp_off, addr_scratch),
            }
            Some(scratch_d)
        }
        Place::IntReg(r) => {
            let word = if single {
                enc_fmov_w_to_s(scratch_d, Reg(r))
            } else {
                enc_fmov_x_to_d(scratch_d, Reg(r))
            };
            emit(code, word);
            Some(scratch_d)
        }
        Place::None => None,
    }
}

/// `materialize_fp_f32` or `materialize_fp` by the value's f32 marker.
pub(super) fn materialize_fp_for(
    code: &mut CodeBuf,
    v: super::super::ir::ValueId,
    place: Place,
    scratch_d: u8,
    frame: Frame,
    func: &super::super::ir::FunctionSsa,
) -> Option<u8> {
    if func.is_f32(v) {
        materialize_fp_f32(code, place, scratch_d, frame)
    } else {
        materialize_fp(code, place, scratch_d, frame)
    }
}

/// The register of a `Place::FpReg`; the s-view shares its index.
fn fp_reg(place: Place) -> Option<u8> {
    place.fp_reg_u8()
}

/// The register of a `Place::IntReg`.
pub(super) fn int_reg(p: Place) -> Option<Reg> {
    p.int_reg_u8().map(Reg)
}
