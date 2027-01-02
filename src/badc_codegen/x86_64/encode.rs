//! x86_64 instruction encoder + per-function lowering shell.
//!
//! Mirrors the structure of [`super::aarch64`]. Per-function code
//! generation routes through [`super::ssa::shadow::produce_ssa_funcs`]
//! + [`super::ssa::reg_alloc::allocate_in`] + `super::emit`; this
//! module owns the encoder catalog, the start-stub, the PLT
//! trampoline emit, and the post-pass fixup walks that the SSA emit
//! defers to.
//!
//! ## Always-on peepholes
//!
//! [`emit_mov_rr`] drops `mov rd, rd` instead of emitting it. Used
//! by the SSA emit, the start stub, and `emit_libc_call`-shaped
//! helpers where source and destination can coincide.
//!
//! [`emit_mov_r_imm64`] picks the smallest encoding for the
//! constant: `xor r32, r32` for zero, 5-byte `mov r32, imm32` for
//! 0..u32::MAX (which zero-extends to 64 per the SDM), 7-byte
//! `REX.W + C7 /0 id` for a negative value that sign-extends from 32
//! bits, 10-byte `REX.W + B8+rd io` otherwise.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::error::C5Error;
use super::super::program::Program;
use super::simd::SMnem;
use super::table::Mnem;
use super::text as t;
use super::{AddrPart, Build, GotFixup, NativeOptions};
use crate::badc_codegen::ssa::code_buf::CodeBuf;
use crate::badc_codegen::target::Target;

// ------------------------------------------------------------------
// Register encoding.
//
// x86_64 has 16 integer registers numbered 0..16. The low 3 bits go
// into ModR/M.reg / ModR/M.rm / SIB.index / SIB.base; the high bit
// goes into REX.R / REX.B / REX.X. The newtype lets the encoders
// pull both halves uniformly.
// ------------------------------------------------------------------

/// One of the 16 x86_64 GPRs. The byte holds the architectural
/// register number 0..15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reg(pub u8);

// Every register has its name, whether or not a lowering names it.
#[allow(dead_code)]
impl Reg {
    pub const RAX: Reg = Reg(0);
    pub const RCX: Reg = Reg(1);
    pub const RDX: Reg = Reg(2);
    pub const RBX: Reg = Reg(3);
    pub const RSP: Reg = Reg(4);
    pub const RBP: Reg = Reg(5);
    pub const RSI: Reg = Reg(6);
    pub const RDI: Reg = Reg(7);
    pub const R8: Reg = Reg(8);
    pub const R9: Reg = Reg(9);
    pub const R10: Reg = Reg(10);
    pub const R11: Reg = Reg(11);
    pub const R12: Reg = Reg(12);
    /// VM accumulator (callee-saved across libc calls).
    pub const R13: Reg = Reg(13);
    pub const R14: Reg = Reg(14);
    pub const R15: Reg = Reg(15);
    // XMM register names. The newtype `Reg` is reused for them
    // because every encoder we hit uses the same 4-bit reg field;
    // a separate `Xmm(u8)` would only duplicate `lo`/`high`. The
    // SSE2 emitters above assert their args by intent (their
    // opcodes are unique), so the GPR/XMM mix-up class of bug is
    // mostly caught by reading the call sites.
    pub const XMM0: Reg = Reg(0);
    pub const XMM1: Reg = Reg(1);

    /// Low 3 bits -- the field encoded in ModR/M / SIB.
    pub fn lo(self) -> u8 {
        self.0 & 7
    }

    /// True if the register is one of R8..R15. The high bit is
    /// encoded in REX.R / REX.B / REX.X.
    pub fn high(self) -> bool {
        self.0 >= 8
    }
}

/// A register as a table-encoder operand.
fn rw(r: Reg, width: u8) -> super::table::Opnd {
    super::table::Opnd::Reg { num: r.0, width }
}

/// An xmm register as a SIMD-catalog operand.
fn vx(r: Reg) -> super::asm::Concrete {
    super::asm::Concrete::Reg {
        reg: super::asm::XMM_BASE + r.0,
        size: crate::badc_codegen::ir::AsmRegSize::Quad,
    }
}

/// A ymm register as a SIMD-catalog operand.
fn vy(r: Reg) -> super::asm::Concrete {
    super::asm::Concrete::Reg {
        reg: super::asm::YMM_BASE + r.0,
        size: crate::badc_codegen::ir::AsmRegSize::Quad,
    }
}

/// A 64- or 32-bit general register as a SIMD-catalog operand.
fn vg(r: Reg, w64: bool) -> super::asm::Concrete {
    use crate::badc_codegen::ir::AsmRegSize;
    super::asm::Concrete::Reg {
        reg: r.0,
        size: if w64 {
            AsmRegSize::Quad
        } else {
            AsmRegSize::Long
        },
    }
}

/// A 64-bit general register as a SIMD-catalog operand.
fn vq(r: Reg) -> super::asm::Concrete {
    super::asm::Concrete::Reg {
        reg: r.0,
        size: crate::badc_codegen::ir::AsmRegSize::Quad,
    }
}

/// `[base + disp]` as a SIMD-catalog operand.
fn vm(base: Reg, disp: i32) -> super::asm::Concrete {
    super::asm::Concrete::Mem {
        base: base.0,
        index: None,
        scale: 1,
        disp,
        size: crate::badc_codegen::ir::AsmRegSize::Quad,
    }
}

/// An imm8 as a SIMD-catalog operand.
/// `m` as the function being emitted encodes it ([`CodeBuf::vex`]).
fn sse(code: &CodeBuf, m: SMnem) -> SMnem {
    use SMnem::*;
    if !code.vex {
        return m;
    }
    match m {
        Movss => Vmovss,
        Movsd => Vmovsd,
        Movups => Vmovups,
        Movq => Vmovq,
        Ucomiss => Vucomiss,
        Ucomisd => Vucomisd,
        Comiss => Vcomiss,
        Comisd => Vcomisd,
        Cvttss2si => Vcvttss2si,
        Cvttsd2si => Vcvttsd2si,
        Cvtsi2ss => Vcvtsi2ss,
        Cvtsi2sd => Vcvtsi2sd,
        Cvtss2sd => Vcvtss2sd,
        Cvtsd2ss => Vcvtsd2ss,
        Xorps => Vxorps,
        Xorpd => Vxorpd,
        m => unreachable!("ICE: `{}` without its VEX form", m.name()),
    }
}

fn vi(imm: u8) -> super::asm::Concrete {
    super::asm::Concrete::Imm(imm.into())
}

/// A `[base + disp]` memory reference of the given width, as a table operand.
fn mw(base: Reg, disp: i32, width: u8) -> super::table::Opnd {
    super::table::Opnd::Mem {
        base: base.0,
        index: None,
        scale: 1,
        disp,
        width,
    }
}

/// A `[base + index * scale]` (SIB) memory reference of the given width.
fn msib(base: Reg, index: Reg, scale: u8, width: u8) -> super::table::Opnd {
    super::table::Opnd::Mem {
        base: base.0,
        index: Some(index.0),
        scale,
        disp: 0,
        width,
    }
}

/// A `disp32(,%index,scale)` reference of the given width: no base
/// register, the displacement a link-time address.
fn mindex(index: Reg, scale: u8, width: u8) -> super::table::Opnd {
    super::table::Opnd::IndexMem {
        index: index.0,
        scale,
        disp: 0,
        width,
    }
}

/// A memory operand with no base register, ending in a 32-bit displacement
/// the writer patches: `disp32(,%index,scale)` or `disp32(%rip)`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Disp32Mem {
    Index(Reg, u8),
    Rip,
}

impl Disp32Mem {
    fn opnd(self, width: u8) -> super::table::Opnd {
        match self {
            Disp32Mem::Index(index, scale) => mindex(index, scale, width),
            Disp32Mem::Rip => super::table::Opnd::RipRel { disp: 0, width },
        }
    }
}

/// Load of `kind` from `mem` into `dst`, extended as the SIB loads extend
/// (`I32` only when `hi`); returns the displacement's offset.
pub(crate) fn emit_load_disp32(
    code: &mut CodeBuf,
    kind: crate::badc_codegen::ir::LoadKind,
    dst: Reg,
    mem: Disp32Mem,
    hi: bool,
) -> usize {
    use crate::badc_codegen::ir::LoadKind;
    let (mnem, width_override, dst_width, width) = match kind {
        LoadKind::I64 => (Mnem::Mov, Some(8), 8, 8),
        LoadKind::I32 if hi => (Mnem::Movsxd, None, 8, 4),
        LoadKind::I32 | LoadKind::U32 => (Mnem::Mov, Some(4), 4, 4),
        LoadKind::I16 => (Mnem::Movsx, None, 8, 2),
        LoadKind::U16 => (Mnem::Movzx, None, 8, 2),
        LoadKind::I8 => (Mnem::Movsx, None, 8, 1),
        LoadKind::U8 => (Mnem::Movzx, None, 8, 1),
        LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            unreachable!("disp32 load of a floating kind")
        }
    };
    super::table::encode_into_disp32(
        code,
        mnem,
        width_override,
        &[rw(dst, dst_width), mem.opnd(width)],
    )
}

/// Store of the low `width` bytes of `src` to `mem`; returns the offset of
/// the displacement field.
pub(crate) fn emit_store_disp32(code: &mut CodeBuf, width: u8, mem: Disp32Mem, src: Reg) -> usize {
    super::table::encode_into_disp32(
        code,
        Mnem::Mov,
        Some(width),
        &[mem.opnd(width), rw(src, width)],
    )
}

/// `op mem, imm`: [`emit_mi`] with no base register; returns the offset of
/// the displacement field.
pub(crate) fn emit_mi_disp32(
    code: &mut CodeBuf,
    mnem: Mnem,
    width: u8,
    mem: Disp32Mem,
    imm: i32,
) -> usize {
    super::table::encode_into_disp32(
        code,
        mnem,
        Some(width),
        &[mem.opnd(width), super::table::Opnd::Imm(imm as i64)],
    )
}

/// `op mem, reg`: [`emit_mr`] with no base register; returns the offset of
/// the displacement field.
pub(crate) fn emit_mr_disp32(
    code: &mut CodeBuf,
    mnem: Mnem,
    width: u8,
    mem: Disp32Mem,
    reg: Reg,
) -> usize {
    super::table::encode_into_disp32(
        code,
        mnem,
        Some(width),
        &[
            mem.opnd(width),
            super::table::Opnd::Reg { num: reg.0, width },
        ],
    )
}

/// `movss` (`F3`) or `movsd` (`F2`) between `xmm` and `disp32(%rip)`:
/// `0F 10` loads, `0F 11` stores; with `vex`, `vmovss` / `vmovsd`. Returns
/// the offset of the displacement.
pub(crate) fn emit_fp_mov_rip(code: &mut CodeBuf, prefix: u8, store: bool, xmm: Reg) -> usize {
    let at = code.len();
    let m = if prefix == 0xF3 {
        SMnem::Movss
    } else {
        SMnem::Movsd
    };
    let m = sse(code, m);
    let rip = Mem::Rip.operand();
    let ops = if store {
        [rip, vx(xmm)]
    } else {
        [vx(xmm), rip]
    };
    super::simd::encode_into(code, m, &ops);
    let field = code.len() - 4;
    code.describe(at, || {
        let m = m.name();
        if store {
            t::Text::with(
                &format!("{m} {}, ", t::xmm(xmm.0)),
                t::Operand::PcRel {
                    field: (field - at) as u8,
                    width: 4,
                },
                &String::from("(%rip)"),
            )
        } else {
            t::Text::with(
                &format!("{m} "),
                t::Operand::PcRel {
                    field: (field - at) as u8,
                    width: 4,
                },
                &format!("(%rip), {}", t::xmm(xmm.0)),
            )
        }
    });
    field
}

/// `[U]COMISS` / `[U]COMISD lhs, [rip + disp32]`: `0F 2E`, or `0F 2F` for
/// the signaling form, `66`-prefixed for a double. Returns the
/// displacement's offset.
pub(crate) fn emit_comis_rip(code: &mut CodeBuf, double: bool, signals: bool, lhs: Reg) -> usize {
    let at = code.len();
    let m = match (signals, double) {
        (false, false) => SMnem::Ucomiss,
        (false, true) => SMnem::Ucomisd,
        (true, false) => SMnem::Comiss,
        (true, true) => SMnem::Comisd,
    };
    let m = sse(code, m);
    super::simd::encode_into(code, m, &[vx(lhs), Mem::Rip.operand()]);
    let field = code.len() - 4;
    code.describe(at, || {
        t::Text::with(
            &format!("{} ", m.name()),
            t::Operand::PcRel {
                field: (field - at) as u8,
                width: 4,
            },
            &format!("(%rip), {}", t::xmm(lhs.0)),
        )
    });
    field
}

/// `VANDPD` (`0x54`) or `VXORPD` (`0x57`) `dst, src, [rip + disp32]`:
/// `VEX.128.66.0F op /r`. Returns the displacement's offset.
pub(crate) fn emit_vex_pd_logic_rip(code: &mut CodeBuf, m: SMnem, dst: Reg, src: Reg) -> usize {
    let at = code.len();
    super::simd::encode_into(code, m, &[vx(dst), vx(src), Mem::Rip.operand()]);
    let field = code.len() - 4;
    code.describe(at, || {
        t::Text::with(
            &format!("{} ", m.name()),
            t::Operand::PcRel {
                field: (field - at) as u8,
                width: 4,
            },
            &format!("(%rip), {}, {}", t::xmm(src.0), t::xmm(dst.0)),
        )
    });
    field
}

fn emit_byte(code: &mut Vec<u8>, b: u8) {
    code.push(b);
}

/// Append a slice of bytes to the code buffer.
fn emit_bytes(code: &mut Vec<u8>, bs: &[u8]) {
    code.extend_from_slice(bs);
}

// ------------------------------------------------------------------
// Instruction encoders.
//
// Each `emit_*` writes the instruction's bytes into `code`. Names
// match Intel mnemonics. Cross-checked against `clang -c` +
// `objdump -d` on x86_64 -- if you change a constant, run that trip
// and confirm.
// ------------------------------------------------------------------

/// `MOV r64, r64` -- register-to-register move.
/// Encoding: `REX.W + 89 /r` with ModR/M.reg = src, r/m = dst.
///
/// Skips emission entirely when `dst == src`: the move would be a
/// no-op but cost 3 bytes of code. The lowering pass calls this on
/// dynamically-chosen register pairs (e.g. moving a popped pool
/// register into r13), so guarding here catches every emit site
/// without the lowering having to spell out the check.
pub fn emit_mov_rr(code: &mut CodeBuf, dst: Reg, src: Reg) {
    if dst == src {
        return;
    }
    if dst != Reg::RSP && src != Reg::RSP && code.has_reg_copy(dst.0, src.0) {
        return;
    }
    let before = code.len();
    emit_rr(code, Mnem::Mov, 8, dst, src);
    if dst != Reg::RSP && src != Reg::RSP {
        code.record_reg_copy(before, dst.0, src.0);
    } else {
        code.clear_reg_copies();
    }
}

/// `mov r32, r32`: the 32-bit write zero-extends, so this is
/// `dst = src & 0xffffffff` with no scratch.
pub(crate) fn emit_mov_r32_r32(code: &mut CodeBuf, dst: Reg, src: Reg) {
    emit_rr(code, Mnem::Mov, 4, dst, src);
}

/// Extend a libc return value sitting in `RAX` to fill the
/// full 64-bit register, per `ext`. msvcrt's int-typed returns
/// (atoi, fclose, isatty, ...) leave the upper 32 bits undefined,
/// so callers that consume the result through c5's 64-bit
/// accumulator need this before reading.
pub(crate) fn emit_extend_rax_for_return(code: &mut CodeBuf, ext: super::ReturnExt) {
    use super::ReturnExt;
    let (mnem, from) = match ext {
        ReturnExt::None => return,
        ReturnExt::Sign32 => (Mnem::Movsxd, 4),
        ReturnExt::Zero32 => return emit_rr(code, Mnem::Mov, 4, Reg::RAX, Reg::RAX),
        ReturnExt::Sign16 => (Mnem::Movsx, 2),
        ReturnExt::Zero16 => (Mnem::Movzx, 2),
        ReturnExt::Sign8 => (Mnem::Movsx, 1),
        ReturnExt::Zero8 => (Mnem::Movzx, 1),
    };
    super::table::encode_into(code, mnem, None, &[rw(Reg::RAX, 8), rw(Reg::RAX, from)]);
}

/// Whether [`emit_mov_r_imm64`] takes the 10-byte `movabs` for `imm`:
/// neither a `u32` nor an `i32`.
pub(crate) fn imm_needs_movabs(imm: i64) -> bool {
    u32::try_from(imm).is_err() && i32::try_from(imm).is_err()
}

/// `dst = imm` in the shortest form: `xor` for zero, the zero-extending
/// 32-bit `mov` for a `u32`, the sign-extending 64-bit one for an `i32`,
/// else `movabs`.
pub(crate) fn emit_mov_r_imm64(code: &mut CodeBuf, dst: Reg, imm: i64) {
    let imm_op = super::table::Opnd::Imm(imm);
    if imm == 0 {
        emit_zero_r(code, dst);
    } else if u32::try_from(imm).is_ok() {
        super::table::encode_into(code, Mnem::Mov, Some(4), &[rw(dst, 4), imm_op]);
    } else if !imm_needs_movabs(imm) {
        super::table::encode_into(code, Mnem::Mov, Some(8), &[rw(dst, 8), imm_op]);
    } else {
        super::table::encode_into(code, Mnem::Movabs, Some(8), &[rw(dst, 8), imm_op]);
    }
}

/// `XOR r32, r32`: zero the full register, the 32-bit write clearing the
/// upper half. Writes the flags.
pub(crate) fn emit_zero_r(code: &mut CodeBuf, dst: Reg) {
    emit_rr(code, Mnem::Xor, 4, dst, dst);
}

/// `PUSH r64`.
pub(crate) fn emit_push_r(code: &mut CodeBuf, r: Reg) {
    super::table::encode_into(code, Mnem::Push, Some(8), &[rw(r, 8)]);
}

/// `POP r64`.
pub(crate) fn emit_pop_r(code: &mut CodeBuf, r: Reg) {
    super::table::encode_into(code, Mnem::Pop, Some(8), &[rw(r, 8)]);
}

/// `NOP`: `90`.
pub(crate) fn emit_nop(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Nop, None, &[]);
}

/// The `len`-byte no-op of [`crate::badc_codegen::asm::X86_NOPS`].
pub(crate) fn emit_long_nop(code: &mut CodeBuf, len: usize) {
    const TEXT: [&str; 11] = [
        "nop",
        "nop",
        "nopl (%rax)",
        "nopl (%rax)",
        "nopl (%rax,%rax)",
        "nopw (%rax,%rax)",
        "nopl (%rax)",
        "nopl (%rax,%rax)",
        "nopw (%rax,%rax)",
        "nopw %cs:(%rax,%rax)",
        "nopw %cs:(%rax,%rax)",
    ];
    let at = code.len();
    emit_bytes(code, crate::badc_codegen::asm::X86_NOPS[len - 1]);
    code.describe(at, || String::from(TEXT[len - 1]));
}

/// Fill `n` bytes with the multi-byte NOPs of `X86_NOPS`, the longest form
/// first.
pub(crate) fn emit_nop_fill(code: &mut CodeBuf, mut n: usize) {
    while n > 0 {
        let k = n.min(crate::badc_codegen::asm::X86_NOPS.len());
        emit_long_nop(code, k);
        n -= k;
    }
}

/// `UD2`: `0F 0B`, an undefined opcode that raises #UD.
pub(crate) fn emit_ud2(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Ud2, None, &[]);
}

/// `RDTSC`: `0F 31`, the time-stamp counter into edx:eax.
pub(crate) fn emit_rdtsc(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Rdtsc, None, &[]);
}

/// `PAUSE`: `F3 90`, the spin-loop hint.
pub(crate) fn emit_pause(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Pause, None, &[]);
}

/// `LFENCE`: `0F AE E8`.
pub(crate) fn emit_lfence(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Lfence, None, &[]);
}

/// `MFENCE`: `0F AE F0`.
pub(crate) fn emit_mfence(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Mfence, None, &[]);
}

/// `RET`. The near-return form, no operand.
pub(crate) fn emit_ret(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Ret, None, &[]);
}

/// `MOV r64, [base + disp]` -- 64-bit memory load.
/// Encoding: `REX.W + 8B /r` with the addressing form chosen by
/// `disp`'s magnitude. Handles `[rsp + disp]` (which always needs a
/// SIB byte) and `[rbp + disp]` (which always needs `mod >= 01`).
pub fn emit_mov_r_mem(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(code, Mnem::Mov, Some(8), &[rw(dst, 8), mw(base, disp, 8)]);
}

/// `MOV [base + disp], r64` -- 64-bit memory store.
/// Encoding: `REX.W + 89 /r`.
pub(crate) fn emit_mov_mem_r(code: &mut CodeBuf, base: Reg, disp: i32, src: Reg) {
    super::table::encode_into(code, Mnem::Mov, Some(8), &[mw(base, disp, 8), rw(src, 8)]);
}

/// `MOV [base + disp], r16` -- 16-bit store of the low half-word of `src`.
pub(crate) fn emit_mov_mem_r16(code: &mut CodeBuf, base: Reg, disp: i32, src: Reg) {
    super::table::encode_into(code, Mnem::Mov, Some(2), &[mw(base, disp, 2), rw(src, 2)]);
}

/// `MOV [base + disp], r8` -- 8-bit store of the low byte of `src`.
pub(crate) fn emit_mov_mem_r8(code: &mut CodeBuf, base: Reg, disp: i32, src: Reg) {
    super::table::encode_into(code, Mnem::Mov, Some(1), &[mw(base, disp, 1), rw(src, 1)]);
}

/// `MOVSXD r64, [base + disp]` -- 32-bit load sign-extended into a
/// 64-bit destination. Encoding: `REX.W + 63 /r`. Used by [`LoadKind::I32`](crate::badc_codegen::ir::LoadKind::I32)
/// for signed `int` lvalue reads -- C signed semantics require the
/// high bit of the 4-byte slot to propagate.
pub(crate) fn emit_movsxd_r_mem(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(code, Mnem::Movsxd, None, &[rw(dst, 8), mw(base, disp, 4)]);
}

/// `MOV r32, [base + disp]` -- 32-bit load. The CPU implicitly
/// zero-extends every write to a 32-bit GPR into the full 64-bit
/// register, so this doubles as a zero-extending u32 load. Used by
/// [`LoadKind::U32`](crate::badc_codegen::ir::LoadKind::U32) for `unsigned int` lvalue reads. Encoding: no REX.W,
/// just `8B /r` (with REX only if any operand needs the high bank).
pub(crate) fn emit_mov_r32_mem(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(code, Mnem::Mov, Some(4), &[rw(dst, 4), mw(base, disp, 4)]);
}

/// `MOV [base + disp], r32` -- 32-bit memory store of the low half
/// of `src`. Encoding: no REX.W, just `89 /r` (with REX only if any
/// operand register needs the high bank). Companion to
/// [`emit_movsxd_r_mem`] for the `StoreKind::I32` lowering.
pub(crate) fn emit_mov_mem_r32(code: &mut CodeBuf, base: Reg, disp: i32, src: Reg) {
    super::table::encode_into(code, Mnem::Mov, Some(4), &[mw(base, disp, 4), rw(src, 4)]);
}

/// `MOV DWORD PTR [base + disp], imm32` -- 32-bit immediate store.
/// Encoding: `C7 /0 id` (with REX only when `base` needs the high
/// bank). Used to initialize the System V `__va_list_tag`
/// `gp_offset` / `fp_offset` (4-byte each) in `va_start`.
pub(crate) fn emit_mov_mem32_imm32(code: &mut CodeBuf, base: Reg, disp: i32, imm: i32) {
    super::table::encode_into(
        code,
        Mnem::Mov,
        Some(4),
        &[mw(base, disp, 4), super::table::Opnd::Imm(imm as i64)],
    );
}

/// `op [base + disp], imm` -- a memory-immediate ALU operation. The catalog
/// selects the shortest form (the `83` imm8 group when the value fits a signed
/// byte, else `81`).
pub(crate) fn emit_mi(code: &mut CodeBuf, mnem: Mnem, width: u8, base: Reg, disp: i32, imm: i32) {
    super::table::encode_into(
        code,
        mnem,
        Some(width),
        &[mw(base, disp, width), super::table::Opnd::Imm(imm as i64)],
    );
}

/// `op [base + disp], reg` -- a memory-destination ALU operation reading a
/// register of the operand's width.
pub(crate) fn emit_mr(code: &mut CodeBuf, mnem: Mnem, width: u8, base: Reg, disp: i32, reg: Reg) {
    super::table::encode_into(
        code,
        mnem,
        Some(width),
        &[
            mw(base, disp, width),
            super::table::Opnd::Reg { num: reg.0, width },
        ],
    );
}

/// `op [base + index * scale], imm`: [`emit_mi`] over an indexed operand.
pub(crate) fn emit_mi_sib(
    code: &mut CodeBuf,
    mnem: Mnem,
    width: u8,
    (base, index, scale, disp): (Reg, Reg, u8, i32),
    imm: i32,
) {
    let mem = super::table::Opnd::Mem {
        base: base.0,
        index: Some(index.0),
        scale,
        disp,
        width,
    };
    super::table::encode_into(
        code,
        mnem,
        Some(width),
        &[mem, super::table::Opnd::Imm(imm as i64)],
    );
}

/// `op [base + index * scale], reg`: [`emit_mr`] over an indexed operand.
pub(crate) fn emit_mr_sib(
    code: &mut CodeBuf,
    mnem: Mnem,
    width: u8,
    (base, index, scale, disp): (Reg, Reg, u8, i32),
    reg: Reg,
) {
    let mem = super::table::Opnd::Mem {
        base: base.0,
        index: Some(index.0),
        scale,
        disp,
        width,
    };
    super::table::encode_into(
        code,
        mnem,
        Some(width),
        &[mem, super::table::Opnd::Reg { num: reg.0, width }],
    );
}

/// `MOVSX r64, [base + disp]` (16-bit memory source) -- 16-bit load
/// sign-extended into a 64-bit register. Used by [`LoadKind::I16`](crate::badc_codegen::ir::LoadKind::I16) for
/// `short` lvalue reads. Encoding: `REX.W + 0F BF /r`.
pub(crate) fn emit_movsx_r_mem16(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(code, Mnem::Movsx, None, &[rw(dst, 8), mw(base, disp, 2)]);
}

/// `MOVZX r64, [base + disp]` (16-bit memory source) -- 16-bit load
/// zero-extended into a 64-bit register. Used by [`LoadKind::U16`](crate::badc_codegen::ir::LoadKind::U16) for
/// `unsigned short` / `u16` lvalue reads. Encoding: `REX.W + 0F B7 /r`.
pub(crate) fn emit_movzx_r_mem16(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(code, Mnem::Movzx, None, &[rw(dst, 8), mw(base, disp, 2)]);
}

/// `LEA r64, [base + disp]` -- compute effective address.
/// Encoding: `REX.W + 8D /r`.
pub fn emit_lea_r_mem(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    emit_lea_r_mem_w(code, 8, dst, base, disp);
}

/// `LEA r32/r64, [base + disp]` at `width` (4 or 8).
pub(crate) fn emit_lea_r_mem_w(code: &mut CodeBuf, width: u8, dst: Reg, base: Reg, disp: i32) {
    if disp == 0 && width == 8 && dst != Reg::RSP && base != Reg::RSP {
        return emit_mov_rr(code, dst, base);
    }
    super::table::encode_into(
        code,
        Mnem::Lea,
        Some(width),
        &[rw(dst, width), mw(base, disp, width)],
    );
}

/// `LEA r64, disp32(%rip)`, 7 bytes with the field at 3. The writer
/// patches `disp32` after layout to point at a data-segment address or
/// another function inside the code blob.
pub(crate) fn emit_lea_r_rip32(code: &mut CodeBuf, dst: Reg, disp32: i32) {
    let mem = super::table::Opnd::RipRel {
        disp: disp32,
        width: 8,
    };
    super::table::encode_into_disp32(code, Mnem::Lea, Some(8), &[rw(dst, 8), mem]);
}

/// Byte length of [`emit_lea_r_rip32`]. The writer needs this to
/// compute the RIP that the disp32 is measured from (i.e. the byte
/// just after the lea, which is `instr_offset + LEA_RIP32_LEN`).
pub const LEA_RIP32_LEN: usize = 7;

/// `CALL rel32`. The 5-byte direct-call form. `rel32` is a signed
/// 32-bit displacement from the byte *after* the instruction.
pub fn emit_call_rel32(code: &mut CodeBuf, rel32: i32) {
    emit_rel(code, Mnem::Call, false, rel32);
}

/// The direct branch `m` (`jmp`, `jcc`, `call`, `xbegin`) with displacement
/// `rel`, in its rel8 form when `short`, else its rel32 one.
pub(crate) fn emit_rel(code: &mut CodeBuf, m: Mnem, short: bool, rel: i32) {
    let at = code.len();
    let op = super::table::rel_opcode(m, short).expect("a direct-branch form");
    let (field, width) = (op.as_slice().len() as u8, if short { 1 } else { 4 });
    code.extend_from_slice(op.as_slice());
    code.extend_from_slice(&rel.to_le_bytes()[..usize::from(width)]);
    code.describe(at, || {
        let name = t::att_mnemonic(m, None, &[super::table::Opnd::Imm(0)]);
        t::Text::with(&format!("{name} "), t::Operand::PcRel { field, width }, "")
    });
}

/// `SUB rsp, imm`: `REX.W + 83 /5 ib` when the amount fits a signed byte,
/// else `REX.W + 81 /5 id`.
///
/// Capped at one page: moving rsp further without a probe can step over
/// a guard region. Callers route larger amounts through the backend's
/// `emit_stack_alloc`, which descends in probed steps.
pub(crate) fn emit_sub_rsp(code: &mut CodeBuf, imm: u32) {
    assert!(
        imm <= super::super::ssa::emit_common::STACK_PROBE_PAGE,
        "guard-unsafe single rsp decrement: {imm} bytes"
    );
    emit_ri(code, Mnem::Sub, 8, Reg::RSP, imm as i32);
}

/// [`emit_sub_rsp`] past one page, for an allocation whose pages the caller
/// has probed.
pub(crate) fn emit_sub_rsp_probed(code: &mut CodeBuf, imm: u32) {
    let imm = i32::try_from(imm).expect("rsp adjustment within i32");
    emit_ri(code, Mnem::Sub, 8, Reg::RSP, imm);
}

/// `leave`: `mov rsp, rbp; pop rbp`.
pub(crate) fn emit_leave(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Leave, None, &[]);
}

/// `ADD rsp, imm`, in the shortest form as [`emit_sub_rsp`].
pub(crate) fn emit_add_rsp(code: &mut CodeBuf, imm: u32) {
    let imm = i32::try_from(imm).expect("rsp adjustment within i32");
    emit_ri(code, Mnem::Add, 8, Reg::RSP, imm);
}

// ---- Two-register integer ALU. The `r/m, r` family of opcodes:
//      ADD=01 SUB=29 AND=21 OR=09 XOR=31 CMP=39. ModR/M.reg=src,
//      r/m=dst.

/// `op dst, src` -- a register-register form. A generic shape emitter the native
/// lowering calls in place of a per-instruction wrapper. The `r/m, r` direction
/// (ADD/SUB/AND/OR/XOR/CMP/TEST/MOV: `dst` is r/m, `src` is reg) and the `r, r/m`
/// direction (IMUL) are both selected by the catalog from the operand shape.
pub(crate) fn emit_rr(code: &mut CodeBuf, mnem: Mnem, width: u8, dst: Reg, src: Reg) {
    super::table::encode_into(code, mnem, Some(width), &[rw(dst, width), rw(src, width)]);
}

// ---- ALU with a memory source: `OP dst, [base + disp]`. The
//      `r, r/m` family of opcodes (ModR/M.reg=dst, r/m=memory):
//      ADD=03 SUB=2B AND=23 OR=0B XOR=33 CMP=3B. A spilled second
//      operand is read in place, avoiding a scratch register the
//      surrounding allocation may not have free.

/// `op dst, mem` -- register-from-memory form over [`Mem`]; returns the
/// `disp32` offset when `mem` is RIP-relative.
pub(crate) fn emit_rm_mem(
    code: &mut CodeBuf,
    mnem: Mnem,
    width: u8,
    dst: Reg,
    mem: Mem,
) -> Option<usize> {
    let ops = [rw(dst, width), mem.opnd(width)];
    if matches!(mem, Mem::Rip | Mem::Index { .. }) {
        Some(super::table::encode_into_disp32(
            code,
            mnem,
            Some(width),
            &ops,
        ))
    } else {
        super::table::encode_into(code, mnem, Some(width), &ops);
        None
    }
}

/// `op mem, reg` -- memory-and-register form over [`Mem`]; returns the
/// `disp32` offset when `mem` has a relocatable `disp32`.
pub(crate) fn emit_mr_mem(
    code: &mut CodeBuf,
    mnem: Mnem,
    width: u8,
    mem: Mem,
    reg: Reg,
) -> Option<usize> {
    let ops = [mem.opnd(width), rw(reg, width)];
    if matches!(mem, Mem::Rip | Mem::Index { .. }) {
        Some(super::table::encode_into_disp32(
            code,
            mnem,
            Some(width),
            &ops,
        ))
    } else {
        super::table::encode_into(code, mnem, Some(width), &ops);
        None
    }
}

/// `op mem, imm` -- memory-immediate form over [`Mem`]; returns the
/// `disp32` offset when `mem` has a relocatable `disp32`.
pub(crate) fn emit_mi_mem(
    code: &mut CodeBuf,
    mnem: Mnem,
    width: u8,
    mem: Mem,
    imm: i64,
) -> Option<usize> {
    let ops = [mem.opnd(width), super::table::Opnd::Imm(imm)];
    if matches!(mem, Mem::Rip | Mem::Index { .. }) {
        Some(super::table::encode_into_disp32(
            code,
            mnem,
            Some(width),
            &ops,
        ))
    } else {
        super::table::encode_into(code, mnem, Some(width), &ops);
        None
    }
}

/// `imul dst, mem, imm` -- three-operand multiply reading `mem`; returns the
/// `disp32` offset when `mem` has a relocatable `disp32`.
pub(crate) fn emit_imul_r_mem_imm(
    code: &mut CodeBuf,
    width: u8,
    dst: Reg,
    mem: Mem,
    imm: i64,
) -> Option<usize> {
    let ops = [
        rw(dst, width),
        mem.opnd(width),
        super::table::Opnd::Imm(imm),
    ];
    if matches!(mem, Mem::Rip | Mem::Index { .. }) {
        Some(super::table::encode_into_disp32(
            code,
            Mnem::Imul,
            Some(width),
            &ops,
        ))
    } else {
        super::table::encode_into(code, Mnem::Imul, Some(width), &ops);
        None
    }
}

/// Byte length of [`emit_call_mem`] for `mem`.
pub(crate) fn call_mem_len(mem: Mem) -> usize {
    super::table::encoded_len(Mnem::Call, None, &[mem.opnd(8)])
}

/// `CALL *mem` (`FF /2`); returns the `disp32` offset when `mem` has a
/// relocatable `disp32`.
pub(crate) fn emit_call_mem(code: &mut CodeBuf, mem: Mem) -> Option<usize> {
    let ops = [mem.opnd(8)];
    if matches!(mem, Mem::Rip | Mem::Index { .. }) {
        Some(super::table::encode_into_disp32(
            code,
            Mnem::Call,
            None,
            &ops,
        ))
    } else {
        super::table::encode_into(code, Mnem::Call, None, &ops);
        None
    }
}

/// Byte length of [`emit_jmp_mem`] for `mem`.
pub(crate) fn jmp_mem_len(mem: Mem) -> usize {
    super::table::encoded_len(Mnem::Jmp, None, &[mem.opnd(8)])
}

/// `JMP *mem` (`FF /4`); returns the `disp32` offset when `mem` has a
/// relocatable `disp32`.
pub(crate) fn emit_jmp_mem(code: &mut CodeBuf, mem: Mem) -> Option<usize> {
    let ops = [mem.opnd(8)];
    if matches!(mem, Mem::Rip | Mem::Index { .. }) {
        Some(super::table::encode_into_disp32(
            code,
            Mnem::Jmp,
            None,
            &ops,
        ))
    } else {
        super::table::encode_into(code, Mnem::Jmp, None, &ops);
        None
    }
}

/// Byte length of [`emit_jmp_disp32`] for `mem`.
pub(crate) fn jmp_disp32_len(mem: Disp32Mem) -> usize {
    super::table::encoded_len(Mnem::Jmp, None, &[mem.opnd(8)])
}

/// `JMP *mem` (`FF /4`) over a base-less `disp32` operand; returns the
/// displacement's offset.
pub(crate) fn emit_jmp_disp32(code: &mut CodeBuf, mem: Disp32Mem) -> usize {
    super::table::encode_into_disp32(code, Mnem::Jmp, None, &[mem.opnd(8)])
}

/// `op dst, [base + disp]` -- a register with a memory source (the generic
/// reg-from-memory shape emitter).
pub(crate) fn emit_rm(code: &mut CodeBuf, mnem: Mnem, width: u8, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(
        code,
        mnem,
        Some(width),
        &[rw(dst, width), mw(base, disp, width)],
    );
}

/// `op reg` -- a one-operand register form (neg / not / inc / dec / mul / div /
/// ...). One of the generic shape emitters the native lowering calls in place of
/// a per-instruction wrapper.
pub(crate) fn emit_unary_r(code: &mut CodeBuf, mnem: Mnem, width: u8, r: Reg) {
    super::table::encode_into(code, mnem, Some(width), &[rw(r, width)]);
}

/// `op [base + disp]` -- a one-operand memory form.
pub(crate) fn emit_unary_m(code: &mut CodeBuf, mnem: Mnem, width: u8, base: Reg, disp: i32) {
    super::table::encode_into(code, mnem, Some(width), &[mw(base, disp, width)]);
}

/// `ADD r64, imm32` whose immediate a relocation fills, holding `imm` until
/// then; returns the field's offset in `code`.
pub(crate) fn emit_add_r_imm32_field(code: &mut CodeBuf, dst: Reg, imm: i32) -> usize {
    let ops = [rw(dst, 8), super::table::Opnd::Imm(imm.into())];
    super::table::encode_into_imm32(code, Mnem::Add, Some(8), &ops)
}

/// `IMUL dst, [base + disp]` -- two-operand signed multiply with a
/// memory source at `width` (4 or 8). Encoding: `[REX] + 0F AF /r`.
pub(crate) fn emit_imul_r_mem(code: &mut CodeBuf, width: u8, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(
        code,
        Mnem::Imul,
        Some(width),
        &[rw(dst, width), mw(base, disp, width)],
    );
}

/// `IMUL dst, src, imm` -- three-operand signed multiply at `width` (4 or 8),
/// `dst = src * sign_extend(imm)`: `6B /r ib` when the immediate fits a
/// signed byte, `69 /r id` otherwise. `dst` and `src` may be the same register.
pub(crate) fn emit_imul_r_r_imm32(code: &mut CodeBuf, width: u8, dst: Reg, src: Reg, imm: i32) {
    super::table::encode_into(
        code,
        Mnem::Imul,
        Some(width),
        &[
            rw(dst, width),
            rw(src, width),
            super::table::Opnd::Imm(imm.into()),
        ],
    );
}

// ---- Atomic memory operations (Intel SDM Vol.2). The memory operand
//      is `[base + disp]` and `width` the access size in bytes.

/// `LOCK XADD [base + disp], reg` -- atomically add `reg` to the memory
/// operand and load the prior contents into `reg` (Intel SDM Vol.2,
/// XADD with the `F0` LOCK prefix).
pub(crate) fn emit_lock_xadd_mem_r(code: &mut CodeBuf, base: Reg, disp: i32, reg: Reg, width: u8) {
    let ops = [mw(base, disp, width), rw(reg, width)];
    super::table::encode_into_locked(code, Mnem::Xadd, Some(width), &ops);
}

/// `XCHG [base + disp], reg` -- atomically exchange `reg` with the
/// memory operand (Intel SDM Vol.2; a memory operand makes XCHG
/// implicitly LOCK-ed, so no `F0` prefix is emitted).
pub(crate) fn emit_xchg_mem_r(code: &mut CodeBuf, base: Reg, disp: i32, reg: Reg, width: u8) {
    super::table::encode_into(
        code,
        Mnem::Xchg,
        Some(width),
        &[mw(base, disp, width), rw(reg, width)],
    );
}

/// `XCHG r64, r64` -- exchange two registers (Intel SDM Vol.2,
/// `REX.W + 87 /r`). A register operand carries no implicit LOCK (that
/// applies only to a memory operand), so this is a plain register swap.
/// Used to break a register-register parallel-move cycle with no scratch.
pub(crate) fn emit_xchg_rr(code: &mut CodeBuf, a: Reg, b: Reg) {
    if a != b {
        super::table::encode_into(code, Mnem::Xchg, Some(8), &[rw(a, 8), rw(b, 8)]);
    }
}

/// `LOCK CMPXCHG [base + disp], reg` -- compare RAX with the memory
/// operand; on equality store `reg` and set ZF, else load the memory
/// operand into RAX and clear ZF (Intel SDM Vol.2 CMPXCHG with the
/// `F0` LOCK prefix).
pub(crate) fn emit_lock_cmpxchg_mem_r(
    code: &mut CodeBuf,
    base: Reg,
    disp: i32,
    reg: Reg,
    width: u8,
) {
    let ops = [mw(base, disp, width), rw(reg, width)];
    super::table::encode_into_locked(code, Mnem::Cmpxchg, Some(width), &ops);
}

/// `LOCK CMPXCHG16B [base + disp]` -- compare rdx:rax with the 16-byte
/// memory operand and on a match store rcx:rbx there, else load it into
/// rdx:rax; ZF reports the match (Intel SDM Vol.2). The operand must be
/// 16-byte aligned.
pub(crate) fn emit_lock_cmpxchg16b_mem(code: &mut CodeBuf, base: Reg, disp: i32) {
    super::table::encode_into_locked(code, Mnem::Cmpxchg16b, None, &[mw(base, disp, 16)]);
}

/// `LOCK ADD` / `SUB` / `AND` / `OR` / `XOR [base + disp], reg` -- combine
/// the memory operand with `reg` atomically, keeping no prior contents
/// (Intel SDM Vol.2, the r/m, r forms with the `F0` LOCK prefix).
pub(crate) fn emit_lock_alu_mem_r(
    code: &mut CodeBuf,
    mnem: Mnem,
    base: Reg,
    disp: i32,
    reg: Reg,
    width: u8,
) {
    let ops = [mw(base, disp, width), rw(reg, width)];
    super::table::encode_into_locked(code, mnem, Some(width), &ops);
}

/// `LOCK op [base + disp], imm` -- [`emit_lock_alu_mem_r`] with the
/// immediate forms of [`emit_mi`].
pub(crate) fn emit_lock_alu_mem_imm(
    code: &mut CodeBuf,
    mnem: Mnem,
    base: Reg,
    disp: i32,
    imm: i32,
    width: u8,
) {
    let ops = [mw(base, disp, width), super::table::Opnd::Imm(imm.into())];
    super::table::encode_into_locked(code, mnem, Some(width), &ops);
}

// ---- SSE2 floating-point. ----
//
// XMM registers share the 0..15 register-id field with GPRs; the
// `Reg` newtype is reused for them as a dedicated `Xmm` newtype
// would balloon the encoder API for negligible safety gain.
//
// The c5 stack carries an FP value as the raw `f64::to_bits()`
// pattern in a GPR slot; the lowering pulls it into XMM only for
// the math itself (`movq xmm, gpr` / `movq gpr, xmm`).

/// `MOVQ xmm, r64` -- move 64 bits from a GPR into the low quad of
/// an XMM register. Encoding: `66 REX.W 0F 6E /r`.
pub(crate) fn emit_movq_xmm_r(code: &mut CodeBuf, xmm: Reg, src: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Movq);
    super::simd::encode_into(code, m, &[vx(xmm), vq(src)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::gpr(src.0, 8), t::xmm(xmm.0))
    });
}

/// `MOVQ r64, xmm` -- move 64 bits from an XMM low quad to a GPR.
/// Encoding: `66 REX.W 0F 7E /r` (note `/r` field carries the
/// XMM source, the `r/m` carries the destination GPR).
pub(crate) fn emit_movq_r_xmm(code: &mut CodeBuf, dst: Reg, xmm: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Movq);
    super::simd::encode_into(code, m, &[vq(dst), vx(xmm)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::xmm(xmm.0), t::gpr(dst.0, 8))
    });
}

/// `MOVSD xmm, [base+disp]` -- load 8 bytes (scalar double) into
/// the low quad of an XMM register, zeroing the rest. Encoding:
/// `F2 0F 10 /r`.
pub(crate) fn emit_movsd_xmm_mem(code: &mut CodeBuf, xmm: Reg, base: Reg, disp: i32) {
    let at = code.len();
    let m = sse(code, SMnem::Movsd);
    super::simd::encode_into(code, m, &[vx(xmm), vm(base, disp)]);
    code.describe(at, || {
        format!(
            "{} {}, {}",
            m.name(),
            t::mem_at(base.0, disp),
            t::xmm(xmm.0)
        )
    });
}

/// `MOVSS` / `MOVSD` between `xmm` and `[base + index * scale + disp]`:
/// `F3` (single) / `F2` (double) `0F 10 /r` loading, `0F 11 /r` storing.
/// A load clears the register above the element. `index` is not rsp. With
/// `vex`, `vmovss` / `vmovsd`.
pub(crate) fn emit_fp_mov_sib(
    code: &mut CodeBuf,
    single: bool,
    store: bool,
    xmm: Reg,
    (base, index, scale, disp): (Reg, Reg, u8, i32),
) {
    let at = code.len();
    let m = if single { SMnem::Movss } else { SMnem::Movsd };
    let m = sse(code, m);
    let mem = Mem::Base {
        base,
        index: Some((index, scale)),
        disp,
    }
    .operand();
    let ops = if store {
        [mem, vx(xmm)]
    } else {
        [vx(xmm), mem]
    };
    super::simd::encode_into(code, m, &ops);
    code.describe(at, || {
        let m = m.name();
        let mem = t::mem(Some(base.0), Some(index.0), scale, disp);
        if store {
            format!("{m} {}, {mem}", t::xmm(xmm.0))
        } else {
            format!("{m} {mem}, {}", t::xmm(xmm.0))
        }
    });
}

/// `MOVUPS` between `xmm` and `[base + index * scale + disp]`: `0F 10 /r`
/// loading, `0F 11 /r` storing, with no alignment requirement. `index` is
/// not rsp.
pub(crate) fn emit_movups_sib(
    code: &mut CodeBuf,
    store: bool,
    xmm: Reg,
    (base, index, scale, disp): (Reg, Reg, u8, i32),
) {
    let at = code.len();
    let mem = Mem::Base {
        base,
        index: Some((index, scale)),
        disp,
    }
    .operand();
    let ops = if store {
        [mem, vx(xmm)]
    } else {
        [vx(xmm), mem]
    };
    let m = sse(code, SMnem::Movups);
    super::simd::encode_into(code, m, &ops);
    code.describe(at, || {
        let m = m.name();
        let mem = t::mem(Some(base.0), Some(index.0), scale, disp);
        if store {
            format!("{m} {}, {mem}", t::xmm(xmm.0))
        } else {
            format!("{m} {mem}, {}", t::xmm(xmm.0))
        }
    });
}

/// A memory operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mem {
    /// `[base + index * scale + disp]`; `index` is not rsp.
    Base {
        base: Reg,
        index: Option<(Reg, u8)>,
        disp: i32,
    },
    /// `[rip + disp32]`, its last four bytes the displacement, which a
    /// literal load patches.
    Rip,
    /// `disp32(,%index,scale)` -- absolute 32-bit base with a scaled index.
    Index { index: Reg, scale: u8 },
}

impl Mem {
    pub(crate) fn at(base: Reg, disp: i32) -> Self {
        Self::Base {
            base,
            index: None,
            disp,
        }
    }

    pub(crate) fn opnd(self, width: u8) -> super::table::Opnd {
        match self {
            Self::Base { base, index, disp } => super::table::Opnd::Mem {
                base: base.0,
                index: index.map(|(r, _)| r.0),
                scale: index.map_or(1, |(_, s)| s),
                disp,
                width,
            },
            Self::Rip => super::table::Opnd::RipRel { disp: 0, width },
            Self::Index { index, scale } => mindex(index, scale, width),
        }
    }

    /// `head`, the operand, then `tail`; a RIP-relative operand's
    /// displacement, `field` bytes into the instruction, is its slot.
    fn text(self, head: &str, field: u8, tail: &str) -> t::Text {
        match self {
            Self::Base { base, index, disp } => {
                let (index, scale) = index.map_or((None, 1), |(r, s)| (Some(r.0), s));
                t::Text::from(format!(
                    "{head}{}{tail}",
                    t::mem(Some(base.0), index, scale, disp)
                ))
            }
            Self::Rip => t::Text::with(
                head,
                t::Operand::PcRel { field, width: 4 },
                &format!("(%rip){tail}"),
            ),
            Self::Index { .. } => unreachable!("Index mem in FP text"),
        }
    }

    /// The operand as the SIMD catalog takes it at `size`.
    fn operand_sized(self, size: crate::badc_codegen::ir::AsmRegSize) -> super::asm::Concrete {
        use super::asm::Concrete;
        match self {
            Self::Base { base, index, disp } => Concrete::Mem {
                base: base.0,
                index: index.map(|(r, _)| r.0),
                scale: index.map_or(1, |(_, s)| s),
                disp,
                size,
            },
            Self::Rip => Concrete::RipRel { disp: 0, size },
            Self::Index { .. } => unreachable!("Index mem in SIMD operand"),
        }
    }

    /// The operand as the SIMD catalog takes it.
    fn operand(self) -> super::asm::Concrete {
        self.operand_sized(crate::badc_codegen::ir::AsmRegSize::Quad)
    }
}

/// `MOVSD [base+disp], xmm` -- store 8 bytes from the low quad of
/// an XMM register. Encoding: `F2 0F 11 /r`.
pub(crate) fn emit_movsd_mem_xmm(code: &mut CodeBuf, base: Reg, disp: i32, xmm: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Movsd);
    super::simd::encode_into(code, m, &[vm(base, disp), vx(xmm)]);
    code.describe(at, || {
        format!(
            "{} {}, {}",
            m.name(),
            t::xmm(xmm.0),
            t::mem_at(base.0, disp)
        )
    });
}

/// `MOVUPS m128, xmm` -- store a full 128-bit xmm to memory with no
/// alignment requirement. Preserves a Win64 non-volatile xmm
/// (xmm6..xmm15) the emit pass uses as FP scratch; the whole 128 bits
/// are saved because the caller's value may occupy the upper lanes.
/// Encoding: `0F 11 /r`.
pub(crate) fn emit_movups_mem_xmm(code: &mut CodeBuf, base: Reg, disp: i32, xmm: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Movups);
    super::simd::encode_into(code, m, &[vm(base, disp), vx(xmm)]);
    code.describe(at, || {
        format!(
            "{} {}, {}",
            m.name(),
            t::xmm(xmm.0),
            t::mem_at(base.0, disp)
        )
    });
}

/// `MOVUPS xmm, m128` -- load a full 128-bit xmm from memory with no
/// alignment requirement. Restores a saved Win64 non-volatile xmm.
/// Encoding: `0F 10 /r`.
pub(crate) fn emit_movups_xmm_mem(code: &mut CodeBuf, xmm: Reg, base: Reg, disp: i32) {
    let at = code.len();
    let m = sse(code, SMnem::Movups);
    super::simd::encode_into(code, m, &[vx(xmm), vm(base, disp)]);
    code.describe(at, || {
        format!(
            "{} {}, {}",
            m.name(),
            t::mem_at(base.0, disp),
            t::xmm(xmm.0)
        )
    });
}

/// `MOVAPD xmm, xmm` -- register-to-register copy of a 128-bit
/// SSE2 packed-double. The scalar form is overkill but
/// instruction-size identical to MOVSD and avoids the
/// merge-with-upper-half semantics of `MOVSD reg, reg`.
/// Encoding: `66 0F 28 /r`.
pub(crate) fn emit_movapd_xmm_xmm(code: &mut CodeBuf, dst: Reg, src: Reg) {
    if code.vex {
        return emit_vmovaps_xmm_xmm(code, dst, src);
    }
    let at = code.len();
    super::simd::encode_into(code, SMnem::Movapd, &[vx(dst), vx(src)]);
    code.describe(at, || {
        format!("movapd {}, {}", t::xmm(src.0), t::xmm(dst.0))
    });
}

/// `MOV AL, imm8` -- set the low byte of rax to a constant. Used
/// to seed the SysV variadic-ABI XMM-register count in AL just
/// before a `printf`-style call.
pub(crate) fn emit_mov_al_imm8(code: &mut CodeBuf, imm: u8) {
    let ops = [rw(Reg::RAX, 1), super::table::Opnd::Imm(imm.into())];
    super::table::encode_into(code, Mnem::Mov, Some(1), &ops);
}

/// `TEST AL, AL` -- set ZF from the low byte of rax. The System V
/// variadic-ABI XMM-register count rides AL (3.2.3); a variadic
/// callee's prologue tests it to skip the XMM save when the caller
/// passed no floating-point arguments (`al == 0`).
pub(crate) fn emit_test_al_al(code: &mut CodeBuf) {
    emit_rr(code, Mnem::Test, 1, Reg::RAX, Reg::RAX);
}

/// The spellings of a scalar FP operation: SSE and VEX, single and double
/// precision (`CVT` converts from the precision named to the other).
#[derive(Clone, Copy)]
pub(crate) struct ScalarOp([SMnem; 4]);

impl ScalarOp {
    pub(crate) const ADD: Self = Self([SMnem::Addss, SMnem::Addsd, SMnem::Vaddss, SMnem::Vaddsd]);
    pub(crate) const SUB: Self = Self([SMnem::Subss, SMnem::Subsd, SMnem::Vsubss, SMnem::Vsubsd]);
    pub(crate) const MUL: Self = Self([SMnem::Mulss, SMnem::Mulsd, SMnem::Vmulss, SMnem::Vmulsd]);
    pub(crate) const DIV: Self = Self([SMnem::Divss, SMnem::Divsd, SMnem::Vdivss, SMnem::Vdivsd]);
    pub(crate) const SQRT: Self =
        Self([SMnem::Sqrtss, SMnem::Sqrtsd, SMnem::Vsqrtss, SMnem::Vsqrtsd]);
    pub(crate) const CVT: Self = Self([
        SMnem::Cvtss2sd,
        SMnem::Cvtsd2ss,
        SMnem::Vcvtss2sd,
        SMnem::Vcvtsd2ss,
    ]);

    fn of(self, f32: bool, vex: bool) -> SMnem {
        self.0[usize::from(vex) * 2 + usize::from(!f32)]
    }
}

pub(crate) fn emit_addss(code: &mut CodeBuf, dst: Reg, src: Reg) {
    emit_sse_fp_arith(code, ScalarOp::ADD, true, dst, src);
}

pub(crate) fn emit_ucomiss(code: &mut CodeBuf, lhs: Reg, rhs: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Ucomiss);
    super::simd::encode_into(code, m, &[vx(lhs), vx(rhs)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::xmm(rhs.0), t::xmm(lhs.0))
    });
}

pub(crate) fn emit_addsd(code: &mut CodeBuf, dst: Reg, src: Reg) {
    emit_sse_fp_arith(code, ScalarOp::ADD, false, dst, src);
}

pub(crate) fn emit_subsd(code: &mut CodeBuf, dst: Reg, src: Reg) {
    emit_sse_fp_arith(code, ScalarOp::SUB, false, dst, src);
}

/// The two-operand SSE form of `op`: `dst = dst <op> src`.
pub(crate) fn emit_sse_fp_arith(
    code: &mut CodeBuf,
    op: ScalarOp,
    is_f32: bool,
    dst: Reg,
    src: Reg,
) {
    let m = op.of(is_f32, code.vex);
    emit_sse_into(code, m, dst, vx(src), || t::xmm(src.0));
}

/// `dst = dst <m> src`, where `text` names `src`; the VEX form takes `dst` as
/// its first source as well.
fn emit_sse_into(
    code: &mut CodeBuf,
    m: SMnem,
    dst: Reg,
    src: super::asm::Concrete,
    text: impl FnOnce() -> String,
) {
    let (at, vex) = (code.len(), code.vex);
    let ops = [vx(dst), vx(dst), src];
    super::simd::encode_into(code, m, &ops[usize::from(!vex)..]);
    code.describe(at, || {
        let (m, src, dst) = (m.name(), text(), t::xmm(dst.0));
        if vex {
            format!("{m} {src}, {dst}, {dst}")
        } else {
            format!("{m} {src}, {dst}")
        }
    });
}

pub(crate) fn emit_sqrtsd(code: &mut CodeBuf, dst: Reg, src: Reg) {
    emit_sse_fp_arith(code, ScalarOp::SQRT, false, dst, src);
}

pub(crate) fn emit_sqrtss(code: &mut CodeBuf, dst: Reg, src: Reg) {
    emit_sse_fp_arith(code, ScalarOp::SQRT, true, dst, src);
}

/// `ROUNDSD xmm, xmm, imm8` -- round a scalar double per the immediate
/// rounding mode (SSE4.1). `66 0F 3A 0B /r ib`. The mode bits: 0x09
/// floor (round down), 0x0A ceil (round up), 0x0B truncate; each sets
/// bit 3 to suppress the precision exception.
pub(crate) fn emit_roundsd(code: &mut CodeBuf, dst: Reg, src: Reg, imm: u8) {
    if code.vex {
        return emit_vex_round(code, false, dst, dst, src, imm);
    }
    let at = code.len();
    super::simd::encode_into(code, SMnem::Roundsd, &[vx(dst), vx(src), vi(imm)]);
    code.describe(at, || {
        format!(
            "roundsd {}, {}, {}",
            t::imm(imm.into()),
            t::xmm(src.0),
            t::xmm(dst.0)
        )
    });
}

/// `ROUNDSS xmm, xmm, imm8` -- scalar single-precision form. `66 0F 3A
/// 0A /r ib`.
pub(crate) fn emit_roundss(code: &mut CodeBuf, dst: Reg, src: Reg, imm: u8) {
    if code.vex {
        return emit_vex_round(code, true, dst, dst, src, imm);
    }
    let at = code.len();
    super::simd::encode_into(code, SMnem::Roundss, &[vx(dst), vx(src), vi(imm)]);
    code.describe(at, || {
        format!(
            "roundss {}, {}, {}",
            t::imm(imm.into()),
            t::xmm(src.0),
            t::xmm(dst.0)
        )
    });
}

/// `VROUNDSS` / `VROUNDSD xmm, xmm, xmm, imm8`: `dst` takes `b` rounded
/// per `imm` in its low element and `a`'s other elements.
/// `VEX.LIG.66.0F3A.WIG 0A` (single) / `0B` (double) `/r ib`.
pub(crate) fn emit_vex_round(code: &mut CodeBuf, is_f32: bool, dst: Reg, a: Reg, b: Reg, imm: u8) {
    let at = code.len();
    super::simd::encode_into(
        code,
        if is_f32 {
            SMnem::Vroundss
        } else {
            SMnem::Vroundsd
        },
        &[vx(dst), vx(a), vx(b), vi(imm)],
    );
    code.describe(at, || {
        format!(
            "vrounds{} {}, {}, {}, {}",
            if is_f32 { "s" } else { "d" },
            t::imm(imm.into()),
            t::xmm(b.0),
            t::xmm(a.0),
            t::xmm(dst.0)
        )
    });
}

/// `XORPD xmm, xmm` -- bitwise XOR of two doubles. With identical
/// operands it zeroes the register, used as a building block for
/// `FNEG` (we XOR with the sign-bit mask in another XMM).
pub(crate) fn emit_xorpd(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let m = sse(code, SMnem::Xorpd);
    emit_sse_into(code, m, dst, vx(src), || t::xmm(src.0));
}

/// `COMISS xmm, xmm` -- as `UCOMISS`, raising invalid for a quiet NaN
/// too. Encoding: `0F 2F /r`.
pub(crate) fn emit_comiss(code: &mut CodeBuf, lhs: Reg, rhs: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Comiss);
    super::simd::encode_into(code, m, &[vx(lhs), vx(rhs)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::xmm(rhs.0), t::xmm(lhs.0))
    });
}

/// `COMISD xmm, xmm` -- as `UCOMISD`, raising invalid for a quiet NaN
/// too. Encoding: `66 0F 2F /r`.
pub(crate) fn emit_comisd(code: &mut CodeBuf, lhs: Reg, rhs: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Comisd);
    super::simd::encode_into(code, m, &[vx(lhs), vx(rhs)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::xmm(rhs.0), t::xmm(lhs.0))
    });
}

/// `UCOMISD xmm, xmm` -- ordered scalar double-precision compare,
/// sets EFLAGS. Encoding: `66 0F 2E /r`.
pub(crate) fn emit_ucomisd(code: &mut CodeBuf, lhs: Reg, rhs: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Ucomisd);
    super::simd::encode_into(code, m, &[vx(lhs), vx(rhs)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::xmm(rhs.0), t::xmm(lhs.0))
    });
}

/// The scalar FMA3 mnemonic: `form` 0, 1 and 2 the 132, 213 and 231 operand
/// orders, with the product and the addend negated or not.
pub(crate) fn fma_scalar(form: usize, neg_product: bool, neg_addend: bool, f32: bool) -> SMnem {
    use SMnem::*;
    #[rustfmt::skip]
    const T: [[SMnem; 8]; 3] = [
        [Vfmadd132ss, Vfmadd132sd, Vfmsub132ss, Vfmsub132sd, Vfnmadd132ss, Vfnmadd132sd, Vfnmsub132ss, Vfnmsub132sd],
        [Vfmadd213ss, Vfmadd213sd, Vfmsub213ss, Vfmsub213sd, Vfnmadd213ss, Vfnmadd213sd, Vfnmsub213ss, Vfnmsub213sd],
        [Vfmadd231ss, Vfmadd231sd, Vfmsub231ss, Vfmsub231sd, Vfnmadd231ss, Vfnmadd231sd, Vfnmsub231ss, Vfnmsub231sd],
    ];
    T[form][usize::from(neg_product) * 4 + usize::from(neg_addend) * 2 + usize::from(!f32)]
}

/// A scalar FMA3 [`fma_scalar`] names: `a` is the VEX.vvvv operand, `b` the
/// ModR/M.r/m one, `dst` the destination and overwritten input.
pub(crate) fn emit_vex_fma(code: &mut CodeBuf, m: SMnem, dst: Reg, a: Reg, b: Reg) {
    let at = code.len();
    super::simd::encode_into(code, m, &[vx(dst), vx(a), vx(b)]);
    code.describe(at, || {
        let (b, a, dst) = (t::xmm(b.0), t::xmm(a.0), t::xmm(dst.0));
        format!("{} {b}, {a}, {dst}", m.name())
    });
}

/// [`emit_vex_fma`] with the `b` operand in memory (`m64` / `m32`).
pub(crate) fn emit_vex_fma_mem(code: &mut CodeBuf, m: SMnem, dst: Reg, a: Reg, mem: Mem) {
    let at = code.len();
    super::simd::encode_into(code, m, &[vx(dst), vx(a), mem.operand()]);
    let field = (code.len() - 4 - at) as u8;
    code.describe(at, || {
        let ops = format!(", {}, {}", t::xmm(a.0), t::xmm(dst.0));
        mem.text(&format!("{} ", m.name()), field, &ops)
    });
}

/// `VMOVUPS xmm, m128`: `VEX.128.0F 10 /r`.
pub(crate) fn emit_vmovups_xmm_mem(code: &mut CodeBuf, xmm: Reg, base: Reg, disp: i32) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vmovups, &[vx(xmm), vm(base, disp)]);
    code.describe(at, || {
        format!("vmovups {}, {}", t::mem_at(base.0, disp), t::xmm(xmm.0))
    });
}

/// `VMOVUPS m128, xmm`: `VEX.128.0F 11 /r`.
pub(crate) fn emit_vmovups_mem_xmm(code: &mut CodeBuf, base: Reg, disp: i32, xmm: Reg) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vmovups, &[vm(base, disp), vx(xmm)]);
    code.describe(at, || {
        format!("vmovups {}, {}", t::xmm(xmm.0), t::mem_at(base.0, disp))
    });
}

/// `VMOVUPS ymm, m256`: `VEX.256.0F 10 /r`.
pub(crate) fn emit_vmovups_ymm_mem(code: &mut CodeBuf, ymm: Reg, base: Reg, disp: i32) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vmovups, &[vy(ymm), vm(base, disp)]);
    code.describe(at, || {
        format!(
            "vmovups {}, {}",
            t::mem_at(base.0, disp),
            t::vreg(ymm.0, 32)
        )
    });
}

/// `VMOVUPS m256, ymm`: `VEX.256.0F 11 /r`.
pub(crate) fn emit_vmovups_mem_ymm(code: &mut CodeBuf, base: Reg, disp: i32, ymm: Reg) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vmovups, &[vm(base, disp), vy(ymm)]);
    code.describe(at, || {
        format!(
            "vmovups {}, {}",
            t::vreg(ymm.0, 32),
            t::mem_at(base.0, disp)
        )
    });
}

/// `VMOVAPS ymm, ymm`: `VEX.256.0F 28 /r`.
pub(crate) fn emit_vmovaps_ymm_ymm(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vmovaps, &[vy(dst), vy(src)]);
    code.describe(at, || {
        format!("vmovaps {}, {}", t::vreg(src.0, 32), t::vreg(dst.0, 32))
    });
}

/// `VMOVAPS xmm, xmm`: `VEX.128.0F 28 /r`.
pub(crate) fn emit_vmovaps_xmm_xmm(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vmovaps, &[vx(dst), vx(src)]);
    code.describe(at, || {
        format!("vmovaps {}, {}", t::xmm(src.0), t::xmm(dst.0))
    });
}

/// `VMOVQ xmm, r64`, which clears bits 64..256: `VEX.128.66.0F.W1 6E /r`.
pub(crate) fn emit_vmovq_xmm_r(code: &mut CodeBuf, xmm: Reg, src: Reg) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vmovq, &[vx(xmm), vq(src)]);
    code.describe(at, || {
        format!("vmovq {}, {}", t::gpr(src.0, 8), t::xmm(xmm.0))
    });
}

/// `VZEROUPPER`: `VEX.128.0F 77`, clearing bits 128..256 of every ymm
/// register, which a legacy SSE instruction after 256-bit code would
/// otherwise carry as a dependency.
pub(crate) fn emit_vzeroupper(code: &mut CodeBuf) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Vzeroupper, &[]);
    code.upper_dirty = false;
    code.describe(at, || String::from("vzeroupper"));
}

/// The VEX three-operand form of `op`: `dst = a <op> b`, neither source
/// overwritten.
pub(crate) fn emit_vex_fp_arith(
    code: &mut CodeBuf,
    op: ScalarOp,
    is_f32: bool,
    dst: Reg,
    a: Reg,
    b: Reg,
) {
    let at = code.len();
    let m = op.of(is_f32, true);
    super::simd::encode_into(code, m, &[vx(dst), vx(a), vx(b)]);
    code.describe(at, || {
        let (b, a, dst) = (t::xmm(b.0), t::xmm(a.0), t::xmm(dst.0));
        format!("{} {b}, {a}, {dst}", m.name())
    });
}

/// [`emit_vex_fp_arith`] with the `b` operand in memory (`m64` / `m32`).
pub(crate) fn emit_vex_fp_arith_mem(
    code: &mut CodeBuf,
    op: ScalarOp,
    is_f32: bool,
    dst: Reg,
    a: Reg,
    mem: Mem,
) {
    let at = code.len();
    let m = op.of(is_f32, true);
    super::simd::encode_into(code, m, &[vx(dst), vx(a), mem.operand()]);
    let field = (code.len() - 4 - at) as u8;
    code.describe(at, || {
        let head = format!("{} ", m.name());
        mem.text(
            &head,
            field,
            &format!(", {}, {}", t::xmm(a.0), t::xmm(dst.0)),
        )
    });
}

/// `SHLX` / `SHRX` / `SARX`: `dst = src OP count` with the count in any
/// register and no flags written (BMI2, part of the x86-64-v3 baseline).
/// `VEX.NDD.LZ.<pp>.0F38.W0/1 F7 /r` with `count` in vvvv and `src` in
/// ModR/M.r/m; `pp` selects the row: 01 -> 66 (SHLX), 11 -> F2 (SHRX),
/// 10 -> F3 (SARX).
pub(crate) fn emit_vex_shift(
    code: &mut CodeBuf,
    pp: u8,
    w64: bool,
    dst: Reg,
    src: Reg,
    count: Reg,
) {
    let at = code.len();
    let m = match pp {
        0b01 => SMnem::Shlx,
        0b11 => SMnem::Shrx,
        _ => SMnem::Sarx,
    };
    let (dq, sq, cq) = (vg(dst, w64), vg(src, w64), vg(count, w64));
    super::simd::encode_into(code, m, &[dq, sq, cq]);
    code.describe(at, || {
        format!(
            "{}x{} {}, {}, {}",
            match pp {
                0b01 => "shl",
                0b11 => "shr",
                _ => "sar",
            },
            if w64 { "q" } else { "l" },
            t::gpr(count.0, if w64 { 8 } else { 4 }),
            t::gpr(src.0, if w64 { 8 } else { 4 }),
            t::gpr(dst.0, if w64 { 8 } else { 4 })
        )
    });
}

/// `ANDN dst, inv, other`: `dst = (~inv) & other`, setting ZF/SF (BMI1,
/// x86-64-v3 baseline). `VEX.LZ.0F38.W0/1 F2 /r`.
pub(crate) fn emit_andn(code: &mut CodeBuf, w64: bool, dst: Reg, inv: Reg, other: Reg) {
    let at = code.len();
    let (dq, iq, oq) = (vg(dst, w64), vg(inv, w64), vg(other, w64));
    super::simd::encode_into(code, SMnem::Andn, &[dq, iq, oq]);
    code.describe(at, || {
        let sz = if w64 { 8 } else { 4 };
        format!(
            "andn{} {}, {}, {}",
            if w64 { "q" } else { "l" },
            t::gpr(other.0, sz),
            t::gpr(inv.0, sz),
            t::gpr(dst.0, sz),
        )
    });
}

/// `ANDN dst, inv, mem`: `dst = (~inv) & *mem` (BMI1). `mem` must be `Base`
/// or `Rip`; returns the `disp32` offset when `mem` is `Rip`.
pub(crate) fn emit_andn_mem(
    code: &mut CodeBuf,
    w64: bool,
    dst: Reg,
    inv: Reg,
    mem: Mem,
) -> Option<usize> {
    let at = code.len();
    let sz_enum = if w64 {
        crate::badc_codegen::ir::AsmRegSize::Quad
    } else {
        crate::badc_codegen::ir::AsmRegSize::Long
    };
    super::simd::encode_into(
        code,
        SMnem::Andn,
        &[vg(dst, w64), vg(inv, w64), mem.operand_sized(sz_enum)],
    );
    let field = matches!(mem, Mem::Rip).then_some(code.len() - 4);
    code.describe(at, || {
        let sz = if w64 { 8 } else { 4 };
        let head = if w64 { "andnq " } else { "andnl " };
        let tail = format!(", {}, {}", t::gpr(inv.0, sz), t::gpr(dst.0, sz));
        mem.text(head, field.map_or(0, |f| (f - at) as u8), &tail)
    });
    field
}

/// `RORX dst, src, imm` -- rotate right by an immediate into another
/// register, flags untouched (BMI2). Encoding: `VEX.LZ.F2.0F3A.W1 F0 /r ib`,
/// W0 for the 32-bit form.
pub(crate) fn emit_rorx(code: &mut CodeBuf, w64: bool, dst: Reg, src: Reg, imm: u8) {
    let at = code.len();
    super::simd::encode_into(code, SMnem::Rorx, &[vg(dst, w64), vg(src, w64), vi(imm)]);
    code.describe(at, || {
        format!(
            "rorx{} {}, {}, {}",
            if w64 { "q" } else { "l" },
            t::imm(imm.into()),
            t::gpr(src.0, if w64 { 8 } else { 4 }),
            t::gpr(dst.0, if w64 { 8 } else { 4 })
        )
    });
}

/// `CVTSI2SD xmm, r64` -- signed 64-bit int to double, with REX.W.
/// Encoding: `F2 REX.W 0F 2A /r`.
pub(crate) fn emit_cvtsi2sd(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let m = sse(code, SMnem::Cvtsi2sd);
    emit_sse_into(code, m, dst, vq(src), || t::gpr(src.0, 8));
}

/// `CVTTSD2SI r64, xmm` -- truncating double-to-signed-int.
/// Encoding: `F2 REX.W 0F 2C /r`.
pub(crate) fn emit_cvttsd2si(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Cvttsd2si);
    super::simd::encode_into(code, m, &[vq(dst), vx(src)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::xmm(src.0), t::gpr(dst.0, 8))
    });
}

/// `CVTSI2SS xmm, r64` -- signed 64-bit int to single, with REX.W.
/// Encoding: `F3 REX.W 0F 2A /r`. The direct form for `(float)n`
/// (C99 6.3.1.4, one rounding) that avoids `cvtsi2sd` + `cvtsd2ss`.
pub(crate) fn emit_cvtsi2ss(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let m = sse(code, SMnem::Cvtsi2ss);
    emit_sse_into(code, m, dst, vq(src), || t::gpr(src.0, 8));
}

/// `CVTTSS2SI r64, xmm` -- truncating single-to-signed-int.
/// Encoding: `F3 REX.W 0F 2C /r`. The direct form for `(int)f`
/// that avoids widening the `float` to double first.
pub(crate) fn emit_cvttss2si(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Cvttss2si);
    super::simd::encode_into(code, m, &[vq(dst), vx(src)]);
    code.describe(at, || {
        format!("{} {}, {}", m.name(), t::xmm(src.0), t::gpr(dst.0, 8))
    });
}

/// `XORPS xmm, xmm` -- bitwise XOR of packed singles. With identical
/// operands it zeroes the destination in the FP domain; emitted
/// before `cvtsi2sd` / `cvtsi2ss` to break the false dependency the
/// convert carries on the destination's prior upper bits. The VEX form
/// zeroes bits 255:128 too, and unlike the 256-bit one leaves the upper
/// halves out of use.
pub(crate) fn emit_xorps(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let m = sse(code, SMnem::Xorps);
    emit_sse_into(code, m, dst, vx(src), || t::xmm(src.0));
}

/// `MOVSS xmm, [base+disp]` -- load 4 bytes (single-precision) into
/// the low dword of an XMM register, zeroing the rest. Encoding:
/// `F3 0F 10 /r`. Used by [`LoadKind::F32`](crate::badc_codegen::ir::LoadKind::F32) to pull a `float`-typed lvalue
/// out of its 4-byte storage before the widening `cvtss2sd`.
pub(crate) fn emit_movss_xmm_mem(code: &mut CodeBuf, xmm: Reg, base: Reg, disp: i32) {
    let at = code.len();
    let m = sse(code, SMnem::Movss);
    super::simd::encode_into(code, m, &[vx(xmm), vm(base, disp)]);
    code.describe(at, || {
        format!(
            "{} {}, {}",
            m.name(),
            t::mem_at(base.0, disp),
            t::xmm(xmm.0)
        )
    });
}

/// `MOVSS [base+disp], xmm` -- store 4 bytes from the low dword of
/// an XMM register. Encoding: `F3 0F 11 /r`. Companion to
/// [`emit_movss_xmm_mem`]; the `StoreKind::F32` lowering uses
/// this for the final narrowed store.
pub(crate) fn emit_movss_mem_xmm(code: &mut CodeBuf, base: Reg, disp: i32, xmm: Reg) {
    let at = code.len();
    let m = sse(code, SMnem::Movss);
    super::simd::encode_into(code, m, &[vm(base, disp), vx(xmm)]);
    code.describe(at, || {
        format!(
            "{} {}, {}",
            m.name(),
            t::xmm(xmm.0),
            t::mem_at(base.0, disp)
        )
    });
}

/// `CVTSS2SD xmm, xmm` -- widen single-precision to double-precision.
/// Encoding: `F3 0F 5A /r`. The IEEE 754 single -> double widening
/// is bit-exact for every finite source value.
pub(crate) fn emit_cvtss2sd(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let m = sse(code, SMnem::Cvtss2sd);
    emit_sse_into(code, m, dst, vx(src), || t::xmm(src.0));
}

/// `CVTSD2SS xmm, xmm` -- narrow double-precision to single-precision
/// with round-to-nearest-ties-to-even (matching IEEE 754 and the
/// VM's `f64 as f32` semantics). Encoding: `F2 0F 5A /r`. Used
/// by the `StoreKind::F32` lowering before the single-precision
/// store.
pub(crate) fn emit_cvtsd2ss(code: &mut CodeBuf, dst: Reg, src: Reg) {
    let m = sse(code, SMnem::Cvtsd2ss);
    emit_sse_into(code, m, dst, vx(src), || t::xmm(src.0));
}

/// `CQO`: sign-extend rax into rdx:rax.
pub(crate) fn emit_cqo(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Cqto, None, &[]);
}

/// `CDQ` -- sign-extend eax into edx.
pub(crate) fn emit_cdq(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Cltd, None, &[]);
}

// ---- Shifts. The `D3` opcode shifts by `cl`; `C1` shifts by an
//      8-bit immediate. We expose both forms because the optimizer
//      emits constant-shift IR ops (`ShlI N`, `ShrI N`) that benefit
//      from the immediate path.

/// `op dst, cl` -- a shift / rotate by the count in `cl` (the `D3` group; the
/// reg field is the /N digit the catalog selects from the mnemonic).
pub(crate) fn emit_shift_cl(code: &mut CodeBuf, mnem: Mnem, width: u8, dst: Reg) {
    super::table::encode_into(code, mnem, Some(width), &[rw(dst, width), rw(Reg::RCX, 1)]);
}

/// `op dst, imm8` -- a shift / rotate by an immediate count (the `C1` group).
pub(crate) fn emit_shift_ri(code: &mut CodeBuf, mnem: Mnem, width: u8, dst: Reg, imm: u8) {
    super::table::encode_into(
        code,
        mnem,
        Some(width),
        &[rw(dst, width), super::table::Opnd::Imm(imm as i64)],
    );
}

// ---- Immediate-form ALU (`ADD r/m, imm`, `SUB r/m, imm`, ...). The catalog
//      selects the shortest form: the `83` imm8 group when the value fits a
//      signed byte, the accumulator form for `rax`, else the `81` imm32 group.

/// `op dst, imm` -- a register-immediate ALU operation (imm sign-extended).
pub(crate) fn emit_ri(code: &mut CodeBuf, mnem: Mnem, width: u8, dst: Reg, imm: i32) {
    super::table::encode_into(
        code,
        mnem,
        Some(width),
        &[rw(dst, width), super::table::Opnd::Imm(imm as i64)],
    );
}

// ---- 8-bit memory + setcc. Used for `LoadKind::U8` /
//      `StoreKind::I8` and for the comparison ops that produce
//      0/1 in the low byte.

/// Condition codes for `Jcc` and `setcc`. Values match Intel's CC
/// encoding so the opcode byte for `Jcc` is `0F 8X+cc` and for
/// `setcc` it is `0F 9X+cc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cc {
    /// Overflow (OF=1).
    O = 0x0,
    /// Not overflow (OF=0).
    No = 0x1,
    /// Equal / zero.
    E = 0x4,
    /// Not equal.
    Ne = 0x5,
    /// Sign (SF=1) -- the result's high bit is set; used to test a
    /// 64-bit value's bit 63.
    S = 0x8,
    /// Not sign (SF=0) -- the complement of `S`, completing the
    /// `flip` pairing.
    Ns = 0x9,
    /// Less than (signed).
    L = 0xC,
    /// Greater than (signed).
    G = 0xF,
    /// Less than or equal (signed).
    Le = 0xE,
    /// Greater than or equal (signed).
    Ge = 0xD,
    /// Below (CF=1) -- used by FP comparisons after `UCOMISD`,
    /// where the "less" result lives under the carry flag rather
    /// than the signed less-than encoding.
    B = 0x2,
    /// Below or equal (CF=1 || ZF=1) -- FP `<=`.
    Be = 0x6,
    /// Above (CF=0 && ZF=0) -- FP `>`.
    A = 0x7,
    /// Above or equal (CF=0) -- FP `>=`.
    Ae = 0x3,
    /// Parity (PF=1). After `UCOMISD` PF=1 indicates an unordered
    /// (NaN) comparison.
    P = 0xA,
    /// Not parity (PF=0). After `UCOMISD` PF=0 indicates an
    /// ordered comparison.
    Np = 0xB,
}

impl Cc {
    /// Logical complement of the condition. The cmp+branch
    /// fusion peephole calls this when a `Terminator::Bz` (test
    /// for boolean zero) lands on a compare op whose `setcc` was
    /// elided: the branch must fire on the inverted predicate.
    /// Mirror of
    /// [`super::aarch64::Cond::flip`].
    pub(crate) fn flip(self) -> Cc {
        match self {
            Cc::O => Cc::No,
            Cc::No => Cc::O,
            Cc::E => Cc::Ne,
            Cc::Ne => Cc::E,
            Cc::L => Cc::Ge,
            Cc::Ge => Cc::L,
            Cc::G => Cc::Le,
            Cc::Le => Cc::G,
            Cc::B => Cc::Ae,
            Cc::Ae => Cc::B,
            Cc::A => Cc::Be,
            Cc::Be => Cc::A,
            Cc::P => Cc::Np,
            Cc::Np => Cc::P,
            Cc::S => Cc::Ns,
            Cc::Ns => Cc::S,
        }
    }

    /// Recover a condition from its architectural nibble, the form an
    /// inline-asm flag-output constraint carries through the IR.
    pub(crate) fn from_nibble(n: u8) -> Option<Cc> {
        Some(match n {
            0x0 => Cc::O,
            0x1 => Cc::No,
            0x2 => Cc::B,
            0x3 => Cc::Ae,
            0x4 => Cc::E,
            0x5 => Cc::Ne,
            0x6 => Cc::Be,
            0x7 => Cc::A,
            0x8 => Cc::S,
            0x9 => Cc::Ns,
            0xA => Cc::P,
            0xB => Cc::Np,
            0xC => Cc::L,
            0xD => Cc::Ge,
            0xE => Cc::Le,
            0xF => Cc::G,
            _ => return None,
        })
    }

    /// The `setcc`, `cmovcc` and `jcc` mnemonics of the condition.
    pub(crate) fn mnem(self) -> [Mnem; 3] {
        use Mnem::*;
        const BY_NIBBLE: [[Mnem; 3]; 16] = [
            [Seto, Cmovo, Jo],
            [Setno, Cmovno, Jno],
            [Setb, Cmovb, Jb],
            [Setae, Cmovae, Jae],
            [Sete, Cmove, Je],
            [Setne, Cmovne, Jne],
            [Setbe, Cmovbe, Jbe],
            [Seta, Cmova, Ja],
            [Sets, Cmovs, Js],
            [Setns, Cmovns, Jns],
            [Setp, Cmovp, Jp],
            [Setnp, Cmovnp, Jnp],
            [Setl, Cmovl, Jl],
            [Setge, Cmovge, Jge],
            [Setle, Cmovle, Jle],
            [Setg, Cmovg, Jg],
        ];
        BY_NIBBLE[self as usize]
    }
}

/// `SETcc r/m8` -- write byte = 1 if condition holds, else 0. The
/// upper bits of the destination are *not* zeroed; the caller is
/// expected to pre-zero the register (the emit path uses
/// `xor r, r`).
pub(crate) fn emit_setcc_r8(code: &mut CodeBuf, cc: Cc, dst: Reg) {
    super::table::encode_into(code, cc.mnem()[0], None, &[rw(dst, 1)]);
}

/// `CMOVcc r64, r64`: `dst = src` when `cc` holds.
pub(crate) fn emit_cmovcc_rr(code: &mut CodeBuf, cc: Cc, dst: Reg, src: Reg) {
    emit_rr(code, cc.mnem()[1], 8, dst, src);
}

/// `MOVZX r64, byte ptr [base + disp]` -- load a byte zero-extended
/// into a 64-bit register. Encoding: `REX.W + 0F B6 /r`.
pub(crate) fn emit_movzx_r_mem8(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(code, Mnem::Movzx, None, &[rw(dst, 8), mw(base, disp, 1)]);
}

/// `MOVSX r64, byte ptr [base + disp]` -- load a byte sign-extended
/// into a 64-bit register. Used by [`LoadKind::I8`](crate::badc_codegen::ir::LoadKind::I8) for `signed char`
/// lvalue reads. Encoding: `REX.W + 0F BE /r`.
pub(crate) fn emit_movsx_r_mem8(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32) {
    super::table::encode_into(code, Mnem::Movsx, None, &[rw(dst, 8), mw(base, disp, 1)]);
}

/// `MOVZX r64, r/m8` -- zero-extend a byte register into a 64-bit
/// register. Encoding: `REX.W + 0F B6 /r` with `mod=11`. The REX
/// prefix also disables the AH/CH/DH/BH high-byte aliases so we
/// can treat any of the 16 GPRs as an 8-bit source.
pub(crate) fn emit_movzx_r_r8(code: &mut CodeBuf, dst: Reg, src: Reg) {
    super::table::encode_into(code, Mnem::Movzx, None, &[rw(dst, 8), rw(src, 1)]);
}

// ---- Branches. All forms encode the displacement relative to the
//      *byte after* the instruction. `JMP rel32` is 5 bytes; `Jcc
//      rel32` is 6.

/// `JMP rel32` -- unconditional branch, 5 bytes.
pub(crate) fn emit_jmp_rel32(code: &mut CodeBuf, rel32: i32) {
    code.note_branch();
    emit_rel(code, Mnem::Jmp, false, rel32);
}

/// `Jcc rel32` -- conditional branch, 6 bytes.
pub(crate) fn emit_jcc_rel32(code: &mut CodeBuf, cc: Cc, rel32: i32) {
    code.note_branch();
    emit_rel(code, cc.mnem()[2], false, rel32);
}

/// `Jmp rel8` -- short unconditional branch, 2 bytes. The target must
/// be within -128..127 of the byte after the rel8 field; the caller
/// (branch relaxation) guarantees the range.
pub(crate) fn emit_jmp_rel8(code: &mut CodeBuf, rel8: i8) {
    code.note_branch();
    emit_rel(code, Mnem::Jmp, true, rel8.into());
}

/// `Jcc rel8` -- short conditional branch, 2 bytes.
pub(crate) fn emit_jcc_rel8(code: &mut CodeBuf, cc: Cc, rel8: i8) {
    code.note_branch();
    emit_rel(code, cc.mnem()[2], true, rel8.into());
}

/// `CALL r64`: an indirect call through a register.
pub(crate) fn emit_call_r(code: &mut CodeBuf, target: Reg) {
    super::table::encode_into(code, Mnem::Call, None, &[rw(target, 8)]);
}

/// `JMP r64`: an indirect branch through a register (GNU C computed
/// goto).
pub(crate) fn emit_jmp_r(code: &mut CodeBuf, target: Reg) {
    super::table::encode_into(code, Mnem::Jmp, None, &[rw(target, 8)]);
}

/// `REX.W JMP r64`: the indirect jump that ends a Win64 epilogue, whose
/// REX.W the unwinder reads as the transfer out of the function.
pub(crate) fn emit_jmp_r_rex_w(code: &mut CodeBuf, target: Reg) {
    let mode = super::table::Mode::Bits64;
    let mut bytes =
        super::table::encode_in(mode, mode.addrsize(), Mnem::Jmp, None, &[rw(target, 8)])
            .expect("jmp r64 is in the catalog");
    super::asm::splice_rex(&mut bytes, 0, 0x48).expect("jmp r64 takes REX.W");
    let at = code.len();
    code.extend_from_slice(&bytes);
    code.describe(at, || format!("rex.W jmpq *{}", t::gpr(target.0, 8)));
}

/// `ENDBR64`. The only instruction an indirect branch may land on when
/// CET indirect-branch tracking is active; emitted under
/// `-fcf-protection=branch`. Decodes as a NOP on parts without CET.
pub(crate) fn emit_endbr64(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Endbr64, None, &[]);
}

/// `INT3`. Placed after an unconditional transfer under
/// `-mharden-sls=`, so the bytes that follow are not an architectural
/// successor the processor can speculate into.
pub(crate) fn emit_int3(code: &mut CodeBuf) {
    super::table::encode_into(code, Mnem::Int3, None, &[]);
}

/// Symbol the return thunk carries under `-mfunction-return=thunk-extern`.
pub(crate) const RETURN_THUNK_SYMBOL: &str = "__x86_return_thunk";

/// Symbol of the indirect-branch thunk for `target` under
/// `-mindirect-branch=thunk-extern`. One thunk per general register,
/// named after the 64-bit register whose value it branches to; `rsp`
/// has no thunk because no indirect branch targets it.
pub(crate) fn indirect_thunk_symbol(target: Reg) -> &'static str {
    const NAMES: [&str; 16] = [
        "__x86_indirect_thunk_rax",
        "__x86_indirect_thunk_rcx",
        "__x86_indirect_thunk_rdx",
        "__x86_indirect_thunk_rbx",
        "__x86_indirect_thunk_rsp",
        "__x86_indirect_thunk_rbp",
        "__x86_indirect_thunk_rsi",
        "__x86_indirect_thunk_rdi",
        "__x86_indirect_thunk_r8",
        "__x86_indirect_thunk_r9",
        "__x86_indirect_thunk_r10",
        "__x86_indirect_thunk_r11",
        "__x86_indirect_thunk_r12",
        "__x86_indirect_thunk_r13",
        "__x86_indirect_thunk_r14",
        "__x86_indirect_thunk_r15",
    ];
    NAMES[(target.0 & 0xf) as usize]
}

/// `CALL qword ptr [rip + disp32]` -- PC-relative indirect call
/// through a memory operand. Encoding: `FF /2` with ModR/M
/// `mod=00 reg=2 r/m=101` (the RIP-relative addressing form,
/// Intel SDM Vol. 2A, Table 2-7) + disp32. 6 bytes total. Used
/// for GOT calls on Linux x86_64; the writer patches `disp32` so
/// the load points at the right `.got` slot.
pub fn emit_call_qword_rip32(code: &mut CodeBuf, disp32: i32) {
    let mem = super::table::Opnd::RipRel {
        disp: disp32,
        width: 8,
    };
    super::table::encode_into_disp32(code, Mnem::Call, None, &[mem]);
}

/// Byte length of [`emit_call_qword_rip32`]. Used by the writer to
/// compute the `disp32` measurement origin (just after the call).
pub const CALL_QWORD_RIP32_LEN: usize = 6;

/// `JMP qword ptr [rip+disp32]` -- 6-byte indirect tail-jump
/// through a memory operand. Same `FF /4` opcode family as the
/// indirect `CALL` above; only the `/4` ModR/M extension changes
/// (4 = JMP, 2 = CALL). Used by the `Terminator::TailExt`
/// lowering to forward control
/// from a c5 trampoline to the IAT/GOT-resolved libc address
/// without disturbing the caller's argument registers or shadow
/// space. Disp32 measurement origin is the byte just past the
/// instruction; the writer (PE / ELF / Mach-O) patches `disp32`
/// to the resolved IAT / GOT slot RVA, identical to how
/// `emit_call_qword_rip32`'s site is patched.
pub(crate) fn emit_jmp_qword_rip32(code: &mut CodeBuf, disp32: i32) {
    let mem = super::table::Opnd::RipRel {
        disp: disp32,
        width: 8,
    };
    super::table::encode_into_disp32(code, Mnem::Jmp, None, &[mem]);
}

/// `MOVSXD r64, r32` -- sign-extend a 32-bit register to 64 bits.
/// Reg-to-reg form of [`emit_movsxd_r_mem`].
pub(crate) fn emit_movsxd_r_r(code: &mut CodeBuf, dst: Reg, src: Reg) {
    super::table::encode_into(code, Mnem::Movsxd, None, &[rw(dst, 8), rw(src, 4)]);
}

/// `MOVSX r64, r/m16` (register form) -- sign-extend low 16 bits.
pub(crate) fn emit_movsx_r_r16(code: &mut CodeBuf, dst: Reg, src: Reg) {
    super::table::encode_into(code, Mnem::Movsx, None, &[rw(dst, 8), rw(src, 2)]);
}

/// `MOVZX r32, r/m16` (register form) -- zero-extend low 16 bits;
/// the 32-bit write clears the upper half of the 64-bit register.
pub(crate) fn emit_movzx_r_r16(code: &mut CodeBuf, dst: Reg, src: Reg) {
    super::table::encode_into(code, Mnem::Movzx, None, &[rw(dst, 4), rw(src, 2)]);
}

/// `BSWAP r32/r64` -- reverse the register's bytes. The 32-bit form
/// zero-extends into the full 64-bit register.
pub(crate) fn emit_bswap_r(code: &mut CodeBuf, dst: Reg, width: u8) {
    super::table::encode_into(code, Mnem::Bswap, Some(width), &[rw(dst, width)]);
}

/// `MOVSX r64, r/m8` (register form) -- sign-extend low 8 bits.
/// REX is always emitted to access the new-encoding 8-bit subregs
/// (`sil` / `dil` / `bpl` / `spl`) instead of the legacy AH/CH/etc.
pub(crate) fn emit_movsx_r_r8(code: &mut CodeBuf, dst: Reg, src: Reg) {
    super::table::encode_into(code, Mnem::Movsx, None, &[rw(dst, 8), rw(src, 1)]);
}

/// `MOVSXD r64, [base + index * scale]` -- 32-bit signed indexed load.
pub(crate) fn emit_movsxd_r_sib(code: &mut CodeBuf, dst: Reg, base: Reg, index: Reg, scale: u8) {
    super::table::encode_into(
        code,
        Mnem::Movsxd,
        None,
        &[rw(dst, 8), msib(base, index, scale, 4)],
    );
}

/// A load of `mem_width` bytes from `[base + index * scale + disp]` into
/// `dst` at `dst_width` by `mnem` (`mov`, `movsx`, `movzx`, `movsxd`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_load_sib_disp(
    code: &mut CodeBuf,
    mnem: Mnem,
    (dst_width, mem_width): (u8, u8),
    dst: Reg,
    (base, index, scale, disp): (Reg, Reg, u8, i32),
) {
    let width = (mnem == Mnem::Mov).then_some(dst_width);
    let mem = super::table::Opnd::Mem {
        base: base.0,
        index: Some(index.0),
        scale,
        disp,
        width: mem_width,
    };
    super::table::encode_into(code, mnem, width, &[rw(dst, dst_width), mem]);
}

/// `lea dst, [base + index * scale + disp]`.
pub fn emit_lea_sib_disp(
    code: &mut CodeBuf,
    dst: Reg,
    (base, index, scale, disp): (Reg, Reg, u8, i32),
) {
    let mem = super::table::Opnd::Mem {
        base: base.0,
        index: Some(index.0),
        scale,
        disp,
        width: 8,
    };
    super::table::encode_into(code, Mnem::Lea, Some(8), &[rw(dst, 8), mem]);
}

/// A store of `width` bytes of `src` to `[base + index * scale + disp]`.
pub(crate) fn emit_store_sib_disp(
    code: &mut CodeBuf,
    width: u8,
    (base, index, scale, disp): (Reg, Reg, u8, i32),
    src: Reg,
) {
    let mem = super::table::Opnd::Mem {
        base: base.0,
        index: Some(index.0),
        scale,
        disp,
        width,
    };
    super::table::encode_into(code, Mnem::Mov, Some(width), &[mem, rw(src, width)]);
}

/// `MOV r64, [base + index * scale]` -- 64-bit indexed load.
pub(crate) fn emit_mov_r_sib(code: &mut CodeBuf, dst: Reg, base: Reg, index: Reg, scale: u8) {
    super::table::encode_into(
        code,
        Mnem::Mov,
        Some(8),
        &[rw(dst, 8), msib(base, index, scale, 8)],
    );
}

/// `LEA r32/r64, [base + index * scale]` at `width` (4 or 8).
pub(crate) fn emit_lea_r_sib_w(
    code: &mut CodeBuf,
    width: u8,
    dst: Reg,
    base: Reg,
    index: Reg,
    scale: u8,
) {
    super::table::encode_into(
        code,
        Mnem::Lea,
        Some(width),
        &[rw(dst, width), msib(base, index, scale, width)],
    );
}

/// The x87 or MXCSR instruction `name` (`fldt`, `fstpl`, `fnstcw`,
/// `stmxcsr`, ...) on `disp(base)`, in the form the assembler gives it.
pub(crate) fn emit_fp_mem(code: &mut CodeBuf, name: &'static str, base: Reg, disp: i32) {
    let at = code.len();
    let mem = [vm(base, disp)];
    match name {
        "stmxcsr" => super::simd::encode_into(code, SMnem::Stmxcsr, &mem),
        "ldmxcsr" => super::simd::encode_into(code, SMnem::Ldmxcsr, &mem),
        _ => {
            let (op, width) = super::x87::lookup(name).expect("an x87 mnemonic");
            let mut bytes = Vec::new();
            super::asm::encode_x87(&mut bytes, super::table::Mode::Bits64, 8, op, width, &mem)
                .unwrap_or_else(|e| panic!("native emit: {e}"));
            code.extend_from_slice(&bytes);
        }
    }
    code.describe(at, || format!("{name} {}", t::mem_at(base.0, disp)));
}

/// `movq %gs:disp, r` or, with `store`, `movq r, %gs:disp`.
pub(crate) fn emit_mov_gs(code: &mut CodeBuf, store: bool, r: Reg, disp: i32) {
    let at = code.len();
    emit_byte(code, 0x65);
    code.prefix_next(at, t::segment, 0x65);
    let mem = super::table::Opnd::AbsMem { disp, width: 8 };
    let ops = if store {
        [mem, rw(r, 8)]
    } else {
        [rw(r, 8), mem]
    };
    super::table::encode_into(code, Mnem::Mov, Some(8), &ops);
}

// ------------------------------------------------------------------
// `_start` stub.
//
// Linux x86_64 process startup hands control to `e_entry` with `rsp`
// pointing at argc:
//   [rsp + 0]  : argc
//   [rsp + 8]  : argv[0]
//   [rsp + 16] : argv[1]
//   ...
//
// We load argc/argv into rdi/rsi, call main, then call libc `exit`
// through the GOT so atexit hooks and stdio flushing run -- without
// that, printf("...\n") to a pipe loses output because glibc
// block-buffers non-tty stdout.
// ------------------------------------------------------------------

// ------------------------------------------------------------------
// Branch fixups. Bytecode branches target absolute ent_pcs, but
// the native PC of those targets isn't known until the whole function
// body is laid out. Two-pass approach mirrors aarch64.rs: emit a
// 5-byte (jmp / call) placeholder, record (offset,
// target bc PC, kind), patch after the walk.
// ------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub(crate) enum BranchKind {
    Jmp,
    Call,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Fixup {
    /// Byte offset within `code` of the placeholder's first byte.
    pub(crate) native_offset: usize,
    pub(crate) target_ent_pc: usize,
    pub(crate) kind: BranchKind,
}

impl super::ssa::emit_common::Moves for Fixup {
    fn move_to(&mut self, start: super::ssa::emit_common::PartStart) {
        self.native_offset += start.code;
    }
}

// ------------------------------------------------------------------
// Lowering pass. Walks every SSA function once, emits native code
// per Inst, and records branch fixups for later patching. The phase
// order is `ssa::emit_common::lower_unit`'s; this is its x86_64 half.
// ------------------------------------------------------------------

/// What only this target produces.
#[derive(Default)]
struct X64Output {
    fixups: Vec<Fixup>,
    fn_unwind: Vec<super::FnUnwind>,
    asm_text_abs_refs: Vec<super::AsmTextAbsRef>,
    abs_addr_refs: Vec<super::AbsAddrRef>,
}

/// The x86_64 half of the lowering shell: the callee tables this target
/// derives, and the encodings behind
/// [`super::ssa::emit_common::LowerTarget`].
struct X64Lower<'p> {
    /// Per-callee declared return type, read by the tail-call conversion to
    /// compare extension contracts.
    ret_tags: alloc::collections::BTreeMap<usize, i64>,
    /// Every function's entry PC -> its name, defined or extern (an extern
    /// function referenced by address gets an ent_pc placeholder too). A
    /// `%c` function operand a replacement `call` in a section relocates
    /// against resolves its `ImmCode` ent_pc through this.
    fn_name_by_pc: alloc::collections::BTreeMap<usize, &'p str>,
    /// Entry PC -> the x87 code a direct call of the XF routine there
    /// stands for, on linux-x64 (`x87_routines`).
    x87_routines:
        alloc::collections::BTreeMap<usize, &'static [&'static [super::x87_routines::Insn]]>,
}

impl<'p> X64Lower<'p> {
    fn new(program: &'p Program) -> Self {
        let fn_name_by_pc: alloc::collections::BTreeMap<usize, &'p str> = program
            .symbols
            .iter()
            .filter(|s| s.is_fun_entity() && !s.name.is_empty())
            .map(|s| (s.val as usize, s.link_name()))
            .collect();
        let x87_routines = match program.target {
            Target::ElfX64(_) => (fn_name_by_pc.iter())
                .filter_map(|(&pc, name)| Some((pc, super::x87_routines::body(name)?)))
                .collect(),
            _ => alloc::collections::BTreeMap::new(),
        };
        Self {
            ret_tags: alloc::collections::BTreeMap::new(),
            fn_name_by_pc,
            x87_routines,
        }
    }
}

impl super::ssa::emit_common::LowerTarget for X64Lower<'_> {
    type Fixup = Fixup;
    type Output = X64Output;

    const ARCH: &'static str = "x86_64";
    const ERR_TAG: &'static str = " (x86_64)";
    const WALK_PASS: &'static str = "ssa_emit_x86_64 (block walk)";
    // `.align` takes a byte count on x86-64 ELF.
    const FILE_ASM_ALIGN_POW2: bool = false;
    const FILE_ASM_COMMENTS: crate::badc_codegen::asm::AsmComments =
        crate::badc_codegen::asm::AsmComments::X86;
    const WEAK_ADDR_PCREL: Option<i64> = Some(-4);

    const PASSES: &'static [super::ssa::pipeline::Pass] = &[];

    fn note_callees(&mut self, funcs: &[crate::badc_codegen::ir::FunctionSsa]) {
        self.ret_tags = (funcs.iter())
            .filter_map(|f| f.ret_type_tag.map(|tag| (f.ent_pc, tag)))
            .collect();
    }

    /// A cross-TU callee's return type comes off its declaration in this
    /// unit, the same place the definition's would. A declaration without
    /// a prototype states no return contract a tail call could rely on.
    fn note_extern_callee(&mut self, sym: &crate::badc_codegen::symbol::Symbol) {
        if sym.prototyped() {
            self.ret_tags.insert(sym.val as usize, sym.type_);
        }
    }

    #[cfg(feature = "std")]
    fn dump_function(
        &self,
        func: &crate::badc_codegen::ir::FunctionSsa,
        alloc_for: &super::ssa::reg_alloc::Allocation,
        ok: bool,
        out: &mut super::ssa::dump::SsaDump,
    ) {
        out.push_str(&alloc::format!(
            "; --- SSA dump (ok={ok}) ent_pc={ent_pc} ---\n; name={name}\n",
            ent_pc = func.ent_pc,
            name = func.name,
        ));
        out.function(func, alloc_for);
    }

    fn align_entry(
        _own: &mut X64Output,
        st: &mut super::ssa::emit_common::LowerState,
        fn_align: usize,
        lead: usize,
    ) {
        let end = st.code.len() + lead;
        emit_nop_fill(&mut st.code, end.next_multiple_of(fn_align) - end);
    }

    fn entry_nops(code: &mut CodeBuf, n: u32) {
        for _ in 0..n {
            emit_nop(code);
        }
    }

    fn emit_function(
        &self,
        own: &mut X64Output,
        fe: super::ssa::emit_common::FunctionEmit<'_>,
        inputs: &super::ssa::emit_common::FunctionInputs<'_>,
        func: &crate::badc_codegen::ir::FunctionSsa,
        alloc_for: &super::ssa::reg_alloc::Allocation,
        target: Target,
        native: &NativeOptions,
        imports: &super::ResolvedImports,
        entry: super::FunctionEntry,
    ) -> super::ssa::emit_common::Emit {
        // A `%c` function operand a replacement `call` / `jmp` in a section
        // relocates against: each `ImmCode` value id maps to its callee's
        // name via the entry PC.
        let extern_code_names: alloc::collections::BTreeMap<u32, alloc::string::String> = func
            .insts
            .iter()
            .enumerate()
            .filter_map(|(v, inst)| match inst {
                super::super::ir::Inst::ImmCode(pc) => self
                    .fn_name_by_pc
                    .get(pc)
                    .map(|n| (v as u32, alloc::string::String::from(*n))),
                _ => None,
            })
            .collect();
        let mut cx = fe.cx;
        super::emit::emit_function(
            func,
            alloc_for,
            target,
            &mut cx,
            &mut own.fixups,
            fe.got_fixups,
            inputs.extern_data_names,
            &extern_code_names,
            inputs.extern_tls_names,
            imports,
            &self.ret_tags,
            // Variant II places the block at `tp - roundup(memsz, align)`.
            (inputs.tls.0)
                .next_multiple_of(crate::badc_codegen::layout::tls_image_align(inputs.tls.1)),
            &mut own.fn_unwind,
            inputs.name2entpc,
            &self.x87_routines,
            fe.asm_section_text_refs,
            &mut own.asm_text_abs_refs,
            fe.asm_text_labels,
            &mut own.abs_addr_refs,
            native.no_fp_regs,
            native.strict_align,
            fe.rodata,
            native.output_kind == super::OutputKind::Relocatable && !native.pic,
            native.abs32_addrs(target),
            native.hardening,
            native.stack_protect.resolved_for(target, native.code_model),
            entry,
            native.fixed_regs,
            native.optimizes(),
            (native.makes_sibling_calls(), native.red_zone),
            native.branch_padding(),
        )
    }

    fn join(own: &mut X64Output, part: X64Output, start: super::ssa::emit_common::PartStart) {
        use super::ssa::emit_common::join;
        let X64Output {
            fixups,
            fn_unwind,
            asm_text_abs_refs,
            abs_addr_refs,
        } = part;
        assert!(
            asm_text_abs_refs.is_empty(),
            "a function with assembly was emitted apart"
        );
        join(&mut own.fixups, fixups, start);
        join(&mut own.fn_unwind, fn_unwind, start);
        join(&mut own.abs_addr_refs, abs_addr_refs, start);
    }

    fn after_functions(
        &self,
        st: &mut super::ssa::emit_common::LowerState,
        native: &NativeOptions,
    ) {
        if !native.profiling.record_mcount {
            st.mcount_sites.clear();
        }
    }

    /// `rsp`, at which the return address is.
    const FRAME_AT_ENTRY: (u64, i64) = (7, 8);

    fn described<'s>(
        own: &'s X64Output,
        st: &'s super::ssa::emit_common::LowerState,
    ) -> alloc::collections::BTreeMap<usize, super::ssa::frame_table::Described<'s>> {
        let framed = own.fn_unwind.iter().filter(|u| !u.leaf);
        let of = |u: &'s super::FnUnwind| {
            let early = st.early_return_at(u.begin).map(|e| e.exit);
            let ops = super::ssa::cfi::x64_frame_ops(u, early);
            let (begin, landings) = (u.begin as usize, u.landings.as_slice());
            let described = super::ssa::frame_table::Described {
                ops,
                landings,
                early,
            };
            (begin, described)
        };
        framed.map(of).collect()
    }

    fn take_fixups(own: &mut X64Output) -> Vec<Fixup> {
        core::mem::take(&mut own.fixups)
    }

    fn fixup_native_offset(f: &Fixup) -> usize {
        f.native_offset
    }

    fn fixup_target_ent_pc(f: &Fixup) -> usize {
        f.target_ent_pc
    }

    fn fixup_is_tail(f: &Fixup) -> bool {
        matches!(f.kind, BranchKind::Jmp)
    }

    fn apply_fixups(
        code: &mut [u8],
        fixups: &[Fixup],
        pc_to_native: &[usize],
        pc_extent: usize,
    ) -> Result<(), C5Error> {
        apply_fixups(code, fixups, pc_to_native, pc_extent)
    }

    // The writer rewrites an `is_data_load` fixup's `lea` into the `mov`.
    fn address_to_slot_load(_code: &mut [u8], _at: usize) -> Result<(), C5Error> {
        Ok(())
    }

    fn emit_plt_trampolines(
        code: &mut CodeBuf,
        got_fixups: &mut Vec<GotFixup>,
        n_imports: usize,
    ) -> Vec<usize> {
        emit_plt_trampolines(code, got_fixups, n_imports)
    }

    fn apply_plt_call_fixups(
        code: &mut [u8],
        fixups: &[PltCallFixup],
        trampoline_offsets: &[usize],
    ) -> Result<(), C5Error> {
        apply_plt_call_fixups(code, fixups, trampoline_offsets)
    }

    fn entry_native_offset(pc_to_native: &[usize], entry_pc: usize) -> Result<usize, C5Error> {
        Ok(pc_to_native.get(entry_pc).copied().unwrap_or(usize::MAX))
    }

    /// `-m32` narrows the object to i386, whose frame register numbering and
    /// alignment factors differ from x86-64's.
    fn cfi_target(native: &NativeOptions) -> super::ssa::cfi::CfiTarget {
        super::ssa::cfi::CfiTarget {
            arch: match native.elf_class {
                crate::badc_codegen::ElfClass::Elf32 => super::ssa::cfi::CfiArch::X86,
                crate::badc_codegen::ElfClass::Elf64 => super::ssa::cfi::CfiArch::X86_64,
            },
            addr_bytes: native.elf_class.addr_size() as u8,
        }
    }

    fn install(own: X64Output, build: &mut Build) {
        build.fn_unwind = own.fn_unwind;
        build.asm_text_abs_refs = own.asm_text_abs_refs;
        build.abs_addr_refs = own.abs_addr_refs;
    }
}

pub(crate) fn lower(
    evaluate: crate::badc_codegen::passes::ipsccp::CtfeEvaluator,
    program: &Program,
    target: Target,
    native: NativeOptions,
    imports: &super::ResolvedImports,
    prebuilt: Option<super::ssa::shadow::PrebuiltSsa>,
    mode: super::LowerMode,
) -> Result<Build, C5Error> {
    super::ssa::emit_common::lower_unit(
        evaluate,
        X64Lower::new(program),
        program,
        target,
        native,
        imports,
        prebuilt,
        mode,
    )
}

fn apply_fixups(
    code: &mut [u8],
    fixups: &[Fixup],
    pc_to_native: &[usize],
    pc_extent: usize,
) -> Result<(), C5Error> {
    for f in fixups {
        if f.target_ent_pc > pc_extent {
            return Err(C5Error::internal(format!(
                "native codegen (x86_64): branch target {} past end of PC space",
                f.target_ent_pc
            )));
        }
        let target = pc_to_native[f.target_ent_pc];
        if target == usize::MAX {
            return Err(C5Error::internal(format!(
                "native codegen (x86_64): branch target {} did not land on an instruction",
                f.target_ent_pc
            )));
        }
        // The rel32 displacement is computed from the byte *after*
        // the placeholder. Layouts:
        //   JMP rel32:  E9 dd dd dd dd        (5 bytes, rel32 at +1)
        //   CALL rel32: E8 dd dd dd dd        (5 bytes, rel32 at +1)
        let (placeholder_len, rel32_offset) = match f.kind {
            BranchKind::Jmp => (5usize, 1usize),
            BranchKind::Call => (5usize, 1usize),
        };
        let after = (f.native_offset + placeholder_len) as i64;
        let rel32 = (target as i64 - after) as i32;
        let lo = f.native_offset + rel32_offset;
        code[lo..lo + 4].copy_from_slice(&rel32.to_le_bytes());
    }
    Ok(())
}

pub(crate) use super::PltCallFixup;

/// Append one PLT trampoline per import. Each trampoline is a
/// single 6-byte `JMP qword ptr [rip + disp32]` whose disp32 is
/// patched by the per-format writer (via the recorded
/// `GotFixup`) to point at the GOT/IAT slot. libc's `RET`
/// returns directly to the original `CALL rel32` caller, so the
/// trampoline costs one branch on the call path -- predicted
/// after the first hit.
fn emit_plt_trampolines(
    code: &mut CodeBuf,
    got_fixups: &mut Vec<GotFixup>,
    n_imports: usize,
) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(n_imports);
    for import_index in 0..n_imports {
        let tramp_off = code.len();
        offsets.push(tramp_off);
        // Same `GotFixup` shape the inline indirect-call site used.
        // The writer reads `instr_offset` as the byte position of the
        // instruction whose disp32 needs the GOT-slot RVA; the JMP's
        // encoding puts disp32 at byte 2.
        got_fixups.push(GotFixup {
            instr_offset: tramp_off,
            part: AddrPart::Whole,
            import_index,
            is_data_load: false,
        });
        emit_jmp_qword_rip32(code, 0);
    }
    offsets
}

/// Resolve every `PltCallFixup` against the trampoline byte
/// offsets. CALL rel32 / JMP rel32 measure their displacement
/// from the byte just past the instruction (5 bytes long).
fn apply_plt_call_fixups(
    code: &mut [u8],
    fixups: &[PltCallFixup],
    trampoline_offsets: &[usize],
) -> Result<(), C5Error> {
    const REL32_INSTR_LEN: usize = 5;
    for fx in fixups {
        let tramp_off = *trampoline_offsets.get(fx.import_index).ok_or_else(|| {
            C5Error::internal(format!(
                "PLT call fixup at offset {} references import {} but only \
                 {} trampolines were emitted",
                fx.instr_offset,
                fx.import_index,
                trampoline_offsets.len()
            ))
        })?;
        if fx.is_addr {
            // Address-of sites (`lea` taking the import's address)
            // resolve through a `FuncFixup` to the trampoline offset
            // in the local-image path, so the writer's func-fixup
            // pass patches them. Nothing to do here.
            continue;
        }
        let after = fx.instr_offset + REL32_INSTR_LEN;
        let rel32 = (tramp_off as i64 - after as i64) as i32;
        // Opcode byte at instr_offset: 0xE8 (CALL rel32) or
        // 0xE9 (JMP rel32). The lower-pass already wrote the
        // correct opcode; we only patch the disp32 field at
        // `instr_offset + 1`.
        code[fx.instr_offset + 1..fx.instr_offset + 1 + 4].copy_from_slice(&rel32.to_le_bytes());
    }
    Ok(())
}

/// Recover a function's Win64 unwind descriptor from its emitted
/// prologue bytes, which the tests check against the [`super::FnUnwind`]
/// the emitter records. The decode matches this backend's own fixed prologue
/// grammar, not arbitrary machine code: an optional `endbr64` and the
/// patchable-entry NOPs and `-pg` call ahead of the frame, then `55`
/// (push rbp) and either `48 89 E5` (mov rbp,rsp) or the Win64 save block
/// (`emit_win64_saves`): pushes of callee-saved registers, an optional
/// `sub rsp,ib`, `movups [rsp+d], xmm` saves and `lea rbp, [rsp+d]`. Then an
/// optional `sub rsp,N` (`48 83 EC ib` or `48 81 EC id`) not followed by a
/// probe store -- a larger frame lowers to probed page steps with no single
/// `sub` to read, so the alloc is left out of the codes (the body still
/// unwinds through the frame pointer). The System V pushes follow that
/// `sub` and are not described. A frame with no pointer is `push rax` for 8
/// bytes or `sub rsp` steps, each with its probe past one unprobed step,
/// the pushes behind them, rbp among them, and a `sub rsp` for the
/// outgoing-argument area, each a step; on Win64 the pushes come first, then
/// `push rax` or a `sub rsp` behind the probes of its pages, then the xmm
/// saves. A leaf emits none of the above, and any
/// other shape is described as a frameless leaf -- safe (the unwinder
/// returns off the top-of-stack RA) rather than codes that do not match the
/// prologue. The test of a return taken ahead of the frame places `push rbp`
/// at `frame_start` (0 when none), where the decode starts.
#[cfg(test)]
pub(crate) fn decode_x86_64_prologue_unwind(
    text: &[u8],
    begin: u32,
    end: u32,
    prologue_end: u32,
    frame_start: u32,
) -> super::FnUnwind {
    let uw = super::FnUnwind {
        begin,
        end,
        leaf: true,
        ..super::FnUnwind::default()
    };
    let b = begin as usize;
    let pe = (prologue_end as usize).min(text.len());
    if b >= pe {
        return uw;
    }
    match decode_frame(&text[b..pe], frame_start.saturating_sub(begin) as usize) {
        Some(steps) => super::FnUnwind {
            leaf: false,
            steps,
            ..uw
        },
        None => uw,
    }
}

/// The steps of the frame [`decode_x86_64_prologue_unwind`] reads in
/// `window`, `frame` bytes in when an early return's test precedes it.
#[cfg(test)]
fn decode_frame(window: &[u8], frame: usize) -> Option<Vec<(u32, super::PrologueStep)>> {
    use super::PrologueStep as S;
    let mut fp = frame;
    // Entry instructions that leave the stack alone: `endbr64`, the
    // one-byte NOP, the five-byte NOP of `-mnop-mcount`, `call rel32`.
    if fp == 0 {
        loop {
            let rest = &window[fp.min(window.len())..];
            if rest.starts_with(&[0xF3, 0x0F, 0x1E, 0xFA]) {
                fp += 4;
            } else if rest.starts_with(&[0x90]) {
                fp += 1;
            } else if rest.starts_with(&[0x0F, 0x1F, 0x44, 0x00, 0x00]) || rest.starts_with(&[0xE8])
            {
                fp += 5;
            } else {
                break;
            }
        }
    }
    let at = |i: usize| window.get(i..).unwrap_or(&[]);
    // `sub rsp, N` == REX.W 0x83 /5 ib or REX.W 0x81 /5 id (modrm 0xEC).
    let sub = |rest: &[u8]| match *rest {
        [0x48, 0x83, 0xEC, imm8, ..] if imm8 < 0x80 => Some((u32::from(imm8), 4)),
        [0x48, 0x81, 0xEC, a, b, c, d, ..] => Some((u32::from_le_bytes([a, b, c, d]), 7)),
        _ => None,
    };
    // The probe store, `mov qword [rsp], 0`.
    let probe = [0x48u8, 0xC7, 0x04, 0x24, 0x00, 0x00, 0x00, 0x00];
    // `movups [rsp + d], xmm`: 0F 11, ModRM rm=100 with SIB 24, mod 00, 01 or
    // 10; xmm8..15 behind REX.R (0x44). `vmovups` has C5 F8 or C5 78 for 0F.
    let xmm_saves = |mut fp: usize, steps: &mut Vec<(u32, S)>| loop {
        let (high, prefix, rest) = match at(fp) {
            [0x44, 0x0F, rest @ ..] => (8, 2, rest),
            [0x0F, rest @ ..] => (0, 1, rest),
            [0xC5, 0x78, rest @ ..] => (8, 2, rest),
            [0xC5, 0xF8, rest @ ..] => (0, 2, rest),
            _ => return fp,
        };
        let (xmm, off, len) = match *rest {
            [0x11, m, 0x24, ..] if m & 0xC7 == 0x04 => (high + (m >> 3 & 7), 0, 3),
            [0x11, m, 0x24, d, ..] if m & 0xC7 == 0x44 && d < 0x80 => {
                (high + (m >> 3 & 7), u32::from(d), 4)
            }
            [0x11, m, 0x24, a, b, c, d, ..] if m & 0xC7 == 0x84 => {
                (high + (m >> 3 & 7), u32::from_le_bytes([a, b, c, d]), 7)
            }
            _ => return fp,
        };
        fp += len + prefix;
        steps.push((fp as u32, S::SaveXmm { xmm, off }));
    };
    // The Win64 probes of the pages below rsp: `mov qword [rsp + d32], 0`,
    // or the loop `mov r11, -4096`, `mov qword [rsp + r11], 0`, `sub r11,
    // 4096`, `cmp r11, i32`, `jne`.
    let probes = |mut fp: usize| loop {
        fp += match *at(fp) {
            [0x48, 0xC7, 0x84, 0x24, _, _, _, _, 0, 0, 0, 0, ..] => 12,
            [0x49, 0xC7, 0xC3, ..] | [0x49, 0x81, 0xEB | 0xFB, ..] => 7,
            [0x4A, 0xC7, 0x04, 0x1C, 0, 0, 0, 0, ..] => 8,
            [0x0F, 0x85, ..] => 6,
            _ => return fp,
        };
    };
    // A frame record: `push rbp`, then `mov rbp, rsp` or the Win64 block.
    let framed = |mut fp: usize| -> Option<Vec<(u32, S)>> {
        if at(fp).first() != Some(&0x55) {
            return None;
        }
        fp += 1;
        let mut steps = alloc::vec![(fp as u32, S::Push(Reg::RBP.0))];
        if at(fp).starts_with(&[0x48, 0x89, 0xE5]) {
            fp += 3;
            steps.push((fp as u32, S::SetFrame(0)));
        } else {
            // rbx, rsi, rdi, then r12..r15 behind REX.B.
            loop {
                let (r, len) = match *at(fp) {
                    [b @ (0x53 | 0x56 | 0x57), ..] => (b - 0x50, 1),
                    [0x41, b @ 0x54..=0x57, ..] => (b - 0x50 + 8, 2),
                    _ => break,
                };
                fp += len;
                steps.push((fp as u32, S::Push(r)));
            }
            if let Some((n, len)) = sub(at(fp)) {
                fp += len;
                steps.push((fp as u32, S::Alloc(n)));
            }
            fp = xmm_saves(fp, &mut steps);
            // `lea rbp, [rsp + d]`: 48 8D, ModRM reg=101 rm=100, SIB 24.
            let (off, len) = match *at(fp) {
                [0x48, 0x8D, 0x6C, 0x24, d, ..] if d < 0x80 => (u32::from(d), 5),
                [0x48, 0x8D, 0xAC, 0x24, a, b, c, d, ..] => (u32::from_le_bytes([a, b, c, d]), 8),
                _ => return None,
            };
            fp += len;
            steps.push((fp as u32, S::SetFrame(off)));
        }
        // Single when no probe store (`mov qword [rsp], 0`) follows it.
        if let Some((n, len)) = sub(at(fp))
            && !at(fp + len).starts_with(&probe)
        {
            steps.push(((fp + len) as u32, S::Alloc(n)));
        }
        Some(steps)
    };
    // A frame with no pointer: `push rax` for 8 bytes, or `sub rsp` steps
    // each with its probe past one unprobed step, then the callee-saved
    // pushes, rbp among them.
    let pointerless = |mut fp: usize| -> Option<Vec<(u32, S)>> {
        let mut steps = Vec::new();
        if at(fp).first() == Some(&0x50) {
            fp += 1;
            steps.push((fp as u32, S::Alloc(8)));
        }
        while let Some((n, len)) = sub(at(probes(fp))) {
            fp = probes(fp) + len;
            if at(fp).starts_with(&probe) {
                fp += probe.len();
            }
            steps.push((fp as u32, S::Alloc(n)));
        }
        loop {
            let (r, len) = match *at(fp) {
                [b @ (0x53 | 0x55 | 0x56 | 0x57), ..] => (b - 0x50, 1),
                [0x41, b @ 0x54..=0x57, ..] => (b - 0x50 + 8, 2),
                _ => break,
            };
            fp += len;
            steps.push((fp as u32, S::Push(r)));
        }
        // The outgoing-argument area below the pushes, or on Win64 the whole
        // allocation and the xmm saves into it.
        let alloc = sub(at(probes(fp))).filter(|_| !steps.is_empty());
        if let Some((n, len)) = alloc {
            fp = probes(fp) + len;
            steps.push((fp as u32, S::Alloc(n)));
        } else if at(fp).first() == Some(&0x50) && !steps.is_empty() {
            fp += 1;
            steps.push((fp as u32, S::Alloc(8)));
        }
        if steps
            .iter()
            .all(|s| matches!(s.1, S::Push(_)) || s.0 as usize == fp)
        {
            fp = xmm_saves(fp, &mut steps);
        }
        // A `mov rbp, rsp` past pushes is a frame record out of order.
        let record = at(fp).starts_with(&[0x48, 0x89, 0xE5]);
        (!steps.is_empty() && !record).then_some(steps)
    };
    framed(fp).or_else(|| pointerless(fp))
}

// ------------------------------------------------------------------
// Encoder unit tests. Expected byte sequences come from the cross-check
// described at the encoders.
// ------------------------------------------------------------------

#[cfg(test)]
mod tests {
    /// The SIB forms of `movss` / `movsd` match the assembler's encoding,
    /// an rbp base taking a zero disp8 and an extended index taking REX.X.
    #[test]
    fn sse_scalar_moves_take_any_sib_operand() {
        let enc = |single, store, x: u8, b: u8, i: u8, s: u8, d: i32| {
            let mem = (Reg(b), Reg(i), s, d);
            assemble(|c| emit_fp_mov_sib(c, single, store, Reg(x), mem))
        };
        assert_eq!(
            enc(false, false, 2, 7, 0, 8, 0),
            [0xF2, 0x0F, 0x10, 0x14, 0xC7]
        );
        assert_eq!(
            enc(true, true, 9, 13, 12, 4, 0x10),
            [0xF3, 0x47, 0x0F, 0x11, 0x4C, 0xA5, 0x10]
        );
        assert_eq!(
            enc(false, false, 0, 5, 1, 8, 0),
            [0xF2, 0x0F, 0x10, 0x44, 0xCD, 0x00]
        );
        assert_eq!(
            enc(false, false, 1, 0, 3, 8, 0x1000),
            [0xF2, 0x0F, 0x10, 0x8C, 0xD8, 0x00, 0x10, 0x00, 0x00]
        );
        assert_eq!(
            enc(true, true, 15, 4, 9, 4, -8),
            [0xF3, 0x46, 0x0F, 0x11, 0x7C, 0x8C, 0xF8]
        );
    }

    use super::*;
    use crate::badc_codegen::ssa::code_buf::CodeBuf;
    use alloc::vec;

    fn assemble<F: FnOnce(&mut CodeBuf)>(f: F) -> Vec<u8> {
        let mut buf = CodeBuf::default();
        f(&mut buf);
        buf.into_bytes()
    }

    /// The 16-bit store, over the low and the extended registers, a
    /// base that takes a displacement byte, and one that takes a SIB.
    /// Bytes from LLVM's assembler.
    #[test]
    fn mov_mem_r16() {
        let b = |base, disp, src| assemble(|c| emit_mov_mem_r16(c, Reg(base), disp, Reg(src)));
        assert_eq!(b(1, 8, 0), [0x66, 0x89, 0x41, 0x08]);
        assert_eq!(b(9, 8, 8), [0x66, 0x45, 0x89, 0x41, 0x08]);
        assert_eq!(b(5, -8, 6), [0x66, 0x89, 0x75, 0xF8]);
        let sib = [0x66, 0x44, 0x89, 0x94, 0x24, 0x00, 0x10, 0x00, 0x00];
        assert_eq!(b(4, 0x1000, 10), sib);
        assert_eq!(b(13, 0, 0), [0x66, 0x41, 0x89, 0x45, 0x00]);
    }

    /// Bytes from LLVM's assembler.
    #[test]
    fn cmovcc_rr() {
        let b = |cc, d, s| assemble(|c| emit_cmovcc_rr(c, cc, Reg(d), Reg(s)));
        assert_eq!(b(Cc::Ne, 0, 1), [0x48, 0x0F, 0x45, 0xC1]);
        assert_eq!(b(Cc::L, 10, 9), [0x4D, 0x0F, 0x4C, 0xD1]);
        assert_eq!(b(Cc::Ae, 15, 7), [0x4C, 0x0F, 0x43, 0xFF]);
    }

    #[test]
    fn mov_rdi_rax() {
        // mov rdi, rax  ->  48 89 C7
        assert_eq!(
            assemble(|c| emit_mov_rr(c, Reg::RDI, Reg::RAX)),
            vec![0x48, 0x89, 0xC7]
        );
    }

    #[test]
    fn bswap_and_16bit_swap_forms() {
        // bswap rax -> 48 0F C8; bswap ecx -> 0F C9
        assert_eq!(
            assemble(|c| emit_bswap_r(c, Reg::RAX, 8)),
            vec![0x48, 0x0F, 0xC8]
        );
        assert_eq!(assemble(|c| emit_bswap_r(c, Reg::RCX, 4)), vec![0x0F, 0xC9]);
        // movzx eax, di -> 0F B7 C7; rol ax, 8 -> 66 C1 C0 08
        assert_eq!(
            assemble(|c| emit_movzx_r_r16(c, Reg::RAX, Reg::RDI)),
            vec![0x0F, 0xB7, 0xC7]
        );
        assert_eq!(
            assemble(|c| emit_shift_ri(c, Mnem::Rol, 2, Reg::RAX, 8)),
            vec![0x66, 0xC1, 0xC0, 0x08]
        );
    }

    #[test]
    fn test_rax_rax_is_three_bytes() {
        // test rax, rax  ->  48 85 C0 -- the compare-with-zero form,
        // shorter than `cmp rax, 0` (48 81 F8 00 00 00 00).
        assert_eq!(
            assemble(|c| emit_rr(c, Mnem::Test, 8, Reg::RAX, Reg::RAX)),
            vec![0x48, 0x85, 0xC0]
        );
    }

    #[test]
    fn test_immediate_forms() {
        // testb $1, %sil -> 40 F6 C6 01 (REX names sil, not dh);
        // testb $0x80, %al -> A8 80; testl $0x8000, %r8d ->
        // 41 F7 C0 00 80 00 00; testq $-8, %rdx -> 48 F7 C2 F8 FF FF FF;
        // testl $0xffffffff, %ecx -> F7 C1 FF FF FF FF
        let t = |w, r, imm| assemble(|c| emit_ri(c, Mnem::Test, w, r, imm));
        assert_eq!(t(1, Reg::RSI, 1), vec![0x40, 0xF6, 0xC6, 0x01]);
        assert_eq!(t(1, Reg::RAX, -128), vec![0xA8, 0x80]);
        assert_eq!(
            t(4, Reg::R8, 0x8000),
            vec![0x41, 0xF7, 0xC0, 0x00, 0x80, 0x00, 0x00]
        );
        assert_eq!(
            t(8, Reg::RDX, -8),
            vec![0x48, 0xF7, 0xC2, 0xF8, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(t(4, Reg::RCX, -1), vec![0xF7, 0xC1, 0xFF, 0xFF, 0xFF, 0xFF]);
        // btq $40, %rdi -> 48 0F BA E7 28
        assert_eq!(
            assemble(|c| emit_ri(c, Mnem::Bt, 8, Reg::RDI, 40)),
            vec![0x48, 0x0F, 0xBA, 0xE7, 0x28]
        );
    }

    #[test]
    fn sse_memory_forms_take_the_shortest_displacement() {
        // movsd 0x8(%rsp), %xmm0; movsd %xmm14, (%rdi); movsd -0x10(%rbp),
        // %xmm1; movups %xmm6, 0x100(%rsp); movss %xmm2, (%r13);
        // movsd 0x10(%r12), %xmm15; movss -0x200(%rbx), %xmm3
        let x = |n: u8| Reg(n);
        assert_eq!(
            assemble(|c| emit_movsd_xmm_mem(c, x(0), Reg::RSP, 8)),
            vec![0xF2, 0x0F, 0x10, 0x44, 0x24, 0x08]
        );
        assert_eq!(
            assemble(|c| emit_movsd_mem_xmm(c, Reg::RDI, 0, x(14))),
            vec![0xF2, 0x44, 0x0F, 0x11, 0x37]
        );
        assert_eq!(
            assemble(|c| emit_movsd_xmm_mem(c, x(1), Reg::RBP, -0x10)),
            vec![0xF2, 0x0F, 0x10, 0x4D, 0xF0]
        );
        assert_eq!(
            assemble(|c| emit_movups_mem_xmm(c, Reg::RSP, 0x100, x(6))),
            vec![0x0F, 0x11, 0xB4, 0x24, 0x00, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            assemble(|c| emit_movss_mem_xmm(c, Reg::R13, 0, x(2))),
            vec![0xF3, 0x41, 0x0F, 0x11, 0x55, 0x00]
        );
        assert_eq!(
            assemble(|c| emit_movsd_xmm_mem(c, x(15), Reg::R12, 0x10)),
            vec![0xF2, 0x45, 0x0F, 0x10, 0x7C, 0x24, 0x10]
        );
        assert_eq!(
            assemble(|c| emit_movss_xmm_mem(c, x(3), Reg::RBX, -0x200)),
            vec![0xF3, 0x0F, 0x10, 0x9B, 0x00, 0xFE, 0xFF, 0xFF]
        );
    }

    #[test]
    fn short_branch_encodings() {
        // jmp rel8  ->  EB cb (2 bytes), vs the 5-byte E9 rel32 form.
        assert_eq!(assemble(|c| emit_jmp_rel8(c, 0x10)), vec![0xEB, 0x10]);
        assert_eq!(assemble(|c| emit_jmp_rel8(c, -2)), vec![0xEB, 0xFE]);
        // jcc rel8  ->  (0x70 | cc) cb (2 bytes), vs the 6-byte
        // 0F 8x rel32 form. je -> 74, jne -> 75, jl -> 7C.
        assert_eq!(
            assemble(|c| emit_jcc_rel8(c, Cc::E, 0x05)),
            vec![0x74, 0x05]
        );
        assert_eq!(
            assemble(|c| emit_jcc_rel8(c, Cc::Ne, 0x05)),
            vec![0x75, 0x05]
        );
        assert_eq!(assemble(|c| emit_jcc_rel8(c, Cc::L, -4)), vec![0x7C, 0xFC]);
    }

    #[test]
    fn vfma_scalar_encodings() {
        // The 132 / 213 / 231 rows of the 0F38 map, add / sub / nmadd
        // / nmsub each: vfmadd132sd xmm0, xmm1, xmm2 (xmm0 = xmm0*xmm2
        // + xmm1) -> C4 E2 F1 99 C2, and the other rows one opcode
        // further per variant.
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmadd132sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0x99, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmsub132sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0x9B, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfnmadd132sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0x9D, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfnmsub132sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0x9F, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmadd213sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xA9, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmsub213sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xAB, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfnmadd213sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xAD, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfnmsub213sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xAF, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmadd231sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xB9, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmsub231sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xBB, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfnmadd231sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xBD, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfnmsub231sd, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0xF1, 0xBF, 0xC2]
        );
        // Single-precision clears VEX.W: vfmadd132ss xmm0, xmm1, xmm2
        //   ->  C4 E2 71 99 C2
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmadd132ss, Reg(0), Reg(1), Reg(2))),
            vec![0xC4, 0xE2, 0x71, 0x99, 0xC2]
        );
        // Extended registers clear VEX.R / VEX.B: vfmadd231sd xmm8,
        // xmm9, xmm10  ->  C4 42 B1 B9 C2
        assert_eq!(
            assemble(|c| emit_vex_fma(c, SMnem::Vfmadd231sd, Reg(8), Reg(9), Reg(10))),
            vec![0xC4, 0x42, 0xB1, 0xB9, 0xC2]
        );
        // A memory r/m operand keeps the base in VEX.B and takes a
        // ModR/M addressing byte: vfmadd231sd xmm0, xmm1, 8(%rsp) ->
        // C4 E2 F1 B9 44 24 08.
        assert_eq!(
            assemble(|c| emit_vex_fma_mem(
                c,
                SMnem::Vfmadd231sd,
                Reg(0),
                Reg(1),
                Mem::at(Reg::RSP, 8)
            )),
            vec![0xC4, 0xE2, 0xF1, 0xB9, 0x44, 0x24, 0x08]
        );
        // A scaled index takes a SIB byte and its high bit in VEX.X.
        let sib = |base, index, scale, disp| Mem::Base {
            base,
            index: Some((index, scale)),
            disp,
        };
        assert_eq!(
            assemble(|c| emit_vex_fma_mem(
                c,
                SMnem::Vfmadd231sd,
                Reg(0),
                Reg(1),
                sib(Reg(6), Reg(0), 8, 0)
            )),
            vec![0xC4, 0xE2, 0xF1, 0xB9, 0x04, 0xC6]
        );
        assert_eq!(
            assemble(|c| emit_vex_fma_mem(
                c,
                SMnem::Vfmadd231sd,
                Reg(9),
                Reg(1),
                sib(Reg(5), Reg(11), 8, -8)
            )),
            vec![0xC4, 0x22, 0xF1, 0xB9, 0x4C, 0xDD, 0xF8]
        );
        // A RIP-relative literal: ModR/M.rm 101 with mod 00 and a disp32.
        assert_eq!(
            assemble(|c| emit_vex_fma_mem(c, SMnem::Vfmadd231sd, Reg(9), Reg(1), Mem::Rip)),
            vec![0xC4, 0x62, 0xF1, 0xB9, 0x0D, 0, 0, 0, 0]
        );
    }

    /// Every SSE instruction takes its VEX form in a function that holds
    /// 256-bit values, with the destination as its first source where the
    /// legacy form reads it.
    #[test]
    fn sse_instructions_take_their_vex_forms() {
        type Row = (fn(&mut CodeBuf), &'static [u8]);
        const A: Reg = Reg(1);
        const B: Reg = Reg(2);
        const HIGH: Reg = Reg(9);
        const SIB: (Reg, Reg, u8, i32) = (Reg(3), Reg(6), 8, 0);
        #[rustfmt::skip]
        let rows: &[Row] = &[
            (|c| emit_addsd(c, A, B), &[0xC5, 0xF3, 0x58, 0xCA]),
            (|c| emit_subsd(c, HIGH, B), &[0xC5, 0x33, 0x5C, 0xCA]),
            (|c| emit_addss(c, A, HIGH), &[0xC4, 0xC1, 0x72, 0x58, 0xC9]),
            (|c| emit_sqrtsd(c, A, B), &[0xC5, 0xF3, 0x51, 0xCA]),
            (|c| emit_sqrtss(c, A, B), &[0xC5, 0xF2, 0x51, 0xCA]),
            (|c| emit_roundsd(c, A, B, 9), &[0xC4, 0xE3, 0x71, 0x0B, 0xCA, 0x09]),
            (|c| emit_roundss(c, A, B, 10), &[0xC4, 0xE3, 0x71, 0x0A, 0xCA, 0x0A]),
            (|c| emit_xorpd(c, A, B), &[0xC5, 0xF1, 0x57, 0xCA]),
            (|c| emit_xorps(c, A, A), &[0xC5, 0xF0, 0x57, 0xC9]),
            (|c| emit_cvtsi2sd(c, A, Reg(7)), &[0xC4, 0xE1, 0xF3, 0x2A, 0xCF]),
            (|c| emit_cvtsi2ss(c, A, Reg(7)), &[0xC4, 0xE1, 0xF2, 0x2A, 0xCF]),
            (|c| emit_cvttsd2si(c, Reg(7), A), &[0xC4, 0xE1, 0xFB, 0x2C, 0xF9]),
            (|c| emit_cvttss2si(c, Reg(7), A), &[0xC4, 0xE1, 0xFA, 0x2C, 0xF9]),
            (|c| emit_cvtss2sd(c, A, B), &[0xC5, 0xF2, 0x5A, 0xCA]),
            (|c| emit_cvtsd2ss(c, A, B), &[0xC5, 0xF3, 0x5A, 0xCA]),
            (|c| emit_ucomisd(c, A, B), &[0xC5, 0xF9, 0x2E, 0xCA]),
            (|c| emit_ucomiss(c, A, B), &[0xC5, 0xF8, 0x2E, 0xCA]),
            (|c| emit_comisd(c, A, B), &[0xC5, 0xF9, 0x2F, 0xCA]),
            (|c| emit_comiss(c, A, B), &[0xC5, 0xF8, 0x2F, 0xCA]),
            (|c| emit_movapd_xmm_xmm(c, A, B), &[0xC5, 0xF8, 0x28, 0xCA]),
            (|c| emit_movq_xmm_r(c, A, Reg(7)), &[0xC4, 0xE1, 0xF9, 0x6E, 0xCF]),
            (|c| emit_movq_r_xmm(c, Reg(7), A), &[0xC4, 0xE1, 0xF9, 0x7E, 0xCF]),
            (|c| emit_movsd_xmm_mem(c, A, Reg(3), 8), &[0xC5, 0xFB, 0x10, 0x4B, 0x08]),
            (|c| emit_movsd_mem_xmm(c, Reg(3), 8, A), &[0xC5, 0xFB, 0x11, 0x4B, 0x08]),
            (|c| emit_movss_xmm_mem(c, A, Reg(3), 8), &[0xC5, 0xFA, 0x10, 0x4B, 0x08]),
            (|c| emit_movss_mem_xmm(c, Reg(3), 8, A), &[0xC5, 0xFA, 0x11, 0x4B, 0x08]),
            (|c| emit_movups_xmm_mem(c, A, Reg(3), 8), &[0xC5, 0xF8, 0x10, 0x4B, 0x08]),
            (|c| emit_movups_mem_xmm(c, Reg(3), 8, A), &[0xC5, 0xF8, 0x11, 0x4B, 0x08]),
            (|c| emit_movups_sib(c, false, A, SIB), &[0xC5, 0xF8, 0x10, 0x0C, 0xF3]),
            (|c| emit_fp_mov_sib(c, false, true, A, SIB), &[0xC5, 0xFB, 0x11, 0x0C, 0xF3]),
            (|c| emit_fp_mov_sib(c, true, false, A, SIB), &[0xC5, 0xFA, 0x10, 0x0C, 0xF3]),
            (|c| { emit_fp_mov_rip(c, 0xF2, false, A); }, &[0xC5, 0xFB, 0x10, 0x0D, 0, 0, 0, 0]),
            (|c| { emit_comis_rip(c, true, false, A); }, &[0xC5, 0xF9, 0x2E, 0x0D, 0, 0, 0, 0]),
        ];
        for (i, (emit, bytes)) in rows.iter().enumerate() {
            let mut code = CodeBuf::default();
            code.vex = true;
            emit(&mut code);
            assert_eq!(code.into_bytes(), *bytes, "row {i}");
        }
    }

    #[test]
    fn vex_fp_arith_scalar_encodings() {
        // The VEX.NDS.LIG rows of the 0F map.
        assert_eq!(
            assemble(|c| emit_vex_fp_arith(c, ScalarOp::ADD, false, Reg(0), Reg(1), Reg(2))),
            vec![0xC5, 0xF3, 0x58, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith(c, ScalarOp::SUB, false, Reg(2), Reg(3), Reg(4))),
            vec![0xC5, 0xE3, 0x5C, 0xD4]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith(c, ScalarOp::ADD, true, Reg(0), Reg(1), Reg(2))),
            vec![0xC5, 0xF2, 0x58, 0xC2]
        );
        // An extended r/m register or base needs VEX.B, which only C4 has.
        assert_eq!(
            assemble(|c| emit_vex_fp_arith(c, ScalarOp::ADD, false, Reg(8), Reg(9), Reg(2))),
            vec![0xC5, 0x33, 0x58, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith(c, ScalarOp::ADD, false, Reg(8), Reg(9), Reg(10))),
            vec![0xC4, 0x41, 0x33, 0x58, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith(c, ScalarOp::MUL, false, Reg(0), Reg(1), Reg(10))),
            vec![0xC4, 0xC1, 0x73, 0x59, 0xC2]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith_mem(
                c,
                ScalarOp::ADD,
                false,
                Reg(0),
                Reg(1),
                Mem::at(Reg::RSP, 8)
            )),
            vec![0xC5, 0xF3, 0x58, 0x44, 0x24, 0x08]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith_mem(
                c,
                ScalarOp::ADD,
                false,
                Reg(0),
                Reg(1),
                Mem::at(Reg(12), 8)
            )),
            vec![0xC4, 0xC1, 0x73, 0x58, 0x44, 0x24, 0x08]
        );
        let sib = |base, index, scale, disp| Mem::Base {
            base,
            index: Some((index, scale)),
            disp,
        };
        assert_eq!(
            assemble(|c| emit_vex_fp_arith_mem(
                c,
                ScalarOp::ADD,
                false,
                Reg(0),
                Reg(1),
                sib(Reg(6), Reg(0), 8, 0)
            )),
            vec![0xC5, 0xF3, 0x58, 0x04, 0xC6]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith_mem(
                c,
                ScalarOp::ADD,
                false,
                Reg(0),
                Reg(1),
                sib(Reg(6), Reg(9), 8, 0)
            )),
            vec![0xC4, 0xA1, 0x73, 0x58, 0x04, 0xCE]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith_mem(
                c,
                ScalarOp::MUL,
                true,
                Reg(8),
                Reg(2),
                sib(Reg(13), Reg(9), 4, 4)
            )),
            vec![0xC4, 0x01, 0x6A, 0x59, 0x44, 0x8D, 0x04]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith_mem(c, ScalarOp::ADD, false, Reg(0), Reg(1), Mem::Rip)),
            vec![0xC5, 0xF3, 0x58, 0x05, 0, 0, 0, 0]
        );
        assert_eq!(
            assemble(|c| emit_vex_fp_arith_mem(c, ScalarOp::DIV, true, Reg(11), Reg(10), Mem::Rip)),
            vec![0xC5, 0x2A, 0x5E, 0x1D, 0, 0, 0, 0]
        );
    }

    #[test]
    fn vex_shift_encodings() {
        // shlxq %rcx, %rsi, %rdi -> C4 E2 F1 F7 FE (count in vvvv, the
        // shifted value in r/m); the shrx / sarx rows change only pp.
        assert_eq!(
            assemble(|c| emit_vex_shift(c, 0b01, true, Reg(7), Reg(6), Reg(1))),
            vec![0xC4, 0xE2, 0xF1, 0xF7, 0xFE]
        );
        assert_eq!(
            assemble(|c| emit_vex_shift(c, 0b11, true, Reg(7), Reg(6), Reg(1))),
            vec![0xC4, 0xE2, 0xF3, 0xF7, 0xFE]
        );
        assert_eq!(
            assemble(|c| emit_vex_shift(c, 0b10, true, Reg(7), Reg(6), Reg(1))),
            vec![0xC4, 0xE2, 0xF2, 0xF7, 0xFE]
        );
        // The dword form clears VEX.W: shlxl %ecx, %esi, %edi.
        assert_eq!(
            assemble(|c| emit_vex_shift(c, 0b01, false, Reg(7), Reg(6), Reg(1))),
            vec![0xC4, 0xE2, 0x71, 0xF7, 0xFE]
        );
        // Extended registers clear VEX.R / VEX.B: shlxq %r9, %r12, %r8
        //   ->  C4 42 B1 F7 C4.
        assert_eq!(
            assemble(|c| emit_vex_shift(c, 0b01, true, Reg(8), Reg(12), Reg(9))),
            vec![0xC4, 0x42, 0xB1, 0xF7, 0xC4]
        );
    }

    #[test]
    fn mov_rax_r13_uses_rex_b() {
        // mov rax, r13  ->  4C 89 E8 (REX.W + REX.R for src=R13)
        assert_eq!(
            assemble(|c| emit_mov_rr(c, Reg::RAX, Reg::R13)),
            vec![0x4C, 0x89, 0xE8]
        );
    }

    #[test]
    fn mov_rr_self_is_elided() {
        // mov r13, r13 -- no bytes. Same for rax, rax (which would
        // cost a REX even if the encoder chose the no-REX form).
        assert!(assemble(|c| emit_mov_rr(c, Reg::R13, Reg::R13)).is_empty());
        assert!(assemble(|c| emit_mov_rr(c, Reg::RAX, Reg::RAX)).is_empty());
        // Distinct regs still produce the 3-byte mov.
        assert_eq!(assemble(|c| emit_mov_rr(c, Reg::R13, Reg::RAX)).len(), 3);
    }

    #[test]
    fn cc_flip_round_trips() {
        for c in [Cc::E, Cc::Ne, Cc::L, Cc::Ge, Cc::G, Cc::Le] {
            assert_eq!(c.flip().flip(), c, "double flip should be identity");
        }
        assert_eq!(Cc::E.flip(), Cc::Ne);
        assert_eq!(Cc::L.flip(), Cc::Ge);
        assert_eq!(Cc::G.flip(), Cc::Le);
    }

    #[test]
    fn mov_r13_imm64() {
        // mov r13, 42 -> short form (5 bytes, zero-extends).
        // 41 BD 2A 00 00 00
        assert_eq!(
            assemble(|c| emit_mov_r_imm64(c, Reg::R13, 42)),
            vec![0x41, 0xBD, 0x2A, 0, 0, 0]
        );
    }

    #[test]
    fn mov_r_imm64_zero_uses_the_32_bit_xor() {
        // xor eax, eax -> 31 C0; xor r12d, r12d -> 45 31 E4. The 32-bit
        // write zero-extends, so no REX.W.
        assert_eq!(
            assemble(|c| emit_mov_r_imm64(c, Reg::RAX, 0)),
            vec![0x31, 0xC0]
        );
        assert_eq!(
            assemble(|c| emit_mov_r_imm64(c, Reg::R12, 0)),
            vec![0x45, 0x31, 0xE4]
        );
    }

    #[test]
    fn mov_r_imm64_negative_simm32_sign_extends() {
        // mov rax, -1 -> 48 C7 C0 FF FF FF FF; mov r10, i32::MIN ->
        // 49 C7 C2 00 00 00 80. The immediate sign-extends to 64 bits.
        assert_eq!(
            assemble(|c| emit_mov_r_imm64(c, Reg::RAX, -1)),
            vec![0x48, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(
            assemble(|c| emit_mov_r_imm64(c, Reg::R10, i64::from(i32::MIN))),
            vec![0x49, 0xC7, 0xC2, 0x00, 0x00, 0x00, 0x80]
        );
    }

    #[test]
    fn mov_r_imm64_outside_both_32_bit_ranges_keeps_the_long_form() {
        // One below i32::MIN and one above u32::MAX: 48 B8 io.
        for imm in [i64::from(i32::MIN) - 1, i64::from(u32::MAX) + 1] {
            let mut want = vec![0x48, 0xB8];
            want.extend_from_slice(&imm.to_le_bytes());
            assert_eq!(assemble(|c| emit_mov_r_imm64(c, Reg::RAX, imm)), want);
        }
        // u32::MAX itself zero-extends from the 5-byte form.
        assert_eq!(
            assemble(|c| emit_mov_r_imm64(c, Reg::RAX, i64::from(u32::MAX))),
            vec![0xB8, 0xFF, 0xFF, 0xFF, 0xFF]
        );
    }

    #[test]
    fn push_pop_rbp_no_rex() {
        assert_eq!(assemble(|c| emit_push_r(c, Reg::RBP)), vec![0x55]);
        assert_eq!(assemble(|c| emit_pop_r(c, Reg::RBP)), vec![0x5D]);
    }

    #[test]
    fn push_pop_r13_uses_rex_b() {
        assert_eq!(assemble(|c| emit_push_r(c, Reg::R13)), vec![0x41, 0x55]);
        assert_eq!(assemble(|c| emit_pop_r(c, Reg::R13)), vec![0x41, 0x5D]);
    }

    #[test]
    fn the_return_extensions_cmov_and_gs_loads_keep_their_forms() {
        use super::super::ReturnExt as X;
        for (ext, want) in [
            (X::Sign32, &[0x48, 0x63, 0xC0][..]),
            (X::Zero32, &[0x89, 0xC0]),
            (X::Sign16, &[0x48, 0x0F, 0xBF, 0xC0]),
            (X::Zero16, &[0x48, 0x0F, 0xB7, 0xC0]),
            (X::Sign8, &[0x48, 0x0F, 0xBE, 0xC0]),
            (X::Zero8, &[0x48, 0x0F, 0xB6, 0xC0]),
            (X::None, &[]),
        ] {
            assert_eq!(assemble(|c| emit_extend_rax_for_return(c, ext)), want);
        }
        assert_eq!(
            assemble(|c| emit_cmovcc_rr(c, Cc::L, Reg::R9, Reg::RAX)),
            [0x4C, 0x0F, 0x4C, 0xC8]
        );
        assert_eq!(
            assemble(|c| emit_mov_gs(c, false, Reg::R10, 0x30)),
            [0x65, 0x4C, 0x8B, 0x14, 0x25, 0x30, 0, 0, 0]
        );
        assert_eq!(
            assemble(|c| emit_mov_gs(c, true, Reg::RAX, 8)),
            [0x65, 0x48, 0x89, 0x04, 0x25, 8, 0, 0, 0]
        );
        assert_eq!(assemble(|c| emit_call_r(c, Reg::R11)), [0x41, 0xFF, 0xD3]);
        assert_eq!(assemble(|c| emit_jmp_r(c, Reg::RAX)), [0xFF, 0xE0]);
        assert_eq!(
            assemble(|c| emit_lea_r_rip32(c, Reg::R8, 0x10)),
            [0x4C, 0x8D, 0x05, 0x10, 0, 0, 0]
        );
    }

    #[test]
    fn x87_mxcsr_branch_and_bare_forms_take_the_assemblers_encoding() {
        let fp = |name, base, disp| assemble(|c| emit_fp_mem(c, name, base, disp));
        assert_eq!(fp("fldt", Reg::RCX, 16), [0xDB, 0x69, 0x10]);
        assert_eq!(fp("fstpt", Reg::R13, 0), [0x41, 0xDB, 0x7D, 0x00]);
        assert_eq!(fp("fldl", Reg::RSP, 8), [0xDD, 0x44, 0x24, 0x08]);
        assert_eq!(fp("fstpl", Reg::RSP, 0), [0xDD, 0x1C, 0x24]);
        assert_eq!(fp("fnstcw", Reg::RAX, 244), [0xD9, 0xB8, 0xF4, 0, 0, 0]);
        assert_eq!(fp("fldcw", Reg::RDX, 244), [0xD9, 0xAA, 0xF4, 0, 0, 0]);
        assert_eq!(
            fp("stmxcsr", Reg::R12, 240),
            [0x41, 0x0F, 0xAE, 0x9C, 0x24, 0xF0, 0, 0, 0]
        );
        assert_eq!(
            fp("ldmxcsr", Reg::RDX, 240),
            [0x0F, 0xAE, 0x92, 0xF0, 0, 0, 0]
        );
        assert_eq!(assemble(|c| emit_jcc_rel8(c, Cc::L, -2)), [0x7C, 0xFE]);
        assert_eq!(
            assemble(|c| emit_jcc_rel32(c, Cc::A, 0x100)),
            [0x0F, 0x87, 0, 1, 0, 0]
        );
        assert_eq!(assemble(|c| emit_jmp_rel8(c, 5)), [0xEB, 0x05]);
        assert_eq!(
            assemble(|c| emit_jmp_rel32(c, -5)),
            [0xE9, 0xFB, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(
            assemble(|c| emit_call_rel32(c, 0x10)),
            [0xE8, 0x10, 0, 0, 0]
        );
        assert_eq!(
            assemble(|c| emit_call_qword_rip32(c, 8)),
            [0xFF, 0x15, 8, 0, 0, 0]
        );
        assert_eq!(
            assemble(|c| emit_jmp_qword_rip32(c, 8)),
            [0xFF, 0x25, 8, 0, 0, 0]
        );
        assert_eq!(assemble(emit_test_al_al), [0x84, 0xC0]);
        assert_eq!(assemble(|c| emit_mov_al_imm8(c, 3)), [0xB0, 0x03]);
        let bare = [
            emit_ret, emit_leave, emit_int3, emit_nop, emit_cqo, emit_cdq,
        ];
        let bytes: Vec<Vec<u8>> = bare.iter().map(|f| assemble(f)).collect();
        assert_eq!(
            bytes,
            [
                &[0xC3][..],
                &[0xC9],
                &[0xCC],
                &[0x90],
                &[0x48, 0x99],
                &[0x99]
            ]
        );
    }

    #[test]
    fn mov_rdi_at_rsp_zero() {
        // mov rdi, [rsp]  ->  48 8B 3C 24
        // mod=00 reg=rdi(7) rm=100 (SIB), SIB=00_100_100
        assert_eq!(
            assemble(|c| emit_mov_r_mem(c, Reg::RDI, Reg::RSP, 0)),
            vec![0x48, 0x8B, 0x3C, 0x24]
        );
    }

    #[test]
    fn lea_rsi_rsp_plus_8() {
        // lea rsi, [rsp + 8]  ->  48 8D 74 24 08
        assert_eq!(
            assemble(|c| emit_lea_r_mem(c, Reg::RSI, Reg::RSP, 8)),
            vec![0x48, 0x8D, 0x74, 0x24, 0x08]
        );
    }

    #[test]
    fn mov_rbp_zero_uses_disp8() {
        // [rbp+0] cannot use mod=00 (that would mean RIP-relative);
        // must encode as mod=01 with disp8=0.
        // mov rax, [rbp]  ->  48 8B 45 00
        assert_eq!(
            assemble(|c| emit_mov_r_mem(c, Reg::RAX, Reg::RBP, 0)),
            vec![0x48, 0x8B, 0x45, 0x00]
        );
    }

    #[test]
    fn mov_rsp_at_disp32() {
        // [rsp + 0x1000]  ->  48 8B 84 24 00 10 00 00
        assert_eq!(
            assemble(|c| emit_mov_r_mem(c, Reg::RAX, Reg::RSP, 0x1000)),
            vec![0x48, 0x8B, 0x84, 0x24, 0x00, 0x10, 0x00, 0x00]
        );
    }

    #[test]
    fn ret_is_c3() {
        assert_eq!(assemble(emit_ret), vec![0xC3]);
    }

    #[test]
    fn call_rel32_zero() {
        // call .+0 (next instruction)  ->  E8 00 00 00 00
        assert_eq!(
            assemble(|c| emit_call_rel32(c, 0)),
            vec![0xE8, 0x00, 0x00, 0x00, 0x00]
        );
    }

    /// `decode_x86_64_prologue_unwind` over `prologue`, which is the whole
    /// window.
    fn decoded(prologue: &[u8]) -> super::super::FnUnwind {
        let n = prologue.len() as u32;
        decode_x86_64_prologue_unwind(prologue, 0, n, n, 0)
    }

    use super::super::PrologueStep::{Alloc, Push, SaveXmm, SetFrame};

    #[test]
    fn prologue_decoder_reads_both_sub_forms() {
        // push rbp; mov rbp,rsp; sub rsp,0x20; push rbx
        let uw = decoded(&[0x55, 0x48, 0x89, 0xE5, 0x48, 0x83, 0xEC, 0x20, 0x53]);
        assert!(!uw.leaf);
        assert_eq!(uw.steps, [(1, Push(5)), (4, SetFrame(0)), (8, Alloc(0x20))]);
        // push rbp; mov rbp,rsp; sub rsp,0x100; push r12
        let uw = decoded(&[
            0x55, 0x48, 0x89, 0xE5, 0x48, 0x81, 0xEC, 0x00, 0x01, 0x00, 0x00, 0x41, 0x54,
        ]);
        assert_eq!(uw.steps[2], (11, Alloc(0x100)));
    }

    #[test]
    fn prologue_decoder_accepts_pushes_without_a_sub() {
        // push rbp; mov rbp,rsp; push r12; push rbx: the System V pushes are
        // the whole frame, so no allocation is described.
        let uw = decoded(&[0x55, 0x48, 0x89, 0xE5, 0x41, 0x54, 0x53]);
        assert!(!uw.leaf);
        assert_eq!(uw.steps, [(1, Push(5)), (4, SetFrame(0))]);
    }

    /// The Win64 save block: each push, the pad and xmm area, each xmm
    /// store, and rbp set back on the saved rbp.
    #[test]
    fn prologue_decoder_reads_the_win64_save_block() {
        // push rbp; push rbx; push rsi; push r12; sub rsp,0x28;
        // movups [rsp],xmm6; movups [rsp+0x10],xmm8; lea rbp,[rsp+0x40];
        // sub rsp,0x30
        let uw = decoded(&[
            0x55, 0x53, 0x56, 0x41, 0x54, 0x48, 0x83, 0xEC, 0x28, 0x0F, 0x11, 0x34, 0x24, 0x44,
            0x0F, 0x11, 0x44, 0x24, 0x10, 0x48, 0x8D, 0x6C, 0x24, 0x40, 0x48, 0x83, 0xEC, 0x30,
        ]);
        let want = [
            (1, Push(5)),
            (2, Push(3)),
            (3, Push(6)),
            (5, Push(12)),
            (9, Alloc(0x28)),
            (13, SaveXmm { xmm: 6, off: 0 }),
            (19, SaveXmm { xmm: 8, off: 0x10 }),
            (24, SetFrame(0x40)),
            (28, Alloc(0x30)),
        ];
        assert_eq!(uw.steps, want);
        // Past 0x7F the store and `lea rbp` take a 32-bit displacement:
        // push rbp; sub rsp,0x90; movups [rsp+0x80],xmm14; lea rbp,[rsp+0x90]
        let uw = decoded(&[
            0x55, 0x48, 0x81, 0xEC, 0x90, 0, 0, 0, 0x44, 0x0F, 0x11, 0xB4, 0x24, 0x80, 0, 0, 0,
            0x48, 0x8D, 0xAC, 0x24, 0x90, 0, 0, 0,
        ]);
        let want = [
            (1, Push(5)),
            (8, Alloc(0x90)),
            (17, SaveXmm { xmm: 14, off: 0x80 }),
            (25, SetFrame(0x90)),
        ];
        assert_eq!(uw.steps, want);
        // A block that does not end in `lea rbp` describes nothing.
        assert!(decoded(&[0x55, 0x53, 0x48, 0x89, 0xE5]).leaf);
    }

    #[test]
    fn prologue_decoder_leaves_a_probed_frame_undescribed() {
        // push rbp; mov rbp,rsp; sub rsp,0x1000; mov qword [rsp],0
        let uw = decoded(&[
            0x55, 0x48, 0x89, 0xE5, 0x48, 0x81, 0xEC, 0x00, 0x10, 0x00, 0x00, 0x48, 0xC7, 0x04,
            0x24, 0x00, 0x00, 0x00, 0x00,
        ]);
        assert!(!uw.leaf);
        assert_eq!(uw.steps, [(1, Push(5)), (4, SetFrame(0))]);
    }

    #[test]
    fn prologue_decoder_skips_the_entry_instructions() {
        // endbr64; nop; call rel32; push rbp; mov rbp,rsp; sub rsp,0x10
        let uw = decoded(&[
            0xF3, 0x0F, 0x1E, 0xFA, 0x90, 0xE8, 0, 0, 0, 0, 0x55, 0x48, 0x89, 0xE5, 0x48, 0x83,
            0xEC, 0x10,
        ]);
        assert_eq!(
            uw.steps,
            [(11, Push(5)), (14, SetFrame(0)), (18, Alloc(0x10))]
        );
        // A frameless leaf: lea rax,[rdi+rsi]; ret.
        assert!(decoded(&[0x48, 0x8D, 0x04, 0x37, 0xC3]).leaf);
    }

    #[test]
    fn rsp_adjustments_take_the_shortest_form() {
        // sub rsp, 0x10 -> 48 83 EC 10; 0x7F is the last imm8 amount.
        assert_eq!(
            assemble(|c| emit_sub_rsp(c, 0x10)),
            vec![0x48, 0x83, 0xEC, 0x10]
        );
        assert_eq!(
            assemble(|c| emit_sub_rsp(c, 0x7F)),
            vec![0x48, 0x83, 0xEC, 0x7F]
        );
        // 0x80 would sign-extend to -128 as an imm8: 48 81 EC 80 00 00 00.
        assert_eq!(
            assemble(|c| emit_sub_rsp(c, 0x80)),
            vec![0x48, 0x81, 0xEC, 0x80, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            assemble(|c| emit_add_rsp(c, 0x20)),
            vec![0x48, 0x83, 0xC4, 0x20]
        );
        assert_eq!(
            assemble(|c| emit_add_rsp(c, 0x1000)),
            vec![0x48, 0x81, 0xC4, 0x00, 0x10, 0x00, 0x00]
        );
    }

    /// `#pragma entrypoint(WinMain)` on Windows x64 must home all four
    /// int-arg-register parameters (rcx/rdx/r8/r9) in the caller's home
    /// area. Probes the prologue bytes for each `mov [rbp + 16 + 8*i],
    /// <reg>` form, each at its parameter's declared width.
    /// Every encoding of `mov <reg>, disp8(%rbp)` at `width` bytes, over
    /// all sixteen source registers. A home store's slot and width are
    /// what the ABI fixes; which register holds the value when the store
    /// is emitted is the allocator's choice and moves under the
    /// register-pressure caps, so a check that pins the source register
    /// is checking the wrong thing.
    fn home_stores(width: usize, disp: u8) -> Vec<Vec<u8>> {
        (0..16u8)
            .map(|reg| {
                let modrm = 0x45 | ((reg & 7) << 3);
                let rex_r = if reg >= 8 { 0x04 } else { 0 };
                let mut out = Vec::new();
                match width {
                    8 => out.push(0x48 | rex_r),
                    4 => {
                        if rex_r != 0 {
                            out.push(0x40 | rex_r);
                        }
                    }
                    _ => panic!("width {width} is not a home-store width"),
                }
                out.extend_from_slice(&[0x89, modrm, disp]);
                out
            })
            .collect()
    }

    #[test]
    fn winmain_4arg_prologue_spills_all_four_host_arg_regs() {
        use crate::Compiler;
        let src = "
            #pragma subsystem(windows)
            #pragma entrypoint(WinMain)
            int WinMain(void *hinst, void *prev, char *cmdline, int show) {
                (void)hinst; (void)prev; (void)cmdline;
                return show;
            }
        ";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let imports = super::super::ResolvedImports::resolve(&program).expect("resolve");
        let build = super::lower(
            crate::badc_backend::vm::run_ctfe_call,
            &program,
            crate::badc_codegen::target::Target::WindowsX64,
            super::super::NativeOptions::default(),
            &imports,
            None,
            super::super::LowerMode::Full,
        )
        .expect("lower");

        let entry = build.entry_offset;
        // 128-byte window covers 4 spills + frame setup + pool
        // save without overlapping the function body.
        let prologue_end = (entry + 128).min(build.text.len());
        let prologue = &build.text[entry..prologue_end];

        // Each parameter is homed once in the slot the caller reserved for
        // its register, `[rbp + 16 + 8*i]`, at the declared width.
        // Encodings:
        // hInstance, hPrevInstance and lpCmdLine are pointers, nShowCmd an
        // `int`, so the first three slots take an eight-byte store and
        // the fourth a four-byte one.
        let contains = |needle: &[u8]| prologue.windows(needle.len()).any(|w| w == needle);
        let homed = |width: usize, disp: u8| home_stores(width, disp).iter().any(|n| contains(n));
        for (disp, name) in [
            (0x10, "hInstance"),
            (0x18, "hPrevInstance"),
            (0x20, "lpCmdLine"),
        ] {
            assert!(
                homed(8, disp),
                "WinMain prologue must home {name} at [rbp+{disp:#x}]; got {:02X?}",
                prologue
            );
        }
        assert!(
            homed(4, 0x28),
            "WinMain prologue must home nShowCmd at [rbp+0x28]; got {:02X?}",
            prologue
        );
        assert!(
            !homed(8, 0x28),
            "WinMain prologue must not also home nShowCmd full width; got {:02X?}",
            prologue
        );
    }

    /// Two-arg `main(argc, argv)`: the prologue homes rcx and rdx on
    /// Win64, not r8 / r9.
    #[test]
    fn console_main_prologue_spills_only_argc_argv() {
        use crate::Compiler;
        let src = "int main(int argc, char **argv) { (void)argc; return (long)argv & 1; }";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let imports = super::super::ResolvedImports::resolve(&program).expect("resolve");
        let build = super::lower(
            crate::badc_backend::vm::run_ctfe_call,
            &program,
            crate::badc_codegen::target::Target::WindowsX64,
            super::super::NativeOptions::default(),
            &imports,
            None,
            super::super::LowerMode::Full,
        )
        .expect("lower");

        let entry = build.entry_offset;
        let prologue_end = (entry + 128).min(build.text.len());
        let prologue = &build.text[entry..prologue_end];
        // Home slots: argc (rcx) at [rbp+0x10] at its `int` width, argv
        // (rdx) at [rbp+0x18] at pointer width. r8 / r9 are not
        // parameters, so no store into their slots appears at either
        // width.
        let contains = |needle: &[u8]| prologue.windows(needle.len()).any(|w| w == needle);
        let homed = |width: usize, disp: u8| home_stores(width, disp).iter().any(|n| contains(n));
        assert!(
            homed(4, 0x10),
            "console main must home argc at [rbp+0x10]; got {:02X?}",
            prologue
        );
        assert!(
            !homed(8, 0x10),
            "console main must not also home argc full width; got {:02X?}",
            prologue
        );
        assert!(
            homed(8, 0x18),
            "console main must home argv at [rbp+0x18]; got {:02X?}",
            prologue
        );
        for disp in [0x20u8, 0x28] {
            for width in [4usize, 8] {
                assert!(
                    !homed(width, disp),
                    "console main must NOT home a third or fourth parameter at                      [rbp+{disp:#x}] (it has two); got {:02X?}",
                    prologue
                );
            }
        }
    }

    #[test]
    fn lock_xadd_qword_rcx_rax() {
        // lock xadd qword [rcx], rax -> F0 48 0F C1 01
        assert_eq!(
            assemble(|c| emit_lock_xadd_mem_r(c, Reg::RCX, 0, Reg::RAX, 8)),
            vec![0xF0, 0x48, 0x0F, 0xC1, 0x01]
        );
    }

    #[test]
    fn xchg_qword_rcx_rax() {
        // xchg qword [rcx], rax -> 48 87 01 (implicitly locked, no F0)
        assert_eq!(
            assemble(|c| emit_xchg_mem_r(c, Reg::RCX, 0, Reg::RAX, 8)),
            vec![0x48, 0x87, 0x01]
        );
    }

    #[test]
    fn lock_cmpxchg_qword_rcx_rdx() {
        // lock cmpxchg qword [rcx], rdx -> F0 48 0F B1 11
        assert_eq!(
            assemble(|c| emit_lock_cmpxchg_mem_r(c, Reg::RCX, 0, Reg::RDX, 8)),
            vec![0xF0, 0x48, 0x0F, 0xB1, 0x11]
        );
    }

    // clang: `lock andl %esi, (%rdi)` = F0 21 37, `lock orq %rsi, (%rdi)` =
    // F0 48 09 37, `lock xorq %r9, 0x10(%rax)` = F0 4C 31 48 10, `lock andb
    // %sil, (%r10)` = F0 41 20 32; `lock orw %cx, (%rax)` = 66 F0 09 08 and
    // `lock xorb %al, (%rdi)` = F0 30 07, which the prefix order and the
    // byte form's REX byte here respell without changing the instruction.
    #[test]
    fn lock_alu_mem_r_forms() {
        let lock = |mnem, base, disp, reg, width| {
            assemble(|c| emit_lock_alu_mem_r(c, mnem, base, disp, reg, width))
        };
        assert_eq!(
            lock(Mnem::And, Reg::RDI, 0, Reg::RSI, 4),
            [0xF0, 0x21, 0x37]
        );
        assert_eq!(
            lock(Mnem::Or, Reg::RDI, 0, Reg::RSI, 8),
            [0xF0, 0x48, 0x09, 0x37]
        );
        assert_eq!(
            lock(Mnem::Xor, Reg::RAX, 0x10, Reg(9), 8),
            [0xF0, 0x4C, 0x31, 0x48, 0x10]
        );
        assert_eq!(
            lock(Mnem::And, Reg(10), 0, Reg::RSI, 1),
            [0xF0, 0x41, 0x20, 0x32]
        );
        assert_eq!(
            lock(Mnem::Or, Reg::RAX, 0, Reg::RCX, 2),
            [0x66, 0xF0, 0x09, 0x08]
        );
        assert_eq!(
            lock(Mnem::Xor, Reg::RDI, 0, Reg::RAX, 1),
            [0xF0, 0x30, 0x07]
        );
    }

    #[test]
    fn neg_rax() {
        // neg rax -> 48 F7 D8
        assert_eq!(
            assemble(|c| emit_unary_r(c, Mnem::Neg, 8, Reg::RAX)),
            vec![0x48, 0xF7, 0xD8]
        );
    }

    #[test]
    fn an_atomic_byte_op_takes_a_rex_only_for_the_uniform_byte_registers() {
        let xadd = |reg| assemble(|c| emit_lock_xadd_mem_r(c, Reg::RAX, 0, reg, 1));
        assert_eq!(xadd(Reg::RCX), [0xF0, 0x0F, 0xC0, 0x08]);
        assert_eq!(xadd(Reg::RSI), [0xF0, 0x40, 0x0F, 0xC0, 0x30]);
        assert_eq!(xadd(Reg(9)), [0xF0, 0x44, 0x0F, 0xC0, 0x08]);
    }

    #[test]
    fn an_atomic_word_op_puts_the_operand_size_prefix_ahead_of_lock() {
        let bytes = assemble(|c| emit_lock_cmpxchg_mem_r(c, Reg::RAX, 0, Reg::RCX, 2));
        assert_eq!(bytes, [0x66, 0xF0, 0x0F, 0xB1, 0x08]);
    }
}
