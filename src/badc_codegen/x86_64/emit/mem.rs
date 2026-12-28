use super::encode::Disp32Mem;
use super::*;

/// `Inst::TlsAddr`. Linux variant 2: `var = fs:[0] - (tls_total - offset)`.
/// Windows: the TEB `gs:[0x58]` table indexed by `_tls_index`, plus a
/// final `lea`; the writer fixup patches the `_tls_index` slot.
pub(super) fn emit_tls_addr(
    code: &mut CodeBuf,
    dst: Place,
    offset: i64,
    v: super::super::ir::ValueId,
    (target, dynamic): (Target, bool),
    tls_index_fixups: &mut Vec<super::TlsIndexFixup>,
    elf_tpoff_fixups: &mut Vec<super::ElfTpoffFixup>,
    extern_tls_names: &alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef>,
    tls_total_size: usize,
    frame: Frame,
) -> Emit {
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("TlsAddr: dst not int reg / spill");
    };
    match target {
        Target::ElfX64(_) if dynamic => {
            // The TLS descriptor (gnu2) form: `rax` comes back as the offset
            // from the thread pointer of the named variable or of the module's
            // block, which `x@dtpoff` then advances to the variable.
            //   lea rax, [rip + disp32]; call qword ptr [rax];
            //   add rax, qword ptr fs:[0]
            let start = code.len();
            let name = extern_tls_names.get(&v).map(|r| r.name.clone());
            let block = || {
                name.clone()
                    .unwrap_or_else(|| alloc::string::String::from("_TLS_MODULE_BASE_"))
            };
            code.extend_from_slice(&[0x48, 0x8D, 0x05, 0, 0, 0, 0]);
            code.describe(start, || {
                alloc::format!("leaq {}@tlsdesc(%rip), %rax", block())
            });
            let at = code.len();
            code.extend_from_slice(&[0xFF, 0x10]);
            code.describe(at, || alloc::format!("callq *{}@tlscall(%rax)", block()));
            let at = code.len();
            code.extend_from_slice(&[0x64, 0x48, 0x03, 0x04, 0x25, 0, 0, 0, 0]);
            code.describe(at, || alloc::string::String::from("addq %fs:0x0, %rax"));
            let target = match name {
                Some(name) => {
                    // mov rd, rax
                    if rd.0 != 0 {
                        let at = code.len();
                        code.extend_from_slice(&[0x48 | (rd.0 >> 3), 0x89, 0xC0 | (rd.0 & 7)]);
                        code.describe(at, || alloc::format!("movq %rax, {}", t::gpr(rd.0, 8)));
                    }
                    super::ElfTpoffTarget::Descriptor(name)
                }
                None => {
                    // lea rd, [rax + disp32]
                    let at = code.len();
                    code.extend_from_slice(&[
                        0x48 | ((rd.0 >> 3) << 2),
                        0x8D,
                        0x80 | ((rd.0 & 7) << 3),
                    ]);
                    code.extend_from_slice(&0i32.to_le_bytes());
                    code.describe(at, || {
                        t::Text::with(
                            "leaq ",
                            t::Operand::Field { field: 3, width: 4 },
                            &alloc::format!("(%rax), {}", t::gpr(rd.0, 8)),
                        )
                    });
                    super::ElfTpoffTarget::ModuleDescriptor(offset as u64)
                }
            };
            elf_tpoff_fixups.push(super::ElfTpoffFixup {
                imm_offset: start,
                target,
            });
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        Target::ElfX64(_) => {
            // mov rd, qword ptr fs:[0]
            //   FS prefix 64; REX.W=1, REX.R = (rd >= 8);
            //   opcode 8B; ModR/M mod=00 reg=rd.lo rm=100 (SIB);
            //   SIB scale=00 index=100 (none) base=101 (disp32);
            //   disp32 = 0.
            let rex = 0x48 | (((rd.0 >> 3) & 1) << 2);
            let at = code.len();
            code.push(0x64);
            code.push(rex);
            code.push(0x8B);
            code.push(0x04 | ((rd.0 & 7) << 3));
            code.push(0x25);
            code.extend_from_slice(&0u32.to_le_bytes());
            code.describe(at, || alloc::format!("movq %fs:0x0, {}", t::gpr(rd.0, 8)));
            // A cross-unit `extern _Thread_local` (`extern_tls_names`) may live
            // in a shared library, whose block the loader places, so its offset
            // comes from the GOT (the initial-exec TLS model): add rd, qword
            // ptr [rip + disp32], REX.W=1, REX.R = (rd >= 8), opcode 03,
            // ModR/M mod=00 reg=rd.lo rm=101.
            let by_name = extern_tls_names.get(&v);
            if let Some(r) = by_name.filter(|r| !r.defined_here) {
                let at = code.len();
                code.push(rex);
                code.push(0x03);
                code.push(0x05 | ((rd.0 & 7) << 3));
                let imm_offset = code.len();
                code.extend_from_slice(&0i32.to_le_bytes());
                code.describe(at, || {
                    alloc::format!("addq {}@gottpoff(%rip), {}", r.name, t::gpr(rd.0, 8))
                });
                elf_tpoff_fixups.push(super::ElfTpoffFixup {
                    imm_offset,
                    target: super::ElfTpoffTarget::InitialExec(r.name.clone()),
                });
                spill_dst_to_slot(code, dst, rd, frame);
                return Ok(());
            }
            // A same-unit access bakes the single-unit TPOFF and records a
            // fixup for the merged layout. Variant-2 TPOFF is negative (`var =
            // fs:[0] + (offset - tls_total)`); an `add` with the signed
            // immediate keeps the field patchable with the standard value.
            let tpoff = if by_name.is_some() {
                0
            } else {
                offset - (tls_total_size as i64)
            };
            if !(i32::MIN as i64..=0).contains(&tpoff) {
                return fail("TlsAddr: tpoff out of i32 range");
            }
            let imm_offset = super::encode::emit_add_r_imm32_field(code, rd, tpoff as i32);
            elf_tpoff_fixups.push(super::ElfTpoffFixup {
                imm_offset,
                target: match by_name {
                    Some(r) => super::ElfTpoffTarget::Extern(r.name.clone()),
                    None => super::ElfTpoffTarget::Local(offset as u64),
                },
            });
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        Target::WindowsX64 => {
            if !(i32::MIN as i64..=i32::MAX as i64).contains(&offset) {
                return fail("TlsAddr: offset out of i32 range");
            }
            // PE TLS: the TEB at gs:[0x58], its TLS array indexed by `_tls_index`,
            // plus the per-variable offset. Scratch `t` holds the TEB pointer and
            // `rd` the index, which is live across one mov only; a spilled
            // result, whose register is scratch 0, is formed in scratch 1.
            let t = scratch(code, S0);
            let rd = if rd == t { scratch(code, S1) } else { rd };
            //
            // mov t, gs:[0x58]             ; TEB
            // mov rd_w, [rip+disp32]       ; _tls_index slot (zero-extends to rd)
            // mov t, [t + rd*8]            ; tls_array[idx]
            // lea rd, [t + offset]
            let at = code.len();
            code.extend_from_slice(&[
                0x65,
                0x48 | ((t.0 >> 3) << 2),
                0x8B,
                0x04 | ((t.0 & 7) << 3),
                0x25,
                0x58,
                0,
                0,
                0,
            ]);
            code.describe(at, || {
                alloc::format!("movq %gs:0x58, {}", super::text::gpr(t.0, 8))
            });
            // mov rd.lo_dword, [rip+disp32]:
            //   REX.R = (rd >= 8); opcode 8B;
            //   ModR/M mod=00 reg=rd.lo rm=101 (rip-relative);
            //   disp32 = 0 (patched).
            let rex_idx = if rd.0 >= 8 { 0x44 } else { 0x00 };
            let at = code.len();
            if rex_idx != 0 {
                code.push(rex_idx);
            }
            // The TLS-index fixup patches the disp32 at `instr_offset + 2`, so the
            // anchor is the opcode byte, not a REX prefix.
            let mov_idx_offset = code.len();
            code.push(0x8B);
            code.push(0x05 | ((rd.0 & 7) << 3));
            code.extend_from_slice(&0i32.to_le_bytes());
            code.describe(at, || {
                alloc::format!("movl _tls_index(%rip), {}", super::text::gpr(rd.0, 4))
            });
            tls_index_fixups.push(super::TlsIndexFixup {
                instr_offset: mov_idx_offset,
            });
            super::encode::emit_mov_r_sib(code, t, t, rd, 8);
            // lea rd, [t + disp32]: t is the TLS block base, so disp32 is the
            // variable's offset in the merged block. A cross-unit offset is a 0
            // placeholder, a same-unit one the raw block offset; both record an
            // `elf_tpoff_fixups` entry the linker rebases (Local) or resolves by
            // symbol (Extern).
            //   REX.W=1, REX.R = (rd >= 8), REX.B = (t >= 8); opcode 8D;
            //   ModR/M mod=10 (disp32), reg=rd.lo, rm=t.lo (a SIB for rm=100).
            let extern_sym = extern_tls_names.get(&v).map(|r| r.name.clone());
            let disp: i64 = if extern_sym.is_some() { 0 } else { offset };
            let at = code.len();
            code.push(0x48 | ((rd.0 >> 3) << 2) | (t.0 >> 3));
            code.push(0x8D);
            code.push(0x80 | ((rd.0 & 7) << 3) | (t.0 & 7));
            if t.0 & 7 == 4 {
                code.push(0x24);
            }
            let imm_offset = code.len();
            code.extend_from_slice(&(disp as i32).to_le_bytes());
            let field = (imm_offset - at) as u8;
            code.describe(at, || {
                let (rd, t) = (super::text::gpr(rd.0, 8), super::text::gpr(t.0, 8));
                let field = super::text::Operand::Field { field, width: 4 };
                super::text::Text::with("leaq ", field, &alloc::format!("({t}), {rd}"))
            });
            elf_tpoff_fixups.push(super::ElfTpoffFixup {
                imm_offset,
                target: match extern_sym {
                    Some(name) => super::ElfTpoffTarget::Extern(name),
                    None => super::ElfTpoffTarget::Local(offset as u64),
                },
            });
            spill_dst_to_slot(code, dst, rd, frame);
            Ok(())
        }
        _ => fail("TlsAddr: target not x86_64"),
    }
}

/// rbp-relative offset of c5 slot `off`: parameter `off - 2`'s home
/// (`param_home_off`) for `off >= 2`, the local at `[rbp + off*8]` below
/// the save block and the canary region otherwise.
pub(super) fn local_slot_off(off: i64, func: &FunctionSsa, frame: Frame, abi: super::Abi) -> i64 {
    if off >= 2 {
        param_home_off((off - 2) as usize, func, frame, abi)
    } else {
        c5_slot_to_fp_offset(off, 16, frame.locals_shift())
    }
}

/// Segment override `p` ahead of the next instruction's opcode.
pub(super) fn emit_seg(code: &mut CodeBuf, p: u8) {
    let at = code.len();
    code.push(p);
    code.prefix_next(at, t::segment, p);
}

/// Segment-override prefix byte for an x86 named address space:
/// `%gs:` is 0x65, `%fs:` is 0x64. `None` carries no override.
pub(super) fn seg_prefix(seg: AsmSeg) -> Option<u8> {
    match seg {
        AsmSeg::Gs => Some(0x65),
        AsmSeg::Fs => Some(0x64),
        AsmSeg::None => None,
    }
}

/// Width-dispatched integer load `rd = *(kind*)[base + disp]`
/// (MOV / MOVSXD / MOVSX / MOVZX per C99 6.3.1.3); an `I32` takes `movsxd`
/// only when `hi`, a reader of its upper half, else the plain 32-bit `mov`.
pub(super) fn emit_load_kind_mem(
    code: &mut CodeBuf,
    kind: LoadKind,
    rd: Reg,
    base: Reg,
    disp: i32,
    seg: Option<u8>,
    hi: bool,
) {
    // A segment override is a legacy prefix preceding the opcode (and REX).
    if let Some(p) = seg {
        emit_seg(code, p);
    }
    match kind {
        LoadKind::I64 => emit_mov_r_mem(code, rd, base, disp),
        LoadKind::I32 if hi => emit_movsxd_r_mem(code, rd, base, disp),
        LoadKind::I32 => super::encode::emit_mov_r32_mem(code, rd, base, disp),
        LoadKind::U32 => super::encode::emit_mov_r32_mem(code, rd, base, disp),
        LoadKind::I16 => emit_movsx_r_mem16(code, rd, base, disp),
        LoadKind::U16 => emit_movzx_r_mem16(code, rd, base, disp),
        LoadKind::I8 => super::encode::emit_movsx_r_mem8(code, rd, base, disp),
        LoadKind::U8 => super::encode::emit_movzx_r_mem8(code, rd, base, disp),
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
    }
}

/// Width-dispatched integer store `*(kind*)[base + disp] = src`.
fn emit_store_kind_mem(
    code: &mut CodeBuf,
    kind: StoreKind,
    base: Reg,
    disp: i32,
    src: Reg,
    seg: Option<u8>,
) {
    if let Some(p) = seg {
        emit_seg(code, p);
    }
    match kind {
        StoreKind::I64 => emit_mov_mem_r(code, base, disp, src),
        StoreKind::I32 => super::encode::emit_mov_mem_r32(code, base, disp, src),
        StoreKind::I16 => super::encode::emit_mov_mem_r16(code, base, disp, src),
        StoreKind::I8 => super::encode::emit_mov_mem_r8(code, base, disp, src),
        StoreKind::F32
        | StoreKind::F64
        | StoreKind::F80
        | StoreKind::F128
        | StoreKind::V128
        | StoreKind::V256
        | StoreKind::V512 => {
            unreachable!()
        }
    }
}

/// Mirror a just-stored FP value into `dst` (movapd into a distinct
/// FP register, or a spill store).
pub(super) fn mirror_fp_dst(code: &mut CodeBuf, dst: Place, dn: Reg, frame: Frame) {
    match dst {
        Place::FpReg(r) if r != dn.0 => emit_movapd_xmm_xmm(code, Reg(r), dn),
        Place::Spill(_) => fp_spill_dst_to_slot(code, dst, dn, frame),
        _ => {}
    }
}

/// FP load `dst = *(f32/f64*)[base + disp]`. `movss` reads the 4-byte
/// storage into the low dword; a single-precision value (C99 6.3.1.8)
/// stays f32 unless the consumer needs the `cvtss2sd` widening.
/// `movsd` covers the 8-byte `double` lvalue.
#[allow(clippy::too_many_arguments)]
fn emit_load_fp_mem(
    code: &mut CodeBuf,
    dst: Place,
    kind: LoadKind,
    keep_f32: bool,
    base: Reg,
    disp: i32,
    seg: Option<u8>,
    frame: Frame,
    bound: Option<u32>,
    site: &str,
) -> Emit {
    let Some(dd) = fp_or_spill_dst(dst, frame) else {
        return fail(alloc::format!("{site}: dst not fp reg / spill"));
    };
    // `movups` carries no alignment requirement.
    if matches!(kind, LoadKind::V256 | LoadKind::V512) {
        let w = VecWidth::of_load(kind);
        if let Some(p) = seg {
            emit_seg(code, p);
        }
        emit_wide_load(code, w, dd, base, disp);
        mirror_wide_dst(code, w, dst, dd, frame);
        return Ok(());
    }
    if matches!(kind, LoadKind::V128) {
        if let Some(p) = seg {
            emit_seg(code, p);
        }
        emit_movups_xmm_mem(code, dd, base, disp);
        mirror_v128_dst(code, dst, dd, frame);
        return Ok(());
    }
    if matches!(kind, LoadKind::F80 | LoadKind::F128) {
        if !matches!(kind, LoadKind::F80) {
            return fail(alloc::format!("{site}: binary128 load on x86-64"));
        }
        // `fld m80` + `fstp m64` narrows the stored x87 value to the
        // f64 the compute path carries, through the red zone (no call
        // intervenes; x87 accesses carry no alignment requirement, so
        // the strict-align compose path does not apply).
        if let Some(p) = seg {
            emit_seg(code, p);
        }
        super::encode::emit_fp_mem(code, "fldt", base, disp);
        let round_trip = x87_round_trip(code, frame);
        super::encode::emit_fp_mem(code, "fstpl", Reg::RSP, round_trip);
        emit_movsd_xmm_mem(code, dd, Reg::RSP, round_trip);
        x87_round_trip_end(code, frame);
        fp_spill_dst_to_slot(code, dst, dd, frame);
        return Ok(());
    }
    // A bounded access composes in a GPR and crosses via `movq`, which
    // zeroes the register above the composed bytes exactly as the
    // `movss` / `movsd` it replaces does.
    if let Some(a) = bound {
        let width = if matches!(kind, LoadKind::F32) { 4 } else { 8 };
        let acc = scratch(code, S1);
        emit_narrow_compose(code, frame, acc, base, disp, width, a, &[]);
        super::encode::emit_movq_xmm_r(code, dd, acc);
        if matches!(kind, LoadKind::F32) && !keep_f32 {
            emit_cvtss2sd(code, dd, dd);
        }
        fp_spill_dst_to_slot(code, dst, dd, frame);
        return Ok(());
    }
    // Segment override precedes the mandatory SSE prefix and the opcode.
    if let Some(p) = seg {
        emit_seg(code, p);
    }
    if matches!(kind, LoadKind::F32) {
        emit_movss_xmm_mem(code, dd, base, disp);
        if !keep_f32 {
            emit_cvtss2sd(code, dd, dd);
        }
    } else {
        emit_movsd_xmm_mem(code, dd, base, disp);
    }
    fp_spill_dst_to_slot(code, dst, dd, frame);
    Ok(())
}

/// FP store `*(f32/f64*)[base + disp] = value`: `movss` for a single
/// (C99 6.3.1.8), `cvtsd2ss` into the second FP scratch first for an f64
/// a `float` receives, so the source xmm survives; `movsd` for a double.
/// The stored value also feeds `dst` (C99 6.5.16p3).
#[allow(clippy::too_many_arguments)]
fn emit_store_fp_mem(
    code: &mut CodeBuf,
    dst: Place,
    value_place: Place,
    value_is_f32: bool,
    kind: StoreKind,
    base: Reg,
    disp: i32,
    seg: Option<u8>,
    frame: Frame,
    bound: Option<u32>,
    site: &str,
) -> Emit {
    if matches!(kind, StoreKind::V256 | StoreKind::V512) {
        let w = if kind == StoreKind::V512 {
            VecWidth::V512
        } else {
            VecWidth::V256
        };
        let scratch = Reg(frame.fp_scratch[0]);
        let Some(dn) = materialize_wide(code, w, value_place, scratch, frame) else {
            return fail(alloc::format!("{site}: value not fp reg / spill / int reg"));
        };
        if let Some(p) = seg {
            emit_seg(code, p);
        }
        emit_wide_store(code, w, base, disp, dn);
        mirror_wide_dst(code, w, dst, dn, frame);
        return Ok(());
    }
    if matches!(kind, StoreKind::V128) {
        let Some(dn) = materialize_v128(code, value_place, Reg(frame.fp_scratch[0]), frame) else {
            return fail(alloc::format!("{site}: value not fp reg / spill / int reg"));
        };
        if let Some(p) = seg {
            emit_seg(code, p);
        }
        emit_movups_mem_xmm(code, base, disp, dn);
        mirror_v128_dst(code, dst, dn, frame);
        return Ok(());
    }
    let Some(dn) = materialize_fp(code, value_place, Reg(frame.fp_scratch[0]), frame) else {
        return fail(alloc::format!("{site}: value not fp reg / spill / int reg"));
    };
    if matches!(kind, StoreKind::F80 | StoreKind::F128) {
        if !matches!(kind, StoreKind::F80) {
            return fail(alloc::format!("{site}: binary128 store on x86-64"));
        }
        // `fld m64` widens the f64 exactly; `fstp m80` writes the 10
        // significant bytes and leaves the object's padding untouched.
        // The round trip rides the red zone.
        let round_trip = x87_round_trip(code, frame);
        emit_movsd_mem_xmm(code, Reg::RSP, round_trip, dn);
        super::encode::emit_fp_mem(code, "fldl", Reg::RSP, round_trip);
        x87_round_trip_end(code, frame);
        if let Some(p) = seg {
            emit_seg(code, p);
        }
        super::encode::emit_fp_mem(code, "fstpt", base, disp);
        mirror_fp_dst(code, dst, dn, frame);
        return Ok(());
    }
    // Emit the segment override immediately before the store opcode, past any
    // value materialization / narrowing the branches do first.
    let push_seg = |code: &mut CodeBuf| {
        if let Some(p) = seg {
            emit_seg(code, p);
        }
    };
    let narrowed = |code: &mut CodeBuf, src: Reg, width: u32, a: u32| {
        let t = scratch(code, S1);
        super::encode::emit_movq_r_xmm(code, t, src);
        emit_narrow_store(code, frame, t, (base, disp), width, a);
    };
    if matches!(kind, StoreKind::F32) {
        let src = if value_is_f32 {
            dn
        } else {
            emit_cvtsd2ss(code, Reg(frame.fp_scratch[1]), dn);
            Reg(frame.fp_scratch[1])
        };
        match bound {
            Some(a) => narrowed(code, src, 4, a),
            None => {
                push_seg(code);
                emit_movss_mem_xmm(code, base, disp, src);
            }
        }
    } else {
        match bound {
            Some(a) => narrowed(code, dn, 8, a),
            None => {
                push_seg(code);
                emit_movsd_mem_xmm(code, base, disp, dn);
            }
        }
    }
    mirror_fp_dst(code, dst, dn, frame);
    Ok(())
}

/// Base register and displacement of a local slot. An over-aligned object
/// lives at `region_off` from the realigned rsp or the region base, at
/// `[rbp + align_region_off + region_off]` in the static 16-aligned
/// placement; any other slot at `[rbp + local_slot_off]` (C11 6.7.5).
pub(super) fn local_slot_base_disp(
    off: i64,
    func: &FunctionSsa,
    frame: Frame,
    abi: super::Abi,
) -> (Reg, i64) {
    if off < 0
        && (frame.align_region_off != 0 || frame.realign_align > 0)
        && let Some(region_off) = func
            .over_aligned
            .iter()
            .find(|m| m.slot == off)
            .map(|m| m.off)
    {
        if frame.align_region_off != 0 {
            frame.fp_addr64(frame.align_region_off + region_off)
        } else {
            (frame.region_base.map_or(Reg::RSP, Reg), region_off)
        }
    } else {
        frame.fp_addr64(local_slot_off(off, func, frame, abi))
    }
}

/// `Inst::LoadLocal`: the c5 slot offset folds into the load's
/// displacement with `disp`, so no `LocalAddr` is materialized.
pub(super) fn emit_load_local(
    code: &mut CodeBuf,
    dst: Place,
    off: i64,
    disp: i32,
    kind: LoadKind,
    keep_f32: bool,
    hi: bool,
    frame: Frame,
    func: &FunctionSsa,
    abi: super::Abi,
) -> Emit {
    let (base, bytes) = local_slot_base_disp(off, func, frame, abi);
    let Ok(disp) = i32::try_from(bytes + i64::from(disp)) else {
        return fail("LoadLocal: offset doesn't fit in disp32");
    };
    if is_fp_load(kind) {
        return emit_load_fp_mem(
            code,
            dst,
            kind,
            keep_f32,
            base,
            disp,
            None,
            frame,
            None,
            "LoadLocal",
        );
    }
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("LoadLocal: dst not int reg / spill");
    };
    emit_load_kind_mem(code, kind, rd, base, disp, None, hi);
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// The kinds that load through an xmm register.
pub(super) fn is_fp_load(kind: LoadKind) -> bool {
    matches!(
        kind,
        LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
    )
}

/// The kinds that store from an xmm register.
pub(super) fn is_fp_store(kind: StoreKind) -> bool {
    matches!(
        kind,
        StoreKind::F32
            | StoreKind::F64
            | StoreKind::F80
            | StoreKind::F128
            | StoreKind::V128
            | StoreKind::V256
            | StoreKind::V512
    )
}

/// Single-instruction rbp-relative store for `Inst::StoreLocal`.
/// Mirrors [`emit_load_local`]; the c5 store ops leave the
/// stored value in the accumulator, so the destination `Place`
/// receives a copy after the store lands.
pub(super) fn emit_store_local(
    code: &mut CodeBuf,
    dst: Place,
    _v: super::super::ir::ValueId,
    off: i64,
    disp: i32,
    value: u32,
    kind: StoreKind,
    alloc: &Allocation,
    frame: Frame,
    func: &FunctionSsa,
    abi: super::Abi,
) -> Emit {
    let (base, bytes) = local_slot_base_disp(off, func, frame, abi);
    let Ok(disp) = i32::try_from(bytes + i64::from(disp)) else {
        return fail("StoreLocal: offset doesn't fit in disp32");
    };
    let value_place = place_of(alloc, value);
    if is_fp_store(kind) {
        // Mirrors the `Store` FP path so a mem2reg-promoted slot
        // round-trips identically to the prior address-taken
        // `LocalAddr + Store` form.
        return emit_store_fp_mem(
            code,
            dst,
            value_place,
            func.is_f32(value),
            kind,
            base,
            disp,
            None,
            frame,
            None,
            "StoreLocal",
        );
    }
    // c5 spills an FP-typed accumulator through the store-local path, so an
    // FpReg value bridges through `movq r, xmm` into scratch 0.
    let rv = if let Place::FpReg(xr) = value_place {
        let t = scratch(code, S0);
        super::encode::emit_movq_r_xmm(code, t, Reg(xr));
        t
    } else {
        match materialize_int(code, value_place, S0, frame) {
            Some(r) => r,
            None => return fail("StoreLocal: value not int reg / spill"),
        }
    };
    // Store the low `kind`-width bytes; the accumulator below keeps
    // the full source value, matching the c5 rule that an
    // assignment expression yields the stored value before any
    // re-narrowing on read-back (C99 6.5.16p3).
    emit_store_kind_mem(code, kind, base, disp, rv, None);
    // Mirror the store value into the destination Place.
    mirror_int_dst(code, dst, rv, frame);
    Ok(())
}

/// Lower `Inst::LoadIndexed`: `dst = *(kind*)(base + index * scale)`.
/// Emitted as a single MOVSXD/MOV/MOVSX/MOVZX with SIB-byte
/// addressing (`[base + index * scale]`), or off the frame register
/// (`[rbp + index * scale + disp]`) for a frame object's address
/// `frame_base` resolves. F32 indexed loads aren't a shape the walker
/// produces today.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_load_indexed(
    code: &mut CodeBuf,
    dst: Place,
    base: u32,
    (index, ext): (u32, IndexExt),
    (scale, extra_disp): (u8, i32),
    kind: LoadKind,
    (hi, keep_f32): (bool, bool),
    alloc: &Allocation,
    frame: Frame,
    frame_base: Option<(Reg, i32)>,
) -> Emit {
    // A double: `vmovq` into the low lane, the rest of the register clear.
    if kind == LoadKind::F64 && scale == 8 && ext == IndexExt::None {
        let Some((rbase, rindex, disp)) = indexed_operands(
            code,
            (place_of(alloc, base), place_of(alloc, index)),
            frame,
            frame_base,
            extra_disp,
        ) else {
            return fail("LoadIndexed: base / index not int reg / spill");
        };
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("LoadIndexed: dst not fp reg / spill");
        };
        let at = super::asm::Concrete::Mem {
            base: rbase.0,
            index: Some(rindex.0),
            scale: 8,
            disp,
            size: crate::badc_codegen::ir::AsmRegSize::Quad,
        };
        let xmm = super::asm::Concrete::Reg {
            reg: super::asm::XMM_BASE + dd.0,
            size: crate::badc_codegen::ir::AsmRegSize::Quad,
        };
        super::intrinsic::encode_wide(code, "vmovq", &[at, xmm])?;
        mirror_fp_dst(code, dst, dd, frame);
        return Ok(());
    }
    // A single or double: `movss` / `movsd` off the SIB form, a single
    // widened where the value is carried as a double.
    if let LoadKind::F32 | LoadKind::F64 = kind
        && ext == IndexExt::None
        && scale == if kind == LoadKind::F32 { 4 } else { 8 }
    {
        let Some((rbase, rindex, disp)) = indexed_operands(
            code,
            (place_of(alloc, base), place_of(alloc, index)),
            frame,
            frame_base,
            extra_disp,
        ) else {
            return fail("LoadIndexed: base / index not int reg / spill");
        };
        let Some(dd) = fp_or_spill_dst(dst, frame) else {
            return fail("LoadIndexed: dst not fp reg / spill");
        };
        let single = kind == LoadKind::F32;
        super::encode::emit_fp_mov_sib(
            code,
            single,
            false,
            dd,
            (rbase, rindex, scale, disp),
            frame.wide_regs,
        );
        if single && !keep_f32 {
            emit_cvtss2sd(code, dd, dd);
        }
        fp_spill_dst_to_slot(code, dst, dd, frame);
        return Ok(());
    }
    if is_fp_load(kind) {
        return fail("LoadIndexed: FP not implemented");
    }
    // The SIB index is a 64-bit register; only the AArch64 pipeline
    // produces a widening index.
    if ext != IndexExt::None {
        return fail("LoadIndexed: widening index on x86_64");
    }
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
    let Some((rbase, rindex, disp)) = indexed_operands(
        code,
        (place_of(alloc, base), place_of(alloc, index)),
        frame,
        frame_base,
        extra_disp,
    ) else {
        return fail("LoadIndexed: base / index not int reg / spill");
    };
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("LoadIndexed: dst not int reg / spill");
    };
    let (mnem, widths) = match kind {
        LoadKind::I64 => (Mnem::Mov, (8, 8)),
        LoadKind::I32 if hi => (Mnem::Movsxd, (8, 4)),
        LoadKind::I32 | LoadKind::U32 => (Mnem::Mov, (4, 4)),
        LoadKind::I16 => (Mnem::Movsx, (8, 2)),
        LoadKind::U16 => (Mnem::Movzx, (8, 2)),
        LoadKind::I8 => (Mnem::Movsx, (8, 1)),
        LoadKind::U8 => (Mnem::Movzx, (8, 1)),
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
    super::encode::emit_load_sib_disp(code, mnem, widths, rd, (rbase, rindex, scale, disp));
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// The base and index registers and the displacement of an indexed access:
/// the frame register and the object's offset for a frame object's address,
/// else both operands, a spilled one loaded into a scratch of the site.
pub(super) fn indexed_operands(
    code: &mut CodeBuf,
    (base, index): (Place, Place),
    frame: Frame,
    frame_base: Option<(Reg, i32)>,
    extra_disp: i32,
) -> Option<(Reg, Reg, i32)> {
    match frame_base {
        Some((fb, disp)) => Some((
            fb,
            materialize_int(code, index, S0, frame)?,
            disp.checked_add(extra_disp)?,
        )),
        None => {
            let regs = materialize_int_operands_distinct(code, &[base, index], frame)?;
            Some((regs[0], regs[1], extra_disp))
        }
    }
}

/// Lower `Inst::StoreIndexed`: `*(kind*)(base + index * scale + disp) = value`.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_store_indexed(
    code: &mut CodeBuf,
    dst: Place,
    base: u32,
    (index, ext): (u32, IndexExt),
    (scale, extra_disp): (u8, i32),
    value: u32,
    kind: StoreKind,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    frame_base: Option<(Reg, i32)>,
) -> Emit {
    if ext != IndexExt::None {
        return fail("StoreIndexed: widening index on x86_64");
    }
    // A single or double through the SIB form of `movss` / `movsd`, a
    // value carried as a double narrowed first.
    if let StoreKind::F32 | StoreKind::F64 = kind
        && scale == if kind == StoreKind::F32 { 4 } else { 8 }
    {
        let Some((rbase, rindex, disp)) = indexed_operands(
            code,
            (place_of(alloc, base), place_of(alloc, index)),
            frame,
            frame_base,
            extra_disp,
        ) else {
            return fail("StoreIndexed: base / index not int reg / spill");
        };
        let Some(dn) = materialize_fp(
            code,
            place_of(alloc, value),
            Reg(frame.fp_scratch[0]),
            frame,
        ) else {
            return fail("StoreIndexed: value not fp reg / spill / int reg");
        };
        let single = kind == StoreKind::F32;
        let src = if single && !func.is_f32(value) {
            let narrow = Reg(frame.fp_scratch[1]);
            emit_cvtsd2ss(code, narrow, dn);
            narrow
        } else {
            dn
        };
        super::encode::emit_fp_mov_sib(
            code,
            single,
            true,
            src,
            (rbase, rindex, scale, disp),
            frame.wide_regs,
        );
        mirror_fp_dst(code, dst, dn, frame);
        return Ok(());
    }
    if is_fp_store(kind) {
        return fail("StoreIndexed: FP not implemented");
    }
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
    let value_place = place_of(alloc, value);
    let Some((rbase, rindex, disp)) = indexed_operands(
        code,
        (place_of(alloc, base), place_of(alloc, index)),
        frame,
        frame_base,
        extra_disp,
    ) else {
        return fail("StoreIndexed: base / index not int reg / spill");
    };
    // When both scratch registers hold the spilled base and index, the
    // effective address is precomputed into scratch 0 and scratch 1 receives
    // the value.
    let fp_value = matches!(value_place, Place::FpReg(_)) && matches!(kind, StoreKind::I64);
    let free = [S0, S1].into_iter().find(|&s| {
        let r = scratch_reg(code, s);
        r != rbase && r != rindex
    });
    let mut precomputed_addr: Option<Reg> = None;
    let rv = if fp_value {
        let Place::FpReg(xr) = value_place else {
            unreachable!()
        };
        let target = match free {
            Some(s) => scratch(code, s),
            None => {
                let a = scratch(code, S0);
                super::encode::emit_lea_sib_disp(code, a, (rbase, rindex, scale, disp));
                precomputed_addr = Some(a);
                scratch(code, S1)
            }
        };
        super::encode::emit_movq_r_xmm(code, target, Reg(xr));
        target
    } else if let Place::IntReg(r) = value_place {
        Reg(r)
    } else {
        match free {
            Some(s) => match materialize_int(code, value_place, s, frame) {
                Some(r) => r,
                None => return fail("StoreIndexed: value not int reg / spill"),
            },
            None => {
                let a = scratch(code, S0);
                super::encode::emit_lea_sib_disp(code, a, (rbase, rindex, scale, disp));
                precomputed_addr = Some(a);
                match materialize_int(code, value_place, S1, frame) {
                    Some(r) => r,
                    None => return fail("StoreIndexed: value not int reg / spill"),
                }
            }
        }
    };
    match precomputed_addr {
        Some(addr) => match kind {
            StoreKind::I64 => super::encode::emit_mov_mem_r(code, addr, 0, rv),
            StoreKind::I32 => super::encode::emit_mov_mem_r32(code, addr, 0, rv),
            StoreKind::I16 => super::encode::emit_mov_mem_r16(code, addr, 0, rv),
            StoreKind::I8 => super::encode::emit_mov_mem_r8(code, addr, 0, rv),
            StoreKind::F32
            | StoreKind::F64
            | StoreKind::F80
            | StoreKind::F128
            | StoreKind::V128
            | StoreKind::V256
            | StoreKind::V512 => unreachable!(),
        },
        None => {
            let width = match kind {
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
                | StoreKind::V512 => unreachable!(),
            };
            super::encode::emit_store_sib_disp(code, width, (rbase, rindex, scale, disp), rv);
        }
    }
    // c5 store-op leaves the value in the accumulator.
    mirror_int_dst(code, dst, rv, frame);
    Ok(())
}

/// A load the allocator fused into its block's `Bz` / `Bnz`
/// (`Allocation::branch_fused`): `cmp $0, mem` at the load's width, which
/// sets ZF as a test of the extended value would. The terminator branches
/// on it; no register is written.
pub(super) fn emit_zero_test_of_load(code: &mut CodeBuf, inst: &Inst, fcx: &FnCtx) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        ..
    } = *fcx;
    match inst {
        Inst::Load {
            addr, disp, kind, ..
        } => {
            let Some(base) = materialize_int(code, place_of(alloc, *addr), S0, frame) else {
                return fail("Load: addr Place not int reg / spill");
            };
            super::encode::emit_mi(code, Mnem::Cmp, kind.int_shape().0 as u8, base, *disp, 0);
        }
        Inst::SegLoad {
            addr, kind, seg, ..
        } => {
            let Some(base) = materialize_int(code, place_of(alloc, *addr), S0, frame) else {
                return fail("SegLoad: addr Place not int reg / spill");
            };
            if let Some(p) = seg_prefix(*seg) {
                emit_seg(code, p);
            }
            super::encode::emit_mi(code, Mnem::Cmp, kind.int_shape().0 as u8, base, 0, 0);
        }
        Inst::LoadLocal {
            off, disp, kind, ..
        } => {
            let (base, bytes) = local_slot_base_disp(*off, func, frame, abi);
            let Ok(disp) = i32::try_from(bytes + i64::from(*disp)) else {
                return fail("LoadLocal: offset doesn't fit in disp32");
            };
            super::encode::emit_mi(code, Mnem::Cmp, kind.int_shape().0 as u8, base, disp, 0);
        }
        Inst::LoadIndexed {
            base,
            index,
            scale,
            disp: inst_disp,
            kind,
            ..
        } => {
            let places = (place_of(alloc, *base), place_of(alloc, *index));
            let frame_base = super::inst::frame_object_base(fcx.func, *base, frame, fcx.abi);
            let Some((rbase, rindex, disp)) =
                indexed_operands(code, places, frame, frame_base, *inst_disp)
            else {
                return fail("LoadIndexed: base / index not int reg / spill");
            };
            let operand = (rbase, rindex, *scale, disp);
            super::encode::emit_mi_sib(code, Mnem::Cmp, kind.int_shape().0 as u8, operand, 0);
        }
        _ => return fail("zero test: not a load"),
    }
    Ok(())
}

/// The width and the immediate of a store the allocator marked in
/// `Allocation::imm_store`.
fn store_imm_operand(inst: &Inst, func: &FunctionSsa) -> Emit<(u8, i32)> {
    let (value, kind) = match inst {
        Inst::Store { value, kind, .. }
        | Inst::SegStore { value, kind, .. }
        | Inst::StoreLocal { value, kind, .. }
        | Inst::StoreIndexed { value, kind, .. } => (*value, *kind),
        _ => return fail("immediate store: not a store"),
    };
    let width: u8 = match kind {
        StoreKind::I8 => 1,
        StoreKind::I16 => 2,
        StoreKind::I32 | StoreKind::F32 => 4,
        StoreKind::I64 | StoreKind::F64 => 8,
        StoreKind::F80 | StoreKind::F128 | StoreKind::V128 | StoreKind::V256 | StoreKind::V512 => {
            return fail("immediate store: no immediate form at this width");
        }
    };
    let imm = match func.insts.get(value as usize) {
        Some(Inst::Imm(k)) if width < 8 => *k as i32,
        Some(Inst::Imm(k)) => match i32::try_from(*k) {
            Ok(k) => k,
            Err(_) => return fail("immediate store: quadword constant beyond imm32"),
        },
        _ => return fail("immediate store: value not an Imm"),
    };
    Ok((width, imm))
}

/// A store the allocator marked in `Allocation::imm_store`: `mov mem, imm`
/// of the constant's low bytes at the store's width. The `Imm` was never
/// materialized, and the store's own value is unread.
pub(super) fn emit_store_of_imm(
    code: &mut CodeBuf,
    inst: &Inst,
    func: &FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
) -> Emit {
    let (width, imm) = store_imm_operand(inst, func)?;
    match inst {
        Inst::Store {
            addr, disp, align, ..
        } => {
            let Some(base) = materialize_int(code, place_of(alloc, *addr), S0, frame) else {
                return fail("Store: addr Place not int reg / spill");
            };
            match narrow_bound(*align, abi) {
                Some(a) => emit_narrow_store_imm(code, imm, base, *disp, width as u32, a),
                None => super::encode::emit_mi(code, Mnem::Mov, width, base, *disp, imm),
            }
        }
        Inst::SegStore { addr, seg, .. } => {
            let Some(base) = materialize_int(code, place_of(alloc, *addr), S0, frame) else {
                return fail("SegStore: addr Place not int reg / spill");
            };
            if let Some(p) = seg_prefix(*seg) {
                emit_seg(code, p);
            }
            super::encode::emit_mi(code, Mnem::Mov, width, base, 0, imm);
        }
        Inst::StoreLocal { off, disp, .. } => {
            let (base, bytes) = local_slot_base_disp(*off, func, frame, abi);
            let Ok(disp) = i32::try_from(bytes + i64::from(*disp)) else {
                return fail("StoreLocal: offset doesn't fit in disp32");
            };
            super::encode::emit_mi(code, Mnem::Mov, width, base, disp, imm);
        }
        Inst::StoreIndexed {
            base,
            index,
            index_ext,
            scale,
            disp: inst_disp,
            ..
        } => {
            if *index_ext != IndexExt::None || *scale != width {
                return fail("StoreIndexed: index form doesn't match the access");
            }
            let places = (place_of(alloc, *base), place_of(alloc, *index));
            let frame_base = super::inst::frame_object_base(func, *base, frame, abi);
            let Some((rbase, rindex, disp)) =
                indexed_operands(code, places, frame, frame_base, *inst_disp)
            else {
                return fail("StoreIndexed: base / index not int reg / spill");
            };
            super::encode::emit_mi_sib(code, Mnem::Mov, width, (rbase, rindex, *scale, disp), imm);
        }
        _ => unreachable!(),
    }
    Ok(())
}

/// The `ImmData` an `abs_base` access names, through the copies a hoist or
/// a live-range split may have placed in front of it.
pub(super) fn abs_base_data(func: &FunctionSsa, mut v: u32) -> Option<u32> {
    for _ in 0..func.insts.len() {
        match func.insts.get(v as usize)? {
            Inst::ImmData(_) => return Some(v),
            Inst::Copy { value, .. } => v = *value,
            _ => return None,
        }
    }
    None
}

/// Lower an indexed access marked `abs_base`: the base's link-time address
/// is the displacement of `sym(,%index,scale)`, recorded in `refs` for the
/// writer's `R_X86_64_32S`. The allocator's fused forms apply as to the
/// register-based access: a zero test and an immediate store.
pub(super) fn emit_abs_indexed(
    code: &mut CodeBuf,
    refs: &mut Vec<super::AbsAddrRef>,
    inst: &Inst,
    v: u32,
    dst: Place,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func,
        alloc,
        frame,
        extern_data_names,
        ..
    } = *fcx;
    let (base, index, scale, disp, width) = match inst {
        Inst::LoadIndexed {
            base,
            index,
            index_ext: IndexExt::None,
            scale,
            disp,
            kind,
            ..
        } => (*base, *index, *scale, *disp, kind.int_shape().0),
        Inst::StoreIndexed {
            base,
            index,
            index_ext: IndexExt::None,
            scale,
            disp,
            kind,
            ..
        } => (
            *base,
            *index,
            *scale,
            *disp,
            kind.int_bytes().map_or(0, u32::from),
        ),
        _ => return fail("indexed access: absolute base on a widening index"),
    };
    if width == 0 || u32::from(scale) != width {
        return fail("indexed access: absolute base on a non-integer or rescaled access");
    }
    let Some(target) = abs_base_target(func, base, extern_data_names) else {
        return fail("indexed access: absolute base not a data address");
    };
    let Some(ri) = materialize_int(code, place_of(alloc, index), S0, frame) else {
        return fail("indexed access: index not int reg / spill");
    };
    let marked = |set: &[bool]| set.get(v as usize).copied().unwrap_or(false);
    let width = width as u8;
    let field = if marked(&alloc.selection.branch_fused) {
        super::encode::emit_mi_disp32(code, Mnem::Cmp, width, Disp32Mem::Index(ri, scale), 0)
    } else if marked(&alloc.folded.imm_store) {
        let (_, imm) = store_imm_operand(inst, func)?;
        super::encode::emit_mi_disp32(code, Mnem::Mov, width, Disp32Mem::Index(ri, scale), imm)
    } else {
        match inst {
            Inst::LoadIndexed { kind, .. } => {
                let Some(rd) = int_or_spill_dst(code, dst) else {
                    return fail("LoadIndexed: dst not int reg / spill");
                };
                let hi = !alloc.high_dead(v);
                let mem = Disp32Mem::Index(ri, scale);
                let field = super::encode::emit_load_disp32(code, *kind, rd, mem, hi);
                spill_dst_to_slot(code, dst, rd, frame);
                field
            }
            Inst::StoreIndexed { value, kind, .. } => {
                // Scratch 1 is free: the index took scratch 0 at most.
                let rv = match place_of(alloc, *value) {
                    Place::FpReg(x) if *kind == StoreKind::I64 => {
                        let t = scratch(code, S1);
                        super::encode::emit_movq_r_xmm(code, t, Reg(x));
                        t
                    }
                    p => match materialize_int(code, p, S1, frame) {
                        Some(r) => r,
                        None => return fail("StoreIndexed: value not int reg / spill"),
                    },
                };
                let mem = Disp32Mem::Index(ri, scale);
                let field = super::encode::emit_store_disp32(code, width, mem, rv);
                mirror_int_dst(code, dst, rv, frame);
                field
            }
            _ => unreachable!(),
        }
    };
    refs.push(super::AbsAddrRef {
        field_offset: field,
        target,
        addend: i64::from(disp),
        pc_rel: false,
    });
    Ok(())
}

/// Target symbol or data offset of an `abs_base` value.
pub(super) fn abs_base_target(
    func: &FunctionSsa,
    base: u32,
    extern_data_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
) -> Option<super::AbsAddrTarget> {
    let d = abs_base_data(func, base)?;
    match (extern_data_names.get(&d), &func.insts[d as usize]) {
        (Some(name), _) => Some(super::AbsAddrTarget::Extern(name.clone())),
        (None, Inst::ImmData(off)) => Some(super::AbsAddrTarget::Data(*off as u64)),
        (None, _) => None,
    }
}

/// Record the PC-relative fixup or external relocation for a `disp32(%rip)`
/// field at `field`, adjusting for any trailing immediate bytes emitted after
/// the displacement.
pub(super) fn record_pc_rel_fixup(
    code: &mut CodeBuf,
    data_fixups: &mut Vec<DataFixup>,
    abs_addr_refs: &mut Vec<super::AbsAddrRef>,
    field: usize,
    d: u32,
    total_disp: i32,
    fcx: &FnCtx,
) {
    let trailing = (code.len() - field - 4) as i64;
    if let Some(name) = fcx.extern_data_names.get(&d) {
        abs_addr_refs.push(super::AbsAddrRef {
            field_offset: field,
            target: super::AbsAddrTarget::Extern(name.clone()),
            addend: i64::from(total_disp) - 4 - trailing,
            pc_rel: true,
        });
        code.name_last(|| t::Operand::Name(name.clone()));
    } else if let Some(Inst::ImmData(off)) = fcx.func.insts.get(d as usize) {
        data_fixups.push(DataFixup {
            instr_offset: field,
            data_offset: *off as u64,
            addend: i64::from(total_disp) - trailing,
            part: AddrPart::Disp32,
        });
        code.name_last(|| t::Operand::Data(*off + i64::from(total_disp)));
    }
}

/// Lower an access marked `pc_rel`: `disp32(%rip)` names the object of its
/// `ImmData` (with optional segment override for `SegLoad`/`SegStore`),
/// recorded as an [`AddrPart::Disp32`] data fixup or a PC-relative external
/// relocation. The allocator's fused forms apply as to the register-based
/// access.
pub(super) fn emit_pc_rel(
    code: &mut CodeBuf,
    data_fixups: &mut Vec<DataFixup>,
    abs_addr_refs: &mut Vec<super::AbsAddrRef>,
    inst: &Inst,
    v: u32,
    dst: Place,
    fcx: &FnCtx,
) -> Emit {
    let FnCtx {
        func, alloc, frame, ..
    } = *fcx;
    let (addr, disp, seg) = match inst {
        Inst::Load { addr, disp, .. } | Inst::Store { addr, disp, .. } => {
            (*addr, *disp, AsmSeg::None)
        }
        Inst::SegLoad { addr, seg, .. } | Inst::SegStore { addr, seg, .. } => (*addr, 0, *seg),
        _ => unreachable!(),
    };
    let Some((d, total_disp)) =
        super::super::passes::index_fold::pc_rel_data(func, addr, i64::from(disp))
    else {
        return fail("pc_rel access: address not a data address");
    };
    if !matches!(func.insts.get(d as usize), Some(Inst::ImmData(_))) {
        return fail("pc_rel access: address not a data address");
    }
    let mut record = |code: &mut CodeBuf, field: usize| {
        record_pc_rel_fixup(code, data_fixups, abs_addr_refs, field, d, total_disp, fcx);
    };
    let push_seg = |code: &mut CodeBuf| {
        if let Some(p) = seg_prefix(seg) {
            emit_seg(code, p);
        }
    };
    let marked = |set: &[bool]| set.get(v as usize).copied().unwrap_or(false);
    if marked(&alloc.selection.branch_fused) {
        let (Inst::Load { kind, .. } | Inst::SegLoad { kind, .. }) = inst else {
            return fail("zero test: not a load");
        };
        let width = kind.int_shape().0 as u8;
        push_seg(code);
        let field = super::encode::emit_mi_disp32(code, Mnem::Cmp, width, Disp32Mem::Rip, 0);
        record(code, field);
        return Ok(());
    }
    if marked(&alloc.folded.imm_store) {
        let (width, imm) = store_imm_operand(inst, func)?;
        push_seg(code);
        let field = super::encode::emit_mi_disp32(code, Mnem::Mov, width, Disp32Mem::Rip, imm);
        record(code, field);
        return Ok(());
    }
    match inst {
        Inst::Load { kind, .. } | Inst::SegLoad { kind, .. }
            if matches!(kind, LoadKind::F32 | LoadKind::F64) =>
        {
            let Some(dd) = fp_or_spill_dst(dst, frame) else {
                return fail("Load: dst not fp reg / spill");
            };
            let single = *kind == LoadKind::F32;
            push_seg(code);
            let field = super::encode::emit_fp_mov_rip(
                code,
                if single { 0xF3 } else { 0xF2 },
                false,
                dd,
                frame.wide_regs,
            );
            record(code, field);
            if single && !func.is_f32(v) {
                emit_cvtss2sd(code, dd, dd);
            }
            fp_spill_dst_to_slot(code, dst, dd, frame);
        }
        Inst::Load { kind, .. } | Inst::SegLoad { kind, .. } => {
            let Some(rd) = int_or_spill_dst(code, dst) else {
                return fail("Load: dst not int reg / spill");
            };
            let hi = !alloc.high_dead(v);
            push_seg(code);
            let field = super::encode::emit_load_disp32(code, *kind, rd, Disp32Mem::Rip, hi);
            record(code, field);
            spill_dst_to_slot(code, dst, rd, frame);
        }
        Inst::Store { value, kind, .. } | Inst::SegStore { value, kind, .. }
            if matches!(kind, StoreKind::F32 | StoreKind::F64) =>
        {
            let Some(dn) = materialize_fp(
                code,
                place_of(alloc, *value),
                Reg(frame.fp_scratch[0]),
                frame,
            ) else {
                return fail("Store: value not fp reg / spill / int reg");
            };
            let single = *kind == StoreKind::F32;
            let src = if single && !func.is_f32(*value) {
                emit_cvtsd2ss(code, Reg(frame.fp_scratch[1]), dn);
                Reg(frame.fp_scratch[1])
            } else {
                dn
            };
            push_seg(code);
            let field = super::encode::emit_fp_mov_rip(
                code,
                if single { 0xF3 } else { 0xF2 },
                true,
                src,
                frame.wide_regs,
            );
            record(code, field);
            mirror_fp_dst(code, dst, dn, frame);
        }
        Inst::Store { value, kind, .. } | Inst::SegStore { value, kind, .. } => {
            let Some(rs) = materialize_int(code, place_of(alloc, *value), S1, frame) else {
                return fail("Store: value Place not int reg / spill");
            };
            let width = kind.int_bytes().unwrap_or(0);
            push_seg(code);
            let field = super::encode::emit_store_disp32(code, width, Disp32Mem::Rip, rs);
            record(code, field);
            mirror_int_dst(code, dst, rs, frame);
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(super) fn emit_load(
    code: &mut CodeBuf,
    dst: Place,
    addr: u32,
    disp: i32,
    kind: LoadKind,
    seg: Option<u8>,
    keep_f32: bool,
    hi: bool,
    alloc: &Allocation,
    frame: Frame,
    bound: Option<u32>,
) -> Emit {
    let addr_place = place_of(alloc, addr);
    // Spill-tolerant base materialization: load a spilled address
    // into scratch 0 first, write into rd next, then spill rd to its
    // slot if the allocator wants it parked there. Matches the
    // aarch64 module's primary-scratch shape.
    let Some(base) = materialize_int(code, addr_place, S0, frame) else {
        return fail("Load: addr Place not int reg / spill");
    };
    if is_fp_load(kind) {
        return emit_load_fp_mem(
            code, dst, kind, keep_f32, base, disp, seg, frame, bound, "Load",
        );
    }
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("Load: dst not int reg / spill");
    };
    match bound {
        Some(a) => {
            let acc = scratch(code, S1);
            emit_narrow_load(code, frame, acc, rd, (base, disp), kind, a);
        }
        None => emit_load_kind_mem(code, kind, rd, base, disp, seg, hi),
    }
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

pub(super) fn emit_store(
    code: &mut CodeBuf,
    dst: Place,
    _v: super::super::ir::ValueId,
    addr: u32,
    disp: i32,
    value: u32,
    kind: StoreKind,
    seg: Option<u8>,
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    bound: Option<u32>,
) -> Emit {
    let addr_place = place_of(alloc, addr);
    let value_place = place_of(alloc, value);
    // Scratch 0 for a spilled address, scratch 1 for a spilled value.
    let Some(base) = materialize_int(code, addr_place, S0, frame) else {
        return fail("Store: addr Place not int reg / spill");
    };
    if is_fp_store(kind) {
        return emit_store_fp_mem(
            code,
            dst,
            value_place,
            func.is_f32(value),
            kind,
            base,
            disp,
            seg,
            frame,
            bound,
            "Store",
        );
    }
    // A spilled value loads into scratch 1, which is never `base`.
    let Some(rs) = materialize_int(code, value_place, S1, frame) else {
        return fail("Store: value Place not int reg / spill");
    };
    match bound {
        Some(a) => emit_narrow_store(
            code,
            frame,
            rs,
            (base, disp),
            kind.int_bytes().map_or(0, u32::from),
            a,
        ),
        None => emit_store_kind_mem(code, kind, base, disp, rs, seg),
    }
    // Stored value also feeds dst when the allocator wants it
    // parked (Store ops leave the written value in the
    // accumulator per the c5 stack-machine semantics).
    match dst {
        Place::IntReg(r) if r != rs.0 => emit_mov_rr(code, Reg(r), rs),
        Place::Spill(_) => spill_dst_to_slot(code, dst, rs, frame),
        _ => {}
    }
    Ok(())
}

pub(super) fn emit_imm_data(
    code: &mut CodeBuf,
    dst: Place,
    offset: i64,
    data_fixups: &mut Vec<DataFixup>,
    frame: Frame,
) -> Emit {
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("ImmData: dst not int reg / spill");
    };
    let instr_offset = code.len();
    data_fixups.push(DataFixup {
        instr_offset,
        data_offset: offset as u64,
        addend: 0,
        part: AddrPart::Whole,
    });
    // `lea rd, [rip + 0]` placeholder; the writer patches the
    // disp32 once the data segment's runtime address is known.
    super::encode::emit_lea_r_rip32(code, rd, 0);
    code.name_last(|| t::Operand::Data(offset));
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

pub(super) fn emit_imm_code(
    code: &mut CodeBuf,
    dst: Place,
    target_ent_pc: usize,
    pending_func_fixups: &mut Vec<(usize, usize)>,
    frame: Frame,
) -> Emit {
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("ImmCode: dst not int reg / spill");
    };
    let instr_offset = code.len();
    pending_func_fixups.push((instr_offset, target_ent_pc));
    super::encode::emit_lea_r_rip32(code, rd, 0);
    code.name_last(|| t::Operand::Func(target_ent_pc));
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// `Inst::ImmExtCode`: `lea rd, [rip+disp32]` of a dynamically imported
/// function, resolved to the import's shared stub (the `jmp [GOT]` a call
/// reaches) by an `is_addr` PLT-call fixup; the disp32 sits three bytes
/// in.
pub(super) fn emit_imm_ext_code(
    code: &mut CodeBuf,
    dst: Place,
    binding_idx: i64,
    plt_call_fixups: &mut Vec<PltCallFixup>,
    imports: &super::ResolvedImports,
    frame: Frame,
) -> Emit {
    let Some(rd) = int_or_spill_dst(code, dst) else {
        return fail("ImmExtCode: dst not int reg / spill");
    };
    let Some(import_index) = imports.index_of_binding(binding_idx) else {
        return fail("ImmExtCode: binding index has no resolved import");
    };
    plt_call_fixups.push(PltCallFixup {
        instr_offset: code.len(),
        import_index,
        is_tail: false,
        is_addr: true,
    });
    super::encode::emit_lea_r_rip32(code, rd, 0);
    code.name_last(|| t::Operand::Import(import_index));
    spill_dst_to_slot(code, dst, rd, frame);
    Ok(())
}

/// One load / store pair of `width` bytes (8, 4, 2 or 1) moving
/// `[src + disp]` to `[dst + disp]` through `temp`.
pub(super) fn emit_copy_unit(
    code: &mut CodeBuf,
    width: u32,
    temp: Reg,
    src: Reg,
    dst: Reg,
    disp: i32,
) {
    emit_load_unit(code, width, temp, src, disp);
    emit_store_unit(code, width, dst, disp, temp);
}

/// The rsp displacement of the eight bytes an x87 conversion passes a value
/// through: keep slot [`super::keep::X87`] in a frame with no pointer or a
/// red zone, else a slot the conversion reserves, ended by
/// [`x87_round_trip_end`]. `lea` moves rsp and leaves the flags alone.
fn x87_round_trip(code: &mut CodeBuf, frame: Frame) -> i32 {
    if frame.red_zone || frame.omit_fp {
        return super::keep_slot(code, frame, super::keep::X87).1;
    }
    emit_lea_r_mem(code, Reg::RSP, Reg::RSP, -8);
    0
}

/// Release what [`x87_round_trip`] reserved.
fn x87_round_trip_end(code: &mut CodeBuf, frame: Frame) {
    if !frame.red_zone && !frame.omit_fp {
        emit_lea_r_mem(code, Reg::RSP, Reg::RSP, 8);
    }
}

/// Registers a lowering borrows at one site: the free ones of its
/// candidate list (`site_registers`) first, then ones holding a live
/// value, each pushed, or kept in keep slots in a frame with no pointer
/// ([`super::keep`]), and restored by [`Self::restore`]. No call
/// intervenes, so the transient stack misalignment is harmless.
pub(super) struct SiteRegs {
    free: Vec<u8>,
    held: Vec<u8>,
    next_free: usize,
    saved: Vec<Reg>,
    /// The first keep slot, in a frame with no pointer.
    keep: Option<i32>,
    frame: Frame,
}

impl SiteRegs {
    pub(super) fn new(
        alloc: &Allocation,
        v: super::super::ir::ValueId,
        candidates: &[u8],
        taken: &[u8],
        frame: Frame,
    ) -> Self {
        let (free, held) =
            super::ssa::emit_common::site_registers(alloc, v, candidates, taken, frame.fixed_regs);
        Self {
            free,
            held,
            next_free: 0,
            saved: Vec::new(),
            keep: frame.omit_fp.then_some(super::keep::SITE),
            frame,
        }
    }

    /// Keep borrowed registers from keep slot `k` on, past the slots
    /// another instance at the same site holds.
    pub(super) fn keeping_from(mut self, k: i32) -> Self {
        self.keep = self.keep.map(|_| k);
        self
    }

    /// The next free register, if any.
    pub(super) fn free(&mut self) -> Option<Reg> {
        let r = self.free.get(self.next_free).copied()?;
        self.next_free += 1;
        Some(Reg(r))
    }

    /// The next free register, else one pushed on the stack; none once the
    /// candidates are exhausted.
    pub(super) fn take(&mut self, code: &mut CodeBuf) -> Option<Reg> {
        if let Some(r) = self.free() {
            return Some(r);
        }
        let r = Reg(self.held.get(self.saved.len()).copied()?);
        match self.keep {
            Some(k) => {
                let k = k + self.saved.len() as i32;
                if k > super::keep::LAST {
                    return None;
                }
                let (base, disp) = super::keep_slot(code, self.frame, k);
                emit_mov_mem_r(code, base, disp, r);
            }
            None => emit_push_r(code, r),
        }
        self.saved.push(r);
        Some(r)
    }

    /// Restore the saved registers, the last saved first.
    pub(super) fn restore(&self, code: &mut CodeBuf) {
        for (i, &r) in self.saved.iter().enumerate().rev() {
            match self.keep {
                Some(k) => {
                    let (base, disp) = super::keep_slot(code, self.frame, k + i as i32);
                    emit_mov_r_mem(code, r, base, disp);
                }
                None => emit_pop_r(code, r),
            }
        }
    }

    /// Whether `r` is a pushed register, which the restore overwrites.
    pub(super) fn borrowed(&self, r: Reg) -> bool {
        self.saved.contains(&r)
    }

    /// The bytes the pushes moved rsp down by.
    pub(super) fn saved_bytes(&self) -> u32 {
        if self.keep.is_some() {
            return 0;
        }
        8 * self.saved.len() as u32
    }
}

/// Store the low `width` bytes (8, 4, 2 or 1) of `src` to
/// `[base + disp]`.
pub(super) fn emit_store_unit(code: &mut CodeBuf, width: u32, base: Reg, disp: i32, src: Reg) {
    match width {
        8 => emit_mov_mem_r(code, base, disp, src),
        4 => super::encode::emit_mov_mem_r32(code, base, disp, src),
        2 => super::encode::emit_mov_mem_r16(code, base, disp, src),
        _ => super::encode::emit_mov_mem_r8(code, base, disp, src),
    }
}

/// Zero-extending load of `width` bytes (8, 4, 2 or 1) from
/// `[base + disp]` into `dst`.
pub(super) fn emit_load_unit(code: &mut CodeBuf, width: u32, dst: Reg, base: Reg, disp: i32) {
    match width {
        8 => emit_mov_r_mem(code, dst, base, disp),
        4 => super::encode::emit_mov_r32_mem(code, dst, base, disp),
        2 => super::encode::emit_movzx_r_mem16(code, dst, base, disp),
        _ => super::encode::emit_movzx_r_mem8(code, dst, base, disp),
    }
}

/// Load `width` bytes at `[base + disp]` into `dst` with no access wider
/// than `align` proves at that address (`access_pieces`). `tmp` holds each
/// narrow piece and must differ from `base` and `dst`; it stays untouched
/// when one access suffices, the only case in which `dst` may alias
/// `base`.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_agg_load_int(
    code: &mut CodeBuf,
    dst: Reg,
    base: Reg,
    disp: i32,
    width: u32,
    align: u32,
    strict_align: bool,
    tmp: Reg,
) {
    let off = disp.max(0) as u32;
    for (i, (o, w)) in super::super::access_pieces(off, width, align, strict_align).enumerate() {
        let at = disp + (o - off) as i32;
        if i == 0 {
            emit_load_unit(code, w, dst, base, at);
            continue;
        }
        debug_assert!(dst.0 != base.0 && tmp.0 != base.0 && tmp.0 != dst.0);
        emit_load_unit(code, w, tmp, base, at);
        emit_shift_ri(code, Mnem::Shl, 8, tmp, ((o - off) * 8) as u8);
        emit_rr(code, Mnem::Or, 8, dst, tmp);
    }
}

/// [`emit_agg_load_int`] into an SSE register: `width` 8 for a `double` or
/// two `float`s, 4 for the lone `float` ending an aggregate. Below the
/// natural access the value composes in `tmp` and moves across with
/// `movq`; the second composition register is borrowed from the stack,
/// nothing between the push and the pop addressing rsp. `base` and `tmp`
/// are never `rax`.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_agg_load_sse(
    code: &mut CodeBuf,
    dst: Reg,
    base: Reg,
    disp: i32,
    width: u32,
    align: u32,
    strict_align: bool,
    tmp: Reg,
    frame: Frame,
) {
    if super::super::access_unit(disp.max(0) as u32, width, align, strict_align) == width {
        if width == 4 {
            super::encode::emit_movss_xmm_mem(code, dst, base, disp);
        } else {
            emit_movsd_xmm_mem(code, dst, base, disp);
        }
        return;
    }
    debug_assert!(base.0 != Reg::RAX.0 && tmp.0 != Reg::RAX.0);
    super::save_across(code, frame, Reg::RAX, super::keep::SSE_PART);
    emit_agg_load_int(code, tmp, base, disp, width, align, strict_align, Reg::RAX);
    super::encode::emit_movq_xmm_r(code, dst, tmp);
    super::restore_across(code, frame, Reg::RAX, super::keep::SSE_PART);
}

/// Load one SSE-bank register slot of an aggregate from `[base +
/// disp]`. A `Vector` slot is the whole 128 bits the System V SSE +
/// SSEUP pair occupies (psABI 3.2.3); `movups` carries no alignment
/// requirement, so it needs no narrowing. Any other class is the low
/// `width` bytes, the eightbyte or what of it the aggregate holds.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_agg_load_slot_sse(
    code: &mut CodeBuf,
    class: super::abi_classify::RegClass,
    dst: Reg,
    base: Reg,
    disp: i32,
    width: u32,
    align: u32,
    strict_align: bool,
    tmp: Reg,
    frame: Frame,
) {
    match class {
        super::abi_classify::RegClass::Vector => {
            super::encode::emit_movups_xmm_mem(code, dst, base, disp)
        }
        super::abi_classify::RegClass::Vector256 => {
            super::encode::emit_vmovups_ymm_mem(code, dst, base, disp)
        }
        _ => emit_agg_load_sse(
            code,
            dst,
            base,
            disp,
            width,
            align,
            strict_align,
            tmp,
            frame,
        ),
    }
}

/// The partner of [`emit_agg_load_slot_sse`]: store the slot back to
/// `[base + disp]`.
pub(super) fn emit_agg_store_slot_sse(
    code: &mut CodeBuf,
    class: super::abi_classify::RegClass,
    base: Reg,
    disp: i32,
    src: Reg,
) {
    match class {
        super::abi_classify::RegClass::Vector => {
            super::encode::emit_movups_mem_xmm(code, base, disp, src)
        }
        super::abi_classify::RegClass::Vector256 => {
            super::encode::emit_vmovups_mem_ymm(code, base, disp, src)
        }
        _ => emit_movsd_mem_xmm(code, base, disp, src),
    }
}

/// Alignment a scalar access must respect, or `None` when it may keep
/// its natural width: an access carries a bound only where the walker
/// proved one, and only `-mstrict-align` acts on it.
pub(super) fn narrow_bound(align: u8, abi: super::Abi) -> Option<u32> {
    crate::badc_codegen::ssa::selection::narrow_bound(align, abi.strict_align)
}

/// Register a narrowed scalar access borrows for its piece temp. Each
/// candidate is in the allocator's caller-saved bank, so it is pushed
/// and popped across the sequence; nothing in between addresses `rsp`.
/// Mirrors the reservation `emit_mcpy` makes.
fn narrow_borrow(avoid: &[u8]) -> Reg {
    for cand in [Reg::RAX, Reg::RCX, Reg::RDX, Reg::RSI, Reg::RDI] {
        if !avoid.contains(&cand.0) {
            return cand;
        }
    }
    unreachable!("narrow access: no free borrow register")
}

/// Compose `width` bytes at `[base + disp]`, whose address is proven
/// only `align`-aligned, into `acc`, which is not `base`.
#[allow(clippy::too_many_arguments)]
fn emit_narrow_compose(
    code: &mut CodeBuf,
    frame: Frame,
    acc: Reg,
    base: Reg,
    disp: i32,
    width: u32,
    align: u32,
    avoid: &[u8],
) {
    let mut blocked = alloc::vec![base.0, acc.0];
    blocked.extend_from_slice(avoid);
    let tmp = narrow_borrow(&blocked);
    super::save_across(code, frame, tmp, super::keep::NARROW);
    emit_agg_load_int(code, acc, base, disp, width, align, true, tmp);
    super::restore_across(code, frame, tmp, super::keep::NARROW);
}

/// Lower an integer load bounded by `align` into `rd`, composed in `acc`,
/// sign-extending the composed value when the kind is signed.
fn emit_narrow_load(
    code: &mut CodeBuf,
    frame: Frame,
    acc: Reg,
    rd: Reg,
    (base, disp): (Reg, i32),
    kind: LoadKind,
    align: u32,
) {
    let (width, signed) = kind.int_shape();
    emit_narrow_compose(code, frame, acc, base, disp, width, align, &[rd.0]);
    match (signed, width) {
        (true, 4) => super::encode::emit_movsxd_r_r(code, rd, acc),
        (true, 2) => super::encode::emit_movsx_r_r16(code, rd, acc),
        (true, 1) => super::encode::emit_movsx_r_r8(code, rd, acc),
        _ if rd.0 != acc.0 => emit_mov_rr(code, rd, acc),
        _ => {}
    }
}

/// Store companion to [`emit_narrow_load`]: write the low `width`
/// bytes of `rs` to `[base + disp]` in `align`-wide pieces.
fn emit_narrow_store(
    code: &mut CodeBuf,
    frame: Frame,
    rs: Reg,
    (base, disp): (Reg, i32),
    width: u32,
    align: u32,
) {
    let tmp = narrow_borrow(&[base.0, rs.0]);
    super::save_across(code, frame, tmp, super::keep::NARROW);
    let off = disp.max(0) as u32;
    for (i, (o, w)) in super::super::access_pieces(off, width, align, true).enumerate() {
        let at = disp + (o - off) as i32;
        let src = if i == 0 {
            rs
        } else {
            emit_mov_rr(code, tmp, rs);
            emit_shift_ri(code, Mnem::Shr, 8, tmp, ((o - off) * 8) as u8);
            tmp
        };
        emit_store_unit(code, w, base, at, src);
    }
    super::restore_across(code, frame, tmp, super::keep::NARROW);
}

/// [`emit_narrow_store`] of a constant, sign-extended from `imm`: each
/// piece stores its own bytes as an immediate, so no temp is borrowed.
fn emit_narrow_store_imm(
    code: &mut CodeBuf,
    imm: i32,
    base: Reg,
    disp: i32,
    width: u32,
    align: u32,
) {
    let off = disp.max(0) as u32;
    for (o, w) in super::super::access_pieces(off, width, align, true) {
        let at = disp + (o - off) as i32;
        let piece = (i64::from(imm) >> ((o - off) * 8)) as i32;
        super::encode::emit_mi(code, Mnem::Mov, w as u8, base, at, piece);
    }
}
