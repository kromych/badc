//! The operands of a GNU extended-asm statement, as every frontend that
//! lowers one to `Inst::InlineAsm` reads them: the constraint classes, the
//! immediate ranges, the operand types a class takes, the clobber list and
//! the named operand references (GCC "Extended Asm" and "Constraints for
//! asm Operands").

use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::diag::Code;
use crate::badc_codegen::ir::{AsmConstraint, AsmOperand};
use crate::badc_codegen::target::Target;

/// The x86 range-restricted immediate constraint letters (GCC "Machine
/// Constraints", i386 family). Each admits only an integer constant in the
/// stated range; `text` is the range as it appears in a diagnostic. `L`
/// admits a three-value set rather than an interval, so it carries no bounds
/// and is tested against [`X86_IMM_L_VALUES`]. The band `I`..`P` is reserved
/// for machine-dependent immediates; x86 leaves `P` undefined, so it stays
/// unrecognized here.
const X86_IMM_CONSTRAINTS: &[(char, i64, i64, &str)] = &[
    // 32-bit shift counts.
    ('I', 0, 31, "0..31"),
    // 64-bit shift counts.
    ('J', 0, 63, "0..63"),
    // A signed 8-bit value.
    ('K', -128, 127, "-128..127"),
    // `lea` scale-factor shift counts.
    ('M', 0, 3, "0..3"),
    // An unsigned 8-bit value (`in` / `out` port numbers).
    ('N', 0, 255, "0..255"),
    // 128-bit shift counts.
    ('O', 0, 127, "0..127"),
];

/// The values the x86 `L` constraint admits: the and-masks that turn a
/// masking `and` into a zero-extending move.
const X86_IMM_L_VALUES: [i64; 3] = [0xFF, 0xFFFF, 0xFFFF_FFFF];

/// The x86 range-restricted immediate letter `body` selects, if any. Only
/// meaningful once the constraint has resolved to a pure immediate: a
/// register or memory alternative alongside the letter (`"Ir"`) lets the
/// operand be loaded, which lifts the restriction.
fn x86_imm_constraint_letter(body: &str) -> Option<char> {
    body.chars()
        .find(|&c| c == 'L' || X86_IMM_CONSTRAINTS.iter().any(|&(l, ..)| l == c))
}

/// True when the constant `v` takes the immediate arm `letter` of an x86
/// register-or-immediate constraint: `i` / `n` admit any constant, a range
/// letter its range.
pub(crate) fn x86_imm_alternative_accepts(letter: char, v: i64) -> bool {
    matches!(letter, 'i' | 'n') || x86_imm_constraint_accepts(letter, v)
}

/// True when `v` satisfies the x86 immediate constraint `letter`.
pub(crate) fn x86_imm_constraint_accepts(letter: char, v: i64) -> bool {
    if letter == 'L' {
        return X86_IMM_L_VALUES.contains(&v);
    }
    X86_IMM_CONSTRAINTS
        .iter()
        .find(|&&(l, ..)| l == letter)
        .is_some_and(|&(_, lo, hi, _)| (lo..=hi).contains(&v))
}

/// The admissible values of the x86 immediate constraint `letter`, spelled
/// for a diagnostic.
fn x86_imm_constraint_range_text(letter: char) -> &'static str {
    if letter == 'L' {
        return "0xff, 0xffff or 0xffffffff";
    }
    X86_IMM_CONSTRAINTS
        .iter()
        .find(|&&(l, ..)| l == letter)
        .map_or("", |&(.., text)| text)
}

/// The AArch64 range-restricted immediate letter `body` selects, if any (I,
/// J, K, L, M, N). Only meaningful once the constraint has resolved to a pure
/// immediate: a register or memory alternative alongside the letter (`"rI"`)
/// lets the operand be loaded, which lifts the restriction. A multi-letter
/// `U` / `D` / `v` class (`UsM`, `vsN`, `DL`) embeds these letters without
/// being an immediate, so such bodies are excluded.
fn aarch64_imm_constraint_letter(body: &str) -> Option<char> {
    if body.contains(['U', 'D', 'v']) {
        return None;
    }
    body.chars().find(|c| matches!(c, 'I'..='N'))
}

/// A 12-bit unsigned `add` / `sub` operand: the value fits the low 12 bits,
/// or the next 12 bits with a left shift of 12.
fn aarch64_uimm12_shift(x: u64) -> bool {
    (x & !0xFFF) == 0 || (x & !0xFF_F000) == 0
}

/// A single-`movz` immediate: one non-zero 16-bit lane, the lane count being
/// 2 for a 32-bit and 4 for a 64-bit move.
fn aarch64_movz_imm(x: u64, is64: bool) -> bool {
    let lanes: u32 = if is64 { 4 } else { 2 };
    (0..lanes).any(|i| (x & !(0xFFFFu64 << (16 * i))) == 0)
}

/// A single-instruction `mov` immediate: `movz`, `movn` (the complement as a
/// `movz`), or a logical bitmask (`orr` with the zero register).
fn aarch64_mov_imm(x: u64, is64: bool) -> bool {
    let mask = if is64 { u64::MAX } else { 0xFFFF_FFFF };
    aarch64_movz_imm(x, is64)
        || aarch64_movz_imm(!x & mask, is64)
        || crate::badc_codegen::aarch64::encode::encode_logical_imm(x, is64).is_some()
}

/// The AArch64 counterpart of [`x86_imm_alternative_accepts`].
pub(crate) fn aarch64_imm_alternative_accepts(letter: char, v: i64) -> bool {
    matches!(letter, 'i' | 'n') || aarch64_imm_constraint_accepts(letter, v)
}

/// True when `v` satisfies the AArch64 immediate constraint `letter` (GCC
/// machine constraints; validated against gcc 16 and clang 22).
pub(crate) fn aarch64_imm_constraint_accepts(letter: char, v: i64) -> bool {
    use crate::badc_codegen::aarch64::encode::encode_logical_imm;
    let u = v as u64;
    match letter {
        'I' => aarch64_uimm12_shift(u),
        'J' => aarch64_uimm12_shift(u.wrapping_neg()),
        'K' => encode_logical_imm(u & 0xFFFF_FFFF, false).is_some(),
        'L' => encode_logical_imm(u, true).is_some(),
        'M' => aarch64_mov_imm(u & 0xFFFF_FFFF, false),
        'N' => aarch64_mov_imm(u, true),
        _ => false,
    }
}

/// The admissible values of the AArch64 immediate constraint `letter`,
/// spelled for a diagnostic.
fn aarch64_imm_constraint_range_text(letter: char) -> &'static str {
    match letter {
        'I' => "a 12-bit unsigned value, optionally shifted left by 12 (add/sub)",
        'J' => "the negation of an `I` value (sub)",
        'K' => "a 32-bit logical-instruction bitmask",
        'L' => "a 64-bit logical-instruction bitmask",
        'M' => "a 32-bit move immediate",
        'N' => "a 64-bit move immediate",
        _ => "",
    }
}

/// The output a matching constraint names: the decimal number its digits
/// spell, all of them.
fn matching_index(body: &str) -> Option<usize> {
    let start = body.find(|c: char| c.is_ascii_digit())?;
    let digits = &body[start..];
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    Some(digits[..end].parse().unwrap_or(usize::MAX))
}

/// Classify an asm operand constraint string into an [`AsmConstraint`] and
/// whether it is a read-write (`+`) output. `is_output` selects the output vs
/// input grammar; `n_outputs` is the count of outputs already parsed, so a
/// digit (matching) constraint resolves to an earlier output. `is_x86`
/// selects the target-specific letters: the flag-output form on x86_64, `Q`
/// on AArch64. Returns `None` for a constraint the codegen does not model.
///
/// A constraint naming several alternatives (`rm`, `=qm`, `ri`) is satisfied
/// by the register alternative whenever the constraint admits one, in both
/// input and output position: a register operand is always a legal choice
/// for such a constraint and needs no addressing-mode analysis to place.
/// Only a constraint with no register alternative at all (`m`, `=m`) takes
/// the memory path.
pub fn parse_asm_constraint(
    cstr: &str,
    is_output: bool,
    n_outputs: usize,
    is_x86: bool,
) -> Option<(AsmConstraint, bool)> {
    let is_rw = cstr.starts_with('+');
    let body = cstr.trim_start_matches(['=', '+', '&', '%']);
    // Flag output (`=@cc<cond>`): the block's condition flags are the
    // operand. Outputs only, and x86_64 only -- the condition names and the
    // `setcc` materialization are that target's.
    if let Some(cond) = body.strip_prefix("@cc") {
        // Write-only: the flags are produced by the template, so there is no
        // prior value to load, and `+` has no meaning here.
        if !is_output || !is_x86 || is_rw {
            return None;
        }
        let cc = crate::badc_codegen::x86_64::asm::flag_cond_code(cond)?;
        return Some((AsmConstraint::Flags(cc), is_rw));
    }
    // No other `@` form is modeled; without this the letters after it would
    // be read as ordinary class letters.
    if body.contains('@') {
        return None;
    }
    // AArch64 `Q`: a base-register-only memory operand. `Qo` / `Qm` broaden
    // it with the offsettable / any-memory classes; the operand's address is
    // captured into the base register and rendered `[xN]` for every form, so
    // all map alike.
    if !is_x86 && body.contains('Q') && body.bytes().all(|c| matches!(c, b'Q' | b'o' | b'm')) {
        return Some((AsmConstraint::MemBase, is_rw));
    }
    // `p`: an address operand. The operand expression is a valid address
    // taken by value into a general register, so unlike `m` it accepts any
    // pointer-valued rvalue and forces no addressing mode. The `%a` modifier
    // renders that register as an address reference. Matched exactly: the
    // aarch64 `U`-prefixed memory classes spell their own multi-letter names
    // and must keep reaching the `m` path below.
    if body == "p" {
        return Some((AsmConstraint::Reg, is_rw));
    }
    // x86 `A`. On i386 this names the `edx:eax` pair; on x86-64 it is the `a`
    // or `d` register (a value wider than a register has no pair form here
    // and is rejected at the operand). It allocates `rax`, which `Fixed(0)`
    // spells.
    if is_x86 && body == "A" {
        return Some((AsmConstraint::Fixed(0), is_rw));
    }
    // `X` admits any operand; its class is settled once the function is
    // built (`resolve_any_operands`).
    if body == "X" {
        return Some((AsmConstraint::Any, is_rw));
    }
    // AArch64 `S`: an absolute symbolic address, an input that prints as
    // its symbol.
    if !is_x86 && body == "S" {
        return (!is_output).then_some((AsmConstraint::Imm, is_rw));
    }
    // A matching constraint ties an input to an earlier output.
    if let Some(idx) = matching_index(body) {
        return (idx < n_outputs)
            .then(|| u8::try_from(idx).ok())
            .flatten()
            .map(|idx| (AsmConstraint::Match(idx), is_rw));
    }
    // The x86 fixed-register class letters; AArch64 has none.
    let fixed = |c: char| -> Option<u8> {
        if !is_x86 {
            return None;
        }
        Some(match c {
            'a' => 0,
            'b' => 3,
            'c' => 1,
            'd' => 2,
            'S' => 6,
            'D' => 7,
            _ => return None,
        })
    };
    // `i` / `n` (and the immediate arm of `g`) take any integer constant; the
    // range-restricted letters additionally bound its value, which the
    // operand site checks once the constant is in hand. The letters are
    // target-specific: x86 and aarch64 each give `I`..`N` their own ranges.
    let imm_letter = if body.contains(['i', 'n', 'g']) {
        Some('i')
    } else if is_x86 {
        x86_imm_constraint_letter(body)
    } else {
        aarch64_imm_constraint_letter(body)
    };
    let has_imm = imm_letter.is_some();
    // A memory-only constraint (`m`, `=m`, `+m`): the operand is accessed
    // through a memory reference. `g` / `rm` also permit memory but prefer a
    // register, which the register path below handles.
    // A general-register alternative subsumes any specific-register or FP
    // letter alongside it: `"rax"` is the multi-alternative r|a|x, not a
    // register name, and any GP register may satisfy it.
    let has_general = body.contains(['r', 'q', 'g']) || is_x86 && body.contains('Q');
    if body.contains('m')
        && !has_general
        && !has_imm
        && !body
            .chars()
            .any(|c| matches!(c, 'a' | 'b' | 'c' | 'd' | 'S' | 'D'))
    {
        return Some((AsmConstraint::Mem, is_rw));
    }
    let has_reg = has_general || body.contains('m');
    // A specific-register letter (possibly combined with `i` as in `ci`: the
    // value takes that register, or an immediate). Only an input can be an
    // immediate.
    if !has_general && let Some(reg) = body.chars().find_map(fixed) {
        if let Some(imm) = imm_letter.filter(|_| !is_output) {
            return Some((
                AsmConstraint::RegOrImm {
                    reg: Some(reg),
                    imm,
                },
                is_rw,
            ));
        }
        return Some((AsmConstraint::Fixed(reg), is_rw));
    }
    // A SIMD/FP-register value: AArch64 `w`, `x` (v0-v15) or `y` (v0-v7), or
    // x86 `x` (an XMM register) or `Yz` (xmm0). None collides with the
    // register, immediate and memory classes handled above; the backend
    // emitter reads the constraint to pick the v-register or xmm file.
    if !has_general
        && (body.contains('w')
            || body.contains('x')
            || (!is_x86 && body.contains('y'))
            || (is_x86 && body == "Yz"))
    {
        return Some((AsmConstraint::Fp, is_rw));
    }
    if has_reg {
        if let Some(imm) = imm_letter.filter(|_| has_general && !is_output) {
            return Some((AsmConstraint::RegOrImm { reg: None, imm }, is_rw));
        }
        return Some((AsmConstraint::Reg, is_rw));
    }
    if has_imm && !is_output {
        return Some((AsmConstraint::Imm, is_rw));
    }
    None
}

/// The diagnostic for a constraint [`parse_asm_constraint`] refuses.
pub fn asm_constraint_error(cstr: &str, is_output: bool, n_outputs: usize) -> String {
    match matching_index(cstr) {
        Some(_) if !is_output => match n_outputs.checked_sub(1) {
            Some(last) => alloc::format!(
                "inline asm: matching constraint `{cstr}` names no output: the last is {last}"
            ),
            None => alloc::format!(
                "inline asm: matching constraint `{cstr}` in a statement with no outputs"
            ),
        },
        _ => alloc::format!("inline asm: unsupported constraint `{cstr}`"),
    }
}

/// The register class an operand with `constraint` takes: a matching input
/// takes the class of the output it names.
pub fn asm_constraint_class(operands: &[AsmOperand], constraint: AsmConstraint) -> AsmConstraint {
    match constraint {
        AsmConstraint::Match(n) => operands
            .get(n as usize)
            .map_or(constraint, |o| o.constraint),
        c => c,
    }
}

/// What the operand rules read of an operand's type.
#[derive(Clone, Copy, Debug)]
pub struct AsmOperandType {
    pub size: u64,
    /// A floating scalar.
    pub floating: bool,
    /// An integer, pointer or floating scalar.
    pub scalar: bool,
    pub vector: bool,
}

/// An operand's access width for its register class `class`, and whether an
/// x86 `x` operand is a floating scalar passed by value, or the diagnostic
/// for a type the class cannot take.
pub fn asm_operand_width(
    target: Target,
    cstr: &str,
    class: AsmConstraint,
    ty: AsmOperandType,
) -> Result<(u8, bool), (Code, String)> {
    let aarch64 = target.is_aarch64();
    let fp = matches!(class, AsmConstraint::Fp);
    // A SIMD (`w`/`x`) operand records its full size so the emitter can tell
    // a vector from a scalar double; other operands live in 8-byte registers
    // and cap there.
    let width = ty.size.min(if fp { 64 } else { 8 }) as u8;
    // A value wider than a general register needs a register pair, which no
    // constraint here models; a single register would carry only part of the
    // value. Memory, SIMD, and immediate operands have defined handling for
    // wider values and stay accepted.
    if ty.size > 8
        && !matches!(
            class,
            AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Fp | AsmConstraint::Imm
        )
    {
        let size = ty.size;
        return Err((
            Code::ASM_SYNTAX,
            alloc::format!(
                "inline asm: {size}-byte operand for constraint `{cstr}` exceeds a general \
                 register; use a memory operand or split the value"
            ),
        ));
    }
    // An x86 `x` operand is a vector of 16, 32, or 64 bytes, moved whole, or a
    // `float` / `double` in the low lane, as the SysV ABI passes one. An AArch64 `w`
    // operand is a scalar of up to 8 bytes, floating or integer, or an 8- or
    // 16-byte vector.
    let scalar_fp = fp && !aarch64 && ty.floating;
    if fp && aarch64 && !(ty.scalar && ty.size <= 8 || ty.vector && matches!(ty.size, 8 | 16)) {
        return Err((
            Code::UNSUPPORTED,
            alloc::format!(
                "inline asm: a `{cstr}` operand is a scalar of up to 8 bytes or an 8- or 16-byte \
                 vector"
            ),
        ));
    }
    let vector = ty.size == 16 || ty.vector && matches!(ty.size, 32 | 64);
    if fp && !aarch64 && !vector && !scalar_fp {
        return Err((
            Code::UNSUPPORTED,
            String::from(
                "inline asm: an `x` operand is a vector of 16, 32, or 64 bytes, a `float`, or a \
                 `double`",
            ),
        ));
    }
    Ok((width, scalar_fp))
}

/// A range-restricted immediate constraint admits only an integer constant
/// within its range. The constraint resolved to a pure immediate, so there is
/// no register alternative to fall back on: a non-constant (`value` `None`)
/// or out-of-range operand cannot be satisfied. The letters and their ranges
/// are target-specific.
pub fn check_asm_immediate(cstr: &str, is_x86: bool, value: Option<i64>) -> Result<(), String> {
    let body = cstr.trim_start_matches(['=', '+', '&', '%']);
    let letter = if is_x86 {
        x86_imm_constraint_letter(body)
    } else {
        aarch64_imm_constraint_letter(body)
    };
    let Some(letter) = letter else {
        return Ok(());
    };
    let accepts = |v| {
        if is_x86 {
            x86_imm_constraint_accepts(letter, v)
        } else {
            aarch64_imm_constraint_accepts(letter, v)
        }
    };
    if value.is_some_and(accepts) {
        return Ok(());
    }
    let range = if is_x86 {
        x86_imm_constraint_range_text(letter)
    } else {
        aarch64_imm_constraint_range_text(letter)
    };
    Err(match value {
        Some(v) => alloc::format!(
            "inline asm: value {v} out of range for constraint `{letter}` (expected {range})"
        ),
        None => alloc::format!(
            "inline asm: constraint `{letter}` requires an integer constant (expected {range})"
        ),
    })
}

/// An `&` output: the template writes it before it has read every input.
pub fn asm_early_clobber(cstr: &str) -> bool {
    cstr.chars()
        .take_while(|c| matches!(c, '=' | '+' | '&' | '%'))
        .any(|c| c == '&')
}

/// The registers an operand of constraint `cstr` may take, as
/// [`AsmOperand::regs`] holds them: AArch64 `x` / `y` v0-v15 / v0-v7, x86
/// `Yz` xmm0 and `Q` a, b, c, and d; 0 for any, as `w` beside the AArch64
/// classes takes, and `r` beside `Q`.
pub fn asm_register_mask(target: Target, constraint: AsmConstraint, cstr: &str) -> u32 {
    match constraint {
        AsmConstraint::Reg | AsmConstraint::RegOrImm { reg: None, .. }
            if !target.is_aarch64() && cstr.contains('Q') && !cstr.contains(['r', 'q', 'g']) =>
        {
            X86_ABCD
        }
        AsmConstraint::Fp if !target.is_aarch64() => u32::from(cstr.contains("Yz")),
        AsmConstraint::Fp if !cstr.contains('w') => {
            if cstr.contains('x') {
                0xffff
            } else {
                0xff
            }
        }
        _ => 0,
    }
}

/// The registers and memory a clobber list names.
#[derive(Clone, Copy, Debug, Default)]
pub struct AsmClobbers {
    pub regs: u32,
    pub fp_regs: u32,
    pub memory: bool,
}

impl AsmClobbers {
    /// Add one clobber string: a register after one `%` or `#`, or `cc` /
    /// `memory` after one `%`; `cc` needs nothing, no flags outlive the
    /// statement.
    pub fn add(&mut self, target: Target, cstr: &str) -> Result<(), String> {
        let (sigil, name) = match cstr.as_bytes().first() {
            Some(&c @ (b'%' | b'#')) => (Some(c), &cstr[1..]),
            _ => (None, cstr),
        };
        if name == "memory" && sigil != Some(b'#') {
            self.memory = true;
        } else if name != "cc" || sigil == Some(b'#') {
            let Some((gpr, fpr)) = crate::badc_codegen::clobber_registers(target, name) else {
                return Err(alloc::format!(
                    "inline asm: unknown register name `{cstr}` in the clobber list"
                ));
            };
            self.regs |= gpr;
            self.fp_regs |= fpr;
        }
        Ok(())
    }
}

/// rax, rcx, rdx, and rbx, the second byte of which has a name.
pub const X86_ABCD: u32 = 0b1111;

/// One of the registers `allowed` for an input for which no other one is free, out of `late`:
/// those that the template overwrites only after it has read its inputs and that no operand has.
/// The last ones come first, as templates name the first ones.
pub(crate) fn take_late_register(operand: &AsmOperand, late: &mut u32, allowed: u32) -> Option<u8> {
    let free = *late & allowed;
    if operand.is_output || free == 0 {
        return None;
    }
    let r = free.ilog2() as u8;
    *late &= !(1 << r);
    Some(r)
}

/// Give each `Fp` operand a SIMD register of `file` that its
/// [`AsmOperand::regs`] admits and `used` leaves free, the most restricted
/// operands first; `file` is the registers the backend gives operands. An
/// input can have one of `late` ([`take_late_register`]).
pub(crate) fn assign_fp_operands(
    operands: &[AsmOperand],
    used: &mut [bool; 32],
    file: u32,
    mut late: u32,
    assigned: &mut [Option<u8>],
) -> Result<(), String> {
    let allowed = |i: usize| match operands[i].regs {
        0 => file,
        m => m,
    };
    let mut fp_ops: Vec<usize> = (0..operands.len())
        .filter(|&i| matches!(operands[i].constraint, AsmConstraint::Fp))
        .collect();
    fp_ops.sort_by_key(|&i| allowed(i).count_ones());
    for i in fp_ops {
        let free = |r: &u8| allowed(i) & file & (1 << r) != 0 && !used[*r as usize];
        let found = (0..32u8).find(free);
        let shared = || take_late_register(&operands[i], &mut late, allowed(i) & file);
        let Some(r) = found.or_else(shared) else {
            let named = operands[i].regs.count_ones() == 1;
            return Err(match operands[i].regs.trailing_zeros() {
                r if named && file & (1 << r) == 0 => {
                    alloc::format!("inline asm: SIMD register {r} cannot hold an operand")
                }
                r if named => alloc::format!(
                    "inline asm: SIMD register {r} is clobbered or holds another operand"
                ),
                _ => String::from("inline asm: out of SIMD registers for operands"),
            });
        };
        used[r as usize] = true;
        late &= !(1 << r);
        assigned[i] = Some(r);
    }
    Ok(())
}

/// Two outputs bound to one fixed register leave two values in it, which is
/// refused; an input and an output may share one as a tied pair, the
/// register carrying the input value in and the output value out.
pub fn check_fixed_outputs(operands: &[AsmOperand]) -> Result<(), &'static str> {
    for (i, a) in operands.iter().enumerate() {
        let Some(r) = fixed_register(a).filter(|_| a.is_output) else {
            continue;
        };
        if operands[..i]
            .iter()
            .any(|b| b.is_output && fixed_register(b) == Some(r))
        {
            return Err("inline asm: two outputs bound to one fixed register");
        }
    }
    Ok(())
}

fn fixed_register(op: &AsmOperand) -> Option<u8> {
    match op.constraint {
        AsmConstraint::Fixed(r) | AsmConstraint::RegOrImm { reg: Some(r), .. } => Some(r),
        _ => None,
    }
}

/// The registers the operands pin by a fixed-register letter, which the
/// statement preserves like clobbered ones. A `Bound` operand is left out:
/// preserving the register the asm was asked to see and affect would defeat
/// the binding.
pub fn fixed_operand_registers(operands: &[AsmOperand]) -> u32 {
    operands
        .iter()
        .filter_map(fixed_register)
        .fold(0, |m, r| m | 1 << r)
}

/// Canonicalize named operand references: `%[name]` and `%<modifier>[name]`
/// (one modifier letter, e.g. `%c[x]` / `%w[x]`) become `%N` /
/// `%<modifier>N` with `N` the operand's position. `%l[label]` is the
/// `asm goto` label reference and is left as it is. `%{`, `%|`, and `%}` are the
/// characters themselves, which gcc otherwise reads as alternatives of dialects.
pub fn rewrite_named_operand_refs(
    template: &[u8],
    names: &[Option<String>],
) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::with_capacity(template.len());
    let mut i = 0usize;
    while i < template.len() {
        if template[i] != b'%' {
            out.push(template[i]);
            i += 1;
            continue;
        }
        if template.get(i + 1) == Some(&b'%') {
            out.extend_from_slice(&template[i..i + 2]);
            i += 2;
            continue;
        }
        if let Some(&c @ (b'{' | b'|' | b'}')) = template.get(i + 1) {
            out.push(c);
            i += 2;
            continue;
        }
        // `%[name]` or `%<modifier>[name]`; `%l[` is a goto label.
        let (modifier, bstart) = match template.get(i + 1) {
            Some(&b'[') => (None, i + 2),
            Some(&m)
                if m.is_ascii_alphabetic() && m != b'l' && template.get(i + 2) == Some(&b'[') =>
            {
                (Some(m), i + 3)
            }
            _ => {
                out.push(template[i]);
                i += 1;
                continue;
            }
        };
        let Some(len) = template[bstart..].iter().position(|&c| c == b']') else {
            return Err(String::from(
                "inline asm: unterminated `%[` operand reference",
            ));
        };
        let name = core::str::from_utf8(&template[bstart..bstart + len]).unwrap_or("");
        let Some(n) = names.iter().position(|o| o.as_deref() == Some(name)) else {
            return Err(alloc::format!("inline asm: `%[{name}]` names no operand"));
        };
        out.push(b'%');
        if let Some(m) = modifier {
            out.push(m);
        }
        out.extend_from_slice(alloc::format!("{n}").as_bytes());
        i = bstart + len + 1;
    }
    Ok(out)
}
