//! AArch64 instruction encoder + per-function lowering shell.
//!
//! All AArch64 instructions are 32 bits wide and little-endian on every
//! supported OS, which makes the encoder a flat catalog of
//! `fn enc_xxx(...) -> Insn`, the word and its assembly text. Per-function
//! code generation routes
//! through [`super::ssa::shadow::produce_ssa_funcs`] +
//! [`super::ssa::reg_alloc::allocate_in`] + `super::emit`; this
//! module's `lower()` is the shell that drives the SSA pipeline and
//! the post-pass fixups (PLT trampolines, branch fixups,
//! data-relocation patching).
//!
//! ## Always-on peepholes
//!
//! [`emit_mov_reg`] drops `mov xd, xd` instead of emitting it. Used
//! by both the SSA emit and the start-stub for the few reg-to-reg
//! moves the lowering produces with potentially-coinciding source
//! and destination.
//!
//! ## What lives here
//!
//! * The `enc_*` instruction encoders (used by the SSA emit, the
//!   start stub, and the PLT trampoline emit).
//! * [`emit_setjmp_aarch64`] -- a CRT-free setjmp inlined at the call
//!   site so Windows AArch64 (where msvcrt's longjmp routes through
//!   SEH) can be supported uniformly with macOS / Linux.
//! * The lowering shell `lower()` -- frame layout, post-pass fixup
//!   walks, and the per-arch sticking points the SSA emit can't see
//!   (PLT trampoline placement, x19 reservation, branch placeholder
//!   patching).

// Encoder catalog: a few entries (e.g. unused arithmetic forms,
// MSR/MRS variants we'd reach for if we ever grow scheduling) sit
// here for completeness and aren't called by the lowering pass.
// Suppress the dead-code lint for the whole module so adding the
// next encoder doesn't need a per-item attribute.

use alloc::format;
use alloc::vec::Vec;

use super::super::error::C5Error;
use super::super::ir::IndexExt;
use super::super::program::Program;
use super::table::{self as tb, A64Op::*, Form, Opnd};
use super::text::{self as t, Op};
use super::{AddrPart, Build, GotFixup, NativeOptions};
use crate::badc_codegen::ssa::code_buf::CodeBuf;
use crate::badc_codegen::target::Target;

/// AArch64 register name. Wraps the 5-bit register field that nearly
/// every instruction needs in some position; using a newtype prevents
/// the "I passed `1` for a register and `1` for an immediate to the
/// same encoder" bug class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reg(pub u8);

// Some Reg constants here aren't reached by every lowering path
// but are kept for completeness so the assembler-style API stays
// uniform.
#[allow(dead_code)]
impl Reg {
    pub const X0: Reg = Reg(0);
    pub const X1: Reg = Reg(1);
    pub const X2: Reg = Reg(2);
    pub const X8: Reg = Reg(8); // Linux/aarch64 intrinsic number register
    pub const X16: Reg = Reg(16); // IP0 -- temp scratch
    pub const X17: Reg = Reg(17); // IP1 -- second temp
    /// AAPCS64 reserves x18 as the "platform register". On
    /// Windows/aarch64 it always holds the TEB pointer; the
    /// PE TLS lowering pulls `TEB->ThreadLocalStoragePointer`
    /// out of `[x18 + 0x58]`. Linux shadow-call-stack uses x18 as
    /// its stack pointer. The allocator always leaves x18 alone.
    pub const X18: Reg = Reg(18);
    pub const X19: Reg = Reg(19); // VM accumulator (callee-saved)
    /// Base of the SSA allocator's callee-saved register bank
    /// (x20..x27). All eight regs are AAPCS64 callee-saved, so
    /// the prologue only has to save the prefix the function
    /// actually uses.
    pub const CALLEE_POOL_BASE: Reg = Reg(20);
    /// Base of the SSA allocator's caller-saved register bank
    /// (x9..x15). AAPCS64 marks these caller-saved, so a `bl` /
    /// `blr` would clobber them; the allocator guarantees a
    /// caller-bank value is never live across a call, so no
    /// spill is needed. The prologue / epilogue likewise saves
    /// none of these.
    pub const CALLER_POOL_BASE: Reg = Reg(9);
    pub const X29: Reg = Reg(29); // frame pointer (fp)
    pub const X30: Reg = Reg(30); // link register (lr)
    /// Register field 31 where the encoding reads it as the stack pointer:
    /// a load or store base, `add` / `sub` (immediate or extended register)
    /// other than a flag-setting destination, and logical-immediate results.
    pub const SP: Reg = Reg(31);
    /// Register field 31 where the encoding reads it as zero: the
    /// shifted-register and conditional-select forms, multiply operands,
    /// flag-setting destinations, and an LSE store's discarded result.
    pub const XZR: Reg = Reg(31);
}

/// An instruction word and, under the `listing` feature, how its assembly
/// text is formed: fixed, or by a closure over the encoder's operands that
/// the sink calls only when a listing is open.
#[derive(Clone, Copy)]
pub struct Insn {
    pub word: u32,
    #[cfg(feature = "listing")]
    text: TextOf,
}

#[cfg(feature = "listing")]
#[derive(Clone, Copy)]
enum TextOf {
    Fixed(&'static str),
    Lazy(t::Lazy),
}

impl Insn {
    /// `word`, reading as `text` whatever its operands.
    /// The one word of operand-free form `f`, its mnemonic the text.
    pub(crate) const fn of_form(f: &'static Form) -> Self {
        Self::fixed(f.base, f.mnemonic)
    }

    pub(crate) const fn fixed(word: u32, text: &'static str) -> Self {
        #[cfg(not(feature = "listing"))]
        let _ = text;
        Insn {
            word,
            #[cfg(feature = "listing")]
            text: TextOf::Fixed(text),
        }
    }

    /// `word`, reading as `text` forms it; [`insn!`] builds the closure.
    #[cfg(feature = "listing")]
    #[inline(always)]
    pub(crate) fn lazy<F: Fn() -> super::listing::Text + Copy + 'static>(
        word: u32,
        text: F,
    ) -> Self {
        Insn {
            word,
            text: TextOf::Lazy(t::Lazy::new(text)),
        }
    }

    /// `word` alone, the listing compiled out.
    #[cfg(not(feature = "listing"))]
    #[inline(always)]
    pub(crate) const fn bare(word: u32) -> Self {
        Insn { word }
    }

    #[cfg(feature = "listing")]
    pub fn text(&self) -> super::listing::Text {
        match self.text {
            TextOf::Fixed(s) => super::listing::Text::from(alloc::string::String::from(s)),
            TextOf::Lazy(l) => l.text(),
        }
    }
}

impl core::fmt::Debug for Insn {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Insn({:#010x})", self.word)
    }
}

/// [`Insn`] of `word` reading as `mnem` over the operands: with the
/// `listing` feature a closure over what the operands read forms the text
/// when a listing is open; without it the operands are not evaluated.
#[cfg(feature = "listing")]
macro_rules! insn {
    ($word:expr, $mnem:expr, [$($op:expr),* $(,)?]) => {
        $crate::badc_codegen::aarch64::encode::Insn::lazy($word, move || {
            $crate::badc_codegen::aarch64::text::text($mnem, &[$($op),*])
        })
    };
}

#[cfg(not(feature = "listing"))]
macro_rules! insn {
    ($word:expr, $mnem:expr, [$($op:expr),* $(,)?]) => {{
        let _ = || ($mnem, $($op,)*);
        $crate::badc_codegen::aarch64::encode::Insn::bare($word)
    }};
}

pub(crate) use insn;

mod memory;

pub use memory::enc_ldr_imm;
pub(crate) use memory::*;

/// General register `r` as an operand of form `f`, at the form's width.
fn g(f: &Form, r: Reg) -> Opnd {
    Opnd::Reg {
        num: r.0,
        is64: f.ops[0] != W,
        sp: false,
    }
}

/// Register `n` as operand slot `k` of `f` takes it.
fn op_reg(f: &Form, k: usize, n: u8) -> Opnd {
    match f.ops[k] {
        Fpr(4) => Opnd::QReg(n),
        Fpr(s @ (2 | 3)) => Opnd::VReg {
            num: n,
            is_d: s == 3,
        },
        Fpr(size) => Opnd::VScalar { num: n, size },
        Mem => Opnd::Mem {
            base: n,
            off: 0,
            pre: false,
        },
        op => Opnd::Reg {
            num: n,
            is64: op != W,
            sp: false,
        },
    }
}

/// `f` with register `regs[k]` in each operand slot `k`.
fn regs<const N: usize>(f: &Form, regs: [u8; N]) -> u32 {
    tb::place(
        f,
        &core::array::from_fn::<_, N, _>(|k| op_reg(f, k, regs[k])),
    )
}

/// Form `f` over general registers `rd`, `rn` and `rm`.
fn rrr(f: &Form, rd: Reg, rn: Reg, rm: Reg) -> u32 {
    tb::place(f, &[g(f, rd), g(f, rn), g(f, rm)])
}

/// Form `f` over general register `rn`.
fn r(f: &Form, rn: Reg) -> u32 {
    tb::place(f, &[g(f, rn)])
}

/// Form `f` over general registers `rd` and `rn`.
fn rr(f: &Form, rd: Reg, rn: Reg) -> u32 {
    tb::place(f, &[g(f, rd), g(f, rn)])
}

impl PartialEq<u32> for Insn {
    fn eq(&self, word: &u32) -> bool {
        self.word == *word
    }
}

// ---------------------------------------------------------------
// Encoders. Each `enc_*` returns the 32-bit instruction word with its
// text; the caller funnels it through `emit` to land in the code buffer
// in the right byte order. They're unit-tested standalone; `lower`
// composes them into the per-op sequences.
// ---------------------------------------------------------------

/// `f`, a move-wide form, placing `imm16` at halfword `hw`.
fn move_wide(f: &Form, rd: Reg, imm16: u16, hw: u8) -> u32 {
    let shift = Opnd::Lsl(16 * u32::from(hw));
    tb::place(f, &[g(f, rd), Opnd::Imm(imm16.into()), shift])
}

/// `MOVZ <Xd>, #imm16, LSL #(hw*16)` -- load a zero-extended 16-bit
/// immediate into the given lane of `Xd`, clearing the others.
///
/// `hw` selects which 16-bit lane: 0 = `bits[15:0]`, 1 = `bits[31:16]`,
/// 2 = `bits[47:32]`, 3 = `bits[63:48]`.
pub fn enc_movz(rd: Reg, imm16: u16, hw: u8) -> Insn {
    debug_assert!(hw < 4, "movz: hw must be 0..=3");
    insn!(
        move_wide(const { tb::form("movz", &[X, Imm, OptLsl]) }, rd, imm16, hw),
        "movz",
        [t::x(rd), t::imm(imm16.into()), t::lsl(16 * u32::from(hw))]
    )
}

/// `MOVK <Xd>, #imm16, LSL #(hw*16)` -- overwrite one 16-bit lane of
/// `Xd` with `imm16`, leaving the other lanes intact. Combined with
/// `movz` it builds an arbitrary 64-bit constant in 1-4 instructions
/// (see [`load_imm64`]).
pub fn enc_movk(rd: Reg, imm16: u16, hw: u8) -> Insn {
    debug_assert!(hw < 4, "movk: hw must be 0..=3");
    insn!(
        move_wide(const { tb::form("movk", &[X, Imm, OptLsl]) }, rd, imm16, hw),
        "movk",
        [t::x(rd), t::imm(imm16.into()), t::lsl(16 * u32::from(hw))]
    )
}

/// `MOVN <Xd>, #imm16, LSL #(hw*16)` -- load the complement of `imm16` in
/// lane `hw`, which sets every other lane.
pub(crate) fn enc_movn(rd: Reg, imm16: u16, hw: u8) -> Insn {
    debug_assert!(hw < 4, "movn: hw must be 0..=3");
    insn!(
        move_wide(const { tb::form("movn", &[X, Imm, OptLsl]) }, rd, imm16, hw),
        "movn",
        [t::x(rd), t::imm(imm16.into()), t::lsl(16 * u32::from(hw))]
    )
}

/// `RET <Xn>` -- branch to the address in `Xn` (default `x30`/`lr`).
/// AAPCS64 puts the return address in `x30` on entry, so the bare form
/// `ret` (= `ret x30`) is the usual one.
pub fn enc_ret(rn: Reg) -> Insn {
    insn!(r(const { tb::form("ret", &[X]) }, rn), "ret", [t::x(rn)])
}

/// `BL <label>` -- branch with link to a PC-relative label.
///
/// `imm26` is the signed offset measured in **instructions** (i.e.
/// bytes/4); ARM ARM allows the range +/-128 MiB. We sign-mask down
/// to 26 bits so a negative offset (calling backwards) emits the
/// right two's-complement bits.
pub fn enc_bl(imm26: i32) -> Insn {
    debug_assert!(
        (-(1 << 25)..(1 << 25)).contains(&imm26),
        "bl: offset {imm26} out of range (must fit in signed 26 bits)"
    );
    insn!(
        0x9400_0000 | ((imm26 as u32) & 0x03FF_FFFF),
        "bl",
        [t::target(0, 26)]
    )
}

/// The addressing forms of the general-register `LDP` / `STP`.
#[derive(Clone, Copy)]
enum PairForm {
    Offset,
    Post,
    Pre,
}

/// The `STP` then `LDP` forms, of W then X registers, by [`PairForm`].
const PAIRS: [[[&Form; 3]; 2]; 2] = [
    [pair_forms("stp", W), pair_forms("stp", X)],
    [pair_forms("ldp", W), pair_forms("ldp", X)],
];

/// The SIMD&FP `STP` then `LDP` forms of D registers, by [`PairForm`].
const D_PAIRS: [[&Form; 3]; 2] = [pair_forms("stp", Fpr(3)), pair_forms("ldp", Fpr(3))];

/// The SIMD&FP `STP` then `LDP` forms of S registers, by [`PairForm`].
const S_PAIRS: [[&Form; 3]; 2] = [pair_forms("stp", Fpr(2)), pair_forms("ldp", Fpr(2))];

/// The SIMD&FP `STP` then `LDP` forms of Q registers, by [`PairForm`].
const Q_PAIRS: [[&Form; 3]; 2] = [pair_forms("stp", Fpr(4)), pair_forms("ldp", Fpr(4))];

const fn pair_forms(m: &str, r: tb::A64Op) -> [&'static Form; 3] {
    [
        tb::form(m, &[r, r, Mem]),
        tb::form(m, &[r, r, Mem, Imm]),
        tb::form(m, &[r, r, MemPre]),
    ]
}

/// `LDP` / `STP` of two `width`-byte (8 or 4) general registers at `rn`:
/// `imm` is the byte offset, a multiple of `width` whose scaled value fits
/// the 7-bit field, so 8-byte pairs reach `[-512, 504]` and 4-byte pairs
/// `[-256, 252]`.
fn enc_pair(load: bool, form: PairForm, width: u32, rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> u32 {
    debug_assert!(matches!(width, 4 | 8));
    let forms = PAIRS[usize::from(load)][usize::from(width == 8)];
    pair(forms, form, rt.0, rt2.0, rn, imm)
}

/// The `form` of `forms` over registers `a` and `b` at `rn` and byte offset `imm`.
fn pair(forms: [&Form; 3], form: PairForm, a: u8, b: u8, rn: Reg, imm: i32) -> u32 {
    let f = forms[form as usize];
    let (a, b, imm) = (op_reg(f, 0, a), op_reg(f, 1, b), i64::from(imm));
    let mem = |off, pre| Opnd::Mem {
        base: rn.0,
        off,
        pre,
    };
    match form {
        PairForm::Offset => tb::place(f, &[a, b, mem(imm, false)]),
        PairForm::Pre => tb::place(f, &[a, b, mem(imm, true)]),
        PairForm::Post => tb::place(f, &[a, b, mem(0, false), Opnd::Imm(imm)]),
    }
}

/// `STP <Xt1>, <Xt2>, [<Xn|SP>, #imm]!` -- store-pair, pre-indexed.
///
/// Used in function prologues: `stp x29, x30, [sp, #-16]!` saves the
/// caller's frame pointer + link register and bumps sp in one go.
pub fn enc_stp_pre(rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(false, PairForm::Pre, 8, rt, rt2, rn, imm),
        "stp",
        [t::x(rt), t::x(rt2), t::pre(rn, imm.into())]
    )
}

/// `LDP <Xt1>, <Xt2>, [<Xn|SP>], #imm` -- load-pair, post-indexed.
/// Mirror of [`enc_stp_pre`] for function epilogues:
/// `ldp x29, x30, [sp], #16` restores fp/lr and bumps sp back.
pub(crate) fn enc_ldp_post(rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(true, PairForm::Post, 8, rt, rt2, rn, imm),
        "ldp",
        [t::x(rt), t::x(rt2), t::mem(rn, 0), t::imm(imm.into())]
    )
}

/// `STP <Xt1>, <Xt2>, [<Xn|SP>], #imm` -- store-pair, post-indexed.
pub(crate) fn enc_stp_post(rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(false, PairForm::Post, 8, rt, rt2, rn, imm),
        "stp",
        [t::x(rt), t::x(rt2), t::mem(rn, 0), t::imm(imm.into())]
    )
}

/// `STP <Xt1>, <Xt2>, [<Xn|SP>, #imm]` -- store-pair, signed offset
/// (no writeback).
pub(crate) fn enc_stp_off(rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(false, PairForm::Offset, 8, rt, rt2, rn, imm),
        "stp",
        [t::x(rt), t::x(rt2), t::mem(rn, imm.into())]
    )
}

/// `LDP <Xt1>, <Xt2>, [<Xn|SP>, #imm]` -- load-pair, signed offset
/// (no writeback). Mirror of [`enc_stp_off`].
pub(crate) fn enc_ldp_off(rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(true, PairForm::Offset, 8, rt, rt2, rn, imm),
        "ldp",
        [t::x(rt), t::x(rt2), t::mem(rn, imm.into())]
    )
}

/// `LDP` of two `width`-byte (8 or 4) registers at `[rn, #imm]`.
pub(crate) fn enc_ldp_unit_off(width: u32, rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(true, PairForm::Offset, width, rt, rt2, rn, imm),
        "ldp",
        [
            t::r(rt, width == 8),
            t::r(rt2, width == 8),
            t::mem(rn, imm.into()),
        ]
    )
}

/// `STP` of two `width`-byte (8 or 4) registers at `[rn, #imm]`.
pub(crate) fn enc_stp_unit_off(width: u32, rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(false, PairForm::Offset, width, rt, rt2, rn, imm),
        "stp",
        [
            t::r(rt, width == 8),
            t::r(rt2, width == 8),
            t::mem(rn, imm.into()),
        ]
    )
}

/// `LDP` of two `width`-byte (8 or 4) registers at `[rn], #imm`, post-indexed.
pub(crate) fn enc_ldp_unit_post(width: u32, rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(true, PairForm::Post, width, rt, rt2, rn, imm),
        "ldp",
        [
            t::r(rt, width == 8),
            t::r(rt2, width == 8),
            t::mem(rn, 0),
            t::imm(imm.into()),
        ]
    )
}

/// `STP` of two `width`-byte (8 or 4) registers at `[rn], #imm`, post-indexed.
pub(crate) fn enc_stp_unit_post(width: u32, rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        enc_pair(false, PairForm::Post, width, rt, rt2, rn, imm),
        "stp",
        [
            t::r(rt, width == 8),
            t::r(rt2, width == 8),
            t::mem(rn, 0),
            t::imm(imm.into()),
        ]
    )
}

/// `LDPSW <Xt1>, <Xt2>, [<Xn|SP>, #imm]` -- signed-word load-pair, 4-byte scaled.
pub(crate) fn enc_ldpsw_off(rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(
            const { pair_forms("ldpsw", X) },
            PairForm::Offset,
            rt.0,
            rt2.0,
            rn,
            imm
        ),
        "ldpsw",
        [t::x(rt), t::x(rt2), t::mem(rn, imm.into())]
    )
}

/// `STP <St1>, <St2>, [<Xn|SP>, #imm]` -- single-precision store-pair.
pub(crate) fn enc_stp_s_off(st: u8, st2: u8, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(S_PAIRS[0], PairForm::Offset, st, st2, rn, imm),
        "stp",
        [t::s(st), t::s(st2), t::mem(rn, imm.into())]
    )
}

/// `LDP <St1>, <St2>, [<Xn|SP>, #imm]` -- single-precision load-pair.
pub(crate) fn enc_ldp_s_off(st: u8, st2: u8, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(S_PAIRS[1], PairForm::Offset, st, st2, rn, imm),
        "ldp",
        [t::s(st), t::s(st2), t::mem(rn, imm.into())]
    )
}

/// `LDP` or `STP` of two Q registers at `[rn, #imm]`, a multiple of 16 in
/// `[-1024, 1008]`.
pub(crate) fn enc_q_pair_off(load: bool, qt: u8, qt2: u8, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(
            Q_PAIRS[usize::from(load)],
            PairForm::Offset,
            qt,
            qt2,
            rn,
            imm
        ),
        if load { "ldp" } else { "stp" },
        [t::q(qt), t::q(qt2), t::mem(rn, imm.into())]
    )
}

/// `STP <Dt1>, <Dt2>, [<Xn|SP>, #imm]` -- store-pair, signed offset.
pub(crate) fn enc_stp_d_off(dt: u8, dt2: u8, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(D_PAIRS[0], PairForm::Offset, dt, dt2, rn, imm),
        "stp",
        [t::d(dt), t::d(dt2), t::mem(rn, imm.into())]
    )
}

/// `LDP <Dt1>, <Dt2>, [<Xn|SP>, #imm]` -- load-pair, signed offset.
pub(crate) fn enc_ldp_d_off(dt: u8, dt2: u8, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(D_PAIRS[1], PairForm::Offset, dt, dt2, rn, imm),
        "ldp",
        [t::d(dt), t::d(dt2), t::mem(rn, imm.into())]
    )
}

/// `STP <Dt1>, <Dt2>, [<Xn|SP>, #imm]!` -- store-pair, pre-indexed.
pub(crate) fn enc_stp_d_pre(dt: u8, dt2: u8, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(D_PAIRS[0], PairForm::Pre, dt, dt2, rn, imm),
        "stp",
        [t::d(dt), t::d(dt2), t::pre(rn, imm.into())]
    )
}

/// `LDP <Dt1>, <Dt2>, [<Xn|SP>], #imm` -- load-pair, post-indexed.
pub(crate) fn enc_ldp_d_post(dt: u8, dt2: u8, rn: Reg, imm: i32) -> Insn {
    insn!(
        pair(D_PAIRS[1], PairForm::Post, dt, dt2, rn, imm),
        "ldp",
        [t::d(dt), t::d(dt2), t::mem(rn, 0), t::imm(imm.into())]
    )
}

/// `STR <Dt>, [<Xn|SP>, #imm]!` -- pre-indexed store with writeback
/// (unscaled imm9). D-register mirror of [`enc_str_pre`].
pub(crate) fn enc_str_d_pre(dt: u8, rn: Reg, imm: i32) -> Insn {
    let off = STR_D.pre_indexed(imm.into());
    enc_mem(
        STR_D,
        dt,
        rn,
        off.unwrap_or_else(|| panic!("str-d-pre imm: {imm} out of range")),
    )
}

/// `LDR <Dt>, [<Xn|SP>], #imm` -- post-indexed load with writeback
/// (unscaled imm9). D-register mirror of [`enc_ldr_post`].
pub(crate) fn enc_ldr_d_post(dt: u8, rn: Reg, imm: i32) -> Insn {
    let off = LDR_D.post_indexed(imm.into());
    enc_mem(
        LDR_D,
        dt,
        rn,
        off.unwrap_or_else(|| panic!("ldr-d-post imm: {imm} out of range")),
    )
}

/// `MOV <Xd>, <Xn>` -- alias for `ORR <Xd>, XZR, <Xn>`. Note that ARM
/// uses two distinct mov forms: this one (register-to-register, where
/// `Rn` field 31 means XZR) and `add xd, sp, #0` (which is what you
/// need when the source is SP itself, because in `add` field 31 means
/// SP). Use [`enc_add_imm`] with `imm=0` for the `mov xd, sp` case.
pub(crate) fn enc_mov_reg(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rrr(ORR_REG, rd, Reg::XZR, rn),
        "orr",
        [t::x(rd), t::x(Reg::XZR), t::x(rn)]
    )
}

/// `ADD <Xd>, <Xn|SP>, #imm12` -- 12-bit unsigned immediate, no shift.
/// Larger immediates need either the `lsl #12` shift form or the
/// load-into-register-and-add long form; we don't need either yet.
/// `f`, an add/sub immediate form, with `imm12` shifted by 12 when `lsl12`.
fn addsub_imm(f: &Form, rd: Reg, rn: Reg, imm12: u32, lsl12: bool) -> u32 {
    let shift = Opnd::Lsl(if lsl12 { 12 } else { 0 });
    tb::place(f, &[g(f, rd), g(f, rn), Opnd::Imm(imm12.into()), shift])
}

pub fn enc_add_imm(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "add imm: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("add", &[X, X, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            false
        ),
        "add",
        [t::xsp(rd), t::xsp(rn), t::lo12(imm12)]
    )
}

/// `SUB <Xd>, <Xn|SP>, #imm12` -- 12-bit unsigned immediate, no shift.
/// Used to allocate stack space in function prologues.
pub(crate) fn enc_sub_imm(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "sub imm: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("sub", &[X, X, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            false
        ),
        "sub",
        [t::xsp(rd), t::xsp(rn), t::imm(imm12.into())]
    )
}

/// Whether the immediate of an add or a subtraction holds `imm`: 12 bits,
/// shifted left by 12 or not.
pub(crate) fn is_addsub_imm(imm: u64) -> bool {
    imm < 1 << 12 || (imm < 1 << 24 && imm.is_multiple_of(1 << 12))
}

/// `f`, an `adds` or `subs` of the immediate `imm`, which [`is_addsub_imm`]
/// admits.
fn flags_imm(f: &'static Form, rd: Reg, rn: Reg, imm: u32) -> Insn {
    debug_assert!(is_addsub_imm(imm.into()), "{} imm: {imm}", f.mnemonic);
    let shifted = imm >= 1 << 12;
    let imm12 = if shifted { imm >> 12 } else { imm };
    let word = addsub_imm(f, rd, rn, imm12, shifted);
    let is64 = f.ops[0] == X;
    let d = move || if is64 { t::x(rd) } else { t::w(rd) };
    let n = move || if is64 { t::xsp(rn) } else { t::wsp(rn) };
    match shifted {
        true => insn!(
            word,
            f.mnemonic,
            [d(), n(), t::imm(imm12.into()), t::lsl(12)]
        ),
        false => insn!(word, f.mnemonic, [d(), n(), t::imm(imm12.into())]),
    }
}

/// `SUBS <Xd>, <Xn|SP>, #imm` -- like `SUB` but sets NZCV; `cmp <Xn>, #imm`
/// with Xd = XZR.
pub(crate) fn enc_subs_imm(rd: Reg, rn: Reg, imm: u32) -> Insn {
    let f = const { tb::form("subs", &[X, X, Imm, OptLsl]) };
    flags_imm(f, rd, rn, imm)
}

/// `SUB <Xd>, <Xn|SP>, #imm12, LSL #12`. The shifted-12 form
/// extends the reach of the immediate to multiples of 4096 up
/// to ~16 MiB, used together with the unshifted form to cover
/// any 24-bit byte count in two instructions.
pub(crate) fn enc_sub_imm_lsl12(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "sub imm lsl12: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("sub", &[X, X, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            true
        ),
        "sub",
        [t::xsp(rd), t::xsp(rn), t::imm(imm12.into()), t::lsl(12)]
    )
}

/// `ADD <Xd>, <Xn|SP>, #imm12, LSL #12`. Mirror of
/// [`enc_sub_imm_lsl12`] -- used to fold large
/// stack-restoration adjustments into two instructions.
pub(crate) fn enc_add_imm_lsl12(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "add imm lsl12: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("add", &[X, X, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            true
        ),
        "add",
        [t::xsp(rd), t::xsp(rn), t::lo12(imm12), t::lsl(12)]
    )
}

/// `ADD <Xd|SP>, <Xn|SP>, <Xm>, UXTX #0` -- the extended-register
/// form, the only register add whose Rn / Rd may be SP (the
/// shifted-register form reads register 31 as XZR).
const ADD_EXT: &Form = tb::form("add", &[X, X, RegAny, OptExt]);

/// `f`, an extended-register form, with `rm` extended by `option` and
/// shifted by `amount`: an X register for `uxtx` / `sxtx`, else a W.
fn ext_reg(f: &Form, rd: Reg, rn: Reg, rm: Reg, option: u8, amount: u8) -> u32 {
    let m = Opnd::Reg {
        num: rm.0,
        is64: option & 3 == 3,
        sp: false,
    };
    tb::place(f, &[g(f, rd), g(f, rn), m, Opnd::Extend { option, amount }])
}

pub(crate) fn enc_add_ext_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        ext_reg(ADD_EXT, rd, rn, rm, 3, 0),
        "add",
        [t::xsp(rd), t::xsp(rn), t::x(rm), t::ext(3, 0)]
    )
}

/// The address `base + index * 2^shift` of an indexed access:
/// `ADD Xd, Xn, Xm, LSL #shift` for a full-width index, else
/// `ADD Xd, Xn, Wm, <ext> #shift` with `shift` at most 4.
pub(crate) fn enc_add_index(rd: Reg, rn: Reg, rm: Reg, ext: IndexExt, shift: u32) -> Insn {
    if ext == IndexExt::None {
        return enc_add_reg_lsl(rd, rn, rm, shift);
    }
    debug_assert!(shift <= 4, "add (extended register): shift {shift} > 4");
    let option = index_option(ext);
    let word = ext_reg(ADD_EXT, rd, rn, rm, option as u8, shift as u8);
    insn!(
        word,
        "add",
        [
            t::xsp(rd),
            t::xsp(rn),
            t::w(rm),
            t::ext(option as u8, shift as u8),
        ]
    )
}

/// `SUB <Xd|SP>, <Xn|SP>, <Xm>, UXTX #0`. Mirror of
/// [`enc_add_ext_reg`].
pub(crate) fn enc_sub_ext_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        ext_reg(
            const { tb::form("sub", &[X, X, RegAny, OptExt]) },
            rd,
            rn,
            rm,
            3,
            0
        ),
        "sub",
        [t::xsp(rd), t::xsp(rn), t::x(rm), t::ext(3, 0)]
    )
}

/// True when `bytes` fits the two-instruction split of `ADD` / `SUB`
/// (immediate): a 12-bit value plus a 12-bit value left-shifted by 12.
/// Past it an offset must be materialized into a register.
pub(crate) fn add_sub_imm24_in_range(bytes: u32) -> bool {
    bytes < (1 << 24)
}

/// Subtract `bytes` from SP in one instruction. AArch64's `SUB
/// (immediate)` carries a 12-bit value optionally left-shifted by 12, so
/// `bytes < 4096` encodes directly and a multiple of 4096 encodes
/// shifted; the two-instruction split the wider forms would need is not
/// available here, because moving SP by more than
/// [`MAX_UNPROBED_STACK_STEP`](crate::badc_codegen::ssa::emit_common::MAX_UNPROBED_STACK_STEP) without a probe can step over a guard
/// region. Callers route larger amounts through the backend's
/// `emit_stack_alloc`, which descends in probed steps.
pub(crate) fn emit_sub_sp_imm(code: &mut CodeBuf, bytes: u32) {
    if bytes == 0 {
        return;
    }
    assert!(
        bytes <= super::super::ssa::emit_common::STACK_PROBE_PAGE,
        "guard-unsafe single SP decrement: {bytes} bytes"
    );
    if bytes == super::super::ssa::emit_common::STACK_PROBE_PAGE {
        emit(code, enc_sub_imm_lsl12(Reg::SP, Reg::SP, 1));
    } else {
        emit(code, enc_sub_imm(Reg::SP, Reg::SP, bytes));
    }
}

/// Add `bytes` to SP using the same 24-bit reach as
/// [`emit_sub_sp_imm`]. Used for stack-arg cleanup after a call
/// and by anything else that needs to grow the stack pointer
/// back by more than 4 KiB in one go.
pub(crate) fn emit_add_sp_imm(code: &mut CodeBuf, bytes: u32) {
    if bytes == 0 {
        return;
    }
    assert!(
        add_sub_imm24_in_range(bytes),
        "stack adjustment too large for 24-bit ADD immediate: {bytes} bytes"
    );
    let high = bytes & !0xfff;
    let low = bytes & 0xfff;
    if high != 0 {
        emit(code, enc_add_imm_lsl12(Reg::SP, Reg::SP, high >> 12));
    }
    if low != 0 {
        emit(code, enc_add_imm(Reg::SP, Reg::SP, low));
    }
}

/// Add any 32-bit `bytes` to SP. Past the 24-bit immediate reach the
/// count is materialized into `scratch` and applied with the
/// extended-register form, so the frame size is bounded by the
/// frame-offset width rather than by the immediate encoding. Growing sp
/// needs no probe: it moves back over bytes the frame already reached.
/// `scratch` must be dead across the adjustment.
pub(crate) fn emit_add_sp_imm_scratch(code: &mut CodeBuf, bytes: u32, scratch: Reg) {
    if add_sub_imm24_in_range(bytes) {
        emit_add_sp_imm(code, bytes);
        return;
    }
    load_imm64(code, scratch, bytes as u64);
    emit(code, enc_add_ext_reg(Reg::SP, Reg::SP, scratch));
}

// ---- 3-register arithmetic / bitwise (shifted-register form, no shift). ----
// Each follows the same template: a base opcode | Rm<<16 | Rn<<5 | Rd.

/// 3-register data-processing word: `base | Rm<<16 | Rn<<5 | Rd`. Any baked
/// field (e.g. MUL's `Ra = XZR`) is part of `base`.
/// The mnemonic of a shifted-register operation by its base word.
/// log2 of a `bytes`-wide vector lane.
fn lane_log2(bytes: u32) -> u8 {
    bytes.trailing_zeros() as u8
}

/// `[rn, rm{, <ext> #shift}]` of a register-offset access.
fn index(rn: Reg, rm: Reg, ext: IndexExt, shift: Option<u8>) -> Op {
    t::mem_reg(rn, rm, index_option(ext) as u8, shift)
}

/// The shift a shifted-register operand applies (bits `[23:22]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegShift {
    Lsl = 0,
    Lsr = 1,
    Asr = 2,
}

/// Register forms with an optional shift, at the destination width.
pub(crate) const ADD_W: &Form = tb::form("add", &[W, W, W, OptShift]);
pub(crate) const SUB_W: &Form = tb::form("sub", &[W, W, W, OptShift]);
pub(crate) const AND_W: &Form = tb::form("and", &[W, W, W, OptShift]);
pub(crate) const ORR_W: &Form = tb::form("orr", &[W, W, W, OptShift]);
pub(crate) const EOR_W: &Form = tb::form("eor", &[W, W, W, OptShift]);
pub(crate) const ADD_REG: &Form = tb::form("add", &[X, X, X, OptShift]);
pub(crate) const SUB_REG: &Form = tb::form("sub", &[X, X, X, OptShift]);
pub(crate) const AND_REG: &Form = tb::form("and", &[X, X, X, OptShift]);
pub(crate) const ORR_REG: &Form = tb::form("orr", &[X, X, X, OptShift]);
pub(crate) const EOR_REG: &Form = tb::form("eor", &[X, X, X, OptShift]);
pub(crate) const BIC_REG: &Form = tb::form("bic", &[X, X, X, OptShift]);
pub(crate) const ORN_REG: &Form = tb::form("orn", &[X, X, X, OptShift]);
pub(crate) const EON_REG: &Form = tb::form("eon", &[X, X, X, OptShift]);

/// The shift amount has five bits for W registers and six for X registers.
pub(crate) fn enc_rrr_shifted(
    base: &'static Form,
    rd: Reg,
    rn: Reg,
    rm: Reg,
    shift: RegShift,
    amount: u32,
) -> Insn {
    let shift_op = Opnd::Shift {
        kind: shift as u8,
        amount: amount as u8,
    };
    insn!(
        tb::place(base, &[g(base, rd), g(base, rn), g(base, rm), shift_op]),
        base.mnemonic,
        [
            t::r(rd, base.ops[0] != W),
            t::r(rn, base.ops[0] != W),
            t::r(rm, base.ops[0] != W),
            t::shift(shift as u8, amount as u8),
        ]
    )
}

/// A word add or subtract also zeroes bits 32..63.
pub(crate) fn enc_addsub_w(sub: bool, rd: Reg, rn: Reg, rm: Reg) -> Insn {
    let f = if sub { SUB_W } else { ADD_W };
    insn!(
        rrr(f, rd, rn, rm),
        f.mnemonic,
        [t::w(rd), t::w(rn), t::w(rm)]
    )
}

pub(crate) fn enc_addsub_imm_w(sub: bool, rd: Reg, rn: Reg, k: u32) -> Insn {
    let f = if sub {
        const { tb::form("sub", &[W, W, Imm, OptLsl]) }
    } else {
        const { tb::form("add", &[W, W, Imm, OptLsl]) }
    };
    insn!(
        addsub_imm(f, rd, rn, k, false),
        f.mnemonic,
        [t::w(rd), t::w(rn), t::lo12(k)]
    )
}

/// `ADD <Xd>, <Xn>, <Xm>` -- 64-bit register add, no shift.
pub fn enc_add_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(ADD_REG, rd, rn, rm),
        "add",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `ADD <Xd>, <Xn>, <Xm>, LSL #<shift>` -- 64-bit add of a left-shifted
/// register. `shift` is a 6-bit amount.
pub fn enc_add_reg_lsl(rd: Reg, rn: Reg, rm: Reg, shift: u32) -> Insn {
    enc_rrr_shifted(ADD_REG, rd, rn, rm, RegShift::Lsl, shift)
}

/// `SUB <Xd>, <Xn>, <Xm>` -- 64-bit register subtract.
pub(crate) fn enc_sub_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(SUB_REG, rd, rn, rm),
        "sub",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `NEG <Xd>, <Xm>` (`SUB Xd, XZR, Xm`) -- two's-complement negate.
/// `Rn` is baked to XZR (31); the shifted-register SUB reads 31 as the
/// zero register, not SP.
pub(crate) fn enc_neg(rd: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(SUB_REG, rd, Reg::XZR, rm),
        "sub",
        [t::x(rd), t::x(Reg::XZR), t::x(rm)]
    )
}

/// `AND <Xd>, <Xn>, <Xm>` -- bitwise and.
pub(crate) fn enc_and_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(AND_REG, rd, rn, rm),
        "and",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `BIC <Xd>, <Xn>, <Xm>` -- bit clear: `Xn & ~Xm`.
pub(crate) fn enc_bic_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(BIC_REG, rd, rn, rm),
        "bic",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `ORN <Xd>, <Xn>, <Xm>` -- bitwise OR NOT: `Xn | ~Xm`.
pub(crate) fn enc_orn_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(ORN_REG, rd, rn, rm),
        "orn",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `EON <Xd>, <Xn>, <Xm>` -- bitwise XOR NOT: `Xn ^ ~Xm`.
pub(crate) fn enc_eon_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(EON_REG, rd, rn, rm),
        "eon",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// The logical-immediate field `N<<12 | immr<<6 | imms` (bits `[22:10]`) of
/// `value`: a rotated run of ones, shorter than its element of 2, 4, 8, 16, 32
/// or 64 bits, replicated across the register; `None` otherwise. The 32-bit
/// form reads the low word under a high word of all zeros or all ones.
pub(crate) fn encode_logical_imm(value: u64, is64: bool) -> Option<u32> {
    let size: u32 = if is64 { 64 } else { 32 };
    if !is64 && !matches!(value >> 32, 0 | 0xFFFF_FFFF) {
        return None;
    }
    let value = if is64 { value } else { value & 0xFFFF_FFFF };
    let size_mask = if size == 64 {
        u64::MAX
    } else {
        (1u64 << size) - 1
    };
    if value == 0 || value == size_mask {
        return None;
    }
    // Element size: halve while both halves are equal.
    let mut esize = size;
    while esize > 2 {
        let h = esize >> 1;
        let m = (1u64 << h) - 1;
        if (value & m) != ((value >> h) & m) {
            break;
        }
        esize = h;
    }
    let emask = if esize == 64 {
        u64::MAX
    } else {
        (1u64 << esize) - 1
    };
    let elem = value & emask;

    let ctz = |x: u64| x.trailing_zeros();
    let cto = |x: u64| x.trailing_ones();
    let is_shifted_mask = |x: u64| -> bool {
        if x == 0 {
            return false;
        }
        let y = x >> ctz(x);
        (y & y.wrapping_add(1)) == 0
    };

    let (i, run): (u32, u32);
    if is_shifted_mask(elem) {
        i = ctz(elem);
        run = cto(elem >> i);
    } else {
        // The ones-run wraps the element boundary: the complement, widened to
        // 64 bits with ones above the element, must be a single run.
        let widened = elem | (!emask);
        if !is_shifted_mask(!widened) {
            return None;
        }
        let lead = widened.leading_ones();
        i = 64 - lead;
        run = lead + cto(widened) - (64 - esize);
    }
    let immr = (esize.wrapping_sub(i)) & (esize - 1);
    let nimms = ((!(esize - 1) << 1) | (run - 1)) & 0x7F;
    let n = ((nimms >> 6) & 1) ^ 1;
    Some((n << 12) | (immr << 6) | (nimms & 0x3F))
}

/// The `opc` field of the logical-immediate forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LogicalOp {
    And = 0,
    Orr = 1,
    Eor = 2,
    /// Sets the flags; Rd = 31 is XZR, which makes it `tst`.
    Ands = 3,
}

/// `<op> Rd, Rn, #value` in the 64-bit form, or in the 32-bit form over the
/// low word, when `value` is a bitmask immediate. Rd = 31 is SP.
/// The logical (immediate) forms by [`LogicalOp`], W then X.
const LOGICAL_IMM: [[&Form; 2]; 4] = [
    [tb::form("and", &[W, W, Imm]), tb::form("and", &[X, X, Imm])],
    [tb::form("orr", &[W, W, Imm]), tb::form("orr", &[X, X, Imm])],
    [tb::form("eor", &[W, W, Imm]), tb::form("eor", &[X, X, Imm])],
    [
        tb::form("ands", &[W, W, Imm]),
        tb::form("ands", &[X, X, Imm]),
    ],
];

pub(crate) fn enc_logical_imm(
    op: LogicalOp,
    is64: bool,
    rd: Reg,
    rn: Reg,
    value: u64,
) -> Option<Insn> {
    encode_logical_imm(value, is64)?;
    let f = LOGICAL_IMM[op as usize][usize::from(is64)];
    let word = tb::place(f, &[g(f, rd), g(f, rn), Opnd::Imm(value as i64)]);
    let value = if is64 { value } else { value & 0xFFFF_FFFF };
    let mnem = ["and", "orr", "eor", "ands"][op as usize];
    // Rd = 31 is SP except where the flags are set.
    let sp = op != LogicalOp::Ands;
    Some(insn!(
        word,
        mnem,
        [t::gp(rd.0, is64, sp), t::r(rn, is64), t::uimm(value)]
    ))
}

/// `AND <Xd|SP>, <Xn>, #-(1 << log2_align)`: round a GPR down to a power of two.
pub(crate) fn enc_and_align_down(rd: Reg, rn: Reg, log2_align: u32) -> Insn {
    enc_logical_imm(LogicalOp::And, true, rd, rn, u64::MAX << log2_align)
        .expect("a run of high ones is a bitmask immediate")
}

/// `ORR <Xd>, <Xn>, <Xm>` -- bitwise or.
pub(crate) fn enc_orr_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(ORR_REG, rd, rn, rm),
        "orr",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `MOV <Wd>, <Wn>` (`ORR Wd, WZR, Wn`) -- 32-bit register move. A write
/// to a W register clears the upper 32 bits of the X register, so this is
/// also the one-instruction zero-extension of the low word (`x & 0xffffffff`).
pub(crate) fn enc_mov_w_w(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rrr(ORR_W, rd, Reg::XZR, rn),
        "orr",
        [t::w(rd), t::w(Reg::XZR), t::w(rn)]
    )
}

/// `EOR <Xd>, <Xn>, <Xm>` -- bitwise xor.
pub(crate) fn enc_eor_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(EOR_REG, rd, rn, rm),
        "eor",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `MVN <Xd>, <Xm>` (`ORN Xd, XZR, Xm`) -- bitwise NOT. `Rn` is baked
/// to XZR (31); ORN is ORR with the N bit set.
pub(crate) fn enc_mvn(rd: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(
            const { tb::form("orn", &[X, X, X, OptShift]) },
            rd,
            Reg::XZR,
            rm
        ),
        "orn",
        [t::x(rd), t::x(Reg::XZR), t::x(rm)]
    )
}

/// `MUL <Xd>, <Xn>, <Xm>` -- alias for `MADD Xd, Xn, Xm, XZR`.
/// We bake in `Ra = XZR (31)` so this stays a 3-register helper.
pub(crate) fn enc_mul(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("mul", &[X, X, X]) }, rd, rn, rm),
        "madd",
        [t::x(rd), t::x(rn), t::x(rm), t::x(Reg::XZR)]
    )
}

/// `SMULH <Xd>, <Xn>, <Xm>` -- high 64 bits of the signed 64x64
/// product.
pub(crate) fn enc_smulh(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("smulh", &[X, X, X]) }, rd, rn, rm),
        "smulh",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `UMULH <Xd>, <Xn>, <Xm>` -- high 64 bits of the unsigned 64x64
/// product.
pub(crate) fn enc_umulh(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("umulh", &[X, X, X]) }, rd, rn, rm),
        "umulh",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `SDIV <Xd>, <Xn>, <Xm>` -- signed integer division. Pairs with
/// [`enc_msub`] when computing modulo.
pub(crate) fn enc_sdiv(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("sdiv", &[X, X, X]) }, rd, rn, rm),
        "sdiv",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

pub(crate) fn enc_sdiv_w(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("sdiv", &[W, W, W]) }, rd, rn, rm),
        "sdiv",
        [t::w(rd), t::w(rn), t::w(rm)]
    )
}

/// `UDIV <Xd>, <Xn>, <Xm>` -- unsigned integer division. Differs from
/// SDIV only in the opcode2 field (bit 10 cleared). Pairs with
/// [`enc_msub`] when computing unsigned modulo.
pub(crate) fn enc_udiv(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("udiv", &[X, X, X]) }, rd, rn, rm),
        "udiv",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

pub(crate) fn enc_udiv_w(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("udiv", &[W, W, W]) }, rd, rn, rm),
        "udiv",
        [t::w(rd), t::w(rn), t::w(rm)]
    )
}

/// Four-register multiply-accumulate encoding shared by MADD / MSUB.
fn enc_mul_acc(f: &Form, rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> u32 {
    tb::place(f, &[g(f, rd), g(f, rn), g(f, rm), g(f, ra)])
}

/// `MSUB <Xd>, <Xn>, <Xm>, <Xa>` -- `Xd = Xa - (Xn * Xm)`. The
/// AArch64 idiom for `mod` is `sdiv q, a, b ; msub r, q, b, a`,
/// which yields `r = a - (a/b)*b`.
pub(crate) fn enc_msub(rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> Insn {
    insn!(
        enc_mul_acc(const { tb::form("msub", &[X, X, X, X]) }, rd, rn, rm, ra),
        "msub",
        [t::x(rd), t::x(rn), t::x(rm), t::x(ra)]
    )
}

pub(crate) fn enc_msub_w(rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> Insn {
    insn!(
        enc_mul_acc(const { tb::form("msub", &[W, W, W, W]) }, rd, rn, rm, ra),
        "msub",
        [t::w(rd), t::w(rn), t::w(rm), t::w(ra)]
    )
}

/// `MADD <Xd>, <Xn>, <Xm>, <Xa>` -- `Xd = Xa + (Xn * Xm)`.
pub(crate) fn enc_madd(rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> Insn {
    insn!(
        enc_mul_acc(const { tb::form("madd", &[X, X, X, X]) }, rd, rn, rm, ra),
        "madd",
        [t::x(rd), t::x(rn), t::x(rm), t::x(ra)]
    )
}

/// `LSLV <Xd>, <Xn>, <Xm>` -- variable left shift, masking the shift
/// amount to 6 bits (i.e., shifting by `Xm % 64`).
pub(crate) fn enc_lslv(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("lslv", &[X, X, X]) }, rd, rn, rm),
        "lslv",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `LSRV <Xd>, <Xn>, <Xm>` -- variable logical right shift.
pub(crate) fn enc_lsrv(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("lsrv", &[X, X, X]) }, rd, rn, rm),
        "lsrv",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `ASRV <Xd>, <Xn>, <Xm>` -- variable arithmetic right shift. The
/// signed counterpart to `LSRV`
pub(crate) fn enc_asrv(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("asrv", &[X, X, X]) }, rd, rn, rm),
        "asrv",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `RORV <Xd>, <Xn>, <Xm>` -- variable rotate right.
pub(crate) fn enc_rorv(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("rorv", &[X, X, X]) }, rd, rn, rm),
        "rorv",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `RORV <Wd>, <Wn>, <Wm>` -- the 32-bit rotate, the result zero-extended.
pub(crate) fn enc_rorv_w(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("rorv", &[W, W, W]) }, rd, rn, rm),
        "rorv",
        [t::w(rd), t::w(rn), t::w(rm)]
    )
}

/// `CLZ <Xd>, <Xn>` -- count leading zero bits; 64 for a zero source.
pub(crate) fn enc_clz(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("clz", &[X, X]) }, rd, rn),
        "clz",
        [t::x(rd), t::x(rn)]
    )
}

/// `CLZ <Wd>, <Wn>` -- count leading zero bits of the low word; 32 for a
/// zero source. The 32-bit write zero-extends into `Xd`.
pub(crate) fn enc_clz32(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("clz", &[W, W]) }, rd, rn),
        "clz",
        [t::w(rd), t::w(rn)]
    )
}

/// `CLS <Xd>, <Xn>` -- count leading sign bits: the bits below the sign
/// bit that repeat it, 63 for 0 and -1.
pub(crate) fn enc_cls(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("cls", &[X, X]) }, rd, rn),
        "cls",
        [t::x(rd), t::x(rn)]
    )
}

/// `CLS <Wd>, <Wn>` -- the low word's leading sign bits; the 32-bit write
/// zero-extends into `Xd`.
pub(crate) fn enc_cls32(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("cls", &[W, W]) }, rd, rn),
        "cls",
        [t::w(rd), t::w(rn)]
    )
}

/// `RBIT <Xd>, <Xn>` -- reverse the bit order.
pub(crate) fn enc_rbit64(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("rbit", &[X, X]) }, rd, rn),
        "rbit",
        [t::x(rd), t::x(rn)]
    )
}

/// `RBIT <Wd>, <Wn>` -- reverse the bit order of the low word; the 32-bit
/// write zero-extends into `Xd`.
pub(crate) fn enc_rbit32(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("rbit", &[W, W]) }, rd, rn),
        "rbit",
        [t::w(rd), t::w(rn)]
    )
}

/// `CNT <Vd>.8B, <Vn>.8B` -- the set bits of each of the low eight bytes.
pub(crate) fn enc_cnt_8b(vd: u8, vn: u8) -> Insn {
    debug_assert!(vd < 32 && vn < 32);
    insn!(
        {
            let f =
                const { tb::form("cnt", &[tb::A64Op::Vec(0, false), tb::A64Op::Vec(0, false)]) };
            tb::place(f, &[op_vec(vd, 0, false), op_vec(vn, 0, false)])
        },
        "cnt",
        [t::v(vd, 0, false), t::v(vn, 0, false)]
    )
}

/// `ADDV <Bd>, <Vn>.8B` -- the sum of the low eight bytes, written to byte 0
/// with the rest of `Vd` cleared.
pub(crate) fn enc_addv_8b(vd: u8, vn: u8) -> Insn {
    debug_assert!(vd < 32 && vn < 32);
    insn!(
        {
            let f = const { tb::form("addv", &[Fpr(0), tb::A64Op::Vec(0, false)]) };
            tb::place(f, &[op_reg(f, 0, vd), op_vec(vn, 0, false)])
        },
        "addv",
        [t::fp(vd, 0), t::v(vn, 0, false)]
    )
}

/// `ADD` / `SUB <Xd>, <Xn>, <Xm>, LSR #<shift>`, or the `W` forms when
/// `!is64`.
pub(crate) fn enc_addsub_lsr(sub: bool, rd: Reg, rn: Reg, rm: Reg, shift: u32, is64: bool) -> Insn {
    insn!(
        {
            let f = [[ADD_W, ADD_REG], [SUB_W, SUB_REG]][usize::from(sub)][usize::from(is64)];
            let lsr = Opnd::Shift {
                kind: 1,
                amount: shift as u8,
            };
            tb::place(f, &[g(f, rd), g(f, rn), g(f, rm), lsr])
        },
        if sub { "sub" } else { "add" },
        [
            t::r(rd, is64),
            t::r(rn, is64),
            t::r(rm, is64),
            t::shift(1, shift as u8),
        ]
    )
}

/// `MUL <Wd>, <Wn>, <Wm>` -- `MADD Wd, Wn, Wm, WZR`.
pub(crate) fn enc_mul32(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(const { tb::form("mul", &[W, W, W]) }, rd, rn, rm),
        "madd",
        [t::w(rd), t::w(rn), t::w(rm), t::w(Reg::XZR)]
    )
}

/// `ROR <Xd>, <Xs>, #<shift>` -- bit-rotate-right by constant. Encoded
/// as the EXTR alias `EXTR Xd, Xs, Xs, #shift`.
pub(crate) fn enc_ror_imm(rd: Reg, rn: Reg, shift: u8) -> Insn {
    insn!(
        {
            let f = const { tb::form("extr", &[X, X, X, Imm]) };
            tb::place(
                f,
                &[g(f, rd), g(f, rn), g(f, rn), Opnd::Imm((shift & 63).into())],
            )
        },
        "extr",
        [t::x(rd), t::x(rn), t::x(rn), t::imm((shift & 63).into())]
    )
}

/// `ROR <Wd>, <Wn>, #shift` (`EXTR Wd, Wn, Wn, #shift`) -- the 32-bit form.
pub(crate) fn enc_ror_imm_w(rd: Reg, rn: Reg, shift: u8) -> Insn {
    insn!(
        {
            let f = const { tb::form("extr", &[W, W, W, Imm]) };
            tb::place(
                f,
                &[g(f, rd), g(f, rn), g(f, rn), Opnd::Imm((shift & 31).into())],
            )
        },
        "extr",
        [t::w(rd), t::w(rn), t::w(rn), t::imm((shift & 31).into())]
    )
}

// ---- Floating-point (double-precision). ----
//
// All FP arithmetic happens in d-regs; the c5 stack passes the raw
// `f64::to_bits()` payload through GPR slots, and the lowering moves
// it into d-regs only for the math itself. d0..d3 are AAPCS64
// caller-saved scratch -- no callee-saved bookkeeping required.
//
// FP `dXX` register field is the same 5-bit slot as the integer side;
// they share encoding space because each instruction word names the
// register file via its opcode bits.

/// `FMOV <Dd>, <Xn>` -- copy the 64 low bits of `Xn` into `Dd`. Used
/// to stage a c5-stack slot (raw `f64::to_bits()`) into an FP register
/// before arithmetic.
pub(crate) fn enc_fmov_x_to_d(dd: u8, xn: Reg) -> Insn {
    debug_assert!(dd < 32);
    insn!(
        regs(const { tb::form("fmov", &[Fpr(3), X]) }, [dd, xn.0]),
        "fmov",
        [t::d(dd), t::x(xn)]
    )
}

/// `FMOV <Xd>, <Dn>` -- copy the 64 low bits of `Dn` back into `Xd`.
pub(crate) fn enc_fmov_d_to_x(rd: Reg, dn: u8) -> Insn {
    debug_assert!(dn < 32);
    insn!(
        regs(const { tb::form("fmov", &[X, Fpr(3)]) }, [rd.0, dn]),
        "fmov",
        [t::x(rd), t::d(dn)]
    )
}

/// `FMOV <Dd>, <Dn>` -- copy a double-precision register. Used to
/// move a `double` value into the allocator's chosen d-register
/// when the producer wrote a different one.
pub(crate) fn enc_fmov_d_d(dd: u8, dn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fmov", &[Fpr(3), Fpr(3)]) }, [dd, dn]),
        "fmov",
        [t::d(dd), t::d(dn)]
    )
}

/// VFPExpandImm: the pattern `FMOV <Dd>|<Sd>, #imm8` writes, zero-extended.
pub fn vfp_expand_imm(imm8: u8, single: bool) -> u64 {
    let (e, f) = if single { (8u32, 23u32) } else { (11, 52) };
    let b = u64::from((imm8 >> 6) & 1);
    let exp = ((b ^ 1) << (e - 1)) | ((b * ((1 << (e - 3)) - 1)) << 2) | u64::from((imm8 >> 4) & 3);
    (u64::from(imm8 >> 7) << (e + f)) | (exp << f) | (u64::from(imm8 & 0xF) << (f - 4))
}

/// The `imm8` for which [`vfp_expand_imm`] gives `bits`; zero has none.
pub(crate) fn fp_imm8(bits: u64, single: bool) -> Option<u8> {
    (0..=u8::MAX).find(|&imm8| vfp_expand_imm(imm8, single) == bits)
}

/// `FMOV <Dd>, #imm` / `FMOV <Sd>, #imm` -- the pattern [`vfp_expand_imm`] names.
pub(crate) fn enc_fmov_imm(dd: u8, imm8: u8, single: bool) -> Insn {
    debug_assert!(dd < 32);
    let f = match single {
        true => const { tb::form("fmov", &[Fpr(2), FImm8]) },
        false => const { tb::form("fmov", &[Fpr(3), FImm8]) },
    };
    insn!(
        tb::place(f, &[op_reg(f, 0, dd), Opnd::FpImm(imm8)]),
        "fmov",
        [t::sd(dd, single), t::fp_imm(imm8)]
    )
}

/// `MOVI <Dd>, #0` -- zero the whole vector register, +0.0 in either view.
pub(crate) fn enc_movi_d_zero(dd: u8) -> Insn {
    debug_assert!(dd < 32);
    insn!(
        {
            let f = const { tb::form("movi", &[Fpr(3), Imm, OptModShift]) };
            tb::place(f, &[op_reg(f, 0, dd), Opnd::Imm(0)])
        },
        "movi",
        [t::d(dd), t::lit("#0000000000000000")]
    )
}

/// Write the pattern `bits` (`single`: a float's) to `dd`: `movi` for +0.0,
/// `fmov #imm8` where it has one, else the build in `stage` and `fmov`.
pub(crate) fn load_fp_imm(code: &mut CodeBuf, dd: u8, bits: u64, single: bool, stage: Reg) {
    let bits = if single { bits & 0xFFFF_FFFF } else { bits };
    if bits == 0 {
        emit(code, enc_movi_d_zero(dd));
    } else if let Some(imm8) = fp_imm8(bits, single) {
        emit(code, enc_fmov_imm(dd, imm8, single));
    } else {
        load_imm64(code, stage, bits);
        emit(
            code,
            if single {
                enc_fmov_w_to_s(dd, stage)
            } else {
                enc_fmov_x_to_d(dd, stage)
            },
        );
    }
}

/// `FADD <Dd>, <Dn>, <Dm>` -- double-precision add. `Dd = Dn + Dm`.
pub(crate) fn enc_fadd_d(dd: u8, dn: u8, dm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fadd", &[Fpr(3), Fpr(3), Fpr(3)]) },
            [dd, dn, dm]
        ),
        "fadd",
        [t::d(dd), t::d(dn), t::d(dm)]
    )
}

/// `FSUB <Dd>, <Dn>, <Dm>`. `Dd = Dn - Dm`.
pub(crate) fn enc_fsub_d(dd: u8, dn: u8, dm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fsub", &[Fpr(3), Fpr(3), Fpr(3)]) },
            [dd, dn, dm]
        ),
        "fsub",
        [t::d(dd), t::d(dn), t::d(dm)]
    )
}

/// `FMUL <Dd>, <Dn>, <Dm>`. `Dd = Dn * Dm`.
pub(crate) fn enc_fmul_d(dd: u8, dn: u8, dm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fmul", &[Fpr(3), Fpr(3), Fpr(3)]) },
            [dd, dn, dm]
        ),
        "fmul",
        [t::d(dd), t::d(dn), t::d(dm)]
    )
}

/// `FDIV <Dd>, <Dn>, <Dm>`. `Dd = Dn / Dm`.
pub(crate) fn enc_fdiv_d(dd: u8, dn: u8, dm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fdiv", &[Fpr(3), Fpr(3), Fpr(3)]) },
            [dd, dn, dm]
        ),
        "fdiv",
        [t::d(dd), t::d(dn), t::d(dm)]
    )
}

/// `FNEG <Dd>, <Dn>`. `Dd = -Dn`.
pub(crate) fn enc_fneg_d(dd: u8, dn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fneg", &[Fpr(3), Fpr(3)]) }, [dd, dn]),
        "fneg",
        [t::d(dd), t::d(dn)]
    )
}

/// `FSQRT <Dd>, <Dn>` -- scalar double square root. FP data-processing
/// (1 source), ptype=01, opcode=000011.
pub(crate) fn enc_fsqrt_d(dd: u8, dn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fsqrt", &[Fpr(3), Fpr(3)]) }, [dd, dn]),
        "fsqrt",
        [t::d(dd), t::d(dn)]
    )
}

/// `FSQRT <Sd>, <Sn>` -- scalar single square root. ptype=00.
pub(crate) fn enc_fsqrt_s(sd: u8, sn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fsqrt", &[Fpr(2), Fpr(2)]) }, [sd, sn]),
        "fsqrt",
        [t::s(sd), t::s(sn)]
    )
}

/// `FABS <Dd>, <Dn>` -- scalar double absolute value. opcode=000001.
pub(crate) fn enc_fabs_d(dd: u8, dn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fabs", &[Fpr(3), Fpr(3)]) }, [dd, dn]),
        "fabs",
        [t::d(dd), t::d(dn)]
    )
}

/// `FABS <Sd>, <Sn>` -- scalar single absolute value.
pub(crate) fn enc_fabs_s(sd: u8, sn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fabs", &[Fpr(2), Fpr(2)]) }, [sd, sn]),
        "fabs",
        [t::s(sd), t::s(sn)]
    )
}

/// `FRINTM <Dd>, <Dn>` -- round to integral toward -inf (floor).
/// FP-1-source opcode 001010.
pub(crate) fn enc_frintm_d(dd: u8, dn: u8) -> Insn {
    insn!(
        regs(const { tb::form("frintm", &[Fpr(3), Fpr(3)]) }, [dd, dn]),
        "frintm",
        [t::d(dd), t::d(dn)]
    )
}
/// `FRINTM <Sd>, <Sn>`.
pub(crate) fn enc_frintm_s(sd: u8, sn: u8) -> Insn {
    insn!(
        regs(const { tb::form("frintm", &[Fpr(2), Fpr(2)]) }, [sd, sn]),
        "frintm",
        [t::s(sd), t::s(sn)]
    )
}
/// `FRINTP <Dd>, <Dn>` -- round to integral toward +inf (ceil).
/// FP-1-source opcode 001001.
pub(crate) fn enc_frintp_d(dd: u8, dn: u8) -> Insn {
    insn!(
        regs(const { tb::form("frintp", &[Fpr(3), Fpr(3)]) }, [dd, dn]),
        "frintp",
        [t::d(dd), t::d(dn)]
    )
}
/// `FRINTP <Sd>, <Sn>`.
pub(crate) fn enc_frintp_s(sd: u8, sn: u8) -> Insn {
    insn!(
        regs(const { tb::form("frintp", &[Fpr(2), Fpr(2)]) }, [sd, sn]),
        "frintp",
        [t::s(sd), t::s(sn)]
    )
}
/// `FRINTZ <Dd>, <Dn>` -- round to integral toward zero (trunc).
/// FP-1-source opcode 001011.
pub(crate) fn enc_frintz_d(dd: u8, dn: u8) -> Insn {
    insn!(
        regs(const { tb::form("frintz", &[Fpr(3), Fpr(3)]) }, [dd, dn]),
        "frintz",
        [t::d(dd), t::d(dn)]
    )
}
/// `FRINTZ <Sd>, <Sn>`.
pub(crate) fn enc_frintz_s(sd: u8, sn: u8) -> Insn {
    insn!(
        regs(const { tb::form("frintz", &[Fpr(2), Fpr(2)]) }, [sd, sn]),
        "frintz",
        [t::s(sd), t::s(sn)]
    )
}

/// `FCMP <Dn>, <Dm>` -- set NZCV per the IEEE comparison of `Dn`
/// and `Dm`. Used in the comparison lowering before `CSET`. An
/// unordered (NaN) operand sets N=0, Z=0, C=1, V=1; the condition
/// codes `fp_compare_cond` selects yield the C99 result for that
/// state (`==` false, `!=` true, every relational form false).
pub(crate) fn enc_fcmp_d(dn: u8, dm: u8) -> Insn {
    debug_assert!(dn < 32 && dm < 32);
    insn!(
        regs(const { tb::form("fcmp", &[Fpr(3), Fpr(3)]) }, [dn, dm]),
        "fcmp",
        [t::d(dn), t::d(dm)]
    )
}

/// `FMOV <Sd>, <Wn>` -- copy the low 32 bits of `Wn` into the
/// single-precision view `Sd`. Used to stage an f32 constant (one the
/// allocator parks in a GPR as the int-encoded f32 bit pattern)
/// into an FP register before single-precision arithmetic.
/// `FCMPE <Sn|Dn>, <Sm|Dm>`: [`enc_fcmp_d`] that signals on a quiet NaN.
pub(crate) fn enc_fcmpe(dn: u8, dm: u8, single: bool) -> Insn {
    let f = match single {
        true => const { tb::form("fcmpe", &[Fpr(2), Fpr(2)]) },
        false => const { tb::form("fcmpe", &[Fpr(3), Fpr(3)]) },
    };
    let word = regs(f, [dn, dm]);
    insn!(word, "fcmpe", [t::sd(dn, single), t::sd(dm, single)])
}

pub(crate) fn enc_fmov_w_to_s(sd: u8, wn: Reg) -> Insn {
    debug_assert!(sd < 32);
    insn!(
        regs(const { tb::form("fmov", &[Fpr(2), W]) }, [sd, wn.0]),
        "fmov",
        [t::s(sd), t::w(wn)]
    )
}

/// `FMOV <Wd>, <Sn>` -- copy the low 32 bits of `Sn` into `Wd`; the 32-bit
/// write zero-extends into `Xd`.
pub(crate) fn enc_fmov_s_to_w(rd: Reg, sn: u8) -> Insn {
    debug_assert!(sn < 32);
    insn!(
        regs(const { tb::form("fmov", &[W, Fpr(2)]) }, [rd.0, sn]),
        "fmov",
        [t::w(rd), t::s(sn)]
    )
}

/// `INS <Vd>.<T>[index], <Wn>` -- insert the low `esize` bytes of a
/// general register into one element of a vector register, leaving the
/// other elements alone. `esize` is 1, 2, 4 or 8. Composes a vector
/// value from narrower loads when the source address does not satisfy
/// the full width.
pub(crate) fn enc_ins_gen(vd: u8, esize: u32, index: u32, wn: Reg) -> Insn {
    debug_assert!(vd < 32);
    debug_assert!(esize.is_power_of_two() && esize <= 8);
    debug_assert!(index * esize < 16);
    let (l, e) = lanes_of(esize);
    insn!(
        tb::place(
            l.ins_gen,
            &[elem_op(vd, e, index), op_reg(l.ins_gen, 1, wn.0)]
        ),
        "ins",
        [
            t::elem(vd, lane_log2(esize), index as u8),
            t::r(wn, esize == 8),
        ]
    )
}

/// `UMOV <Wd|Xd>, <Vn>.<T>[index]` -- zero-extend one element of a
/// vector register into a general register. The inverse of
/// [`enc_ins_gen`]; decomposes a vector value into narrower stores when
/// the destination address does not satisfy the full width.
pub(crate) fn enc_umov_gen(rd: Reg, vn: u8, esize: u32, index: u32) -> Insn {
    debug_assert!(vn < 32);
    debug_assert!(esize.is_power_of_two() && esize <= 8);
    debug_assert!(index * esize < 16);
    let (l, e) = lanes_of(esize);
    insn!(
        tb::place(l.umov, &[op_reg(l.umov, 0, rd.0), elem_op(vn, e, index)]),
        "umov",
        [
            t::r(rd, esize == 8),
            t::elem(vn, lane_log2(esize), index as u8),
        ]
    )
}

/// `SMOV <Xd>, <Vn>.<T>[index]` -- sign-extend one byte, halfword or word
/// element of a vector register into a 64-bit general register.
pub(crate) fn enc_smov_gen(rd: Reg, vn: u8, esize: u32, index: u32) -> Insn {
    debug_assert!(vn < 32);
    debug_assert!(esize.is_power_of_two() && esize <= 4);
    debug_assert!(index * esize < 16);
    let (l, e) = lanes_of(esize);
    let f = l.smov.expect("smov of a doubleword");
    insn!(
        tb::place(f, &[op_reg(f, 0, rd.0), elem_op(vn, e, index)]),
        "smov",
        [t::x(rd), t::elem(vn, lane_log2(esize), index as u8)]
    )
}

/// `INS <Vd>.<T>[index], <Vn>.<T>[0]` -- copy the low element of `vn` into
/// one element of `vd`, the others unchanged.
pub(crate) fn enc_ins_elem(vd: u8, esize: u32, index: u32, vn: u8) -> Insn {
    enc_ins_elem_from(vd, esize, index, vn, 0)
}

/// `INS <Vd>.<T>[index], <Vn>.<T>[from]`.
pub(crate) fn enc_ins_elem_from(vd: u8, esize: u32, index: u32, vn: u8, from: u32) -> Insn {
    debug_assert!(vd < 32 && vn < 32);
    debug_assert!(esize.is_power_of_two() && esize <= 8);
    debug_assert!(index * esize < 16 && from * esize < 16);
    let (l, e) = lanes_of(esize);
    insn!(
        tb::place(l.ins_elem, &[elem_op(vd, e, index), elem_op(vn, e, from)]),
        "ins",
        [
            t::elem(vd, lane_log2(esize), index as u8),
            t::elem(vn, lane_log2(esize), from as u8),
        ]
    )
}

/// `LD1 {<Vt>.<T>}[index], [<Xn|SP>]` when `load`, else `ST1`: one
/// `esize`-byte lane between `vt` and memory.
pub(crate) fn enc_ld1_st1_lane(load: bool, vt: u8, esize: u32, index: u32, rn: Reg) -> Insn {
    debug_assert!(vt < 32 && index * esize < 16);
    let (l, e) = lanes_of(esize);
    let f = if load { l.ld1 } else { l.st1 };
    let list = Opnd::VecListLane {
        first: vt,
        count: 1,
        size: e,
        index: index as u8,
    };
    insn!(
        tb::place(f, &[list, op_reg(f, 1, rn.0)]),
        if load { "ld1" } else { "st1" },
        [
            t::lane_list(vt, lane_log2(esize), index as u8),
            t::mem(rn, 0),
        ]
    )
}

/// `ZIP1 <Vd>.2D, <Vn>.2D, <Vm>.2D` -- the low element of `vn`, then the
/// low element of `vm`.
pub(crate) fn enc_zip1_2d(vd: u8, vn: u8, vm: u8) -> Insn {
    debug_assert!(vd < 32 && vn < 32 && vm < 32);
    insn!(
        {
            let f = const { tb::form("zip1", &[Vt(true), Vt(true), Vt(true)]) };
            tb::place(
                f,
                &[
                    op_vec(vd, 3, true),
                    op_vec(vn, 3, true),
                    op_vec(vm, 3, true),
                ],
            )
        },
        "zip1",
        [t::v(vd, 3, true), t::v(vn, 3, true), t::v(vm, 3, true)]
    )
}

/// `DUP <Vd>.<T>, <R>n` -- every `esize`-byte lane of `vd`, all 16 bytes
/// when `q`, from general register `rn` (`X` for 8-byte lanes).
pub(crate) fn enc_dup_gen(vd: u8, esize: u32, q: bool, rn: Reg) -> Insn {
    debug_assert!(vd < 32 && esize.is_power_of_two() && esize <= 8);
    insn!(
        {
            let (l, e) = lanes_of(esize);
            let f = l.dup_gen[usize::from(q)].expect("no 64-bit vector of doublewords");
            tb::place(f, &[op_vec(vd, e, q), op_reg(f, 1, rn.0)])
        },
        "dup",
        [t::v(vd, lane_log2(esize), q), t::r(rn, esize == 8)]
    )
}

/// `DUP <Vd>.<T>, <Vn>.<Ts>[0]` -- every `esize`-byte lane of `vd`, all 16
/// bytes when `q`, from lane 0 of `vn`.
pub(crate) fn enc_dup_elem(vd: u8, esize: u32, q: bool, vn: u8) -> Insn {
    debug_assert!(vd < 32 && vn < 32 && esize.is_power_of_two() && esize <= 8);
    insn!(
        {
            let (l, e) = lanes_of(esize);
            let f = l.dup_elem[usize::from(q)].expect("no 64-bit vector of doublewords");
            tb::place(f, &[op_vec(vd, e, q), elem_op(vn, e, 0)])
        },
        "dup",
        [
            t::v(vd, lane_log2(esize), q),
            t::elem(vn, lane_log2(esize), 0),
        ]
    )
}

/// `DUP <V>d, <Vn>.<T>[index]` -- one element of `vn` into scalar
/// register `vd` (`mov <V>d, <Vn>.<T>[index]`).
/// The lane-transfer forms by element size log2: `dup` of an element to a
/// scalar, to a 64-bit and a 128-bit vector, and of a general register;
/// `ins` from a general register and from an element; `umov`, `smov`; and
/// the single-lane `ld1` / `st1`. `None` where the architecture has no form.
struct Lanes {
    dup_scalar: &'static Form,
    dup_elem: [Option<&'static Form>; 2],
    dup_gen: [Option<&'static Form>; 2],
    ins_gen: &'static Form,
    ins_elem: &'static Form,
    umov: &'static Form,
    smov: Option<&'static Form>,
    ld1: &'static Form,
    st1: &'static Form,
}

const LANES: [Lanes; 4] = [lanes(0), lanes(1), lanes(2), lanes(3)];

const fn lanes(e: u8) -> Lanes {
    let (d, q, el) = (
        tb::A64Op::Vec(e, false),
        tb::A64Op::Vec(e, true),
        VecElem(e),
    );
    let g = if e == 3 { X } else { W };
    let narrow = e < 3;
    Lanes {
        dup_scalar: tb::form("dup", &[Fpr(e), el]),
        dup_elem: [
            if narrow {
                Some(tb::form("dup", &[d, el]))
            } else {
                None
            },
            Some(tb::form("dup", &[q, el])),
        ],
        dup_gen: [
            if narrow {
                Some(tb::form("dup", &[d, g]))
            } else {
                None
            },
            Some(tb::form("dup", &[q, g])),
        ],
        ins_gen: tb::form("ins", &[el, g]),
        ins_elem: tb::form("ins", &[el, el]),
        umov: tb::form("umov", &[g, el]),
        smov: if narrow {
            Some(tb::form("smov", &[X, el]))
        } else {
            None
        },
        ld1: tb::form("ld1", &[VecLane(1, e), Mem]),
        st1: tb::form("st1", &[VecLane(1, e), Mem]),
    }
}

/// The lane-transfer forms of `esize`-byte elements, and the size's log2.
fn lanes_of(esize: u32) -> (&'static Lanes, u8) {
    let e = lane_log2(esize);
    (&LANES[usize::from(e)], e)
}

/// `vN.T` of element size log2 `size`, 128-bit when `q`.
fn op_vec(num: u8, size: u8, q: bool) -> Opnd {
    Opnd::VecReg { num, size, q }
}

/// `vN.T[index]` of element size log2 `size`.
fn elem_op(num: u8, size: u8, index: u32) -> Opnd {
    Opnd::VecElem {
        num,
        size,
        index: index as u8,
    }
}

pub(crate) fn enc_dup_elem_scalar(vd: u8, vn: u8, esize: u32, index: u32) -> Insn {
    debug_assert!(vd < 32 && vn < 32);
    debug_assert!(esize.is_power_of_two() && esize <= 8);
    debug_assert!(index * esize < 16);
    let (l, e) = lanes_of(esize);
    let f = l.dup_scalar;
    insn!(
        tb::place(f, &[op_reg(f, 0, vd), elem_op(vn, e, index)]),
        "dup",
        [
            t::fp(vd, lane_log2(esize)),
            t::elem(vn, lane_log2(esize), index as u8),
        ]
    )
}

/// `FMOV <Sd>, <Sn>` -- copy a single-precision register. Used to
/// move an `float` value into the allocator's chosen register when
/// the producer wrote a different one.
pub(crate) fn enc_fmov_s_s(sd: u8, sn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fmov", &[Fpr(2), Fpr(2)]) }, [sd, sn]),
        "fmov",
        [t::s(sd), t::s(sn)]
    )
}

/// `FADD <Sd>, <Sn>, <Sm>` -- single-precision add. `Sd = Sn + Sm`
/// (C99 6.3.1.8: `float op float` has type `float`).
pub(crate) fn enc_fadd_s(sd: u8, sn: u8, sm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fadd", &[Fpr(2), Fpr(2), Fpr(2)]) },
            [sd, sn, sm]
        ),
        "fadd",
        [t::s(sd), t::s(sn), t::s(sm)]
    )
}

/// `FSUB <Sd>, <Sn>, <Sm>`. `Sd = Sn - Sm`.
pub(crate) fn enc_fsub_s(sd: u8, sn: u8, sm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fsub", &[Fpr(2), Fpr(2), Fpr(2)]) },
            [sd, sn, sm]
        ),
        "fsub",
        [t::s(sd), t::s(sn), t::s(sm)]
    )
}

/// `FMUL <Sd>, <Sn>, <Sm>`. `Sd = Sn * Sm`.
pub(crate) fn enc_fmul_s(sd: u8, sn: u8, sm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fmul", &[Fpr(2), Fpr(2), Fpr(2)]) },
            [sd, sn, sm]
        ),
        "fmul",
        [t::s(sd), t::s(sn), t::s(sm)]
    )
}

/// `FDIV <Sd>, <Sn>, <Sm>`. `Sd = Sn / Sm`.
pub(crate) fn enc_fdiv_s(sd: u8, sn: u8, sm: u8) -> Insn {
    insn!(
        regs(
            const { tb::form("fdiv", &[Fpr(2), Fpr(2), Fpr(2)]) },
            [sd, sn, sm]
        ),
        "fdiv",
        [t::s(sd), t::s(sn), t::s(sm)]
    )
}

/// `FNEG <Sd>, <Sn>`. `Sd = -Sn`.
pub(crate) fn enc_fneg_s(sd: u8, sn: u8) -> Insn {
    insn!(
        regs(const { tb::form("fneg", &[Fpr(2), Fpr(2)]) }, [sd, sn]),
        "fneg",
        [t::s(sd), t::s(sn)]
    )
}

/// Floating-point fused multiply-add (3 source). `Dd = (neg_product ?
/// -(Dn*Dm) : Dn*Dm) + (neg_addend ? -Da : Da)`, computed with a single
/// rounding. `is_f32` selects the single-precision form (Sd/Sn/Sm/Sa).
/// The four sign combinations select FMADD / FNMSUB / FMSUB / FNMADD:
/// the o0 bit (15) and the negate-product bit (21) encode the variant
/// per the ARM "Floating-point data-processing (3 source)" group.
/// The fused multiply-adds `dd = (+/-)(dn * dm) (+/-) da`, single then double.
const FMA: [[&Form; 2]; 4] = [
    fma_forms("fmadd"),
    fma_forms("fmsub"),
    fma_forms("fnmadd"),
    fma_forms("fnmsub"),
];

const fn fma_forms(m: &str) -> [&'static Form; 2] {
    let (s, d) = (Fpr(2), Fpr(3));
    [tb::form(m, &[s, s, s, s]), tb::form(m, &[d, d, d, d])]
}

pub(crate) fn enc_fma(
    dd: u8,
    dn: u8,
    dm: u8,
    da: u8,
    is_f32: bool,
    neg_product: bool,
    neg_addend: bool,
) -> Insn {
    debug_assert!(dd < 32 && dn < 32 && dm < 32 && da < 32);
    let i = usize::from(!is_f32);
    let f = match (neg_product, neg_addend) {
        (false, false) => FMA[0][i],
        (true, false) => FMA[1][i],
        (true, true) => FMA[2][i],
        (false, true) => FMA[3][i],
    };
    insn!(
        regs(f, [dd, dn, dm, da]),
        f.mnemonic,
        [
            t::sd(dd, is_f32),
            t::sd(dn, is_f32),
            t::sd(dm, is_f32),
            t::sd(da, is_f32),
        ]
    )
}

/// `FCMP <Sn>, <Sm>` -- single-precision compare, setting NZCV.
/// Same NaN caveat as [`enc_fcmp_d`].
pub(crate) fn enc_fcmp_s(sn: u8, sm: u8) -> Insn {
    debug_assert!(sn < 32 && sm < 32);
    insn!(
        regs(const { tb::form("fcmp", &[Fpr(2), Fpr(2)]) }, [sn, sm]),
        "fcmp",
        [t::s(sn), t::s(sm)]
    )
}

/// `FCVTZS <Xd>, <Dn>` -- truncating signed FP-to-int. Matches the
/// C `(int)f` semantics: discard the fractional part; out-of-range
/// values saturate.
pub(crate) fn enc_fcvtzs_x_d(rd: Reg, dn: u8) -> Insn {
    debug_assert!(dn < 32);
    insn!(
        regs(const { tb::form("fcvtzs", &[X, Fpr(3)]) }, [rd.0, dn]),
        "fcvtzs",
        [t::x(rd), t::d(dn)]
    )
}

/// `FCVTZU <Xd>, <Dn>` -- truncating unsigned FP-to-int. The
/// `FCVTZS` encoding with the opcode low bit set, so a double in
/// [2^63, 2^64) converts to the correct u64 rather than saturating.
pub(crate) fn enc_fcvtzu_x_d(rd: Reg, dn: u8) -> Insn {
    debug_assert!(dn < 32);
    insn!(
        regs(const { tb::form("fcvtzu", &[X, Fpr(3)]) }, [rd.0, dn]),
        "fcvtzu",
        [t::x(rd), t::d(dn)]
    )
}

/// `SCVTF <Dd>, <Xn>` -- signed int-to-FP. Emits the round-to-
/// nearest-ties-to-even mantissa.
pub(crate) fn enc_scvtf_d_x(dd: u8, xn: Reg) -> Insn {
    debug_assert!(dd < 32);
    insn!(
        regs(const { tb::form("scvtf", &[Fpr(3), X]) }, [dd, xn.0]),
        "scvtf",
        [t::d(dd), t::x(xn)]
    )
}

/// `UCVTF <Dd>, <Xn>` -- unsigned int-to-FP. The `SCVTF` encoding
/// with the opcode low bit set, so a u64 with bit 63 set converts
/// to a positive double rather than a negative one.
pub(crate) fn enc_ucvtf_d_x(dd: u8, xn: Reg) -> Insn {
    debug_assert!(dd < 32);
    insn!(
        regs(const { tb::form("ucvtf", &[Fpr(3), X]) }, [dd, xn.0]),
        "ucvtf",
        [t::d(dd), t::x(xn)]
    )
}

/// `SCVTF <Sd>, <Xn>` -- signed int-to-single. The `enc_scvtf_d_x`
/// encoding with the ptype field cleared to `00` (single). Converts
/// a 64-bit integer to `float` in one rounding (C99 6.3.1.4), the
/// direct form for `(float)n` that avoids the double-then-narrow pair.
pub(crate) fn enc_scvtf_s_x(sd: u8, xn: Reg) -> Insn {
    debug_assert!(sd < 32);
    insn!(
        regs(const { tb::form("scvtf", &[Fpr(2), X]) }, [sd, xn.0]),
        "scvtf",
        [t::s(sd), t::x(xn)]
    )
}

/// `UCVTF <Sd>, <Xn>` -- unsigned int-to-single. `enc_ucvtf_d_x`
/// with ptype `00`.
pub(crate) fn enc_ucvtf_s_x(sd: u8, xn: Reg) -> Insn {
    debug_assert!(sd < 32);
    insn!(
        regs(const { tb::form("ucvtf", &[Fpr(2), X]) }, [sd, xn.0]),
        "ucvtf",
        [t::s(sd), t::x(xn)]
    )
}

/// `FCVTZS <Xd>, <Sn>` -- truncating signed single-to-int.
/// `enc_fcvtzs_x_d` with the ptype field cleared to `00` (single
/// source). The direct form for `(int)f` that avoids widening the
/// `float` to double first.
pub(crate) fn enc_fcvtzs_x_s(rd: Reg, sn: u8) -> Insn {
    debug_assert!(sn < 32);
    insn!(
        regs(const { tb::form("fcvtzs", &[X, Fpr(2)]) }, [rd.0, sn]),
        "fcvtzs",
        [t::x(rd), t::s(sn)]
    )
}

/// `FCVTZU <Xd>, <Sn>` -- truncating unsigned single-to-int.
/// `enc_fcvtzu_x_d` with ptype `00`.
pub(crate) fn enc_fcvtzu_x_s(rd: Reg, sn: u8) -> Insn {
    debug_assert!(sn < 32);
    insn!(
        regs(const { tb::form("fcvtzu", &[X, Fpr(2)]) }, [rd.0, sn]),
        "fcvtzu",
        [t::x(rd), t::s(sn)]
    )
}

/// `MRS <Xt>, TPIDR_EL0` -- read the per-thread pointer system
/// register. Linux glibc populates `TPIDR_EL0` at thread setup
/// with the address of `struct pthread`, and the TLS image (our
/// `.tdata` / `.tbss`) follows immediately after the TCB header.
/// `var_addr = TPIDR_EL0 + TLS_TCB_HEAD (16) + offset_in_block`.
pub(crate) fn enc_mrs_tpidr_el0(rt: Reg) -> Insn {
    enc_mrs(rt, TPIDR_EL0)
}

/// `TPIDR_EL0` as the 16-bit `op0:op1:CRn:CRm:op2` of `mrs`.
const TPIDR_EL0: u16 = 0xDE82;

/// `CNTVCT_EL0`, the virtual count, in the same form.
pub(crate) const CNTVCT_EL0: u16 = 0xDF02;

/// `MRS <Xt>, <systemreg>`, where `field` is the register's `mrs`/`msr`
/// selector packed as `op0<<14 | op1<<11 | CRn<<7 | CRm<<3 | op2` (the
/// form [`crate::badc_codegen::stack_guard_sysreg`] returns). The
/// instruction carries the low 15 bits of the field at bits 19..5.
pub(crate) fn enc_mrs(rt: Reg, field: u16) -> Insn {
    insn!(
        tb::sysreg_move(true, rt.0, field),
        "mrs",
        [t::x(rt), t::sys_reg(field)]
    )
}

/// `LDR <Dt>, [<Xn|SP>, #imm]` -- 64-bit unsigned-offset FP/SIMD
/// load. The offset is byte-addressed but encoded as `imm/8`; the
/// caller passes raw bytes (a multiple of 8, up to 32760).
pub(crate) fn enc_ldr_d_imm(dt: u8, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDR_D, dt, rn, LDR_D.scaled(imm))
}

/// `LDR <St>, [<Xn|SP>, #imm]` -- 32-bit unsigned-offset FP/SIMD
/// load. The offset is byte-addressed but encoded as `imm/4`; the
/// caller passes raw bytes (a multiple of 4, up to 16380).
pub(crate) fn enc_ldr_s_imm(st: u8, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDR_S, st, rn, LDR_S.scaled(imm))
}

/// `STR <St>, [<Xn|SP>, #imm]` -- 32-bit unsigned-offset FP/SIMD
/// store. Same encoding family as [`enc_ldr_s_imm`]; companion
/// to the `StoreKind::F32` lowering.
pub(crate) fn enc_str_s_imm(st: u8, rn: Reg, imm: u32) -> Insn {
    enc_mem(STR_S, st, rn, STR_S.scaled(imm))
}

/// `STR <Dt>, [<Xn|SP>, #imm]` -- 64-bit unsigned-offset FP/SIMD
/// store, the partner of [`enc_ldr_d_imm`].
pub(crate) fn enc_str_d_imm(dt: u8, rn: Reg, imm: u32) -> Insn {
    enc_mem(STR_D, dt, rn, STR_D.scaled(imm))
}

/// `LDR <Bt|Ht>, [<Xn|SP>, #imm]` -- the 1- or 2-byte unsigned-offset
/// FP/SIMD load, by `width`.
pub(crate) fn enc_ldr_bh_imm(width: u32, vt: u8, rn: Reg, imm: u32) -> Insn {
    let op = if width == 1 { LDR_B } else { LDR_H };
    enc_mem(op, vt, rn, op.scaled(imm))
}

/// `STR <Bt|Ht>, [<Xn|SP>, #imm]`, the partner of [`enc_ldr_bh_imm`].
pub(crate) fn enc_str_bh_imm(width: u32, vt: u8, rn: Reg, imm: u32) -> Insn {
    let op = if width == 1 { STR_B } else { STR_H };
    enc_mem(op, vt, rn, op.scaled(imm))
}

/// `USHLL Vd.<2E>, Vn.<E>, #0` (UXTL) on the low 64 bits: each `elem`-byte
/// lane (1 or 2) of `vn` zero-extended to twice its width in `vd`.
pub(crate) fn enc_uxtl(vd: u8, vn: u8, elem: u32) -> Insn {
    debug_assert!(matches!(elem, 1 | 2) && vd < 32 && vn < 32);
    insn!(
        {
            let (f, e) = (
                const { tb::form("uxtl", &[Vt(true), Vt(false)]) },
                lane_log2(elem),
            );
            tb::place(f, &[op_vec(vd, e + 1, true), op_vec(vn, e, false)])
        },
        "uxtl",
        [
            t::v(vd, lane_log2(elem) + 1, true),
            t::v(vn, lane_log2(elem), false),
        ]
    )
}

/// `XTN Vd.<E>, Vn.<2E>`: each lane of `vn` narrowed to its low half, an
/// `elem`-byte lane (1 or 2) of `vd`'s low 64 bits.
pub(crate) fn enc_xtn(vd: u8, vn: u8, elem: u32) -> Insn {
    debug_assert!(matches!(elem, 1 | 2) && vd < 32 && vn < 32);
    insn!(
        {
            let (f, e) = (
                const { tb::form("xtn", &[Vt(false), Vt(true)]) },
                lane_log2(elem),
            );
            tb::place(f, &[op_vec(vd, e, false), op_vec(vn, e + 1, true)])
        },
        "xtn",
        [
            t::v(vd, lane_log2(elem), false),
            t::v(vn, lane_log2(elem) + 1, true),
        ]
    )
}

/// `LDR <Qt>, [<Xn|SP>, #imm]` -- 128-bit unsigned-offset FP/SIMD
/// load. The offset is byte-addressed but encoded as `imm/16`.
pub(crate) fn enc_ldr_q_imm(qt: u8, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDR_Q, qt, rn, LDR_Q.scaled(imm))
}

/// `STR <Qt>, [<Xn|SP>, #imm]` -- 128-bit unsigned-offset FP/SIMD
/// store, the partner of [`enc_ldr_q_imm`].
pub(crate) fn enc_str_q_imm(qt: u8, rn: Reg, imm: u32) -> Insn {
    enc_mem(STR_Q, qt, rn, STR_Q.scaled(imm))
}

/// `MOV <Vd>.16B, <Vn>.16B` (`ORR Vd.16B, Vn.16B, Vn.16B`).
/// The AdvSIMD three-same instruction for the element-wise `op` over
/// 128-bit vectors of `lane` elements: `vd = vn op vm`. `None` for an
/// operation with no single instruction ([`VecLane::binop_in_one_instruction`](crate::badc_codegen::ir::VecLane::binop_in_one_instruction)).
/// The integer vector `add`, `sub`, `mul`, `and`, `orr` and `eor`, 64-bit
/// then 128-bit.
const INT_VEC: [[&Form; 2]; 6] = [
    vec3("add", Vt(false), Vt(true)),
    vec3("sub", Vt(false), Vt(true)),
    vec3("mul", Vt(false), Vt(true)),
    vec3("and", tb::A64Op::Vec(0, false), tb::A64Op::Vec(0, true)),
    vec3("orr", tb::A64Op::Vec(0, false), tb::A64Op::Vec(0, true)),
    vec3("eor", tb::A64Op::Vec(0, false), tb::A64Op::Vec(0, true)),
];
/// `fadd`, `fsub`, `fmul` and `fdiv` over `2s`, `4s` and `2d`.
const FLOAT_VEC: [[&Form; 3]; 4] = [fvec3("fadd"), fvec3("fsub"), fvec3("fmul"), fvec3("fdiv")];

const fn vec3(m: &str, d: tb::A64Op, q: tb::A64Op) -> [&'static Form; 2] {
    [tb::form(m, &[d, d, d]), tb::form(m, &[q, q, q])]
}

const fn fvec3(m: &str) -> [&'static Form; 3] {
    let (s2, s4, d2) = (
        tb::A64Op::Vec(2, false),
        tb::A64Op::Vec(2, true),
        tb::A64Op::Vec(3, true),
    );
    [
        tb::form(m, &[s2, s2, s2]),
        tb::form(m, &[s4, s4, s4]),
        tb::form(m, &[d2, d2, d2]),
    ]
}

pub(crate) fn enc_vec_binop(
    op: crate::badc_codegen::ir::BinOp,
    lane: crate::badc_codegen::ir::VecLane,
    vd: u8,
    vn: u8,
    vm: u32,
    q: bool,
) -> Option<Insn> {
    use crate::badc_codegen::ir::{BinOp, VecLane};
    let size: u8 = match lane {
        VecLane::I8 | VecLane::F32 => 0,
        VecLane::I16 | VecLane::F64 => 1,
        VecLane::I32 => 2,
        VecLane::I64 => 3,
    };
    let q_ix = usize::from(q);
    // The bitwise operations read the register as bytes.
    let (f, lane) = match (op, lane) {
        (BinOp::Add, _) if !lane.is_float() => (INT_VEC[0][q_ix], size),
        (BinOp::Sub, _) if !lane.is_float() => (INT_VEC[1][q_ix], size),
        (BinOp::Mul, _) if !lane.is_float() && size < 3 => (INT_VEC[2][q_ix], size),
        (BinOp::And, _) if !lane.is_float() => (INT_VEC[3][q_ix], 0),
        (BinOp::Or, _) if !lane.is_float() => (INT_VEC[4][q_ix], 0),
        (BinOp::Xor, _) if !lane.is_float() => (INT_VEC[5][q_ix], 0),
        (BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::Fdiv, VecLane::F32 | VecLane::F64) => {
            let k = match op {
                BinOp::Fadd => 0,
                BinOp::Fsub => 1,
                BinOp::Fmul => 2,
                _ => 3,
            };
            // A one-lane double vector is a scalar; the 64-bit form has no `.1d`.
            match (lane, q) {
                (VecLane::F32, _) => (FLOAT_VEC[k][q_ix], 2),
                (_, true) => (FLOAT_VEC[k][2], 3),
                _ => return None,
            }
        }
        _ => return None,
    };
    let (vm, vn, vd) = (vm as u8 & 31, vn & 31, vd & 31);
    let word = tb::place(
        f,
        &[
            op_vec(vd, lane, q),
            op_vec(vn, lane, q),
            op_vec(vm, lane, q),
        ],
    );
    let mnem = f.mnemonic;
    Some(insn!(
        word,
        mnem,
        [t::v(vd, lane, q), t::v(vn, lane, q), t::v(vm, lane, q)]
    ))
}

pub(crate) fn enc_mov_v16b(vd: u8, vn: u8) -> Insn {
    debug_assert!(vd < 32 && vn < 32);
    insn!(
        tb::place(
            INT_VEC[4][1],
            &[
                op_vec(vd, 0, true),
                op_vec(vn, 0, true),
                op_vec(vn, 0, true)
            ]
        ),
        "orr",
        [t::v(vd, 0, true), t::v(vn, 0, true), t::v(vn, 0, true)]
    )
}

/// `ADR <Xd>, label` -- compute a PC-relative byte address (signed
/// 21-bit offset) into `Xd`. Used by the AArch64 setjmp intrinsic
/// to capture the resume address that a later longjmp branches to.
/// Offset is in bytes from the ADR's own PC.
pub fn enc_adr(rd: Reg, off_bytes: i32) -> Insn {
    debug_assert!((-(1 << 20)..(1 << 20)).contains(&off_bytes), "adr off");
    let off = (off_bytes as u32) & 0x001F_FFFF;
    let immlo = off & 0x3;
    let immhi = (off >> 2) & 0x0007_FFFF;
    insn!(
        0x1000_0000 | (immlo << 29) | (immhi << 5) | (rd.0 as u32),
        "adr",
        [t::x(rd), t::adr()]
    )
}

/// `CINC <Xd>, <Xn>, <cond>` -- conditional increment. Alias for
/// `CSINC Xd, Xn, Xn, invert(cond)`: if `cond` is true, write
/// `Xn + 1`; otherwise write `Xn`. Used by the longjmp intrinsic to
/// turn a 0 value into 1 per C99 7.13.2.1 ("if the function returns
/// 0 it is as if longjmp had been called with the value 1").
pub(crate) fn enc_cinc(rd: Reg, rn: Reg, cond: Cond) -> Insn {
    let inv = (cond as u32) ^ 1;
    insn!(
        cond_sel(CSINC, rd, rn, rn, inv),
        "csinc",
        [t::x(rd), t::x(rn), t::x(rn), t::cond(cond.flip())]
    )
}

/// `FCVT <Dd>, <Sn>` -- widen single-precision to double-precision
/// (bit-exact for any finite single value, matching the IEEE
/// short-to-long conversion). Used by [`LoadKind::F32`](crate::badc_codegen::ir::LoadKind::F32) after the
/// single-precision load.
pub(crate) fn enc_fcvt_d_s(dd: u8, sn: u8) -> Insn {
    debug_assert!(dd < 32 && sn < 32);
    insn!(
        regs(const { tb::form("fcvt", &[Fpr(3), Fpr(2)]) }, [dd, sn]),
        "fcvt",
        [t::d(dd), t::s(sn)]
    )
}

/// `FCVT <Sd>, <Dn>` -- narrow double-precision to single-precision
/// with round-to-nearest-ties-to-even (matching IEEE 754 and the
/// VM's `f64 as f32` semantics). Used by the `StoreKind::F32`
/// lowering before the single-precision store.
pub(crate) fn enc_fcvt_s_d(sd: u8, dn: u8) -> Insn {
    debug_assert!(sd < 32 && dn < 32);
    insn!(
        regs(const { tb::form("fcvt", &[Fpr(2), Fpr(3)]) }, [sd, dn]),
        "fcvt",
        [t::s(sd), t::d(dn)]
    )
}

// ---- Comparisons + condition-set. ----

/// `CMP <Xn>, <Xm>` = `SUBS XZR, <Xn>, <Xm>` -- compare two registers,
/// updating the NZCV flags but discarding the result.
pub(crate) fn enc_cmp_reg(rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(
            const { tb::form("subs", &[X, X, X, OptShift]) },
            Reg::XZR,
            rn,
            rm
        ),
        "subs",
        [t::x(Reg::XZR), t::x(rn), t::x(rm)]
    )
}

/// `CMP <Wn>, <Wm>` -- the 32-bit form of [`enc_cmp_reg`]. The operands
/// are read as W registers, so bits 32..63 do not reach the flags.
pub(crate) fn enc_cmp_reg_w(rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(
            const { tb::form("subs", &[W, W, W, OptShift]) },
            Reg::XZR,
            rn,
            rm
        ),
        "subs",
        [t::w(Reg::XZR), t::w(rn), t::w(rm)]
    )
}

/// `SUBS <Wd>, <Wn|WSP>, #imm` -- the 32-bit form of [`enc_subs_imm`].
pub(crate) fn enc_subs_imm_w(rd: Reg, rn: Reg, imm: u32) -> Insn {
    let f = const { tb::form("subs", &[W, W, Imm, OptLsl]) };
    flags_imm(f, rd, rn, imm)
}

/// `ADDS Xd, Xn, #imm`; `cmn Xn, #imm` with Xd = XZR.
pub(crate) fn enc_adds_imm(rd: Reg, rn: Reg, imm: u32) -> Insn {
    let f = const { tb::form("adds", &[X, X, Imm, OptLsl]) };
    flags_imm(f, rd, rn, imm)
}

/// `ADDS Wd, Wn, #imm`; `cmn Wn, #imm` with Wd = WZR.
pub(crate) fn enc_adds_imm_w(rd: Reg, rn: Reg, imm: u32) -> Insn {
    let f = const { tb::form("adds", &[W, W, Imm, OptLsl]) };
    flags_imm(f, rd, rn, imm)
}

/// AArch64 condition codes -- the 4-bit field that follows comparisons
/// and conditional moves. Names match the ARM ARM. The Mi/Ls
/// variants are the FP-comparison flavor: after `FCMP`, the
/// `<`/`<=` results live under the unsigned/sign-bit codes
/// (mi/ls) rather than the signed-arithmetic lt/le, because
/// FCMP's flag layout differs from SUBS's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cond {
    Eq = 0,
    Ne = 1,
    /// Unsigned `>=` (HS = CS). After SUBS, set when no borrow occurred.
    Hs = 0x2,
    /// Unsigned `<` (LO = CC). After SUBS, set when borrow occurred.
    Lo = 0x3,
    /// FP "less than" -- N==1, set by FCMP when Dn < Dm (ordered).
    Mi = 0x4,
    /// N==0, the exact complement of `Mi`; taken by a `Bz`-fused FP
    /// `<` branch, including the unordered case FCMP leaves N clear.
    Pl = 0x5,
    /// V==1; after FCMP, the operands are unordered.
    Vs = 0x6,
    /// V==0, the complement of `Vs`.
    Vc = 0x7,
    /// Unsigned `>`. After SUBS, set when C==1 && Z==0.
    Hi = 0x8,
    /// FP "less than or equal" / unsigned `<=` -- C==0 || Z==1.
    /// Same flag-test for both because CMP and FCMP agree on the
    /// boundary case here.
    Ls = 0x9,
    Lt = 0xB,
    Gt = 0xC,
    Le = 0xD,
    Ge = 0xA,
}

impl Cond {
    /// The `b.<cond>` mnemonic.
    pub(crate) fn branch(self) -> &'static str {
        const NAMES: [&str; 14] = [
            "b.eq", "b.ne", "b.hs", "b.lo", "b.mi", "b.pl", "b.vs", "b.vc", "b.hi", "b.ls", "b.ge",
            "b.lt", "b.gt", "b.le",
        ];
        NAMES[self as usize]
    }

    /// CSET emits `CSINC Xd, XZR, XZR, INVERT(cond)`. The ARM
    /// invariant is that bit 0 of the condition field flips meaning
    /// (EQ <-> NE, LT <-> GE, GT <-> LE), so we just XOR with 1.
    fn invert(self) -> u32 {
        (self as u32) ^ 1
    }

    /// Logical complement of the condition as another [`Cond`]
    /// variant. Used by the cmp+branch fusion peephole: when a
    /// `BinOp::Lt` is followed by a `Terminator::Bz`, the
    /// branch fires on "(lhs < rhs) is false", i.e. "lhs >= rhs"
    /// -- so `Cond::Lt.flip() == Cond::Ge`. The complement is exact
    /// over the NZCV states, so it also inverts an FCMP condition
    /// correctly for the unordered (NaN) state.
    pub(crate) fn flip(self) -> Cond {
        match self {
            Cond::Eq => Cond::Ne,
            Cond::Ne => Cond::Eq,
            Cond::Lt => Cond::Ge,
            Cond::Ge => Cond::Lt,
            Cond::Gt => Cond::Le,
            Cond::Le => Cond::Gt,
            Cond::Lo => Cond::Hs,
            Cond::Hs => Cond::Lo,
            Cond::Hi => Cond::Ls,
            Cond::Ls => Cond::Hi,
            Cond::Mi => Cond::Pl,
            Cond::Pl => Cond::Mi,
            Cond::Vs => Cond::Vc,
            Cond::Vc => Cond::Vs,
        }
    }
}

/// `CSINC <Xd>, <Xn>, <Xm>, <cond>`: `Xd = cond ? Xn : Xm + 1`.
const CSINC: &Form = tb::form("csinc", &[X, X, X, tb::A64Op::Cond]);

/// `f`, a conditional select, choosing `rn` when condition `cond` holds.
fn cond_sel(f: &Form, rd: Reg, rn: Reg, rm: Reg, cond: u32) -> u32 {
    tb::place(f, &[g(f, rd), g(f, rn), g(f, rm), Opnd::Cond(cond as u8)])
}

pub(crate) fn enc_csinc(rd: Reg, rn: Reg, rm: Reg, cond: Cond) -> Insn {
    insn!(
        cond_sel(
            const { tb::form("csinc", &[X, X, X, tb::A64Op::Cond]) },
            rd,
            rn,
            rm,
            cond as u32
        ),
        "csinc",
        [t::x(rd), t::x(rn), t::x(rm), t::cond(cond)]
    )
}

/// `CSEL <Xd>, <Xn>, <Xm>, <cond>`: `Xd = cond ? Xn : Xm`.
pub(crate) fn enc_csel(rd: Reg, rn: Reg, rm: Reg, cond: Cond) -> Insn {
    insn!(
        cond_sel(
            const { tb::form("csel", &[X, X, X, tb::A64Op::Cond]) },
            rd,
            rn,
            rm,
            cond as u32
        ),
        "csel",
        [t::x(rd), t::x(rn), t::x(rm), t::cond(cond)]
    )
}

/// `FCSEL <Dd|Sd>, <Dn|Sn>, <Dm|Sm>, <cond>`: `d = cond ? n : m`.
pub(crate) fn enc_fcsel(dd: u8, dn: u8, dm: u8, cond: Cond, single: bool) -> Insn {
    insn!(
        {
            let f = match single {
                true => const { tb::form("fcsel", &[Fpr(2), Fpr(2), Fpr(2), tb::A64Op::Cond]) },
                false => const { tb::form("fcsel", &[Fpr(3), Fpr(3), Fpr(3), tb::A64Op::Cond]) },
            };
            let ops = [
                op_reg(f, 0, dd),
                op_reg(f, 1, dn),
                op_reg(f, 2, dm),
                Opnd::Cond(cond as u8),
            ];
            tb::place(f, &ops)
        },
        "fcsel",
        [
            t::sd(dd, single),
            t::sd(dn, single),
            t::sd(dm, single),
            t::cond(cond),
        ]
    )
}

/// `CSET <Xd>, <cond>` = `CSINC Xd, XZR, XZR, invert(cond)`.
/// Sets `Xd` to 1 if `cond` holds, 0 otherwise.
pub(crate) fn enc_cset(rd: Reg, cond: Cond) -> Insn {
    insn!(
        cond_sel(CSINC, rd, Reg::XZR, Reg::XZR, cond.invert()),
        "csinc",
        [
            t::x(rd),
            t::x(Reg::XZR),
            t::x(Reg::XZR),
            t::cond(cond.flip())
        ]
    )
}

// ---- Branches. ----

/// `B <label>` -- unconditional branch, PC-relative offset measured
/// in instructions. Same encoding family as `BL` minus the link bit.
pub fn enc_b(imm26: i32) -> Insn {
    debug_assert!(
        (-(1 << 25)..(1 << 25)).contains(&imm26),
        "b: offset {imm26} out of range"
    );
    insn!(
        0x1400_0000 | ((imm26 as u32) & 0x03FF_FFFF),
        "b",
        [t::target(0, 26)]
    )
}

/// `CBZ <Xt>, <label>` -- compare `Xt` with zero and branch if equal.
/// `imm19` is signed, in instructions. +/-1 MiB range.
pub(crate) fn enc_cbz(rt: Reg, imm19: i32) -> Insn {
    debug_assert!(
        (-(1 << 18)..(1 << 18)).contains(&imm19),
        "cbz: offset {imm19} out of range (must fit in signed 19 bits)"
    );
    insn!(
        0xB400_0000 | (((imm19 as u32) & 0x7_FFFF) << 5) | (rt.0 as u32),
        "cbz",
        [t::x(rt), t::target(5, 19)]
    )
}

/// `CBNZ <Xt>, <label>` -- branch if `Xt` is not zero.
pub(crate) fn enc_cbnz(rt: Reg, imm19: i32) -> Insn {
    debug_assert!(
        (-(1 << 18)..(1 << 18)).contains(&imm19),
        "cbnz: offset {imm19} out of range"
    );
    insn!(
        0xB500_0000 | (((imm19 as u32) & 0x7_FFFF) << 5) | (rt.0 as u32),
        "cbnz",
        [t::x(rt), t::target(5, 19)]
    )
}

/// `CBZ Wt, label`: the 32-bit form of [`enc_cbz`].
pub(crate) fn enc_cbz_w(rt: Reg, imm19: i32) -> Insn {
    insn!(
        enc_cbz(rt, imm19).word & !0x8000_0000,
        "cbz",
        [t::w(rt), t::target(5, 19)]
    )
}

/// `CBNZ Wt, label`: the 32-bit form of [`enc_cbnz`].
pub(crate) fn enc_cbnz_w(rt: Reg, imm19: i32) -> Insn {
    let word = enc_cbnz(rt, imm19).word & !0x8000_0000;
    insn!(word, "cbnz", [t::w(rt), t::target(5, 19)])
}

/// `TBZ Rt, #bit, label` -- branch if bit `bit` of `Xt` is zero; `imm14`
/// is signed, in instructions (+/-32 KiB).
pub(crate) fn enc_tbz(rt: Reg, bit: u8, imm14: i32) -> Insn {
    debug_assert!(bit < 64, "tbz: bit {bit}");
    debug_assert!(
        (-(1 << 13)..(1 << 13)).contains(&imm14),
        "tbz: offset {imm14} out of range"
    );
    let b = bit as u32;
    insn!(
        0x3600_0000
            | ((b >> 5) << 31)
            | ((b & 31) << 19)
            | (((imm14 as u32) & 0x3FFF) << 5)
            | rt.0 as u32,
        "tbz",
        [t::r(rt, bit >= 32), t::imm(bit.into()), t::target(5, 14)]
    )
}

/// `TBNZ Rt, #bit, label` -- branch if bit `bit` of `Xt` is one.
pub(crate) fn enc_tbnz(rt: Reg, bit: u8, imm14: i32) -> Insn {
    let word = enc_tbz(rt, bit, imm14).word | 0x0100_0000;
    insn!(
        word,
        "tbnz",
        [t::r(rt, bit >= 32), t::imm(bit.into()), t::target(5, 14)]
    )
}

/// `B.<cond> <label>` -- branch if the NZCV flags satisfy `cond`.
/// `imm19` is signed, in instructions; same +/-1 MiB range as
/// `CBZ`/`CBNZ`. The encoder builds the canonical form
/// `0101_0100 imm19 0 cond`.
pub(crate) fn enc_b_cond(cond: Cond, imm19: i32) -> Insn {
    debug_assert!(
        (-(1 << 18)..(1 << 18)).contains(&imm19),
        "b.cond: offset {imm19} out of range (must fit in signed 19 bits)"
    );
    insn!(
        0x5400_0000 | (((imm19 as u32) & 0x7_FFFF) << 5) | (cond as u32),
        cond.branch(),
        [t::target(5, 19)]
    )
}

/// `BLR <Xn>` -- branch with link to the address in `Xn`. Used for
/// indirect calls (function pointer through GOT).
/// `B.<cond> <label>` of any 4-bit condition field, `al` and `nv` included.
pub(crate) fn enc_b_cond_code(cond: u8, imm19: i32) -> Insn {
    const NAMES: [&str; 16] = [
        "b.eq", "b.ne", "b.hs", "b.lo", "b.mi", "b.pl", "b.vs", "b.vc", "b.hi", "b.ls", "b.ge",
        "b.lt", "b.gt", "b.le", "b.al", "b.nv",
    ];
    let word = 0x5400_0000 | (((imm19 as u32) & 0x7_FFFF) << 5) | u32::from(cond & 15);
    insn!(word, NAMES[usize::from(cond & 15)], [t::target(5, 19)])
}

/// `BRK #imm16`.
pub fn enc_brk(imm16: u16) -> Insn {
    insn!(
        tb::place(
            const { tb::form("brk", &[Imm]) },
            &[Opnd::Imm(imm16.into())]
        ),
        "brk",
        [t::imm(imm16.into())]
    )
}

pub fn enc_blr(rn: Reg) -> Insn {
    insn!(
        regs(const { tb::form("blr", &[X]) }, [rn.0]),
        "blr",
        [t::x(rn)]
    )
}

/// `BTI C` -- branch-target landing pad accepting an indirect call
/// (`BLR`, PSTATE.BTYPE 0b10) and a `BR` through x16/x17 (0b01).
/// `HINT #34`, so it decodes as a NOP where FEAT_BTI is absent.
pub const BTI_C: Insn = Insn::fixed(0xD503_245F, "bti c");

/// `BTI J` -- landing pad accepting a `BR` through any register
/// (PSTATE.BTYPE 0b11) as well as 0b01. `HINT #36`.
pub(crate) const BTI_J: Insn = Insn::fixed(0xD503_249F, "bti j");

/// `PACIASP` -- sign x30 with key A, modifier sp. `HINT #25`, so it
/// decodes as a NOP where FEAT_PAuth is absent. Also a landing pad
/// for PSTATE.BTYPE 0b01 / 0b10, which is every way a function entry
/// is reached indirectly (Arm ARM D24.2.2).
pub const PACIASP: Insn = Insn::of_form(tb::form("paciasp", &[]));

/// `AUTIASP` -- authenticate x30 with key A, modifier sp. `HINT #29`.
/// The modifier must match the one `PACIASP` signed with, so sp has to
/// be back at its function-entry value.
pub(crate) const AUTIASP: Insn = Insn::of_form(tb::form("autiasp", &[]));

/// `PACIBSP` / `AUTIBSP` -- `PACIASP` / `AUTIASP` with key B. `HINT #27`
/// and `HINT #31`.
pub const PACIBSP: Insn = Insn::of_form(tb::form("pacibsp", &[]));
pub(crate) const AUTIBSP: Insn = Insn::of_form(tb::form("autibsp", &[]));

/// The sign and authenticate instructions of the key `hardening` names.
pub(crate) fn pac_pair(hardening: crate::badc_codegen::Hardening) -> (Insn, Insn) {
    match hardening.pac_b_key {
        true => (PACIBSP, AUTIBSP),
        false => (PACIASP, AUTIASP),
    }
}

/// `XPACLRI` -- strip the authentication code from x30. `HINT #7`, so it
/// decodes as a NOP where FEAT_PAuth is absent and leaves an unsigned
/// pointer unchanged. x30 is the only register the hint form reaches;
/// stripping any other needs `XPACI <Xd>`, which requires FEAT_PAuth.
pub(crate) const XPACLRI: Insn = Insn::fixed(0xD503_20FF, "xpaclri");

/// `NOP` (`HINT #0`).
pub const NOP: Insn = Insn::of_form(tb::form("nop", &[]));

/// `BR <Xn>` -- branch (no link) to the address in `Xn`. Used by
/// the `Terminator::TailExt` lowering to forward control to the
/// IAT/GOT-resolved libc address without saving a return point:
/// the libc fn's `RET` lands back at the c5 caller's post-call
/// continuation instead of bouncing back through the trampoline.
pub fn enc_br(rn: Reg) -> Insn {
    insn!(
        regs(const { tb::form("br", &[X]) }, [rn.0]),
        "br",
        [t::x(rn)]
    )
}

/// `SVC #imm16` -- supervisor call (system call). On Linux/aarch64
/// the kernel reads the intrinsic number from `x8` and the arguments
/// from `x0..x5`; the immediate is conventionally zero.
pub fn enc_svc(imm16: u16) -> Insn {
    insn!(
        tb::place(
            const { tb::form("svc", &[Imm]) },
            &[Opnd::Imm(imm16.into())]
        ),
        "svc",
        [t::imm(imm16.into())]
    )
}

/// `LSL <Xd>, <Xn>, #shift` -- logical shift left by immediate.
/// Encoded as `UBFM Xd, Xn, #(-shift mod 64), #(63-shift)`.
const UBFM: &Form = tb::form("ubfm", &[X, X, Imm, Imm]);
const UBFM_W: &Form = tb::form("ubfm", &[W, W, Imm, Imm]);
const SBFM: &Form = tb::form("sbfm", &[X, X, Imm, Imm]);

/// `f`, a bitfield move, with rotation `immr` and top bit `imms`.
fn bitfield(f: &Form, rd: Reg, rn: Reg, immr: u32, imms: u32) -> u32 {
    let (r, s) = (Opnd::Imm(immr.into()), Opnd::Imm(imms.into()));
    tb::place(f, &[g(f, rd), g(f, rn), r, s])
}

/// Insert bits shift..31 of Wn into the low bits of Wd, preserving the
/// remaining bits in Wd. BFXIL is the non-wrapping alias of BFM.
pub(crate) fn enc_bfxil_high_w(rd: Reg, rn: Reg, shift: u8) -> Insn {
    debug_assert!((1..32).contains(&shift));
    const BFM_W: &Form = tb::form("bfm", &[W, W, Imm, Imm]);
    insn!(
        bitfield(BFM_W, rd, rn, u32::from(shift), 31),
        "bfm",
        [t::w(rd), t::w(rn), t::dec(i64::from(shift)), t::dec(31)]
    )
}

/// LSL Wd, Wn, #shift, the 32-bit UBFM alias.
pub(crate) fn enc_lsl32_imm(rd: Reg, rn: Reg, shift: u8) -> Insn {
    debug_assert!(shift < 32);
    let r = (32 - u32::from(shift)) & 31;
    let s = 31 - u32::from(shift);
    insn!(
        bitfield(UBFM_W, rd, rn, r, s),
        "ubfm",
        [
            t::w(rd),
            t::w(rn),
            t::dec(i64::from(r)),
            t::dec(i64::from(s))
        ]
    )
}

pub(crate) fn enc_lsl_imm(rd: Reg, rn: Reg, shift: u8) -> Insn {
    debug_assert!(shift < 64, "lsl imm: {shift} >= 64");
    insn!(
        bitfield(
            UBFM,
            rd,
            rn,
            (64 - u32::from(shift)) & 63,
            (63 - u32::from(shift)) & 63
        ),
        "ubfm",
        [
            t::x(rd),
            t::x(rn),
            t::dec(i64::from((64 - u32::from(shift)) & 63)),
            t::dec(i64::from((63 - u32::from(shift)) & 63)),
        ]
    )
}

/// `LSR <Xd>, <Xn>, #shift` -- logical shift right by immediate.
/// Encoded as `UBFM Xd, Xn, #shift, #63`.
pub(crate) fn enc_lsr_imm(rd: Reg, rn: Reg, shift: u8) -> Insn {
    debug_assert!(shift < 64, "lsr imm: {shift} >= 64");
    insn!(
        bitfield(UBFM, rd, rn, u32::from(shift & 63), 63),
        "ubfm",
        [
            t::x(rd),
            t::x(rn),
            t::dec(i64::from(shift & 63)),
            t::dec(63),
        ]
    )
}

/// `ASR <Xd>, <Xn>, #shift` -- arithmetic shift right by immediate.
/// Encoded as `SBFM Xd, Xn, #shift, #63`.
pub(crate) fn enc_asr_imm(rd: Reg, rn: Reg, shift: u8) -> Insn {
    debug_assert!(shift < 64, "asr imm: {shift} >= 64");
    insn!(
        bitfield(SBFM, rd, rn, u32::from(shift & 63), 63),
        "sbfm",
        [
            t::x(rd),
            t::x(rn),
            t::dec(i64::from(shift & 63)),
            t::dec(63),
        ]
    )
}

/// `REV <Xd>, <Xn>` -- reverse the 8 bytes.
pub(crate) fn enc_rev64(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("rev", &[X, X]) }, rd, rn),
        "rev",
        [t::x(rd), t::x(rn)]
    )
}

/// `REV <Wd>, <Wn>` -- reverse the low 4 bytes; the 32-bit write
/// zero-extends into `Xd`.
pub(crate) fn enc_rev32(rd: Reg, rn: Reg) -> Insn {
    insn!(
        rr(const { tb::form("rev", &[W, W]) }, rd, rn),
        "rev",
        [t::w(rd), t::w(rn)]
    )
}

/// `LSR <Wd>, <Wn>, #shift` -- 32-bit logical shift right by
/// immediate. Encoded as `UBFM Wd, Wn, #shift, #31`; the 32-bit
/// write zero-extends into `Xd`.
pub(crate) fn enc_lsr32_imm(rd: Reg, rn: Reg, shift: u8) -> Insn {
    debug_assert!(shift < 32, "lsr32 imm: {shift} >= 32");
    insn!(
        bitfield(UBFM_W, rd, rn, u32::from(shift & 31), 31),
        "ubfm",
        [
            t::w(rd),
            t::w(rn),
            t::dec(i64::from(shift & 31)),
            t::dec(31),
        ]
    )
}

/// `SBFX` / `UBFX <Xd>, <Xn>, #lsb, #width`, the aliases of `SBFM` / `UBFM
/// Xd, Xn, #lsb, #(lsb + width - 1)`.
pub(crate) fn enc_bfx(signed: bool, rd: Reg, rn: Reg, lsb: u8, width: u8) -> Insn {
    let (lsb, width) = (u32::from(lsb), u32::from(width));
    debug_assert!(
        (1..64).contains(&width) && lsb + width <= 64,
        "bfx #{lsb}, #{width}"
    );
    insn!(
        bitfield(
            if signed { SBFM } else { UBFM },
            rd,
            rn,
            lsb,
            lsb + width - 1
        ),
        if signed { "sbfm" } else { "ubfm" },
        [
            t::x(rd),
            t::x(rn),
            t::dec(lsb.into()),
            t::dec((lsb + width - 1).into()),
        ]
    )
}

/// `SXTW <Xd>, <Wn>` -- sign-extend low 32 bits of `Wn` into `Xd`.
/// Alias of `SBFM Xd, Xn, #0, #31`. Used by the sxtw peephole that
/// folds c5's `Shl 32; Shr 32` sign-narrow shape into one inst.
/// `UXTB` / `UXTH <Wd>, <Wn>`: zero-extend the low `bits` (8 or 16) of
/// `wn`, `UBFM Wd, Wn, #0, #bits-1`.
pub(crate) fn enc_uxt_w(rd: Reg, rn: Reg, bits: u8) -> Insn {
    debug_assert!(matches!(bits, 8 | 16));
    let imms = u32::from(bits) - 1;
    let word = bitfield(UBFM_W, rd, rn, 0, imms);
    insn!(
        word,
        "ubfm",
        [t::w(rd), t::w(rn), t::dec(0), t::dec(imms.into())]
    )
}

pub(crate) fn enc_sxtw(rd: Reg, rn: Reg) -> Insn {
    let word = bitfield(SBFM, rd, rn, 0, 31);
    insn!(word, "sbfm", [t::x(rd), t::x(rn), t::dec(0), t::dec(31)])
}

/// `SXTH <Xd>, <Wn>` -- sign-extend low 16 bits of `Wn` into `Xd`.
/// Alias of `SBFM Xd, Xn, #0, #15`. Companion to `enc_sxtw` for the
/// short-narrow shape (`Shl 48; Shr 48`).
pub(crate) fn enc_sxth(rd: Reg, rn: Reg) -> Insn {
    insn!(
        bitfield(SBFM, rd, rn, 0, 15),
        "sbfm",
        [t::x(rd), t::x(rn), t::dec(0), t::dec(15)]
    )
}

/// `SXTB <Xd>, <Wn>` -- sign-extend low 8 bits of `Wn` into `Xd`.
/// Alias of `SBFM Xd, Xn, #0, #7`. Companion to `enc_sxtw` for the
/// char-narrow shape (`Shl 56; Shr 56`).
pub(crate) fn enc_sxtb(rd: Reg, rn: Reg) -> Insn {
    insn!(
        bitfield(SBFM, rd, rn, 0, 7),
        "sbfm",
        [t::x(rd), t::x(rn), t::dec(0), t::dec(7)]
    )
}

// ---- Page-relative address load. Pairs with `add xd, xd, #pageoff`
//      to materialize an address relative to the program's load
//      address. Used both for libc-call thunks (the GOT slot lookup)
//      and for data / function-pointer immediates patched by the
//      Mach-O writer.

/// `ADRP <Xd>, <label>` -- load the page-aligned base address of a
/// PC-relative label. `imm21` is signed, in *pages* (4096 bytes).
/// Pair with [`enc_add_imm`] using the in-page offset to get the
/// final address.
pub fn enc_adrp(rd: Reg, imm21: i32) -> Insn {
    debug_assert!(
        (-(1 << 20)..(1 << 20)).contains(&imm21),
        "adrp: page offset {imm21} out of signed 21-bit range"
    );
    let v = (imm21 as u32) & 0x1F_FFFF;
    let immlo = v & 0x3;
    let immhi = (v >> 2) & 0x7_FFFF;
    insn!(
        0x9000_0000 | (immlo << 29) | (immhi << 5) | (rd.0 as u32),
        "adrp",
        [t::x(rd), t::adrp()]
    )
}

/// Lanes of `value` that are not zero, at least one.
fn nonzero_lanes(value: u64) -> u32 {
    (0..4)
        .filter(|i| (value >> (i * 16)) & 0xFFFF != 0)
        .count()
        .max(1) as u32
}

/// [`load_imm64`]'s form for `value` and its instruction count: `None` for one
/// `orr` from the zero register, else lanes opened by `movz` or (`true`) `movn`.
fn imm64_plan(value: u64) -> (Option<bool>, u32) {
    let (zeros, ones) = (nonzero_lanes(value), nonzero_lanes(!value));
    if zeros.min(ones) > 1 && encode_logical_imm(value, true).is_some() {
        return (None, 1);
    }
    (Some(ones < zeros), zeros.min(ones))
}

/// Instruction count [`load_imm64`] issues for `value`.
pub(crate) fn imm64_insts(value: u64) -> u32 {
    imm64_plan(value).1
}

/// Build an arbitrary 64-bit immediate into `rd` in the fewest instructions
/// of the `movz` / `movn` + `movk` sequences and the `orr` bitmask form.
pub(crate) fn load_imm64(code: &mut CodeBuf, rd: Reg, value: u64) {
    let (Some(invert), _) = imm64_plan(value) else {
        let word = enc_logical_imm(LogicalOp::Orr, true, rd, Reg(31), value);
        emit(code, word.expect("a bitmask immediate"));
        return;
    };
    let (fill, all_fill) = if invert {
        (0xFFFF, value == u64::MAX)
    } else {
        (0, value == 0)
    };
    let mut first = true;
    for hw in 0..4u8 {
        let lane = (value >> (16 * hw as u32)) as u16;
        if lane == fill && !(all_fill && hw == 0) {
            continue;
        }
        emit(
            code,
            match (first, invert) {
                (false, _) => enc_movk(rd, lane, hw),
                (true, false) => enc_movz(rd, lane, hw),
                (true, true) => enc_movn(rd, !lane, hw),
            },
        );
        first = false;
    }
}

fn is_branch_word(word: u32) -> bool {
    (word & 0x7C00_0000) == 0x1400_0000
        || (word & 0xFE00_0000) == 0x5400_0000
        || (word & 0x7C00_0000) == 0x3400_0000
        || (word & 0xFE00_0000) == 0xD600_0000
}

/// Append an instruction to a code buffer in little-endian byte order,
/// with its text. Every encoder in this module funnels through here so
/// the byte order can't get accidentally inverted.
#[inline(always)]
pub fn emit(code: &mut CodeBuf, insn: Insn) {
    if is_branch_word(insn.word) {
        code.note_branch();
    }
    let at = code.len();
    code.extend_from_slice(&insn.word.to_le_bytes());
    #[cfg(feature = "listing")]
    code.describe(at, || insn.text());
    #[cfg(not(feature = "listing"))]
    let _ = at;
}

/// Append `insn`'s word to bytes no listing reads: a writer's stub in an
/// executable or a library.
pub fn put(code: &mut Vec<u8>, insn: Insn) {
    code.extend_from_slice(&insn.word.to_le_bytes());
}

/// `mnemonic` over `ops` through the instruction catalog, reading as the
/// catalog takes them.
pub(crate) fn emit_table(
    code: &mut CodeBuf,
    mnemonic: &str,
    ops: &[super::table::Opnd],
) -> Result<(), alloc::string::String> {
    let word = super::table::encode(mnemonic, ops)?;
    if is_branch_word(word) {
        code.note_branch();
    }
    let at = code.len();
    code.extend_from_slice(&word.to_le_bytes());
    #[cfg(feature = "listing")]
    code.describe(at, || t::table_text(mnemonic, ops));
    #[cfg(not(feature = "listing"))]
    let _ = at;
    Ok(())
}

/// Rewrite the instruction at `at` into `mnemonic` over `ops` through the
/// instruction catalog.
pub(crate) fn patch_table(
    code: &mut CodeBuf,
    at: usize,
    mnemonic: &str,
    ops: &[super::table::Opnd],
) -> Result<(), alloc::string::String> {
    let word = super::table::encode(mnemonic, ops)?;
    code[at..at + 4].copy_from_slice(&word.to_le_bytes());
    #[cfg(feature = "listing")]
    code.redescribe(at, || t::table_text(mnemonic, ops));
    Ok(())
}

/// `UDF #0`, the placeholder of a word a later pass rewrites.
pub(crate) const UDF: Insn = Insn::fixed(0, "udf #0x0");

/// Rewrite the instruction at `at` into `insn`.
#[inline(always)]
pub fn patch(code: &mut CodeBuf, at: usize, insn: Insn) {
    code[at..at + 4].copy_from_slice(&insn.word.to_le_bytes());
    #[cfg(feature = "listing")]
    code.redescribe(at, || insn.text());
}

/// Emit `mov <rd>, <rn>` -- but skip the encoding entirely when
/// `rd == rn`, since the move would be a no-op. The lowering pass
/// goes through this helper rather than calling
/// `emit(code, enc_mov_reg(rd, rn))` directly so any case where the
/// destination and source happen to coincide (e.g. a future change
/// that lets the regalloc pool overlap with the accumulator) collapses
/// to zero bytes instead of a wasted instruction.
pub(crate) fn emit_mov_reg(code: &mut CodeBuf, rd: Reg, rn: Reg) {
    if rd == rn {
        return;
    }
    if rd.0 < 31 && rn.0 < 31 && code.has_reg_copy(rd.0, rn.0) {
        return;
    }
    let before = code.len();
    emit(code, enc_mov_reg(rd, rn));
    if rd.0 < 31 && rn.0 < 31 {
        code.record_reg_copy(before, rd.0, rn.0);
    } else {
        code.clear_reg_copies();
    }
}

// ---- Branch fixups. Bytecode branches target absolute ent_pcs;
//      the native PC of those targets isn't known until after the
//      whole function body is laid out. Two-pass approach: emit a
//      placeholder branch instruction, record (its native offset, the
//      target ent_pc, the kind), then patch the placeholder
//      after lowering completes.

#[derive(Debug, Clone, Copy)]
pub(crate) enum BranchKind {
    /// Unconditional `B` (PC-relative, 26-bit signed offset).
    B,
    /// `BL` for direct subroutine calls. Same encoding family as `B`,
    /// distinguished only by the link bit.
    Bl,
    /// 12-byte +/-4 GiB `adrp x16; add x16; br x16` tail call.
    LongB,
    /// 12-byte +/-4 GiB `adrp x16; add x16; blr x16` call.
    LongBl,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Fixup {
    /// Byte offset within `code` where the placeholder branch lives.
    pub(crate) native_offset: usize,
    /// Bytecode PC the branch is supposed to land on.
    pub(crate) target_ent_pc: usize,
    pub(crate) kind: BranchKind,
}

impl super::ssa::emit_common::Moves for Fixup {
    fn move_to(&mut self, start: super::ssa::emit_common::PartStart) {
        self.native_offset += start.code;
    }
}

/// What only this target produces.
#[derive(Default)]
struct Aarch64Output {
    fixups: Vec<Fixup>,
    macho_tlv_fixups: Vec<super::MachoTlvFixup>,
    macho_tlv_descriptors: Vec<super::MachoTlvDescriptor>,
    /// The mapping state spans the section: a body ending in data leaves the
    /// padding to the next function's first instruction.
    text_map_state: Option<super::map_syms::MapClass>,
}

/// The AArch64 half of the lowering shell: the tables this target derives
/// from the unit, and the encodings behind
/// [`super::ssa::emit_common::LowerTarget`].
struct Aarch64Lower {
    /// The unit's named data objects, which function-body inline asm
    /// resolves names against.
    data_syms: DataSyms,
    /// [`crate::badc_codegen::layout::data_start_aligns`] over the unit's data.
    data_aligns: Vec<(i64, i64)>,
    /// Callee entry pc -> return type tag, for the tail-call contract.
    ret_tags: alloc::collections::BTreeMap<usize, i64>,
    /// Emit +/-4 GiB `adrp+add; blr/br x16` call sequences when the unit's
    /// `.text` can exceed the +/-128 MiB `b`/`bl` displacement limit.
    long_calls: bool,
}

/// The unit's named data objects. `internal` maps an internal-linkage name
/// to its unified data offset, so an inline-asm symbol operand naming a
/// static resolves to its storage, while an external-linkage name stays
/// symbolic and keeps its own symbol's binding; `names` maps an offset to
/// the name of the object there, of either linkage. First record wins,
/// matching the writer's local-symbol dedup for a block-scope static
/// sharing a file-scope name.
#[derive(Default)]
pub(crate) struct DataSyms {
    pub(crate) internal: alloc::collections::BTreeMap<alloc::string::String, i64>,
    pub(crate) names: alloc::collections::BTreeMap<i64, alloc::string::String>,
}

impl Aarch64Lower {
    fn new(program: &Program) -> Self {
        use crate::badc_codegen::symbol::Linkage;
        use crate::badc_codegen::symbol::SymbolClass;
        let mut data_syms = DataSyms::default();
        for s in program.symbols.iter().filter(|s| {
            s.class == SymbolClass::Glo as i64
                && s.defined_here
                && !s.is_thread_local
                && !s.is_alias
                && !s.name.is_empty()
        }) {
            let name = alloc::string::String::from(s.link_name());
            if s.linkage == Linkage::Internal {
                data_syms.internal.entry(name.clone()).or_insert(s.val);
            }
            data_syms.names.entry(s.val).or_insert(name);
        }
        Self {
            data_syms,
            data_aligns: crate::badc_codegen::layout::data_start_aligns(program, i64::MAX),
            ret_tags: alloc::collections::BTreeMap::new(),
            long_calls: false,
        }
    }
}

impl super::ssa::emit_common::LowerTarget for Aarch64Lower {
    type Fixup = Fixup;
    type Output = Aarch64Output;

    const ARCH: &'static str = "aarch64";
    const ERR_TAG: &'static str = "";
    const WALK_PASS: &'static str = "ssa_emit_aarch64 (block walk)";
    // `.align` takes a power-of-two exponent on aarch64.
    const FILE_ASM_ALIGN_POW2: bool = true;
    const FILE_ASM_COMMENTS: crate::badc_codegen::asm::AsmComments =
        crate::badc_codegen::asm::AsmComments::A64;
    const WEAK_ADDR_PCREL: Option<i64> = None;

    /// Take a word index's widening into its access, then contract an
    /// integer multiply into the add / sub that reads it (madd / msub),
    /// the shifts and mask of a bit-field extract into one SBFX / UBFX,
    /// and a constant shift into its reader's shifted-register operand.
    /// After the index fold and the store forwarding, whose address
    /// matching reads the `base + index * scale` shape a fused node would
    /// hide, and after the divide pairing, which is what leaves `n - q*d`
    /// behind.
    const PASSES: &'static [super::ssa::pipeline::Pass] = &[
        super::ssa::pipeline::Pass {
            name: "passes::index_ext::run",
            when: |_, _| true,
            run: |_, funcs| crate::badc_codegen::passes::index_ext::run(funcs),
        },
        super::ssa::pipeline::Pass {
            name: "passes::mul_add::run",
            when: |_, _| true,
            run: |_, funcs| crate::badc_codegen::passes::mul_add::run(funcs),
        },
        super::ssa::pipeline::Pass {
            name: "passes::bit_field::run",
            when: |_, _| true,
            run: |_, funcs| crate::badc_codegen::passes::bit_field::run(funcs),
        },
        super::ssa::pipeline::Pass {
            name: "passes::shifted_operand::run",
            when: |_, _| true,
            run: |_, funcs| crate::badc_codegen::passes::shifted_operand::run(funcs),
        },
    ];

    fn note_callees(&mut self, funcs: &[crate::badc_codegen::ir::FunctionSsa]) {
        self.ret_tags = (funcs.iter())
            .filter_map(|f| f.ret_type_tag.map(|tag| (f.ent_pc, tag)))
            .collect();
        let total_insts: usize = funcs.iter().map(|f| f.insts.len()).sum();
        self.long_calls = total_insts > 2_500_000 || funcs.len() > 100_000;
    }

    /// A declaration without a prototype states no return contract a tail
    /// call could rely on.
    fn note_extern_callee(&mut self, sym: &crate::badc_codegen::symbol::Symbol) {
        if sym.prototyped() {
            self.ret_tags.insert(sym.val as usize, sym.type_);
        }
    }

    #[cfg(feature = "std")]
    fn dump_unit<'f>(
        &self,
        program: &Program,
        funcs: impl Iterator<
            Item = (
                &'f crate::badc_codegen::ir::FunctionSsa,
                &'f super::ssa::reg_alloc::Allocation,
            ),
        >,
        out: &mut super::ssa::dump::SsaDump,
    ) {
        let name_by_ent: alloc::collections::BTreeMap<usize, &str> =
            (program.bodies.heads(&program.symbols).into_iter())
                .filter_map(|h| Some((h.ent_pc, h.source_name?)))
                .collect();
        for (f, a) in funcs {
            if let Some(name) = name_by_ent.get(&f.ent_pc) {
                out.push_str(&alloc::format!("; name={name}\n"));
            }
            out.function(f, a);
        }
    }

    fn align_entry(
        own: &mut Aarch64Output,
        st: &mut super::ssa::emit_common::LowerState,
        fn_align: usize,
        lead: usize,
    ) {
        // A preceding body's inline-asm data may leave the stream off
        // instruction alignment; the function's first byte pays it.
        super::emit::a64_align_asm_stream(
            &mut st.code,
            &mut st.text_data_ranges,
            &mut own.text_map_state,
        );
        super::pad_to_alignment(&mut st.code, fn_align, lead, &NOP.word.to_le_bytes());
    }

    fn entry_nops(code: &mut CodeBuf, n: u32) {
        for _ in 0..n {
            emit(code, NOP);
        }
    }

    fn emit_function(
        &self,
        own: &mut Aarch64Output,
        fe: super::ssa::emit_common::FunctionEmit<'_>,
        inputs: &super::ssa::emit_common::FunctionInputs<'_>,
        func: &crate::badc_codegen::ir::FunctionSsa,
        alloc_for: &super::ssa::reg_alloc::Allocation,
        target: Target,
        native: &NativeOptions,
        imports: &super::ResolvedImports,
        entry: super::FunctionEntry,
    ) -> super::ssa::emit_common::Emit {
        let mut cx = fe.cx;
        super::emit::emit_function(
            func,
            alloc_for,
            target,
            &mut cx,
            &mut own.fixups,
            inputs.extern_data_names,
            inputs.extern_tls_names,
            crate::badc_codegen::layout::tls_image_align(inputs.tls.1),
            imports,
            &mut own.macho_tlv_fixups,
            &mut own.macho_tlv_descriptors,
            inputs.name2entpc,
            &self.data_syms,
            &self.data_aligns,
            fe.asm_text_labels,
            fe.asm_section_text_refs,
            &mut own.text_map_state,
            native.no_fp_regs,
            native.strict_align,
            fe.rodata,
            native.output_kind == super::OutputKind::Relocatable && !native.pic,
            native.hardening,
            native.stack_protect.resolved_for(target, native.code_model),
            entry,
            native.fixed_regs,
            native.optimizes(),
            native.makes_sibling_calls(),
            &self.ret_tags,
            self.long_calls,
        )
    }

    /// A thread-local object has one descriptor, whichever functions use it.
    fn join(
        own: &mut Aarch64Output,
        part: Aarch64Output,
        start: super::ssa::emit_common::PartStart,
    ) {
        use super::ssa::emit_common::join;
        let Aarch64Output {
            fixups,
            macho_tlv_fixups,
            macho_tlv_descriptors,
            text_map_state: _,
        } = part;
        join(&mut own.fixups, fixups, start);
        let all = &mut own.macho_tlv_descriptors;
        let mut place_of = |descriptor| {
            let found = all.iter().position(|d| *d == descriptor);
            found.unwrap_or_else(|| {
                all.push(descriptor);
                all.len() - 1
            })
        };
        let places: Vec<usize> = macho_tlv_descriptors
            .into_iter()
            .map(&mut place_of)
            .collect();
        let used = macho_tlv_fixups
            .into_iter()
            .map(|fixup| super::MachoTlvFixup {
                descriptor_index: places[fixup.descriptor_index],
                ..fixup
            });
        join(&mut own.macho_tlv_fixups, used.collect(), start);
    }

    fn after_functions(
        &self,
        st: &mut super::ssa::emit_common::LowerState,
        _native: &NativeOptions,
    ) {
        if self.long_calls {
            st.text_align = st.text_align.max(4096);
        }
    }

    /// `sp`.
    const FRAME_AT_ENTRY: (u64, i64) = (31, 0);

    fn described<'s>(
        _own: &'s Aarch64Output,
        st: &'s super::ssa::emit_common::LowerState,
    ) -> alloc::collections::BTreeMap<usize, super::ssa::frame_table::Described<'s>> {
        let framed = st.a64_unwind.iter().filter(|u| !u.steps.is_empty());
        let of = |u: &'s super::A64Unwind| {
            let early = st.early_return_at(u.begin);
            let (frame, exit) = (early.map_or(0, |e| e.frame), early.map(|e| e.exit));
            let ops = super::ssa::cfi::a64_frame_ops(u, frame, exit);
            let (begin, landings) = (u.begin as usize, u.landings.as_slice());
            let described = super::ssa::frame_table::Described {
                ops,
                landings,
                early: exit,
            };
            (begin, described)
        };
        framed.map(of).collect()
    }

    fn take_fixups(own: &mut Aarch64Output) -> Vec<Fixup> {
        core::mem::take(&mut own.fixups)
    }

    fn fixup_native_offset(f: &Fixup) -> usize {
        f.native_offset
    }

    fn fixup_target_ent_pc(f: &Fixup) -> usize {
        f.target_ent_pc
    }

    fn fixup_is_tail(f: &Fixup) -> bool {
        matches!(f.kind, BranchKind::B | BranchKind::LongB)
    }

    fn fixup_is_long(f: &Fixup) -> bool {
        matches!(f.kind, BranchKind::LongB | BranchKind::LongBl)
    }

    fn fixup_reaches(from: usize, to: usize) -> bool {
        super::patch::branch26_word(0, to as i64 - from as i64).is_some()
    }

    fn apply_fixups(
        code: &mut [u8],
        fixups: &[Fixup],
        pc_to_native: &[usize],
        pc_extent: usize,
    ) -> Result<(), C5Error> {
        apply_fixups(code, fixups, pc_to_native, pc_extent)
    }

    fn address_to_slot_load(code: &mut [u8], at: usize) -> Result<(), C5Error> {
        let Some(word) = code.get_mut(at + 4..at + 8) else {
            return Err(C5Error::internal("an import address has no `add` to load"));
        };
        let add = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        let ldr = super::patch::slot_load_form(add, super::patch::SlotWidth::W64)
            .map_err(|e| C5Error::internal(e.describe("an import address load")))?;
        word.copy_from_slice(&ldr.to_le_bytes());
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
        pc_to_native.get(entry_pc).copied().ok_or_else(|| {
            C5Error::internal(format!(
                "native codegen: entry_pc {entry_pc} is out of PC range"
            ))
        })
    }

    fn cfi_target(_native: &NativeOptions) -> super::ssa::cfi::CfiTarget {
        super::ssa::cfi::CfiTarget {
            arch: super::ssa::cfi::CfiArch::Aarch64,
            addr_bytes: 8,
        }
    }

    fn install(own: Aarch64Output, build: &mut Build) {
        build.macho_tlv_fixups = own.macho_tlv_fixups;
        build.macho_tlv_descriptors = own.macho_tlv_descriptors;
    }
}

/// Lower a [`Program`]'s SSA functions to AArch64 machine code.
/// Walks every Inst once, emitting native code; control-flow
/// terminators emit a placeholder branch and record a fixup to be
/// patched after the whole layout is known.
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
        Aarch64Lower::new(program),
        program,
        target,
        native,
        imports,
        prebuilt,
        mode,
    )
}

/// Walk through the patch list, computing the actual native offset
/// of each branch's target and writing the encoded instruction back
/// into `code` over the placeholder we left.
fn apply_fixups(
    code: &mut [u8],
    fixups: &[Fixup],
    pc_to_native: &[usize],
    pc_extent: usize,
) -> Result<(), C5Error> {
    for f in fixups {
        if f.target_ent_pc > pc_extent {
            return Err(C5Error::internal(format!(
                "native codegen: branch target {} past end of PC space",
                f.target_ent_pc
            )));
        }
        let target = pc_to_native[f.target_ent_pc];
        if target == usize::MAX {
            return Err(C5Error::internal(format!(
                "native codegen: branch target {} did not land on an instruction",
                f.target_ent_pc
            )));
        }
        match f.kind {
            BranchKind::B | BranchKind::Bl => {
                let pc_after = f.native_offset as isize;
                let delta_bytes = target as isize - pc_after;
                // All AArch64 branches measure the offset in instructions
                // (4 bytes each).
                if delta_bytes & 3 != 0 {
                    return Err(C5Error::internal(format!(
                        "native codegen: branch delta {delta_bytes} not 4-byte aligned"
                    )));
                }
                if !(-(1i64 << 27)..(1i64 << 27)).contains(&(delta_bytes as i64)) {
                    return Err(C5Error::internal(format!(
                        "native codegen: branch delta {delta_bytes} out of +/-128 MiB AArch64 range"
                    )));
                }
                let delta_insns = (delta_bytes / 4) as i32;
                let insn = match f.kind {
                    BranchKind::B => enc_b(delta_insns),
                    BranchKind::Bl => enc_bl(delta_insns),
                    BranchKind::LongB | BranchKind::LongBl => unreachable!(),
                };
                code[f.native_offset..f.native_offset + 4]
                    .copy_from_slice(&insn.word.to_le_bytes());
            }
            BranchKind::LongB | BranchKind::LongBl => {
                // `.text` is 4 KiB aligned whenever `long_calls` is active, so
                // intra-section `adrp + add` page and in-page deltas are
                // invariant under any 4 KiB-aligned load base.
                let pc_page = (f.native_offset as i64) & !0xFFF;
                let target_page = (target as i64) & !0xFFF;
                let page_delta = (target_page - pc_page) >> 12;
                if !(-(1i64 << 20)..(1i64 << 20)).contains(&page_delta) {
                    return Err(C5Error::internal(format!(
                        "native codegen: long call page delta {page_delta} out of +/-4 GiB range"
                    )));
                }
                let lo12 = (target as u32) & 0xFFF;
                let adrp = enc_adrp(Reg::X16, page_delta as i32);
                let add = enc_add_imm(Reg::X16, Reg::X16, lo12);
                code[f.native_offset..f.native_offset + 4]
                    .copy_from_slice(&adrp.word.to_le_bytes());
                code[f.native_offset + 4..f.native_offset + 8]
                    .copy_from_slice(&add.word.to_le_bytes());
            }
        }
    }
    Ok(())
}

/// A single 4-byte `BL <plt_trampoline>` placeholder at
/// every libc call site, plus a per-import trampoline appended at
/// the tail of `Build::text`. The trampoline holds the
/// `adrp + ldr + br` sequence (with `BR x16` -- libc's RET returns
/// directly to the call's BL site).
///
/// Why this shape:
/// * `b malloc` in gdb / lldb resolves against a real local
///   STT_FUNC symbol on the trampoline, not against macro-expansion
///   sites in the dynamic linker.
/// * `objdump -d ./bin` annotates each call site with `malloc@plt`
///   (when the per-format writer wires the symbol).
/// * The branch predictor catches the trampoline tail-jump after
///   the first call, so the extra hop is free in practice.
///
/// Resolved by `lower()` once trampoline byte offsets are known --
/// the call instruction's `imm26` is rewritten in place.
pub(crate) use super::PltCallFixup;

/// A tail jump through the PLT: emits a 4-byte
/// `B <plt_trampoline>` placeholder. libc's `RET` returns
/// directly to the c5 caller of the trampoline, skipping
/// both this `B` and the trampoline entirely on the way back.
/// Used by the `Terminator::TailExt` lowering.
pub(crate) fn emit_got_tail_jump(
    code: &mut CodeBuf,
    plt_call_fixups: &mut Vec<PltCallFixup>,
    import_index: usize,
    long_calls: bool,
) {
    if long_calls {
        plt_call_fixups.push(PltCallFixup {
            instr_offset: code.len(),
            import_index,
            is_tail: true,
            is_addr: true,
        });
        emit(code, enc_adrp(Reg::X16, 0));
        emit(code, enc_add_imm(Reg::X16, Reg::X16, 0));
        emit(code, enc_br(Reg::X16));
        return;
    }
    plt_call_fixups.push(PltCallFixup {
        instr_offset: code.len(),
        import_index,
        is_tail: true,
        is_addr: false,
    });
    emit(code, enc_b(0));
}

/// Emit one PLT trampoline per import at the tail of `code`,
/// returning the byte-offset map. Each trampoline is a 12-byte
/// `adrp + ldr + br` sequence; the writer patches its adrp/ldr
/// pair via the `GotFixup` we record here, identical to the
/// pre-#61 inline pattern.
fn emit_plt_trampolines(
    code: &mut CodeBuf,
    got_fixups: &mut Vec<GotFixup>,
    n_imports: usize,
) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(n_imports);
    for import_index in 0..n_imports {
        let tramp_off = code.len();
        offsets.push(tramp_off);
        got_fixups.push(GotFixup {
            instr_offset: tramp_off,
            part: AddrPart::Whole,
            import_index,
            is_data_load: false,
        });
        emit(code, enc_adrp(Reg::X16, 0));
        emit(code, enc_ldr_imm(Reg::X16, Reg::X16, 0));
        // BR (not BLR): libc's RET unwinds to the original BL
        // caller in user code rather than bouncing back here.
        emit(code, enc_br(Reg::X16));
    }
    offsets
}

/// Resolve every `PltCallFixup` against the trampoline byte
/// offsets. Each call's `imm26` is rewritten in place; out-of-
/// range deltas surface as a debug_assert in `enc_bl` / `enc_b`.
fn apply_plt_call_fixups(
    code: &mut [u8],
    fixups: &[PltCallFixup],
    trampoline_offsets: &[usize],
) -> Result<(), C5Error> {
    for fx in fixups {
        if fx.is_addr {
            // Address-of sites (`adrp + add` taking the import's
            // address) resolve through a `FuncFixup` to the
            // trampoline offset in the local-image path; the writer's
            // func-fixup pass patches the page-relative pair.
            continue;
        }
        let tramp_off = *trampoline_offsets.get(fx.import_index).ok_or_else(|| {
            C5Error::internal(format!(
                "PLT call fixup at offset {} references import {} but only \
                 {} trampolines were emitted",
                fx.instr_offset,
                fx.import_index,
                trampoline_offsets.len()
            ))
        })?;
        let delta_bytes = tramp_off as i64 - fx.instr_offset as i64;
        if delta_bytes % 4 != 0 {
            return Err(C5Error::internal(format!(
                "PLT call fixup: trampoline byte delta {delta_bytes} not 4-byte aligned"
            )));
        }
        if !(-(1i64 << 27)..(1i64 << 27)).contains(&delta_bytes) {
            return Err(C5Error::internal(format!(
                "PLT call fixup: trampoline byte delta {delta_bytes} out of +/-128 MiB AArch64 range"
            )));
        }
        let delta_insns = (delta_bytes / 4) as i32;
        let insn = if fx.is_tail {
            enc_b(delta_insns)
        } else {
            enc_bl(delta_insns)
        };
        let bytes = insn.word.to_le_bytes();
        code[fx.instr_offset..fx.instr_offset + 4].copy_from_slice(&bytes);
    }
    Ok(())
}

/// jmp_buf field offsets for the AArch64 setjmp / longjmp
/// intrinsics. Lays out 10 callee-saved x-regs, FP (x29), the
/// resume PC, SP, and 8 callee-saved d-regs. Total 168 bytes,
/// within the 192-byte `jmp_buf`, the SDK's `_JUMP_BUFFER`.
pub(crate) const JB_X19_OFF: u32 = 0;
pub(crate) const JB_X29_OFF: u32 = 80;
pub(crate) const JB_PC_OFF: u32 = 88;
pub(crate) const JB_SP_OFF: u32 = 96;
pub(crate) const JB_D8_OFF: u32 = 104;
/// Total instruction count emitted by `emit_setjmp_aarch64` --
/// every entry is one 4-byte AArch64 word. Used to compute the
/// PC-relative offset the ADR captures so a matching longjmp
/// branches to exactly the byte after the inline expansion.
/// Layout: 1 mov + 10 str(x19-x28) + 1 str(x29) + 1 adr + 1
/// str(pc) + 1 add(sp) + 1 str(sp) + 8 str(d8-d15) + 1 movz =
/// 25 instructions; ADR sits at zero-based index 12.
pub(crate) const SETJMP_AARCH64_INSN_COUNT: i32 = 25;
pub(crate) const SETJMP_AARCH64_ADR_INSN_INDEX: i32 = 12;

/// AArch64 setjmp inlined at the call site. The `env` pointer
/// arrives in `x19`. On the initial call this
/// writes the resume context into `[env]` and sets `x19 = 0`; on
/// a matching longjmp control jumps to the address right after
/// the inline expansion with `x19` carrying the longjmp value.
///
/// CRT-independent so it works on Windows AArch64, whose msvcrt
/// `longjmp` routes through SEH and refuses an SEH-free
/// `jmp_buf`. The Linux / macOS bindings continue to use the
/// host libc setjmp -- that's already CRT-independent.
pub(crate) fn emit_setjmp_aarch64(code: &mut CodeBuf) {
    let start = code.len();
    emit(code, enc_mov_reg(Reg::X16, Reg::X19));
    for (i, off) in (JB_X19_OFF..JB_X29_OFF).step_by(8).enumerate() {
        emit(code, enc_str_imm(Reg(19 + i as u8), Reg::X16, off));
    }
    emit(code, enc_str_imm(Reg::X29, Reg::X16, JB_X29_OFF));
    let adr_off_bytes = (SETJMP_AARCH64_INSN_COUNT - SETJMP_AARCH64_ADR_INSN_INDEX) * 4;
    debug_assert_eq!(
        code.len() - start,
        (SETJMP_AARCH64_ADR_INSN_INDEX as usize) * 4,
        "setjmp ADR offset out of sync with instruction count"
    );
    emit(code, enc_adr(Reg::X17, adr_off_bytes));
    emit(code, enc_str_imm(Reg::X17, Reg::X16, JB_PC_OFF));
    emit(code, enc_add_imm(Reg::X17, Reg::SP, 0));
    emit(code, enc_str_imm(Reg::X17, Reg::X16, JB_SP_OFF));
    for (i, off) in (JB_D8_OFF..JB_D8_OFF + 64).step_by(8).enumerate() {
        emit(code, enc_str_d_imm(8 + i as u8, Reg::X16, off));
    }
    emit(code, enc_movz(Reg::X19, 0, 0));
    debug_assert_eq!(
        code.len() - start,
        (SETJMP_AARCH64_INSN_COUNT as usize) * 4,
        "setjmp instruction count drift"
    );
}

#[cfg(test)]
mod tests;
