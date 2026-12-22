//! AArch64 instruction encoder + per-function lowering shell.
//!
//! All AArch64 instructions are 32 bits wide and little-endian on every
//! supported OS, which makes the encoder a flat catalog of
//! `fn enc_xxx(...) -> Insn`, the word and its assembly text. Per-function
//! code generation routes
//! through [`super::ssa::shadow::produce_ssa_funcs`] +
//! [`super::ssa::reg_alloc::allocate`] + `super::emit`; this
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
use super::{AddrPart, Build, GotFixup, NativeOptions, Target};
use crate::c5::codegen::ssa::code_buf::CodeBuf;

/// AArch64 register name. Wraps the 5-bit register field that nearly
/// every instruction needs in some position; using a newtype prevents
/// the "I passed `1` for a register and `1` for an immediate to the
/// same encoder" bug class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reg(pub u8);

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
    /// out of `[x18 + 0x58]`. Linux and macOS leave x18 free
    /// and we don't otherwise touch it.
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
pub(crate) struct Insn {
    pub(crate) word: u32,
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
    pub(crate) fn text(&self) -> super::listing::Text {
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
        $crate::c5::codegen::aarch64::encode::Insn::lazy($word, move || {
            $crate::c5::codegen::aarch64::text::text($mnem, &[$($op),*])
        })
    };
}

#[cfg(not(feature = "listing"))]
macro_rules! insn {
    ($word:expr, $mnem:expr, [$($op:expr),* $(,)?]) => {{
        let _ = || ($mnem, $($op,)*);
        $crate::c5::codegen::aarch64::encode::Insn::bare($word)
    }};
}

pub(crate) use insn;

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
pub(crate) fn enc_movz(rd: Reg, imm16: u16, hw: u8) -> Insn {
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
pub(crate) fn enc_movk(rd: Reg, imm16: u16, hw: u8) -> Insn {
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
pub(crate) fn enc_ret(rn: Reg) -> Insn {
    insn!(r(const { tb::form("ret", &[X]) }, rn), "ret", [t::x(rn)])
}

/// `BL <label>` -- branch with link to a PC-relative label.
///
/// `imm26` is the signed offset measured in **instructions** (i.e.
/// bytes/4); ARM ARM allows the range +/-128 MiB. We sign-mask down
/// to 26 bits so a negative offset (calling backwards) emits the
/// right two's-complement bits.
pub(crate) fn enc_bl(imm26: i32) -> Insn {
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
pub(crate) fn enc_stp_pre(rt: Reg, rt2: Reg, rn: Reg, imm: i32) -> Insn {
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

pub(crate) fn enc_add_imm(rd: Reg, rn: Reg, imm12: u32) -> Insn {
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

/// `SUBS <Xd>, <Xn|SP>, #imm12` -- like `SUB` but sets NZCV.
/// Used by the stack-probe loop's counter decrement so the
/// trailing `b.ne` can read the flags. Top 8 bits flip from
/// `1101_0001` (SUB) to `1111_0001` (SUBS).
pub(crate) fn enc_subs_imm(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "subs imm: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("subs", &[X, X, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            false
        ),
        "subs",
        [t::x(rd), t::xsp(rn), t::imm(imm12.into())]
    )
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
/// [`MAX_UNPROBED_STACK_STEP`](crate::c5::codegen::ssa::emit_common::MAX_UNPROBED_STACK_STEP) without a probe can step over a guard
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

/// The shifted-register base words of the 64-bit ADD, SUB, AND, ORR, EOR
/// and BIC.
const ADD_W: &Form = tb::form("add", &[W, W, W, OptShift]);
const SUB_W: &Form = tb::form("sub", &[W, W, W, OptShift]);
pub(crate) const ADD_REG: &Form = tb::form("add", &[X, X, X, OptShift]);
pub(crate) const SUB_REG: &Form = tb::form("sub", &[X, X, X, OptShift]);
pub(crate) const AND_REG: &Form = tb::form("and", &[X, X, X, OptShift]);
pub(crate) const ORR_REG: &Form = tb::form("orr", &[X, X, X, OptShift]);
pub(crate) const EOR_REG: &Form = tb::form("eor", &[X, X, X, OptShift]);
pub(crate) const BIC_REG: &Form = tb::form("bic", &[X, X, X, OptShift]);
pub(crate) const ORN_REG: &Form = tb::form("orn", &[X, X, X, OptShift]);
pub(crate) const EON_REG: &Form = tb::form("eon", &[X, X, X, OptShift]);

/// `<base> <Xd>, <Xn>, <Xm>, <shift> #<amount>`: one of the words above
/// with its `Xm` operand shifted by a 6-bit amount.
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
            t::x(rd),
            t::x(rn),
            t::x(rm),
            t::shift(shift as u8, amount as u8),
        ]
    )
}

/// `ADD <Xd>, <Xn>, <Xm>` -- 64-bit register add, no shift.
pub(crate) fn enc_add_reg(rd: Reg, rn: Reg, rm: Reg) -> Insn {
    insn!(
        rrr(ADD_REG, rd, rn, rm),
        "add",
        [t::x(rd), t::x(rn), t::x(rm)]
    )
}

/// `ADD <Xd>, <Xn>, <Xm>, LSL #<shift>` -- 64-bit add of a left-shifted
/// register. `shift` is a 6-bit amount.
pub(crate) fn enc_add_reg_lsl(rd: Reg, rn: Reg, rm: Reg, shift: u32) -> Insn {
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
        rrr(
            const { tb::form("orr", &[W, W, W, OptShift]) },
            rd,
            Reg::XZR,
            rn
        ),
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
pub(crate) fn vfp_expand_imm(imm8: u8, single: bool) -> u64 {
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

/// `MRS <Xt>, <systemreg>`, where `field` is the register's `mrs`/`msr`
/// selector packed as `op0<<14 | op1<<11 | CRn<<7 | CRm<<3 | op2` (the
/// form [`crate::c5::codegen::stack_guard_sysreg`] returns). The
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
/// operation with no single instruction ([`VecLane::binop_in_one_instruction`](crate::c5::ir::VecLane::binop_in_one_instruction)).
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
    op: crate::c5::ir::BinOp,
    lane: crate::c5::ir::VecLane,
    vd: u8,
    vn: u8,
    vm: u32,
    q: bool,
) -> Option<Insn> {
    use crate::c5::ir::{BinOp, VecLane};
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
pub(crate) fn enc_adr(rd: Reg, off_bytes: i32) -> Insn {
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
/// short-to-long conversion). Used by [`LoadKind::F32`](crate::c5::ir::LoadKind::F32) after the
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

/// `SUBS <Wd>, <Wn|WSP>, #imm12` -- the 32-bit form of [`enc_subs_imm`].
pub(crate) fn enc_subs_imm_w(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "subs imm: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("subs", &[W, W, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            false
        ),
        "subs",
        [t::w(rd), t::wsp(rn), t::imm(imm12.into())]
    )
}

/// `ADDS Xd, Xn, #imm12`; `cmn Xn, #imm12` with Xd = XZR.
pub(crate) fn enc_adds_imm(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "adds imm: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("adds", &[X, X, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            false
        ),
        "adds",
        [t::x(rd), t::xsp(rn), t::imm(imm12.into())]
    )
}

/// `ADDS Wd, Wn, #imm12`; `cmn Wn, #imm12` with Wd = WZR.
pub(crate) fn enc_adds_imm_w(rd: Reg, rn: Reg, imm12: u32) -> Insn {
    debug_assert!(imm12 < 4096, "adds imm: {imm12} > 12-bit max");
    insn!(
        addsub_imm(
            const { tb::form("adds", &[W, W, Imm, OptLsl]) },
            rd,
            rn,
            imm12,
            false
        ),
        "adds",
        [t::w(rd), t::wsp(rn), t::imm(imm12.into())]
    )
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
pub(crate) fn enc_b(imm26: i32) -> Insn {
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
pub(crate) fn enc_brk(imm16: u16) -> Insn {
    insn!(
        tb::place(
            const { tb::form("brk", &[Imm]) },
            &[Opnd::Imm(imm16.into())]
        ),
        "brk",
        [t::imm(imm16.into())]
    )
}

pub(crate) fn enc_blr(rn: Reg) -> Insn {
    insn!(
        regs(const { tb::form("blr", &[X]) }, [rn.0]),
        "blr",
        [t::x(rn)]
    )
}

/// `BTI C` -- branch-target landing pad accepting an indirect call
/// (`BLR`, PSTATE.BTYPE 0b10) and a `BR` through x16/x17 (0b01).
/// `HINT #34`, so it decodes as a NOP where FEAT_BTI is absent.
pub(crate) const BTI_C: Insn = Insn::fixed(0xD503_245F, "bti c");

/// `BTI J` -- landing pad accepting a `BR` through any register
/// (PSTATE.BTYPE 0b11) as well as 0b01. `HINT #36`.
pub(crate) const BTI_J: Insn = Insn::fixed(0xD503_249F, "bti j");

/// `PACIASP` -- sign x30 with key A, modifier sp. `HINT #25`, so it
/// decodes as a NOP where FEAT_PAuth is absent. Also a landing pad
/// for PSTATE.BTYPE 0b01 / 0b10, which is every way a function entry
/// is reached indirectly (Arm ARM D24.2.2).
pub(crate) const PACIASP: Insn = Insn::of_form(tb::form("paciasp", &[]));

/// `AUTIASP` -- authenticate x30 with key A, modifier sp. `HINT #29`.
/// The modifier must match the one `PACIASP` signed with, so sp has to
/// be back at its function-entry value.
pub(crate) const AUTIASP: Insn = Insn::of_form(tb::form("autiasp", &[]));

/// `PACIBSP` / `AUTIBSP` -- `PACIASP` / `AUTIASP` with key B. `HINT #27`
/// and `HINT #31`.
pub(crate) const PACIBSP: Insn = Insn::of_form(tb::form("pacibsp", &[]));
pub(crate) const AUTIBSP: Insn = Insn::of_form(tb::form("autibsp", &[]));

/// The sign and authenticate instructions of the key `hardening` names.
pub(crate) fn pac_pair(hardening: crate::c5::codegen::Hardening) -> (Insn, Insn) {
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
pub(crate) const NOP: Insn = Insn::of_form(tb::form("nop", &[]));

/// `BR <Xn>` -- branch (no link) to the address in `Xn`. Used by
/// the `Terminator::TailExt` lowering to forward control to the
/// IAT/GOT-resolved libc address without saving a return point:
/// the libc fn's `RET` lands back at the c5 caller's post-call
/// continuation instead of bouncing back through the trampoline.
pub(crate) fn enc_br(rn: Reg) -> Insn {
    insn!(
        regs(const { tb::form("br", &[X]) }, [rn.0]),
        "br",
        [t::x(rn)]
    )
}

/// `SVC #imm16` -- supervisor call (system call). On Linux/aarch64
/// the kernel reads the intrinsic number from `x8` and the arguments
/// from `x0..x5`; the immediate is conventionally zero.
pub(crate) fn enc_svc(imm16: u16) -> Insn {
    insn!(
        tb::place(
            const { tb::form("svc", &[Imm]) },
            &[Opnd::Imm(imm16.into())]
        ),
        "svc",
        [t::imm(imm16.into())]
    )
}

// ---- Loads / stores of one register at an immediate offset (ARM ARM
//      C4.1.94): the scaled imm12, the signed imm9 and the post-indexed form.

/// One register kind and width of `LDR` / `STR`: its scaled, unscaled,
/// post- and pre-indexed catalog forms, log2 of the access size, and the view of
/// Rt: a general register `x` or `w`, else the SIMD&FP register of the
/// access size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MemOp {
    forms: [&'static Form; 4],
    scale: u32,
    rt: char,
}

/// An offset field a load or store of one access size holds, and the byte
/// offset it reads as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MemOff {
    scale: u32,
    /// The index into [`MemOp`]'s forms: scaled, unscaled, post- or
    /// pre-indexed.
    form: u8,
    disp: i64,
}

impl MemOp {
    const fn new(scale: u32, name: &str, unscaled_name: &str, rt: char) -> Self {
        let view = match rt {
            'x' => X,
            'w' => W,
            _ => Fpr(scale as u8),
        };
        Self {
            forms: [
                tb::form(name, &[view, Mem]),
                tb::form(unscaled_name, &[view, Mem]),
                tb::form(name, &[view, Mem, Imm]),
                tb::form(name, &[view, MemPre]),
            ],
            scale,
            rt,
        }
    }

    /// The access size in bytes.
    pub(crate) fn size(self) -> u32 {
        1 << self.scale
    }

    fn scaled_field(self, imm: i64) -> Option<MemOff> {
        let fits = imm >= 0 && imm % (1 << self.scale) == 0 && (imm >> self.scale) < 4096;
        fits.then_some(MemOff {
            scale: self.scale,
            form: 0,
            disp: imm,
        })
    }

    fn unscaled_field(self, imm: i64) -> Option<MemOff> {
        (-256..256).contains(&imm).then_some(MemOff {
            scale: self.scale,
            form: 1,
            disp: imm,
        })
    }

    /// The field for byte displacement `disp`: scaled when aligned and in
    /// its 12-bit reach, else unscaled in [-256, 255]; `None` past both.
    pub(crate) fn offset(self, disp: i64) -> Option<MemOff> {
        self.scaled_field(disp)
            .or_else(|| self.unscaled_field(disp))
    }

    /// The post-indexed form: the access at the base, which then moves by
    /// `step` in [-256, 255].
    pub(crate) fn post_indexed(self, step: i64) -> Option<MemOff> {
        (-256..256).contains(&step).then_some(MemOff {
            scale: self.scale,
            form: 2,
            disp: step,
        })
    }

    /// The pre-indexed form: the base moves by `step` in [-256, 255], then
    /// the access.
    pub(crate) fn pre_indexed(self, step: i64) -> Option<MemOff> {
        (-256..256).contains(&step).then_some(MemOff {
            scale: self.scale,
            form: 3,
            disp: step,
        })
    }

    /// The scaled form at byte offset `imm`, refused in every build past it.
    pub(crate) fn scaled(self, imm: u32) -> MemOff {
        match self.scaled_field(imm.into()) {
            Some(off) => off,
            None => panic!("{self:?}: offset {imm} outside the scaled 12-bit form"),
        }
    }

    /// The unscaled form at byte offset `imm`, refused past [-256, 255].
    pub(crate) fn unscaled(self, imm: i32) -> MemOff {
        match self.unscaled_field(imm.into()) {
            Some(off) => off,
            None => panic!("{self:?}: offset {imm} outside the unscaled 9-bit form"),
        }
    }
}

pub(crate) const LDR_X: MemOp = MemOp::new(3, "ldr", "ldur", 'x');
pub(crate) const STR_X: MemOp = MemOp::new(3, "str", "stur", 'x');
pub(crate) const LDR_W: MemOp = MemOp::new(2, "ldr", "ldur", 'w');
pub(crate) const LDRSW: MemOp = MemOp::new(2, "ldrsw", "ldursw", 'x');
pub(crate) const STR_W: MemOp = MemOp::new(2, "str", "stur", 'w');
pub(crate) const LDRH: MemOp = MemOp::new(1, "ldrh", "ldurh", 'w');
pub(crate) const LDRSH: MemOp = MemOp::new(1, "ldrsh", "ldursh", 'x');
pub(crate) const STRH: MemOp = MemOp::new(1, "strh", "sturh", 'w');
pub(crate) const LDRB: MemOp = MemOp::new(0, "ldrb", "ldurb", 'w');
pub(crate) const LDRSB: MemOp = MemOp::new(0, "ldrsb", "ldursb", 'x');
pub(crate) const STRB: MemOp = MemOp::new(0, "strb", "sturb", 'w');
pub(crate) const LDR_B: MemOp = MemOp::new(0, "ldr", "ldur", 'v');
pub(crate) const STR_B: MemOp = MemOp::new(0, "str", "stur", 'v');
pub(crate) const LDR_H: MemOp = MemOp::new(1, "ldr", "ldur", 'v');
pub(crate) const STR_H: MemOp = MemOp::new(1, "str", "stur", 'v');
pub(crate) const LDR_S: MemOp = MemOp::new(2, "ldr", "ldur", 'v');
pub(crate) const STR_S: MemOp = MemOp::new(2, "str", "stur", 'v');
pub(crate) const LDR_D: MemOp = MemOp::new(3, "ldr", "ldur", 'v');
pub(crate) const STR_D: MemOp = MemOp::new(3, "str", "stur", 'v');
pub(crate) const LDR_Q: MemOp = MemOp::new(4, "ldr", "ldur", 'v');
pub(crate) const STR_Q: MemOp = MemOp::new(4, "str", "stur", 'v');

/// `op` between `rt` (a GPR or SIMD register, by `op`) and `[rn + off]`.
pub(crate) fn enc_mem(op: MemOp, rt: u8, rn: Reg, off: MemOff) -> Insn {
    assert_eq!(
        off.scale, op.scale,
        "{op:?}: offset built for another access size"
    );
    debug_assert!(rt < 32);
    let f = op.forms[usize::from(off.form)];
    let reg = Opnd::Reg {
        num: rt,
        is64: op.rt != 'w',
        sp: false,
    };
    let mem = Opnd::Mem {
        base: rn.0,
        off: if off.form == 2 { 0 } else { off.disp },
        pre: off.form == 3,
    };
    let word = match off.form {
        2 => tb::place(f, &[reg, mem, Opnd::Imm(off.disp)]),
        _ => tb::place(f, &[reg, mem]),
    };
    let (kind, scale, name) = (op.rt, op.scale as u8, f.mnemonic);
    let rt = move || match kind {
        'x' => t::x(Reg(rt)),
        'w' => t::w(Reg(rt)),
        _ => t::fp(rt, scale),
    };
    match off.form {
        0 => insn!(word, name, [rt(), t::mem_lo12(rn, scale)]),
        2 => insn!(word, name, [rt(), t::mem(rn, 0), t::imm(off.disp)]),
        3 => insn!(word, name, [rt(), t::pre(rn, off.disp)]),
        _ => insn!(word, name, [rt(), t::mem(rn, off.disp)]),
    }
}

/// `LDR <Xt>, [<Xn|SP>, #imm]` -- 64-bit load, immediate offset
/// scaled by 8. `imm` is the byte offset; range `[0, 32760]`.
pub(crate) fn enc_ldr_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDR_X, rt.0, rn, LDR_X.scaled(imm))
}

/// `STR <Xt>, [<Xn|SP>, #imm]` -- 64-bit store. Same scaling as `LDR`.
pub(crate) fn enc_str_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STR_X, rt.0, rn, STR_X.scaled(imm))
}

/// `LDR <Wt>, [<Xn|SP>, #imm]` -- 32-bit load (zero-extended into
/// `Xt`), immediate offset scaled by 4. Used by the Win64 TLS
/// lowering to read the 4-byte `_tls_index` slot.
pub(crate) fn enc_ldr32_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDR_W, rt.0, rn, LDR_W.scaled(imm))
}

/// `LDRSW <Xt>, [<Xn|SP>, #imm]` -- 32-bit load sign-extended into
/// the full 64-bit `Xt`, immediate offset scaled by 4. Used by
/// [`LoadKind::I32`](crate::c5::ir::LoadKind::I32) for signed `int` lvalue reads -- the C signed-int
/// model requires the high bit of the 4-byte slot to propagate.
pub(crate) fn enc_ldrsw_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDRSW, rt.0, rn, LDRSW.scaled(imm))
}

/// `STR <Wt>, [<Xn|SP>, #imm]` -- 32-bit store (low half of `Xt`),
/// immediate offset scaled by 4. Companion to [`enc_ldrsw_imm`] /
/// [`enc_ldr32_imm`] for the `StoreKind::I32` lowering.
pub(crate) fn enc_str32_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STR_W, rt.0, rn, STR_W.scaled(imm))
}

/// `option` of a register-offset access or an extended-register add:
/// `lsl` / `uxtx` over Xm, or Wm zero- or sign-extended.
fn index_option(ext: IndexExt) -> u32 {
    match ext {
        IndexExt::None => 0b011,
        IndexExt::Uxtw => 0b010,
        IndexExt::Sxtw => 0b110,
    }
}

/// `f`, a load or store of `rt` at `[Xn|SP, Rm, <ext> {#shift}]`.
fn enc_reg_offset(f: &Form, rt: Reg, rn: Reg, rm: Reg, ext: IndexExt, shift: Option<u8>) -> u32 {
    let mem = Opnd::MemReg {
        base: rn.0,
        index: rm.0,
        option: index_option(ext) as u8,
        shift,
    };
    tb::place(f, &[g(f, rt), mem])
}

/// `LDR Xt, [Xn|SP, Rm, <ext> #3]`. The Win64 TLS lowering fetches
/// `tls_array[_tls_index]` with it.
pub(crate) fn enc_ldr_reg_lsl3(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldr", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(3)
        ),
        "ldr",
        [t::x(rt), index(rn, rm, ext, Some(3))]
    )
}

/// `LDR St` / `LDR Dt, [Xn|SP, Rm, <ext> #2 / #3]`: the integer forms with
/// the SIMD&FP bit (26) set.
pub(crate) fn enc_ldr_fp_reg(single: bool, rt: u8, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    let f = match single {
        true => const { tb::form("ldr", &[Fpr(2), MemReg]) },
        false => const { tb::form("ldr", &[Fpr(3), MemReg]) },
    };
    let shift = Some(if single { 2 } else { 3 });
    insn!(
        enc_reg_offset(f, Reg(rt), rn, rm, ext, shift),
        "ldr",
        [
            t::sd(rt, single),
            index(rn, rm, ext, Some(if single { 2 } else { 3 })),
        ]
    )
}

/// The store counterpart of [`enc_ldr_fp_reg`].
pub(crate) fn enc_str_fp_reg(single: bool, rt: u8, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    let f = match single {
        true => const { tb::form("str", &[Fpr(2), MemReg]) },
        false => const { tb::form("str", &[Fpr(3), MemReg]) },
    };
    let shift = Some(if single { 2 } else { 3 });
    insn!(
        enc_reg_offset(f, Reg(rt), rn, rm, ext, shift),
        "str",
        [
            t::sd(rt, single),
            index(rn, rm, ext, Some(if single { 2 } else { 3 })),
        ]
    )
}

/// `LDRSW Xt, [Xn|SP, Rm, <ext> #2]`.
pub(crate) fn enc_ldrsw_reg_lsl2(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrsw", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(2)
        ),
        "ldrsw",
        [t::x(rt), index(rn, rm, ext, Some(2))]
    )
}

/// `LDR Wt, [Xn|SP, Rm, <ext> #2]`.
pub(crate) fn enc_ldr32_reg_lsl2(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldr", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(2)
        ),
        "ldr",
        [t::w(rt), index(rn, rm, ext, Some(2))]
    )
}

/// `LDRSH Xt, [Xn|SP, Rm, <ext> #1]`.
pub(crate) fn enc_ldrsh_reg_lsl1(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrsh", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(1)
        ),
        "ldrsh",
        [t::x(rt), index(rn, rm, ext, Some(1))]
    )
}

/// `LDRH Wt, [Xn|SP, Rm, <ext> #1]`.
pub(crate) fn enc_ldrh_reg_lsl1(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrh", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(1)
        ),
        "ldrh",
        [t::w(rt), index(rn, rm, ext, Some(1))]
    )
}

/// `LDRSB Xt, [Xn|SP, Rm, <ext>]`.
pub(crate) fn enc_ldrsb_reg(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrsb", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            None
        ),
        "ldrsb",
        [t::x(rt), index(rn, rm, ext, None)]
    )
}

/// `LDRB Wt, [Xn|SP, Rm, <ext>]`.
pub(crate) fn enc_ldrb_reg(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrb", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            None
        ),
        "ldrb",
        [t::w(rt), index(rn, rm, ext, None)]
    )
}

/// `STR Xt, [Xn|SP, Rm, <ext> #3]`.
pub(crate) fn enc_str_reg_lsl3(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("str", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(3)
        ),
        "str",
        [t::x(rt), index(rn, rm, ext, Some(3))]
    )
}

/// `STR Wt, [Xn|SP, Rm, <ext> #2]`.
pub(crate) fn enc_str32_reg_lsl2(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("str", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(2)
        ),
        "str",
        [t::w(rt), index(rn, rm, ext, Some(2))]
    )
}

/// `STRH Wt, [Xn|SP, Rm, <ext> #1]`.
pub(crate) fn enc_strh_reg_lsl1(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("strh", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(1)
        ),
        "strh",
        [t::w(rt), index(rn, rm, ext, Some(1))]
    )
}

/// `STRB Wt, [Xn|SP, Rm, <ext>]`.
pub(crate) fn enc_strb_reg(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("strb", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            None
        ),
        "strb",
        [t::w(rt), index(rn, rm, ext, None)]
    )
}

/// `LDRH <Wt>, [<Xn|SP>, #imm]` -- 16-bit load zero-extended into
/// `Wt` (which clears the high 32 bits of `Xt`), immediate offset
/// scaled by 2. Used by [`LoadKind::U16`](crate::c5::ir::LoadKind::U16) for `unsigned short` lvalue
/// reads. Encoding: opc=01 (load), size=01.
pub(crate) fn enc_ldrh_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDRH, rt.0, rn, LDRH.scaled(imm))
}

/// `STRH <Wt>, [<Xn|SP>, #imm]` -- 16-bit store (low half of `Wt`),
/// immediate offset scaled by 2. Companion to
/// [`enc_ldrh_imm`] for the `StoreKind::I16` lowering.
pub(crate) fn enc_strh_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STRH, rt.0, rn, STRH.scaled(imm))
}

/// `LDRB <Wt>, [<Xn|SP>, #imm]` -- byte load, zero-extended into a
/// 32-bit register (which on AArch64 means the high 32 bits of the
/// 64-bit register are also cleared).
pub(crate) fn enc_ldrb_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDRB, rt.0, rn, LDRB.scaled(imm))
}

/// `STRB <Wt>, [<Xn|SP>, #imm]` -- byte store. Stores the low 8 bits
/// of `Wt` and ignores the rest.
pub(crate) fn enc_strb_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STRB, rt.0, rn, STRB.scaled(imm))
}

// ---- Ordered and atomic accesses (ARM ARM C6.2): load-acquire and
//      store-release registers, the RCpc load-acquire (FEAT_LRCPC) and
//      the LSE read-modify-writes and compare-exchange (FEAT_LSE), all in
//      the ARMv8.4-A baseline. `width` selects the access size variant
//      (B / H / W / X).

/// An LSE atomic memory operation (ARM ARM C6.2, FEAT_LSE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LseOp {
    /// `LDADD`: add.
    Add,
    /// `LDCLR`: clear the operand's bits, an and with its complement.
    Clr,
    /// `LDEOR`: exclusive or.
    Eor,
    /// `LDSET`: set the operand's bits, an or.
    Set,
    /// `SWP`: exchange.
    Swp,
}

/// `LD<op>{A}{L}{B,H} <Ws>, <Wt>, [<Xn|SP>]`, `SWP{A}{L}{B,H}` and the X
/// forms -- combine the `width`-byte memory at `rn` with `rs` and load
/// its prior contents, zero-extended, into `rt`. `acq` / `rel` select the
/// acquire and release forms; a load into the zero register does not
/// acquire.
pub(crate) fn enc_lse(
    op: LseOp,
    acq: bool,
    rel: bool,
    rs: Reg,
    rt: Reg,
    rn: Reg,
    width: u8,
) -> Insn {
    let (wide, w) = (width == 8, width_slot(width));
    // A load into the zero register that does not acquire is the
    // `ST<op>` alias.
    if rt == Reg::XZR && !acq && op != LseOp::Swp {
        let f = LSE_STORE_FORMS[op as usize][usize::from(rel)][w];
        return insn!(
            regs(f, [rs.0, rn.0]),
            f.mnemonic,
            [t::r(rs, wide), t::mem(rn, 0)]
        );
    }
    let f = LSE_LOAD_FORMS[op as usize][ordering(acq, rel)][w];
    let word = regs(f, [rs.0, rt.0, rn.0]);
    insn!(
        word,
        f.mnemonic,
        [t::r(rs, wide), t::r(rt, wide), t::mem(rn, 0)]
    )
}

/// The `LD<op>` and `SWP` mnemonics by [`LseOp`], [`ordering`] and
/// size suffix (`b`, `h`, none).
const LSE_LOADS: [[[&str; 3]; 4]; 5] = [
    [
        ["ldaddb", "ldaddh", "ldadd"],
        ["ldaddab", "ldaddah", "ldadda"],
        ["ldaddalb", "ldaddalh", "ldaddal"],
        ["ldaddlb", "ldaddlh", "ldaddl"],
    ],
    [
        ["ldclrb", "ldclrh", "ldclr"],
        ["ldclrab", "ldclrah", "ldclra"],
        ["ldclralb", "ldclralh", "ldclral"],
        ["ldclrlb", "ldclrlh", "ldclrl"],
    ],
    [
        ["ldeorb", "ldeorh", "ldeor"],
        ["ldeorab", "ldeorah", "ldeora"],
        ["ldeoralb", "ldeoralh", "ldeoral"],
        ["ldeorlb", "ldeorlh", "ldeorl"],
    ],
    [
        ["ldsetb", "ldseth", "ldset"],
        ["ldsetab", "ldsetah", "ldseta"],
        ["ldsetalb", "ldsetalh", "ldsetal"],
        ["ldsetlb", "ldsetlh", "ldsetl"],
    ],
    [
        ["swpb", "swph", "swp"],
        ["swpab", "swpah", "swpa"],
        ["swpalb", "swpalh", "swpal"],
        ["swplb", "swplh", "swpl"],
    ],
];

/// The `ST<op>` mnemonics by [`LseOp`], release and size suffix (`b`, `h`, none).
const LSE_STORES: [[[&str; 3]; 2]; 4] = [
    [
        ["staddb", "staddh", "stadd"],
        ["staddlb", "staddlh", "staddl"],
    ],
    [
        ["stclrb", "stclrh", "stclr"],
        ["stclrlb", "stclrlh", "stclrl"],
    ],
    [
        ["steorb", "steorh", "steor"],
        ["steorlb", "steorlh", "steorl"],
    ],
    [
        ["stsetb", "stseth", "stset"],
        ["stsetlb", "stsetlh", "stsetl"],
    ],
];

/// [`LSE_LOADS`] and [`LSE_STORES`] as forms, by [`width_slot`].
const LSE_LOAD_FORMS: [[[&Form; 4]; 4]; 5] = {
    let mut t = [[[ADD_REG; 4]; 4]; 5];
    let mut i = 0;
    while i < 5 {
        let mut j = 0;
        while j < 4 {
            t[i][j] = by_width(LSE_LOADS[i][j], 2);
            j += 1;
        }
        i += 1;
    }
    t
};
const LSE_STORE_FORMS: [[[&Form; 4]; 2]; 4] = {
    let mut t = [[[ADD_REG; 4]; 2]; 4];
    let mut i = 0;
    while i < 4 {
        t[i] = [by_width(LSE_STORES[i][0], 1), by_width(LSE_STORES[i][1], 1)];
        i += 1;
    }
    t
};

/// The `CAS` mnemonics by [`ordering`] and size suffix (`b`, `h`, none).
const CAS: [[&str; 3]; 4] = [
    ["casb", "cash", "cas"],
    ["casab", "casah", "casa"],
    ["casalb", "casalh", "casal"],
    ["caslb", "caslh", "casl"],
];
const CAS_FORMS: [[&Form; 4]; 4] = [
    by_width(CAS[0], 2),
    by_width(CAS[1], 2),
    by_width(CAS[2], 2),
    by_width(CAS[3], 2),
];

/// The byte, halfword, word and doubleword forms of `names` (the `b`, `h`
/// and unsuffixed mnemonics) over `regs` registers of the access size and
/// a base register.
const fn by_width(names: [&str; 3], regs: usize) -> [&'static Form; 4] {
    let (w, x): (&[tb::A64Op], &[tb::A64Op]) = match regs {
        1 => (&[W, Mem], &[X, Mem]),
        _ => (&[W, W, Mem], &[X, X, Mem]),
    };
    [
        tb::form(names[0], w),
        tb::form(names[1], w),
        tb::form(names[2], w),
        tb::form(names[2], x),
    ]
}

/// The index of a `width`-byte access in [`by_width`]'s forms.
fn width_slot(width: u8) -> usize {
    width.trailing_zeros() as usize
}

/// The ordering suffix of an acquire / release access: none, `a`, `al`, `l`.
fn ordering(acq: bool, rel: bool) -> usize {
    match (acq, rel) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }
}

const LDAPR: [&Form; 4] = by_width(["ldaprb", "ldaprh", "ldapr"], 1);
const LDAR: [&Form; 4] = by_width(["ldarb", "ldarh", "ldar"], 1);
const STLR: [&Form; 4] = by_width(["stlrb", "stlrh", "stlr"], 1);

/// `CAS{A}{L}{B,H} <Ws>, <Wt>, [<Xn|SP>]` and the X form -- compare the
/// `width`-byte memory at `rn` with `rs`, store `rt` on a match, and load
/// the prior contents, zero-extended, into `rs` (FEAT_LSE).
pub(crate) fn enc_cas(acq: bool, rel: bool, rs: Reg, rt: Reg, rn: Reg, width: u8) -> Insn {
    let f = CAS_FORMS[ordering(acq, rel)][width_slot(width)];
    let wide = width == 8;
    insn!(
        regs(f, [rs.0, rt.0, rn.0]),
        f.mnemonic,
        [t::r(rs, wide), t::r(rt, wide), t::mem(rn, 0)]
    )
}

/// `CASP{A}{L} <Xs>, <X(s+1)>, <Xt>, <X(t+1)>, [<Xn|SP>]` -- compare and
/// swap a pair of 64-bit registers (LSE): `rs` and `rt` are even, the
/// pair at `rs` the comparand and then the prior contents, the pair at
/// `rt` the replacement.
pub(crate) fn enc_casp(acq: bool, rel: bool, rs: Reg, rt: Reg, rn: Reg) -> Insn {
    const CASP: [&Form; 4] = {
        let pair: &[tb::A64Op] = &[X, X, X, X, Mem];
        let names = ["casp", "caspa", "caspal", "caspl"];
        [
            tb::form(names[0], pair),
            tb::form(names[1], pair),
            tb::form(names[2], pair),
            tb::form(names[3], pair),
        ]
    };
    let f = CASP[ordering(acq, rel)];
    insn!(
        regs(f, [rs.0, rs.0 + 1, rt.0, rt.0 + 1, rn.0]),
        f.mnemonic,
        [
            t::x(rs),
            t::x(Reg(rs.0 + 1)),
            t::x(rt),
            t::x(Reg(rt.0 + 1)),
            t::mem(rn, 0),
        ]
    )
}

/// `LDAPR{B,H} <Wt>, [<Xn|SP>]` / `LDAPR <Xt>, [<Xn|SP>]` -- load-acquire
/// RCpc register of `width` bytes, zero-extended (FEAT_LRCPC).
pub(crate) fn enc_ldapr(rt: Reg, rn: Reg, width: u8) -> Insn {
    insn!(
        regs(LDAPR[width_slot(width)], [rt.0, rn.0]),
        LDAPR[width_slot(width)].mnemonic,
        [t::r(rt, width == 8), t::mem(rn, 0)]
    )
}

/// `LDAR{B,H} <Wt>, [<Xn|SP>]` / `LDAR <Wt|Xt>, [<Xn|SP>]` --
/// load-acquire register of `width` bytes, zero-extended. No offset.
pub(crate) fn enc_ldar(rt: Reg, rn: Reg, width: u8) -> Insn {
    insn!(
        regs(LDAR[width_slot(width)], [rt.0, rn.0]),
        LDAR[width_slot(width)].mnemonic,
        [t::r(rt, width == 8), t::mem(rn, 0)]
    )
}

/// `STLR{B,H} <Wt>, [<Xn|SP>]` / `STLR <Wt|Xt>, [<Xn|SP>]` --
/// store-release register of `width` bytes. No offset.
pub(crate) fn enc_stlr(rt: Reg, rn: Reg, width: u8) -> Insn {
    insn!(
        regs(STLR[width_slot(width)], [rt.0, rn.0]),
        STLR[width_slot(width)].mnemonic,
        [t::r(rt, width == 8), t::mem(rn, 0)]
    )
}

/// `CCMP <Xn>, <Xm>, #<nzcv>, <cond>` -- conditional compare (register),
/// 64-bit. When `cond` holds, compare `Xn` with `Xm`; otherwise set the
/// flags directly from `nzcv`. Used to fuse a two-word equality test.
pub(crate) fn enc_ccmp(rn: Reg, rm: Reg, nzcv: u8, cond: Cond) -> Insn {
    insn!(
        {
            let f = const { tb::form("ccmp", &[X, X, Imm, tb::A64Op::Cond]) };
            let ops = [
                g(f, rn),
                g(f, rm),
                Opnd::Imm((nzcv & 0xF).into()),
                Opnd::Cond(cond as u8),
            ];
            tb::place(f, &ops)
        },
        "ccmp",
        [
            t::x(rn),
            t::x(rm),
            t::imm((nzcv & 0xF).into()),
            t::cond(cond),
        ]
    )
}

// ---- Loads / stores (unscaled 9-bit signed offset). Used for negative
//      stack-frame offsets (locals at fp - N*8).

/// `LDUR <Xt>, [<Xn|SP>, #imm]` -- unscaled 9-bit signed offset.
/// Range `[-256, 255]`. Locals sit at `fp - 8`, `fp - 16`, ... so we
/// reach for this whenever `LDR`'s unsigned scaled form can't fit
/// the negative offset.
pub(crate) fn enc_ldur(rt: Reg, rn: Reg, imm: i32) -> Insn {
    enc_mem(LDR_X, rt.0, rn, LDR_X.unscaled(imm))
}

/// `STUR <Xt>, [<Xn|SP>, #imm]` -- unscaled 9-bit signed offset.
/// Mirror of [`enc_ldur`].
#[cfg(test)]
pub(crate) fn enc_stur(rt: Reg, rn: Reg, imm: i32) -> Insn {
    enc_mem(STR_X, rt.0, rn, STR_X.unscaled(imm))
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

// ---- Pre-/post-indexed loads & stores. The c5 VM stack push/pop
//      compiles to these because they update sp in the same instruction.

/// `STR <Xt>, [<Xn|SP>, #imm]!` -- pre-indexed store with writeback.
/// Use with `imm = -16` for the accumulator push: store
/// accumulator and bump sp down by 16 bytes (the VM stack stays
/// 16-byte aligned even for 8-byte pushes so calls into libc
/// satisfy AAPCS64).
pub(crate) fn enc_str_pre(rt: Reg, rn: Reg, imm: i32) -> Insn {
    let off = STR_X.pre_indexed(imm.into());
    enc_mem(
        STR_X,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("str-pre imm: {imm} out of range")),
    )
}

/// `LDR <Xt>, [<Xn|SP>], #imm` -- post-indexed load with writeback.
/// Mirror for VM pop.
pub(crate) fn enc_ldr_post(rt: Reg, rn: Reg, imm: i32) -> Insn {
    let off = LDR_X.post_indexed(imm.into());
    enc_mem(
        LDR_X,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("ldr-post imm: {imm} out of range")),
    )
}

/// `LDR <Wt>, [<Xn|SP>], #imm` / `LDRH` / `LDRB` -- post-indexed load of `width` 4, 2 or 1.
pub(crate) fn enc_ldr_w_post(width: u8, rt: Reg, rn: Reg, imm: i32) -> Insn {
    let op = [LDRB, LDRH, LDR_W][usize::from(width / 2).min(2)];
    let off = op.post_indexed(imm.into());
    enc_mem(
        op,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("ldr-post imm: {imm} out of range")),
    )
}

/// `STR <Wt>, [<Xn|SP>], #imm` / `STRH` / `STRB` -- post-indexed store of `width` 4, 2 or 1.
pub(crate) fn enc_str_w_post(width: u8, rt: Reg, rn: Reg, imm: i32) -> Insn {
    let op = [STRB, STRH, STR_W][usize::from(width / 2).min(2)];
    let off = op.post_indexed(imm.into());
    enc_mem(
        op,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("str-post imm: {imm} out of range")),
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
pub(crate) fn enc_adrp(rd: Reg, imm21: i32) -> Insn {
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
pub(crate) fn emit(code: &mut CodeBuf, insn: Insn) {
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
pub(crate) fn put(code: &mut Vec<u8>, insn: Insn) {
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
pub(crate) fn patch(code: &mut CodeBuf, at: usize, insn: Insn) {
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

/// The AArch64 half of the lowering shell: the tables this target derives
/// from the unit, the output only it produces, and the encodings behind
/// [`super::ssa::emit_common::LowerTarget`].
struct Aarch64Lower {
    fixups: Vec<Fixup>,
    macho_tlv_fixups: Vec<super::MachoTlvFixup>,
    macho_tlv_descriptors: Vec<super::MachoTlvDescriptor>,
    /// Internal-linkage data object name -> unified data offset, so a
    /// function-body inline-asm symbol operand naming a static resolves to
    /// its storage; an external-linkage name stays symbolic and keeps its
    /// own symbol's binding. First record wins, matching the writer's
    /// local-symbol dedup for a block-scope static sharing a file-scope
    /// name.
    data_sym_offsets: alloc::collections::BTreeMap<alloc::string::String, i64>,
    /// [`crate::c5::layout::data_start_aligns`] over the unit's data.
    data_aligns: Vec<(i64, i64)>,
    /// The mapping state spans the section: a body ending in data leaves the
    /// padding to the next function's first instruction.
    text_map_state: Option<super::map_syms::MapClass>,
    /// Callee entry pc -> return type tag, for the tail-call contract.
    ret_tags: alloc::collections::BTreeMap<usize, i64>,
    /// Emit +/-4 GiB `adrp+add; blr/br x16` call sequences when the unit's
    /// `.text` can exceed the +/-128 MiB `b`/`bl` displacement limit.
    long_calls: bool,
}

impl Aarch64Lower {
    fn new(program: &Program) -> Self {
        use crate::c5::symbol::Linkage;
        use crate::c5::token::Token;
        let mut data_sym_offsets = alloc::collections::BTreeMap::new();
        for s in program.symbols.iter().filter(|s| {
            s.class == Token::Glo as i64
                && s.defined_here
                && !s.is_thread_local
                && !s.is_alias
                && !s.name.is_empty()
                && s.linkage == Linkage::Internal
        }) {
            data_sym_offsets
                .entry(alloc::string::String::from(s.link_name()))
                .or_insert(s.val);
        }
        Self {
            fixups: Vec::new(),
            macho_tlv_fixups: Vec::new(),
            macho_tlv_descriptors: Vec::new(),
            data_sym_offsets,
            data_aligns: crate::c5::layout::data_start_aligns(program, i64::MAX),
            text_map_state: None,
            ret_tags: alloc::collections::BTreeMap::new(),
            long_calls: false,
        }
    }
}

impl super::ssa::emit_common::LowerTarget for Aarch64Lower {
    type Fixup = Fixup;

    const ARCH: &'static str = "aarch64";
    const ERR_TAG: &'static str = "";
    const WALK_PASS: &'static str = "ssa_emit_aarch64 (block walk)";
    // `.align` takes a power-of-two exponent on aarch64.
    const FILE_ASM_ALIGN_POW2: bool = true;
    const FILE_ASM_COMMENTS: crate::c5::asm::AsmComments = crate::c5::asm::AsmComments::A64;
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
            run: |_, funcs| {
                super::ssa::parallel::for_each_mut(funcs, |f| {
                    crate::c5::codegen::passes::index_ext::run(core::slice::from_mut(f));
                });
            },
        },
        super::ssa::pipeline::Pass {
            name: "passes::mul_add::run",
            when: |_, _| true,
            run: |_, funcs| {
                super::ssa::parallel::for_each_mut(funcs, |f| {
                    crate::c5::codegen::passes::mul_add::run(core::slice::from_mut(f));
                });
            },
        },
        super::ssa::pipeline::Pass {
            name: "passes::bit_field::run",
            when: |_, _| true,
            run: |_, funcs| {
                super::ssa::parallel::for_each_mut(funcs, |f| {
                    crate::c5::codegen::passes::bit_field::run(core::slice::from_mut(f));
                });
            },
        },
        super::ssa::pipeline::Pass {
            name: "passes::shifted_operand::run",
            when: |_, _| true,
            run: |_, funcs| {
                super::ssa::parallel::for_each_mut(funcs, |f| {
                    crate::c5::codegen::passes::shifted_operand::run(core::slice::from_mut(f));
                });
            },
        },
    ];

    fn note_callees(&mut self, funcs: &[crate::c5::ir::FunctionSsa]) {
        self.ret_tags = (funcs.iter())
            .filter_map(|f| f.ret_type_tag.map(|tag| (f.ent_pc, tag)))
            .collect();
        let total_insts: usize = funcs.iter().map(|f| f.insts.len()).sum();
        self.long_calls = total_insts > 2_500_000 || funcs.len() > 100_000;
    }

    /// A declaration without a prototype states no return contract a tail
    /// call could rely on.
    fn note_extern_callee(&mut self, sym: &crate::c5::symbol::Symbol) {
        if sym.prototyped() {
            self.ret_tags.insert(sym.val as usize, sym.type_);
        }
    }

    #[cfg(feature = "std")]
    fn dump_unit(
        &self,
        program: &Program,
        funcs: &[crate::c5::ir::FunctionSsa],
        allocs: &[super::ssa::reg_alloc::Allocation],
        out: &mut super::ssa::dump::SsaDump,
    ) {
        let name_by_ent: alloc::collections::BTreeMap<usize, &str> = program
            .finished_functions
            .iter()
            .map(|ff| (ff.ent_pc, ff.name.as_str()))
            .collect();
        for (f, a) in funcs.iter().zip(allocs.iter()) {
            if let Some(name) = name_by_ent.get(&f.ent_pc) {
                out.push_str(&alloc::format!("; name={name}\n"));
            }
            out.function(f, a);
        }
    }

    fn align_entry(
        &mut self,
        st: &mut super::ssa::emit_common::LowerState,
        fn_align: usize,
        lead: usize,
    ) {
        // A preceding body's inline-asm data may leave the stream off
        // instruction alignment; the function's first byte pays it.
        super::emit::a64_align_asm_stream(
            &mut st.code,
            &mut st.text_data_ranges,
            &mut self.text_map_state,
        );
        super::pad_to_alignment(&mut st.code, fn_align, lead, &NOP.word.to_le_bytes());
    }

    fn entry_nops(&mut self, code: &mut CodeBuf, n: u32) {
        for _ in 0..n {
            emit(code, NOP);
        }
    }

    fn emit_function(
        &mut self,
        fe: super::ssa::emit_common::FunctionEmit<'_>,
        inputs: &super::ssa::emit_common::FunctionInputs<'_>,
        func: &crate::c5::ir::FunctionSsa,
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
            &mut self.fixups,
            inputs.extern_data_names,
            inputs.extern_tls_names,
            crate::c5::layout::tls_image_align(inputs.program.tls_align),
            imports,
            inputs.variadic_targets,
            &mut self.macho_tlv_fixups,
            &mut self.macho_tlv_descriptors,
            inputs.name2entpc,
            &self.data_sym_offsets,
            &self.data_aligns,
            fe.asm_text_labels,
            fe.asm_section_text_refs,
            &mut self.text_map_state,
            native.no_fp_regs,
            native.strict_align,
            fe.rodata,
            native.output_kind == super::OutputKind::Relocatable && !native.pic,
            native.hardening,
            native.stack_protect.resolved_for(target, native.code_model),
            entry,
            native.fixed_regs,
            native.optimizes(),
            native.sibling_calls,
            &self.ret_tags,
            self.long_calls,
        )
    }

    fn after_functions(
        &mut self,
        st: &mut super::ssa::emit_common::LowerState,
        _native: &NativeOptions,
    ) {
        if self.long_calls {
            st.text_align = st.text_align.max(4096);
        }
    }

    fn take_fixups(&mut self) -> Vec<Fixup> {
        core::mem::take(&mut self.fixups)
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

    fn install(&mut self, build: &mut Build) {
        build.macho_tlv_fixups = core::mem::take(&mut self.macho_tlv_fixups);
        build.macho_tlv_descriptors = core::mem::take(&mut self.macho_tlv_descriptors);
    }
}

/// Lower a [`Program`]'s SSA functions to AArch64 machine code.
/// Walks every Inst once, emitting native code; control-flow
/// terminators emit a placeholder branch and record a fixup to be
/// patched after the whole layout is known.
pub(crate) fn lower(
    program: &Program,
    target: Target,
    native: NativeOptions,
    imports: &super::ResolvedImports,
    prebuilt: Option<super::ssa::shadow::PrebuiltSsa>,
    mode: super::LowerMode,
) -> Result<Build, C5Error> {
    let mut backend = Aarch64Lower::new(program);
    super::ssa::emit_common::lower_unit(
        &mut backend,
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
mod tests {
    //! Encoder tests. Expected byte sequences were cross-checked against
    //! `clang -c -arch arm64` + `otool -d` on Apple Silicon -- if you
    //! change a constant here, run the same trip and confirm.
    //!
    //! Bytes are read in the order they appear in `otool -d`, which is
    //! the in-memory order (little-endian word).

    use super::*;
    use alloc::vec;

    fn one(word: u32) -> [u8; 4] {
        word.to_le_bytes()
    }

    #[test]
    fn tbz_and_tbnz_forms() {
        // tbz w4, #0, .+8; tbnz w4, #0, .+8; tbz x3, #40, .-4;
        // tbnz x0, #63, .+32764; tbz w30, #31, .-32768
        assert_eq!(enc_tbz(Reg(4), 0, 2).word, 0x3600_0044);
        assert_eq!(enc_tbnz(Reg(4), 0, 2).word, 0x3700_0044);
        assert_eq!(enc_tbz(Reg(3), 40, -1).word, 0xB647_FFE3);
        assert_eq!(enc_tbnz(Reg::X0, 63, 8191).word, 0xB7FB_FFE0);
        assert_eq!(enc_tbz(Reg(30), 31, -8192).word, 0x36FC_001E);
    }

    #[test]
    fn movz_x0_42() {
        // movz x0, #42  ->  0xD2800540
        assert_eq!(enc_movz(Reg::X0, 42, 0).word, 0xD280_0540);
    }

    #[test]
    fn byte_and_half_vector_loads_and_lane_widths() {
        // ushll v0.8h, v0.8b, #0; ushll v0.4s, v0.4h, #0; ushll v3.8h, v5.8b, #0;
        // xtn v0.8b, v0.8h; xtn v0.4h, v0.4s; xtn v3.8b, v5.8h
        assert_eq!(enc_uxtl(0, 0, 1).word, 0x2F08_A400);
        assert_eq!(enc_uxtl(0, 0, 2).word, 0x2F10_A400);
        assert_eq!(enc_uxtl(3, 5, 1).word, 0x2F08_A4A3);
        assert_eq!(enc_xtn(0, 0, 1).word, 0x0E21_2800);
        assert_eq!(enc_xtn(0, 0, 2).word, 0x0E61_2800);
        assert_eq!(enc_xtn(3, 5, 1).word, 0x0E21_28A3);
        // ldr b0, [x0]; ldr h0, [x0, #2]; str b1, [x3, #1]; str h1, [x3, #2];
        // ldur b0, [x0, #-1]; stur h1, [x3, #-2]
        assert_eq!(enc_ldr_bh_imm(1, 0, Reg::X0, 0).word, 0x3D40_0000);
        assert_eq!(enc_ldr_bh_imm(2, 0, Reg::X0, 2).word, 0x7D40_0400);
        assert_eq!(enc_str_bh_imm(1, 1, Reg(3), 1).word, 0x3D00_0461);
        assert_eq!(enc_str_bh_imm(2, 1, Reg(3), 2).word, 0x7D00_0461);
        assert_eq!(
            enc_mem(LDR_B, 0, Reg::X0, LDR_B.unscaled(-1)).word,
            0x3C5F_F000
        );
        assert_eq!(
            enc_mem(STR_H, 1, Reg(3), STR_H.unscaled(-2)).word,
            0x7C1F_E061
        );
    }

    #[test]
    fn fp_immediate_forms() {
        // fmov d0, #1.0; fmov s0, #1.0; fmov d17, #-2.5; movi d3, #0
        assert_eq!(enc_fmov_imm(0, 0x70, false).word, 0x1E6E_1000);
        assert_eq!(enc_fmov_imm(0, 0x70, true).word, 0x1E2E_1000);
        assert_eq!(enc_fmov_imm(17, 0x84, false).word, 0x1E70_9011);
        assert_eq!(enc_movi_d_zero(3).word, 0x2F00_E403);
    }

    /// The immediate is found by pattern, so a float's pattern read as a
    /// double's, or the reverse, has none; neither zero has one.
    #[test]
    fn fp_imm8_matches_the_pattern_of_its_own_precision() {
        assert_eq!(fp_imm8(1.0f64.to_bits(), false), Some(0x70));
        assert_eq!(fp_imm8(u64::from(1.0f32.to_bits()), true), Some(0x70));
        assert_eq!(fp_imm8(u64::from(1.0f32.to_bits()), false), None);
        assert_eq!(fp_imm8(1.0f64.to_bits() & 0xFFFF_FFFF, true), None);
        assert_eq!(fp_imm8((-2.5f64).to_bits(), false), Some(0x84));
        for single in [false, true] {
            assert_eq!(fp_imm8(0, single), None);
            let neg_zero = if single { 1 << 31 } else { 1 << 63 };
            assert_eq!(fp_imm8(neg_zero, single), None);
        }
        assert_eq!(fp_imm8(0.001f64.to_bits(), false), None);
        assert_eq!(fp_imm8(u64::from(0.1f32.to_bits()), true), None);
        for imm8 in 0..=u8::MAX {
            let d = f64::from_bits(vfp_expand_imm(imm8, false));
            let s = f32::from_bits(vfp_expand_imm(imm8, true) as u32);
            assert_eq!(d, f64::from(s), "imm8 {imm8:#x}");
        }
    }

    #[test]
    fn rev_and_lsr32_forms() {
        // rev x0, x1 -> 0xDAC00C20; rev w2, w3 -> 0x5AC00862;
        // lsr w0, w0, #16 -> 0x53107C00
        assert_eq!(enc_rev64(Reg::X0, Reg(1)).word, 0xDAC0_0C20);
        assert_eq!(enc_rev32(Reg(2), Reg(3)).word, 0x5AC0_0862);
        assert_eq!(enc_lsr32_imm(Reg::X0, Reg::X0, 16).word, 0x5310_7C00);
    }

    #[test]
    fn bit_count_forms() {
        assert_eq!(enc_clz32(Reg(1), Reg(2)).word, 0x5AC0_1041);
        assert_eq!(enc_clz(Reg(1), Reg(2)).word, 0xDAC0_1041);
        assert_eq!(enc_rbit32(Reg(1), Reg(2)).word, 0x5AC0_0041);
        assert_eq!(enc_rbit64(Reg(1), Reg(2)).word, 0xDAC0_0041);
        assert_eq!(enc_cnt_8b(16, 17).word, 0x0E20_5A30);
        assert_eq!(enc_addv_8b(16, 17).word, 0x0E31_BA30);
        assert_eq!(enc_fmov_s_to_w(Reg(1), 16).word, 0x1E26_0201);
        assert_eq!(enc_fmov_w_to_s(16, Reg(1)).word, 0x1E27_0030);
        let (r1, r2, r3) = (Reg(1), Reg(2), Reg(3));
        assert_eq!(enc_addsub_lsr(false, r1, r2, r3, 4, true).word, 0x8B43_1041);
        assert_eq!(
            enc_addsub_lsr(false, r1, r2, r3, 4, false).word,
            0x0B43_1041
        );
        assert_eq!(enc_addsub_lsr(true, r1, r2, r3, 1, true).word, 0xCB43_0441);
        assert_eq!(enc_addsub_lsr(true, r1, r2, r3, 1, false).word, 0x4B43_0441);
        assert_eq!(enc_mul32(r1, r2, r3).word, 0x1B03_7C41);
    }

    #[test]
    fn movz_x0_abcd_lsl16() {
        // movz x0, #0xABCD, lsl #16  ->  0xD2B579A0
        assert_eq!(enc_movz(Reg::X0, 0xABCD, 1).word, 0xD2B5_79A0);
    }

    #[test]
    fn movk_x0_1234_lsl32() {
        // movk x0, #0x1234, lsl #32  ->  0xF2C24680
        assert_eq!(enc_movk(Reg::X0, 0x1234, 2).word, 0xF2C2_4680);
    }

    #[test]
    fn ins_vector_element_from_gpr() {
        // ins v0.b[0], w17 / v0.b[1], w17 / v3.b[7], w16
        assert_eq!(enc_ins_gen(0, 1, 0, Reg(17)).word, 0x4E01_1E20);
        assert_eq!(enc_ins_gen(0, 1, 1, Reg(17)).word, 0x4E03_1E20);
        assert_eq!(enc_ins_gen(3, 1, 7, Reg(16)).word, 0x4E0F_1E03);
        // ins v1.h[1], w17 / v2.s[1], w17 / v5.d[1], x9
        assert_eq!(enc_ins_gen(1, 2, 1, Reg(17)).word, 0x4E06_1E21);
        assert_eq!(enc_ins_gen(2, 4, 1, Reg(17)).word, 0x4E0C_1E22);
        assert_eq!(enc_ins_gen(5, 8, 1, Reg(9)).word, 0x4E18_1D25);
    }

    #[test]
    fn umov_gpr_from_vector_element() {
        // umov w1, v0.b[15] / w5, v7.h[3] / w3, v2.s[2] / x0, v1.d[1]
        assert_eq!(enc_umov_gen(Reg(1), 0, 1, 15).word, 0x0E1F_3C01);
        assert_eq!(enc_umov_gen(Reg(5), 7, 2, 3).word, 0x0E0E_3CE5);
        assert_eq!(enc_umov_gen(Reg(3), 2, 4, 2).word, 0x0E14_3C43);
        assert_eq!(enc_umov_gen(Reg(0), 1, 8, 1).word, 0x4E18_3C20);
    }

    #[test]
    fn smov_ins_and_dup_vector_elements() {
        // smov x2, v3.b[5] / x0, v1.h[7] / x9, v4.s[3]
        assert_eq!(enc_smov_gen(Reg(2), 3, 1, 5).word, 0x4E0B_2C62);
        assert_eq!(enc_smov_gen(Reg(0), 1, 2, 7).word, 0x4E1E_2C20);
        assert_eq!(enc_smov_gen(Reg(9), 4, 4, 3).word, 0x4E1C_2C89);
        // mov v1.s[2], v5.s[0] / v0.d[1], v7.d[0]
        assert_eq!(enc_ins_elem(1, 4, 2, 5).word, 0x6E14_04A1);
        assert_eq!(enc_ins_elem(0, 8, 1, 7).word, 0x6E18_04E0);
        // ld1 {v0.b}[15], [x2]; ld1 {v3.h}[6], [x1]; ld1 {v2.d}[1], [x3];
        // st1 {v0.s}[3], [x0]; st1 {v5.d}[1], [sp]
        assert_eq!(enc_ld1_st1_lane(true, 0, 1, 15, Reg(2)).word, 0x4D40_1C40);
        assert_eq!(enc_ld1_st1_lane(true, 3, 2, 6, Reg(1)).word, 0x4D40_5023);
        assert_eq!(enc_ld1_st1_lane(true, 2, 8, 1, Reg(3)).word, 0x4D40_8462);
        assert_eq!(enc_ld1_st1_lane(false, 0, 4, 3, Reg(0)).word, 0x4D00_9000);
        assert_eq!(enc_ld1_st1_lane(false, 5, 8, 1, Reg(31)).word, 0x4D00_87E5);
        // ror w0, w1, #2; rorv w0, w1, w2
        assert_eq!(enc_ror_imm_w(Reg(0), Reg(1), 2).word, 0x1381_0820);
        assert_eq!(enc_rorv_w(Reg(0), Reg(1), Reg(2)).word, 0x1AC2_2C20);
        // mov v1.d[1], v2.d[1]; zip1 v3.2d, v4.2d, v5.2d
        assert_eq!(enc_ins_elem_from(1, 8, 1, 2, 1).word, 0x6E18_4441);
        assert_eq!(enc_zip1_2d(3, 4, 5).word, 0x4EC5_3883);
        // mov s0, v2.s[3] / d6, v1.d[1]
        assert_eq!(enc_dup_elem_scalar(0, 2, 4, 3).word, 0x5E1C_0440);
        assert_eq!(enc_dup_elem_scalar(6, 1, 8, 1).word, 0x5E18_0426);
    }

    #[test]
    fn ret_x30() {
        // ret  ->  0xD65F03C0
        assert_eq!(enc_ret(Reg::X30).word, 0xD65F_03C0);
    }

    #[test]
    fn bl_backwards_one_insn() {
        // bl . - 4 (-1 instruction)  ->  0x97FFFFFF
        // (covers the "two's-complement masking is right" case)
        assert_eq!(enc_bl(-1).word, 0x97FF_FFFF);
    }

    #[test]
    fn bl_backwards_four_insns() {
        // bl . - 16 (-4 instructions)  ->  0x97FFFFFC
        assert_eq!(enc_bl(-4).word, 0x97FF_FFFC);
    }

    #[test]
    fn bl_forwards() {
        // bl . + 8 (+2 instructions)  ->  0x94000002
        assert_eq!(enc_bl(2).word, 0x9400_0002);
    }

    #[test]
    fn stp_pre_fp_lr_minus_16() {
        // stp x29, x30, [sp, #-16]!  ->  0xA9BF7BFD
        assert_eq!(
            enc_stp_pre(Reg::X29, Reg::X30, Reg::SP, -16).word,
            0xA9BF_7BFD
        );
    }

    #[test]
    fn ldp_post_fp_lr_plus_16() {
        // ldp x29, x30, [sp], #16  ->  0xA8C17BFD
        assert_eq!(
            enc_ldp_post(Reg::X29, Reg::X30, Reg::SP, 16).word,
            0xA8C1_7BFD
        );
    }

    /// The pair forms at both widths and the post-indexed narrow loads.
    #[test]
    fn pair_and_post_indexed_unit_forms() {
        let (x1, x2, x3) = (Reg(1), Reg(2), Reg(3));
        // ldp w1, w2, [x3, #8]; stp w1, w2, [x3, #-8]
        assert_eq!(enc_ldp_unit_off(4, x1, x2, x3, 8).word, 0x2941_0861);
        assert_eq!(enc_stp_unit_off(4, x1, x2, x3, -8).word, 0x293F_0861);
        // ldp x16, x17, [x1, #504]
        assert_eq!(
            enc_ldp_unit_off(8, Reg(16), Reg(17), x1, 504).word,
            0xA95F_C430
        );
        // ldp x1, x2, [x3], #16; stp x1, x2, [x3], #16
        assert_eq!(enc_ldp_unit_post(8, x1, x2, x3, 16).word, 0xA8C1_0861);
        assert_eq!(enc_stp_unit_post(8, x1, x2, x3, 16).word, 0xA881_0861);
        // ldp w1, w2, [x3], #8; stp w1, w2, [x3], #8
        assert_eq!(enc_ldp_unit_post(4, x1, x2, x3, 8).word, 0x28C1_0861);
        assert_eq!(enc_stp_unit_post(4, x1, x2, x3, 8).word, 0x2881_0861);
        // ldr w1, [x3], #4; ldrh w1, [x3], #2; ldrb w1, [x3], #1
        assert_eq!(enc_ldr_w_post(4, x1, x3, 4).word, 0xB840_4461);
        assert_eq!(enc_ldr_w_post(2, x1, x3, 2).word, 0x7840_2461);
        assert_eq!(enc_ldr_w_post(1, x1, x3, 1).word, 0x3840_1461);
    }

    #[test]
    fn mov_x0_x19() {
        // mov x0, x19  =  orr x0, xzr, x19  ->  0xAA1303E0
        assert_eq!(enc_mov_reg(Reg::X0, Reg::X19).word, 0xAA13_03E0);
    }

    #[test]
    fn emit_mov_reg_elides_self_move() {
        // mov x19, x19 -- the lowering wrapper drops the encoding,
        // since the target == source. Distinct registers still emit
        // the full 4-byte word.
        let mut code = CodeBuf::default();
        emit_mov_reg(&mut code, Reg::X19, Reg::X19);
        assert!(code.is_empty(), "self-mov should be elided");

        emit_mov_reg(&mut code, Reg::X0, Reg::X19);
        assert_eq!(code.len(), 4, "distinct-reg mov still emits");
        assert_eq!(&code[..], &one(enc_mov_reg(Reg::X0, Reg::X19).word));
    }

    #[test]
    fn add_x29_sp_zero() {
        // add x29, sp, #0  ->  0x910003FD  (frame-pointer setup)
        assert_eq!(enc_add_imm(Reg::X29, Reg::SP, 0).word, 0x9100_03FD);
    }

    #[test]
    fn sub_sp_sp_16() {
        // sub sp, sp, #16  ->  0xD10043FF  (one local slot, padded)
        assert_eq!(enc_sub_imm(Reg::SP, Reg::SP, 16).word, 0xD100_43FF);
    }

    #[test]
    fn sub_sp_sp_32() {
        // sub sp, sp, #32  ->  0xD10083FF  (covers the 12-bit shift)
        assert_eq!(enc_sub_imm(Reg::SP, Reg::SP, 32).word, 0xD100_83FF);
    }

    /// `LDR Xt, [Xn, Xm, LSL #3]` -- Win64 TLS lookup uses this to
    /// fetch `tls_array[_tls_index]`.
    #[test]
    fn ldr_x16_x16_x17_lsl3() {
        // ldr x16, [x16, x17, lsl #3]  ->  0xF8717A10
        assert_eq!(
            enc_ldr_reg_lsl3(Reg::X16, Reg::X16, Reg::X17, IndexExt::None).word,
            0xF871_7A10
        );
    }

    /// The unscaled register-offset byte forms (`S = 0`) of the scale-1
    /// indexed accesses.
    #[test]
    fn byte_register_offset_forms() {
        let lsl = IndexExt::None;
        assert_eq!(enc_ldrb_reg(r(0), r(1), r(2), lsl).word, 0x3862_6820);
        assert_eq!(enc_ldrsb_reg(r(0), r(1), r(2), lsl).word, 0x38A2_6820);
        assert_eq!(enc_strb_reg(r(0), r(1), r(2), lsl).word, 0x3822_6820);
        assert_eq!(enc_ldrb_reg(r(30), r(29), r(17), lsl).word, 0x3871_6BBE);
        assert_eq!(enc_ldrsb_reg(r(9), r(16), r(28), lsl).word, 0x38BC_6A09);
        assert_eq!(enc_strb_reg(r(21), r(3), r(15), lsl).word, 0x382F_6875);
    }

    /// The register-offset forms over a word index, every access size with
    /// and without the scaling shift, and the extended-register add of the
    /// spilled-operand store.
    #[test]
    fn word_index_forms() {
        use IndexExt::{Sxtw, Uxtw};
        assert_eq!(enc_ldr_reg_lsl3(r(0), r(1), r(2), Sxtw).word, 0xF862_D820);
        assert_eq!(enc_ldr_reg_lsl3(r(0), r(1), r(2), Uxtw).word, 0xF862_5820);
        assert_eq!(enc_ldrsw_reg_lsl2(r(3), r(4), r(5), Sxtw).word, 0xB8A5_D883);
        assert_eq!(enc_ldr32_reg_lsl2(r(3), r(4), r(5), Uxtw).word, 0xB865_5883);
        assert_eq!(enc_ldrsh_reg_lsl1(r(6), r(7), r(8), Sxtw).word, 0x78A8_D8E6);
        assert_eq!(enc_ldrh_reg_lsl1(r(6), r(7), r(8), Uxtw).word, 0x7868_58E6);
        assert_eq!(enc_ldrsb_reg(r(9), r(10), r(11), Sxtw).word, 0x38AB_C949);
        assert_eq!(enc_ldrb_reg(r(9), r(10), r(11), Uxtw).word, 0x386B_4949);
        assert_eq!(
            enc_str_reg_lsl3(r(12), r(13), r(14), Sxtw).word,
            0xF82E_D9AC
        );
        assert_eq!(
            enc_str32_reg_lsl2(r(15), r(16), r(17), Uxtw).word,
            0xB831_5A0F
        );
        assert_eq!(
            enc_strh_reg_lsl1(r(18), r(19), r(20), Sxtw).word,
            0x7834_DA72
        );
        assert_eq!(enc_strb_reg(r(21), r(22), r(23), Uxtw).word, 0x3837_4AD5);
        assert_eq!(enc_strb_reg(r(21), r(22), r(23), Sxtw).word, 0x3837_CAD5);
        assert_eq!(
            enc_add_index(r(16), r(16), r(17), Sxtw, 3).word,
            0x8B31_CE10
        );
        assert_eq!(enc_add_index(r(16), r(1), r(2), Uxtw, 2).word, 0x8B22_4830);
        assert_eq!(
            enc_add_index(r(16), r(16), r(17), Sxtw, 0).word,
            0x8B31_C210
        );
        assert_eq!(enc_add_index(r(0), r(29), r(30), Uxtw, 1).word, 0x8B3E_47A0);
        // A full-width index keeps the shifted-register add.
        assert_eq!(
            enc_add_index(r(16), r(16), r(17), IndexExt::None, 3).word,
            enc_add_reg_lsl(r(16), r(16), r(17), 3).word
        );
    }

    /// The shifted-register forms of the six base words, each shift kind,
    /// and the widest amount.
    #[test]
    fn shifted_register_forms() {
        use RegShift::{Asr, Lsl, Lsr};
        let f = enc_rrr_shifted;
        assert_eq!(f(ORR_REG, r(0), r(1), r(0), Lsl, 16), 0xAA00_4020);
        assert_eq!(f(ADD_REG, r(0), r(0), r(1), Lsl, 2), 0x8B01_0800);
        assert_eq!(f(SUB_REG, r(0), r(0), r(1), Asr, 3), 0xCB81_0C00);
        assert_eq!(f(EOR_REG, r(0), r(0), r(1), Lsr, 7), 0xCA41_1C00);
        assert_eq!(f(AND_REG, r(0), r(0), r(1), Lsr, 7), 0x8A41_1C00);
        assert_eq!(f(BIC_REG, r(13), r(13), r(13), Asr, 63), 0x8AAD_FDAD);
        assert_eq!(f(ORR_REG, r(10), r(10), r(9), Lsr, 49), 0xAA49_C54A);
        assert_eq!(f(ADD_REG, r(2), r(3), r(4), Asr, 63), 0x8B84_FC62);
    }

    /// `LDR Wt, [Xn, #imm]` -- 32-bit unsigned-offset load. The
    /// Win64 TLS lookup uses this to read the 4-byte `_tls_index`
    /// slot.
    #[test]
    fn ldr_w17_x17_4() {
        // ldr w17, [x17, #4]  ->  0xB9400631
        assert_eq!(enc_ldr32_imm(Reg::X17, Reg::X17, 4).word, 0xB940_0631);
    }

    /// `LDR Xt, [X18, #0x58]` -- the Win64 TLS lookup pulls
    /// `TEB->ThreadLocalStoragePointer` out of `[x18 + 0x58]`,
    /// and the encoder needs to handle x18 as a base.
    #[test]
    fn ldr_x16_x18_0x58() {
        // ldr x16, [x18, #0x58]  ->  0xF9402E50
        assert_eq!(enc_ldr_imm(Reg::X16, Reg::X18, 0x58).word, 0xF940_2E50);
    }

    /// `MRS Xt, TPIDR_EL0` -- Linux/aarch64 TLS lookup reads the
    /// per-thread pointer system register here.
    #[test]
    fn mrs_x19_tpidr_el0() {
        // mrs x19, tpidr_el0  ->  0xD53BD053
        assert_eq!(enc_mrs_tpidr_el0(Reg::X19).word, 0xD53B_D053);
    }

    // Encoder spot checks.

    fn r(n: u8) -> Reg {
        Reg(n)
    }

    #[test]
    fn arith_register_forms() {
        assert_eq!(enc_add_reg(r(0), r(1), r(2)).word, 0x8B02_0020);
        assert_eq!(enc_sub_reg(r(0), r(1), r(2)).word, 0xCB02_0020);
        assert_eq!(enc_and_reg(r(0), r(1), r(2)).word, 0x8A02_0020);
        assert_eq!(enc_orr_reg(r(0), r(1), r(2)).word, 0xAA02_0020);
        assert_eq!(enc_eor_reg(r(0), r(1), r(2)).word, 0xCA02_0020);
        assert_eq!(enc_mul(r(0), r(1), r(2)).word, 0x9B02_7C20);
        assert_eq!(enc_sdiv(r(0), r(1), r(2)).word, 0x9AC2_0C20);
        assert_eq!(enc_smulh(r(0), r(1), r(2)).word, 0x9B42_7C20);
        assert_eq!(enc_umulh(r(0), r(1), r(2)).word, 0x9BC2_7C20);
        assert_eq!(enc_msub(r(0), r(1), r(2), r(3)).word, 0x9B02_8C20);
        assert_eq!(enc_madd(r(0), r(1), r(2), r(3)).word, 0x9B02_0C20);
        assert_eq!(enc_lslv(r(0), r(1), r(2)).word, 0x9AC2_2020);
        assert_eq!(enc_asrv(r(0), r(1), r(2)).word, 0x9AC2_2820);
        assert_eq!(enc_lsrv(r(0), r(1), r(2)).word, 0x9AC2_2420);
    }

    #[test]
    fn extended_register_forms_accept_sp() {
        // sub sp, sp, x16 / add sp, sp, x16 / add x0, sp, x0
        assert_eq!(enc_sub_ext_reg(Reg::SP, Reg::SP, r(16)).word, 0xCB30_63FF);
        assert_eq!(enc_add_ext_reg(Reg::SP, Reg::SP, r(16)).word, 0x8B30_63FF);
        assert_eq!(enc_add_ext_reg(r(0), Reg::SP, r(0)).word, 0x8B20_63E0);
    }

    #[test]
    fn sp_restore_past_immediate_reach_uses_register_form() {
        // Tearing down a frame beyond the 24-bit immediate reach materializes
        // the byte count and applies it with the extended-register form rather
        // than truncating or refusing.
        let bytes = 20_000_016u32;
        assert!(!add_sub_imm24_in_range(bytes));
        let mut add = CodeBuf::default();
        emit_add_sp_imm_scratch(&mut add, bytes, Reg(16));
        let mut want = CodeBuf::default();
        load_imm64(&mut want, Reg(16), bytes as u64);
        emit(&mut want, enc_add_ext_reg(Reg::SP, Reg::SP, Reg(16)));
        assert_eq!(*add, *want);

        // In-reach counts keep the two-instruction immediate form.
        let mut small = CodeBuf::default();
        emit_add_sp_imm_scratch(&mut small, 0x11180, Reg(16));
        let mut want_small = CodeBuf::default();
        emit_add_sp_imm(&mut want_small, 0x11180);
        assert_eq!(*small, *want_small);
    }

    #[test]
    fn cmp_and_cset() {
        // cmp x0, x1
        assert_eq!(enc_cmp_reg(r(0), r(1)).word, 0xEB01_001F);
        // cset x0, eq / ne / lt / gt / le / ge
        assert_eq!(enc_cset(r(0), Cond::Eq).word, 0x9A9F_17E0);
        assert_eq!(enc_cset(r(0), Cond::Ne).word, 0x9A9F_07E0);
        assert_eq!(enc_cset(r(0), Cond::Lt).word, 0x9A9F_A7E0);
        assert_eq!(enc_cset(r(0), Cond::Gt).word, 0x9A9F_D7E0);
        assert_eq!(enc_cset(r(0), Cond::Le).word, 0x9A9F_C7E0);
        assert_eq!(enc_cset(r(0), Cond::Ge).word, 0x9A9F_B7E0);
    }

    #[test]
    fn branches() {
        // b . - 44 bytes (-11 instructions)  ->  0x17FFFFF5
        assert_eq!(enc_b(-11).word, 0x17FF_FFF5);
        // cbz x19, . - 48 (-12 instructions)
        assert_eq!(enc_cbz(Reg::X19, -12).word, 0xB4FF_FE93);
        // cbnz x19, . - 52 (-13 instructions)
        assert_eq!(enc_cbnz(Reg::X19, -13).word, 0xB5FF_FE73);
        // blr x16
        assert_eq!(enc_blr(r(16)).word, 0xD63F_0200);
    }

    #[test]
    fn b_cond_encodings() {
        // b.eq .+0  ->  0x54000000
        assert_eq!(enc_b_cond(Cond::Eq, 0).word, 0x5400_0000);
        // b.ne .+0  ->  0x54000001
        assert_eq!(enc_b_cond(Cond::Ne, 0).word, 0x5400_0001);
        // b.lt .+0  ->  0x5400000B
        assert_eq!(enc_b_cond(Cond::Lt, 0).word, 0x5400_000B);
        // b.ge .+0  ->  0x5400000A
        assert_eq!(enc_b_cond(Cond::Ge, 0).word, 0x5400_000A);
        // b.gt .+0  ->  0x5400000C
        assert_eq!(enc_b_cond(Cond::Gt, 0).word, 0x5400_000C);
        // b.le .+0  ->  0x5400000D
        assert_eq!(enc_b_cond(Cond::Le, 0).word, 0x5400_000D);
        // b.ge . - 8 (-2 instructions)  ->  0x54FFFFCA
        assert_eq!(enc_b_cond(Cond::Ge, -2).word, 0x54FF_FFCA);
    }

    #[test]
    fn cond_flip_round_trips() {
        for c in [
            Cond::Eq,
            Cond::Ne,
            Cond::Lt,
            Cond::Ge,
            Cond::Gt,
            Cond::Le,
            Cond::Mi,
            Cond::Pl,
            Cond::Vs,
            Cond::Vc,
        ] {
            assert_eq!(c.flip().flip(), c, "double flip should be identity");
            // The architectural inversion flips bit 0 of the encoding.
            assert_eq!(c.flip() as u32, (c as u32) ^ 1);
        }
        // Spot checks of the inversion semantics.
        assert_eq!(Cond::Eq.flip(), Cond::Ne);
        assert_eq!(Cond::Lt.flip(), Cond::Ge);
        assert_eq!(Cond::Gt.flip(), Cond::Le);
        assert_eq!(Cond::Mi.flip(), Cond::Pl);
        // cset w0, vs; csinc x0, x0, xzr, le
        assert_eq!(enc_cset(r(0), Cond::Vs).word, 0x9A9F_77E0);
        assert_eq!(enc_csinc(r(0), r(0), Reg::XZR, Cond::Le).word, 0x9A9F_D400);
    }

    #[test]
    fn loads_stores_scaled() {
        assert_eq!(enc_ldr_imm(r(0), r(1), 16).word, 0xF940_0820);
        assert_eq!(enc_str_imm(r(0), r(1), 24).word, 0xF900_0C20);
        assert_eq!(enc_ldrb_imm(r(0), r(1), 1).word, 0x3940_0420);
        assert_eq!(enc_strb_imm(r(0), r(1), 2).word, 0x3900_0820);
    }

    #[test]
    fn loads_stores_unscaled_negative() {
        // ldur x0, [x29, #-8]  ->  0xF85F83A0
        assert_eq!(enc_ldur(r(0), Reg::X29, -8).word, 0xF85F_83A0);
        // stur x0, [x29, #-16] ->  0xF81F03A0
        assert_eq!(enc_stur(r(0), Reg::X29, -16).word, 0xF81F_03A0);
    }

    #[test]
    fn loads_stores_unscaled_simd() {
        // size 111100 opc 0 imm9 00 Rn Rt: D size 11 and S 10 with opc 01 / 00,
        // Q size 00 with opc 11 / 10.
        let ldur =
            |op: MemOp, rt: u8, rn: Reg, imm: i32| enc_mem(op, rt, rn, op.unscaled(imm)).word;
        assert_eq!(ldur(LDR_D, 0, Reg::X29, -16), 0xFC5F_03A0);
        assert_eq!(ldur(STR_D, 0, Reg::X29, -16), 0xFC1F_03A0);
        assert_eq!(ldur(LDR_D, 17, r(2), 255), 0xFC4F_F051);
        assert_eq!(ldur(STR_D, 31, Reg::SP, -256), 0xFC10_03FF);
        assert_eq!(ldur(LDR_S, 0, Reg::X29, -4), 0xBC5F_C3A0);
        assert_eq!(ldur(STR_S, 0, Reg::X29, -4), 0xBC1F_C3A0);
        assert_eq!(ldur(LDR_S, 3, r(4), -256), 0xBC50_0083);
        assert_eq!(ldur(STR_S, 5, Reg::SP, 1), 0xBC00_13E5);
        assert_eq!(ldur(LDR_Q, 0, Reg::X29, -16), 0x3CDF_03A0);
        assert_eq!(ldur(STR_Q, 0, Reg::X29, -16), 0x3C9F_03A0);
        assert_eq!(ldur(LDR_Q, 6, Reg::X16, -1), 0x3CDF_F206);
        assert_eq!(ldur(STR_Q, 7, Reg::X17, 255), 0x3C8F_F227);
    }

    #[test]
    fn load_store_offset_takes_the_form_that_holds_it() {
        let at = |op: MemOp, rt: u8, rn: Reg, disp: i64| {
            op.offset(disp).map(|o| enc_mem(op, rt, rn, o).word)
        };
        assert_eq!(at(LDR_D, 2, r(3), 32760), Some(0xFD7F_FC62));
        assert_eq!(at(STR_S, 4, r(5), 16380), Some(0xBD3F_FCA4));
        assert_eq!(at(LDR_Q, 1, r(2), 16), Some(0x3DC0_0441));
        assert_eq!(at(STR_Q, 3, r(4), 65520), Some(0x3DBF_FC83));
        assert_eq!(at(LDRB, 1, r(0), 3), Some(0x3940_0C01));
        assert_eq!(at(LDR_X, 1, r(0), 3), Some(0xF840_3001));
        assert_eq!(at(LDR_X, 0, Reg::X29, -8), Some(0xF85F_83A0));
        assert_eq!(at(LDRB, 0, r(0), 8192), None);
        assert_eq!(at(LDRH, 0, r(0), 40000), None);
        assert_eq!(at(LDR_W, 0, r(0), 40004), None);
        assert_eq!(at(LDR_X, 0, r(0), 32768), None);
        assert_eq!(at(LDR_X, 0, r(0), 257), None);
        assert_eq!(at(STR_D, 0, Reg::X29, -257), None);
    }

    #[test]
    #[should_panic(expected = "outside the scaled 12-bit form")]
    fn scaled_form_refuses_an_offset_past_its_reach() {
        enc_ldrb_imm(r(0), r(0), 8192);
    }

    #[test]
    #[should_panic(expected = "outside the unscaled 9-bit form")]
    fn unscaled_form_refuses_an_offset_past_its_reach() {
        enc_stur(r(0), Reg::X29, -257);
    }

    #[test]
    fn pre_post_indexed_for_vm_stack() {
        // str x19, [sp, #-16]!  ->  0xF81F0FF3
        assert_eq!(enc_str_pre(Reg::X19, Reg::SP, -16).word, 0xF81F_0FF3);
        // ldr x19, [sp], #16    ->  0xF84107F3
        assert_eq!(enc_ldr_post(Reg::X19, Reg::SP, 16).word, 0xF841_07F3);
    }

    #[test]
    fn adrp_zero_offset() {
        // adrp x0, .  ->  0x90000000
        assert_eq!(enc_adrp(r(0), 0).word, 0x9000_0000);
    }

    #[test]
    fn emit_writes_little_endian() {
        let mut code = CodeBuf::default();
        emit(&mut code, insn!(0xDEAD_BEEF, "udf", []));
        assert_eq!(*code, vec![0xEF, 0xBE, 0xAD, 0xDE]);
    }

    #[test]
    fn load_imm64_zero_uses_one_movz() {
        let mut code = CodeBuf::default();
        load_imm64(&mut code, Reg::X0, 0);
        assert_eq!(code.len(), 4);
        assert_eq!(&code[..], &one(enc_movz(Reg::X0, 0, 0).word));
    }

    #[test]
    fn load_imm64_small_uses_one_movz() {
        let mut code = CodeBuf::default();
        load_imm64(&mut code, Reg::X0, 42);
        assert_eq!(code.len(), 4);
        assert_eq!(&code[..], &one(enc_movz(Reg::X0, 42, 0).word));
    }

    #[test]
    fn load_imm64_high_lane_starts_at_movz() {
        // value 0x1234_0000 -- only one non-zero lane (lane 1). The
        // sequence should be a single `movz xN, #0x1234, lsl #16`,
        // not `movz #0; movk #0x1234, lsl #16`.
        let mut code = CodeBuf::default();
        load_imm64(&mut code, Reg::X0, 0x1234_0000);
        assert_eq!(code.len(), 4);
        assert_eq!(&code[..], &one(enc_movz(Reg::X0, 0x1234, 1).word));
    }

    #[test]
    fn load_imm64_full_64bit_uses_movz_plus_three_movk() {
        // value with all four lanes non-zero -- 4 instructions.
        let v: u64 = 0xAAAA_BBBB_CCCC_DDDD;
        let mut code = CodeBuf::default();
        load_imm64(&mut code, Reg::X1, v);
        assert_eq!(code.len(), 16);
        let want = [
            enc_movz(Reg::X1, 0xDDDD, 0).word,
            enc_movk(Reg::X1, 0xCCCC, 1).word,
            enc_movk(Reg::X1, 0xBBBB, 2).word,
            enc_movk(Reg::X1, 0xAAAA, 3).word,
        ];
        for (i, w) in want.iter().enumerate() {
            let off = i * 4;
            assert_eq!(&code[off..off + 4], &one(*w));
        }
    }

    /// The value a load sequence leaves in `rd`; `None` for another word or register.
    fn run_loads(code: &[u8], rd: Reg) -> Option<u64> {
        let mut x = 0u64;
        for w in code
            .chunks(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        {
            let (hw, imm) = (((w >> 21) & 3) * 16, u64::from((w >> 5) & 0xFFFF));
            if w & 0x1F != rd.0 as u32 {
                return None;
            }
            x = match w & 0xFF80_0000 {
                0xD280_0000 => imm << hw,
                0x9280_0000 => !(imm << hw),
                0xF280_0000 => (x & !(0xFFFF << hw)) | (imm << hw),
                _ if w & 0xFF80_03E0 == 0xB200_03E0 => {
                    decode_logical_imm((w >> 10) & 0x1FFF, true)?
                }
                _ => return None,
            };
        }
        Some(x)
    }

    #[test]
    fn load_imm64_takes_the_shortest_form() {
        let fills = [0u64, 0xFFFF, 0x1234, 0x8000];
        let mut values: Vec<u64> = (0..256u32)
            .map(|i| {
                (0..4).fold(0, |v, hw| {
                    v | fills[((i >> (2 * hw)) & 3) as usize] << (16 * hw)
                })
            })
            .collect();
        values.extend([
            0xF0F0_F0F0_F0F0_F0F0,
            0xFFFF_FFFF_FFFF_FFF0,
            0x7FFF_FFFF_FFFF_FFFF,
        ]);
        values.extend([
            0x0000_FFFF_FFFF_0000,
            0x5555_5555_5555_5555,
            0x0FF0_0000_0000_0000,
        ]);
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        values.extend((0..512).map(|_| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed
        }));
        for value in values {
            let mut code = CodeBuf::default();
            load_imm64(&mut code, Reg(9), value);
            assert_eq!(run_loads(&code, Reg(9)), Some(value), "{value:#x}");
            let n = (code.len() / 4) as u32;
            assert_eq!(n, imm64_insts(value), "{value:#x}");
            let lanes = |v: u64| {
                (0..4)
                    .filter(|i| (v >> (i * 16)) & 0xFFFF != 0)
                    .count()
                    .max(1)
            };
            let bound = if encode_logical_imm(value, true).is_some() {
                1
            } else {
                4
            };
            assert_eq!(
                n as usize,
                lanes(value).min(lanes(!value)).min(bound),
                "{value:#x}"
            );
        }
        // One instruction prefers `movz`, then `movn`, then `orr`.
        let first = |value| {
            let mut code = CodeBuf::default();
            load_imm64(&mut code, Reg(9), value);
            u32::from_le_bytes(code[..4].try_into().unwrap())
        };
        assert_eq!(first(0xFF00), enc_movz(Reg(9), 0xFF00, 0).word);
        assert_eq!(first(!0xF), enc_movn(Reg(9), 0xF, 0).word);
        assert_eq!(first(0xFF00_FF00_FF00_FF00) & 0xFF80_03FF, 0xB200_03E9);
        assert_eq!(first(u64::MAX), enc_movn(Reg(9), 0, 0).word);
    }

    #[test]
    fn fma_three_source_encodings() {
        // fmadd d0, d0, d1, d2  (a*b + c)
        assert_eq!(enc_fma(0, 0, 1, 2, false, false, false).word, 0x1F41_0800);
        // fnmsub d0, d0, d1, d2  (a*b - c)
        assert_eq!(enc_fma(0, 0, 1, 2, false, false, true).word, 0x1F61_8800);
        // fmsub d0, d0, d1, d2  (c - a*b)
        assert_eq!(enc_fma(0, 0, 1, 2, false, true, false).word, 0x1F41_8800);
        // fnmadd d0, d0, d1, d2  (-a*b - c)
        assert_eq!(enc_fma(0, 0, 1, 2, false, true, true).word, 0x1F61_0800);
        // Single-precision clears the type bit: fmadd s0, s0, s1, s2
        assert_eq!(enc_fma(0, 0, 1, 2, true, false, false).word, 0x1F01_0800);
    }

    #[test]
    fn load_imm64_skips_middle_zero_lane() {
        // 0x1111_0000_2222 -- lane 0 = 0x2222, lane 1 = 0, lane 2 = 0x1111.
        // The middle zero lane would clobber the bottom if we emitted a
        // `movk #0, lsl #16`, so it MUST be skipped.
        let mut code = CodeBuf::default();
        load_imm64(&mut code, Reg::X0, 0x1111_0000_2222);
        assert_eq!(code.len(), 8);
        let want = [
            enc_movz(Reg::X0, 0x2222, 0).word,
            enc_movk(Reg::X0, 0x1111, 2).word,
        ];
        for (i, w) in want.iter().enumerate() {
            let off = i * 4;
            assert_eq!(&code[off..off + 4], &one(*w));
        }
    }

    // The LSE and RCpc encodings below were cross-checked against
    // `clang -target aarch64-linux-gnu -march=armv8.4-a -c` + `objdump -d`.
    #[test]
    fn lse_rmw_orders_widths_and_operations() {
        let lse = |op, acq, rel, s, t, n, w| enc_lse(op, acq, rel, Reg(s), Reg(t), Reg(n), w).word;
        // ldadd / ldadda / ldaddl / ldaddal x1, x0, [x0]
        assert_eq!(lse(LseOp::Add, false, false, 1, 0, 0, 8), 0xF821_0000);
        assert_eq!(lse(LseOp::Add, true, false, 1, 0, 0, 8), 0xF8A1_0000);
        assert_eq!(lse(LseOp::Add, false, true, 1, 0, 0, 8), 0xF861_0000);
        assert_eq!(lse(LseOp::Add, true, true, 1, 0, 0, 8), 0xF8E1_0000);
        // ldaddalb / ldaddalh / ldaddal w3, w4, [x5]
        assert_eq!(lse(LseOp::Add, true, true, 3, 4, 5, 1), 0x38E3_00A4);
        assert_eq!(lse(LseOp::Add, true, true, 3, 4, 5, 2), 0x78E3_00A4);
        assert_eq!(lse(LseOp::Add, true, true, 3, 4, 5, 4), 0xB8E3_00A4);
        // ldclral / ldeoral / ldsetal / swpal x9, x10, [x11]
        assert_eq!(lse(LseOp::Clr, true, true, 9, 10, 11, 8), 0xF8E9_116A);
        assert_eq!(lse(LseOp::Eor, true, true, 9, 10, 11, 8), 0xF8E9_216A);
        assert_eq!(lse(LseOp::Set, true, true, 9, 10, 11, 8), 0xF8E9_316A);
        assert_eq!(lse(LseOp::Swp, true, true, 9, 10, 11, 8), 0xF8E9_816A);
        // swpb / swpah w9, w10, [x11]; swpl w9, w10, [sp]
        assert_eq!(lse(LseOp::Swp, false, false, 9, 10, 11, 1), 0x3829_816A);
        assert_eq!(lse(LseOp::Swp, true, false, 9, 10, 11, 2), 0x78A9_816A);
        assert_eq!(lse(LseOp::Swp, false, true, 9, 10, 31, 4), 0xB869_83EA);
        // stadd x1, [x0] / staddl w1, [x2]: the zero register as Rt.
        assert_eq!(lse(LseOp::Add, false, false, 1, 31, 0, 8), 0xF821_001F);
        assert_eq!(lse(LseOp::Add, false, true, 1, 31, 2, 4), 0xB861_005F);
    }

    #[test]
    fn cas_orders_and_widths() {
        let cas = |acq, rel, s, t, n, w| enc_cas(acq, rel, Reg(s), Reg(t), Reg(n), w).word;
        // cas / casa / casl / casal x8, x2, [x0]
        assert_eq!(cas(false, false, 8, 2, 0, 8), 0xC8A8_7C02);
        assert_eq!(cas(true, false, 8, 2, 0, 8), 0xC8E8_7C02);
        assert_eq!(cas(false, true, 8, 2, 0, 8), 0xC8A8_FC02);
        assert_eq!(cas(true, true, 8, 2, 0, 8), 0xC8E8_FC02);
        // casalb / casalh / casal w8, w2, [x0]; casb w17, w16, [x15]
        assert_eq!(cas(true, true, 8, 2, 0, 1), 0x08E8_FC02);
        assert_eq!(cas(true, true, 8, 2, 0, 2), 0x48E8_FC02);
        assert_eq!(cas(true, true, 8, 2, 0, 4), 0x88E8_FC02);
        assert_eq!(cas(false, false, 17, 16, 15, 1), 0x08B1_7DF0);
    }

    #[test]
    fn ldapr_widths() {
        assert_eq!(enc_ldapr(Reg(0), Reg(0), 8).word, 0xF8BF_C000);
        assert_eq!(enc_ldapr(Reg(1), Reg(2), 4).word, 0xB8BF_C041);
        assert_eq!(enc_ldapr(Reg(1), Reg(2), 2).word, 0x78BF_C041);
        assert_eq!(enc_ldapr(Reg(1), Reg(2), 1).word, 0x38BF_C041);
        assert_eq!(enc_ldapr(Reg(3), Reg(31), 8).word, 0xF8BF_C3E3);
    }

    // Cross-checked against `clang -c` + `otool -t` (aarch64):
    //   ccmp x11,x13,#0,eq=fa4d0160
    #[test]
    fn ccmp_register() {
        assert_eq!(enc_ccmp(Reg(11), Reg(13), 0, Cond::Eq).word, 0xFA4D_0160);
    }

    // Cross-checked the same way:
    //   ldp x1,x2,[x3]=a9400861   stp x1,x2,[x3]=a9000861
    #[test]
    fn ldp_stp_zero_offset() {
        assert_eq!(enc_ldp_off(Reg(1), Reg(2), Reg(3), 0).word, 0xA940_0861);
        assert_eq!(enc_stp_off(Reg(1), Reg(2), Reg(3), 0).word, 0xA900_0861);
    }

    /// DecodeBitMasks over a logical-immediate field; `None` when reserved.
    fn decode_logical_imm(field: u32, is64: bool) -> Option<u64> {
        let (n, immr, imms) = (field >> 12, (field >> 6) & 0x3F, field & 0x3F);
        let top = (n << 6) | (!imms & 0x3F);
        if (!is64 && n != 0) || top < 2 {
            return None;
        }
        let len = 31 - top.leading_zeros();
        let levels = (1 << len) - 1;
        let (s, r, esize) = (imms & levels, immr & levels, 1u32 << len);
        if s == levels {
            return None;
        }
        let ones = (1u64 << (s + 1)) - 1;
        let elem = ((ones >> r) | (ones << ((esize - r) % esize))) & (u64::MAX >> (64 - esize));
        let width = if is64 { 64 } else { 32 };
        Some((0..width / esize).fold(0, |v, k| v | (elem << (k * esize))))
    }

    #[test]
    fn logical_immediates_round_trip() {
        // Every run, rotation and element size: 5334 64-bit and 1302 32-bit values.
        for (is64, width, count) in [(true, 64u32, 5334), (false, 32, 1302)] {
            let mut all = alloc::collections::BTreeSet::new();
            for esize in [2u32, 4, 8, 16, 32, 64].into_iter().filter(|&e| e <= width) {
                let emask = u64::MAX >> (64 - esize);
                for run in 1..esize {
                    let ones = (1u64 << run) - 1;
                    for rot in 0..esize {
                        let elem = ((ones << rot) | (ones >> ((esize - rot) % esize))) & emask;
                        let value = (0..width / esize).fold(0, |v, k| v | (elem << (k * esize)));
                        let field = encode_logical_imm(value, is64);
                        let back = field.and_then(|f| decode_logical_imm(f, is64));
                        assert_eq!(back, Some(value), "{value:#x}");
                        all.insert(value);
                    }
                }
            }
            assert_eq!(all.len(), count);
            // A replicated 16-bit element, zero and all ones included, encodes iff a run.
            for e in 0..=u64::from(u16::MAX) {
                let value = (0..width / 16).fold(0, |v, k| v | (e << (k * 16)));
                let taken = encode_logical_imm(value, is64).is_some();
                assert_eq!(taken, all.contains(&value), "{value:#x}");
            }
            for value in [
                0x1234_5678,
                0x8000_0002,
                0x0F0F_0F0E,
                0xFFFF_0000_FFFE,
                0x5555_5555_5555_5554,
                0x8000_0000_0000_0002,
            ] {
                assert_eq!(encode_logical_imm(value, is64), None, "{value:#x}");
            }
        }
        // The 32-bit form reads the low word under a zero or all-ones high word.
        let low = encode_logical_imm(0xFFFF_FFF0, false);
        assert!(low.is_some());
        assert_eq!(encode_logical_imm(0xFFFF_FFFF_FFFF_FFF0, false), low);
        assert_eq!(encode_logical_imm(0x1_0000_000F, false), None);
    }

    #[test]
    fn logical_immediate_words() {
        use super::super::table::{Opnd, encode};
        // and x0, x1, #0xff; orr w5, w6, #0x1; eor x2, x3, #1 << 63; and sp, x16, #-16.
        let and = enc_logical_imm(LogicalOp::And, true, Reg(0), Reg(1), 0xFF).map(|i| i.word);
        assert_eq!(and, Some(0x9240_1C20));
        let orr = enc_logical_imm(LogicalOp::Orr, false, Reg(5), Reg(6), 1).map(|i| i.word);
        assert_eq!(orr, Some(0x3200_00C5));
        let eor = enc_logical_imm(LogicalOp::Eor, true, Reg(2), Reg(3), 1 << 63).map(|i| i.word);
        assert_eq!(eor, Some(0xD241_0062));
        assert_eq!(enc_and_align_down(Reg::SP, Reg(16), 4).word, 0x927C_EE1F);
        assert_eq!(
            enc_logical_imm(LogicalOp::And, true, Reg(0), Reg(1), 0x1234).map(|i| i.word),
            None
        );
        // Each form packs the word the assembler catalog does.
        let reg = |num, is64| Opnd::Reg {
            num,
            is64,
            sp: false,
        };
        let ops = [
            (LogicalOp::And, "and"),
            (LogicalOp::Orr, "orr"),
            (LogicalOp::Eor, "eor"),
        ];
        for (op, mnemonic) in ops {
            for (is64, value) in [
                (true, 0xFFu64),
                (true, 0xF0F0_F0F0_F0F0_F0F0),
                (false, 0x0F0F_0F0F),
                (false, 0x8000_0001),
            ] {
                let args = [reg(9, is64), reg(20, is64), Opnd::Imm(value as i64)];
                let want = encode(mnemonic, &args).ok();
                let got = enc_logical_imm(op, is64, Reg(9), Reg(20), value).map(|i| i.word);
                assert_eq!(got, want, "{mnemonic} {value:#x}");
            }
        }
    }

    /// Words from LLVM's assembler.
    #[test]
    fn csel_and_fcsel() {
        assert_eq!(enc_csel(Reg(1), Reg(2), Reg(3), Cond::Ne).word, 0x9A83_1041);
        assert_eq!(
            enc_csel(Reg(30), Reg(0), Reg(29), Cond::Lt).word,
            0x9A9D_B01E
        );
        assert_eq!(enc_fcsel(1, 2, 3, Cond::Ne, false).word, 0x1E63_1C41);
        assert_eq!(enc_fcsel(4, 5, 6, Cond::Gt, true).word, 0x1E26_CCA4);
        assert_eq!(
            enc_csinc(Reg(1), Reg(2), Reg(3), Cond::Ne).word,
            0x9A83_1441
        );
        // `cinc x5, x6, lt`.
        assert_eq!(
            enc_csinc(Reg(5), Reg(6), Reg(6), Cond::Ge).word,
            0x9A86_A4C5
        );
    }

    /// Words from clang's integrated assembler (`-march=armv8.4-a`).
    #[test]
    fn indexed_and_ordered_forms_match_the_reference_assembler() {
        let r = Reg;
        let rows = [
            (enc_str_w_post(1, r(3), r(4), 1), 0x3800_1483),
            (enc_str_w_post(2, r(3), r(4), 2), 0x7800_2483),
            (enc_str_w_post(4, r(3), r(4), -4), 0xB81F_C483),
            (enc_ldr_d_post(9, Reg::SP, 16), 0xFC41_07E9),
            (enc_str_d_pre(9, Reg::SP, -16), 0xFC1F_0FE9),
            (enc_str_pre(r(19), Reg::SP, -32), 0xF81E_0FF3),
            (enc_casp(false, false, r(0), r(2), r(5)), 0x4820_7CA2),
            (enc_casp(true, true, r(4), r(6), r(9)), 0x4864_FD26),
            (enc_ldar(r(1), r(2), 8), 0xC8DF_FC41),
            (enc_ldar(r(1), r(2), 1), 0x08DF_FC41),
            (enc_stlr(r(1), r(2), 4), 0x889F_FC41),
            (enc_stlr(r(1), r(2), 2), 0x489F_FC41),
        ];
        for (i, (insn, want)) in rows.into_iter().enumerate() {
            assert_eq!(insn.word, want, "row {i}: {:#010x}", insn.word);
        }
    }

    #[test]
    fn apply_fixups_checks_imm26_range_and_patches_long_calls() {
        let far_target = 0x0C80_0124usize; // 200 MiB + 0x124 (> 128 MiB)
        let pc_to_native = alloc::vec![0, far_target];

        // Short `bl` past +/-128 MiB must error rather than silently truncate.
        let mut short_code = enc_bl(0).word.to_le_bytes().to_vec();
        let err = apply_fixups(
            &mut short_code,
            &[Fixup {
                native_offset: 0,
                target_ent_pc: 1,
                kind: BranchKind::Bl,
            }],
            &pc_to_native,
            1,
        )
        .unwrap_err();
        assert!(err.to_string().contains("128 MiB"), "{err}");

        // `LongBl` patches `adrp x16, page_delta; add x16, x16, lo12` over 200 MiB.
        let mut long_code = Vec::new();
        long_code.extend_from_slice(&enc_adrp(Reg::X16, 0).word.to_le_bytes());
        long_code.extend_from_slice(&enc_add_imm(Reg::X16, Reg::X16, 0).word.to_le_bytes());
        long_code.extend_from_slice(&enc_blr(Reg::X16).word.to_le_bytes());
        apply_fixups(
            &mut long_code,
            &[Fixup {
                native_offset: 0,
                target_ent_pc: 1,
                kind: BranchKind::LongBl,
            }],
            &pc_to_native,
            1,
        )
        .expect("long call fixup over 200 MiB");
        let w0 = u32::from_le_bytes(long_code[0..4].try_into().unwrap());
        let w1 = u32::from_le_bytes(long_code[4..8].try_into().unwrap());
        let w2 = u32::from_le_bytes(long_code[8..12].try_into().unwrap());
        assert_eq!(w0, enc_adrp(Reg::X16, (far_target >> 12) as i32).word);
        assert_eq!(
            w1,
            enc_add_imm(Reg::X16, Reg::X16, (far_target & 0xFFF) as u32).word
        );
        assert_eq!(w2, enc_blr(Reg::X16).word);
    }
}
