//! Code shape of the `tests/perf` hot paths at `-O`, on both ELF targets.
//!
//! Each source is a reduction of a loop from `fib.c`, `qsort.c`, `sieve.c`
//! or `munchausen.c`, and each test states the shape the emitted function
//! must have. A test whose shape is not produced yet is `#[ignore]`d under
//! a `TODO`; `cargo test -- --ignored perf_codegen` reproduces the defect.
//!
//! The checks decode the function's machine code: AArch64 by instruction
//! class masks, x86-64 through [`x64_insns`].

use super::codegen::{
    elf_func_value, function_bytes, function_words, optimized_function_full_pool,
};
use crate::Target;
use crate::badc_codegen::ssa::reg_alloc::with_default_registers;
use crate::badc_codegen::ssa::thread_state;
use std::collections::BTreeSet;

#[cfg(feature = "optimizer")]
mod aarch64_indexed;
#[cfg(all(badc_aarch64, feature = "optimizer"))]
mod aarch64_reuse;
#[cfg(feature = "optimizer")]
mod bulk_copy;
#[cfg(feature = "optimizer")]
mod countdown;
#[cfg(feature = "optimizer")]
mod jam;
#[cfg(feature = "optimizer")]
mod loop_conditions;
#[cfg(all(badc_x86_64, feature = "optimizer"))]
mod x64_vec_addr;

#[cfg(feature = "optimizer")]
const LOOP_REUSE: &str = include_str!("../../../tests/fixtures/c/vectorize_loop_reuse.c");

/// The relocatable object of `src` at `-O` or `-O0`, over the full register
/// pool so the pressure caps do not move registers.
pub(super) fn object_at(src: &str, target: Target, optimize: bool) -> Vec<u8> {
    object_with(src, target, optimize, (usize::MAX, usize::MAX), false)
}

/// The `-O` object of `src` over integer / FP banks capped to `caps`.
pub(super) fn object_with_pool(src: &str, target: Target, caps: (usize, usize)) -> Vec<u8> {
    object_with(src, target, true, caps, false)
}

fn object_with(
    src: &str,
    target: Target,
    optimize: bool,
    caps: (usize, usize),
    wrapv: bool,
) -> Vec<u8> {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(optimize)
            .with_wrapv(wrapv),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
    let level = if optimize {
        NativeOptions::new().with_optimize()
    } else {
        NativeOptions::new()
    };
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..level
    };
    crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(caps.0, caps.1, || {
        emit_native_with_options(&program, target, opts)
    })
    .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"))
}

/// [`object_with_pool`] with the loops left scalar.
#[cfg(feature = "optimizer")]
fn scalar_object(src: &str, target: Target, caps: (usize, usize)) -> Vec<u8> {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let options = CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::with_options(src.to_string(), target, options.with_optimize(true))
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        vectorize_loops: false,
        ..NativeOptions::new().with_optimize()
    };
    crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(caps.0, caps.1, || {
        emit_native_with_options(&program, target, opts)
    })
    .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"))
}

/// The `-O` object of `src` under the `-ffixed-` reservations `names`.
fn object_fixed(src: &str, target: Target, names: &[&str]) -> Vec<u8> {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let mut fixed = crate::FixedRegs::NONE;
    for name in names {
        fixed.insert(crate::fixed_register(target, name).unwrap_or_else(|e| panic!("{e}")));
    }
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        fixed_regs: fixed,
        ..NativeOptions::new().with_optimize()
    };
    crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
        emit_native_with_options(&program, target, opts)
    })
    .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"))
}

pub(super) fn a64_at(src: &str, name: &str, optimize: bool) -> Vec<u32> {
    function_words(&object_at(src, Target::LinuxAarch64, optimize), name)
}

pub(super) fn x64_at(src: &str, name: &str, optimize: bool) -> Vec<X64Insn> {
    x64_insns(&function_bytes(
        &object_at(src, Target::LinuxX64, optimize),
        name,
    ))
}

fn a64(src: &str, name: &str) -> Vec<u32> {
    a64_at(src, name, true)
}

fn x64(src: &str, name: &str) -> Vec<X64Insn> {
    x64_at(src, name, true)
}

/// [`a64`] and [`x64`] under `-fwrapv`.
fn a64_wrapv(src: &str, name: &str) -> Vec<u32> {
    let caps = (usize::MAX, usize::MAX);
    function_words(
        &object_with(src, Target::LinuxAarch64, true, caps, true),
        name,
    )
}

fn x64_wrapv(src: &str, name: &str) -> Vec<X64Insn> {
    let caps = (usize::MAX, usize::MAX);
    x64_insns(&function_bytes(
        &object_with(src, Target::LinuxX64, true, caps, true),
        name,
    ))
}

/// One decoded x86-64 instruction. `op` is the opcode with `0x0F00` set for
/// the two-byte map and `0x3800` / `0x3A00` for the three-byte ones; `imm`
/// is the sign-extended immediate or displacement of a relative branch, and
/// `disp` the sign-extended displacement of a memory operand.
#[derive(Debug, Clone, Copy)]
pub(super) struct X64Insn {
    pub(super) at: usize,
    pub(super) len: usize,
    pub(super) rex: u8,
    pub(super) op: u16,
    pub(super) modrm: Option<u8>,
    pub(super) sib: Option<u8>,
    pub(super) imm: i64,
    pub(super) disp: i64,
    /// A VEX-encoded instruction (C4 / C5 prefix).
    pub(super) vex: bool,
    /// Its VEX.L: a 256-bit operation.
    pub(super) l256: bool,
}

impl X64Insn {
    pub(super) fn is_jmp(&self) -> bool {
        matches!(self.op, 0xEB | 0xE9)
    }
    pub(super) fn is_jcc(&self) -> bool {
        matches!(self.op, 0x70..=0x7F | 0x0F80..=0x0F8F)
    }
    pub(super) fn target(&self) -> usize {
        (self.at as i64 + self.len as i64 + self.imm) as usize
    }
    /// ModRM `mod == 3`: both operands are registers.
    pub(super) fn reg_form(&self) -> bool {
        self.modrm.is_some_and(|m| m >> 6 == 3)
    }
    /// The base register of a memory operand, REX-extended; `None` for a
    /// register form and for the RIP-relative and absolute forms.
    pub(super) fn mem_base(&self) -> Option<u8> {
        let m = self.modrm?;
        let (md, rm) = (m >> 6, m & 7);
        let base = match (md, rm, self.sib) {
            (3, _, _) => return None,
            (0, 5, _) => return None,
            (_, 4, Some(s)) if md == 0 && s & 7 == 5 => return None,
            (_, 4, Some(s)) => s & 7,
            _ => rm,
        };
        Some(base | ((self.rex & 1) << 3))
    }
    pub(super) fn rex_w(&self) -> bool {
        self.rex & 8 != 0
    }
    /// The ModRM `reg` and `rm` register numbers, REX-extended.
    pub(super) fn regs(&self) -> (u8, u8) {
        let m = self.modrm.unwrap_or(0);
        (
            ((m >> 3) & 7) | ((self.rex & 4) << 1),
            (m & 7) | ((self.rex & 1) << 3),
        )
    }
    /// `movslq r32, r64` between registers.
    pub(super) fn is_movsxd_rr(&self) -> bool {
        self.op == 0x63 && self.rex_w() && self.reg_form()
    }
}

/// Instruction boundaries of `code`, for the integer and scalar-SSE subset
/// the backend emits. An opcode outside the subset panics rather than
/// desynchronizing the walk.
pub(super) fn x64_insns(code: &[u8]) -> Vec<X64Insn> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let at = i;
        let mut op16 = false;
        while matches!(
            code[i],
            0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3 | 0x2E | 0x36 | 0x3E | 0x26 | 0x64 | 0x65
        ) {
            op16 |= code[i] == 0x66;
            i += 1;
        }
        let mut rex = 0;
        if code[i] & 0xF0 == 0x40 {
            rex = code[i];
            i += 1;
        }
        let mut op = u16::from(code[i]);
        i += 1;
        let vex = matches!(op, 0xC4 | 0xC5);
        let mut l256 = false;
        if op == 0x0F {
            op = 0x0F00 | u16::from(code[i]);
            i += 1;
            if matches!(op, 0x0F38 | 0x0F3A) {
                op = (op & 0xFF) << 8 | u16::from(code[i]);
                i += 1;
            }
        } else if matches!(op, 0xC4 | 0xC5) {
            // VEX: the inverted R / X / B and W fold into `rex`, the map
            // selects the opcode page as the escape bytes do.
            let (rxb, map, w) = if op == 0xC4 {
                let (b1, b2) = (code[i], code[i + 1]);
                i += 2;
                l256 = b2 & 4 != 0;
                (!b1 >> 5, b1 & 0x1F, b2 >> 7)
            } else {
                i += 1;
                l256 = code[i - 1] & 4 != 0;
                ((!code[i - 1] >> 5) & 4, 1, 0)
            };
            rex = 0x40 | (w << 3) | (rxb & 7);
            let page = match map {
                1 => 0x0F00,
                2 => 0x3800,
                3 => 0x3A00,
                _ => panic!("VEX map {map} at {at:#x}: {code:02x?}"),
            };
            op = page | u16::from(code[i]);
            i += 1;
        }
        let wide = if op16 { 2 } else { 4 };
        // (has ModRM, immediate bytes); 0xF6 / 0xF7 add theirs below.
        let (has_modrm, mut imm_len) = match op {
            0x00..=0x3F => match op & 7 {
                0..=3 => (true, 0),
                4 => (false, 1),
                5 => (false, wide),
                _ => panic!("x86-64 opcode {op:#x} at {at:#x}: {code:02x?}"),
            },
            0x50..=0x5F | 0x90..=0x99 | 0xC3 | 0xC9 | 0xCC | 0xF4 => (false, 0),
            // 0xD8..0xDF: the x87 escapes, ModRM in both the memory and
            // the register form, never an immediate.
            0x63
            | 0x84..=0x8B
            | 0x8D
            | 0x8F
            | 0xD0..=0xD3
            | 0xD8..=0xDF
            | 0xF6
            | 0xF7
            | 0xFE
            | 0xFF => (true, 0),
            0x68 | 0xA9 | 0xE8 | 0xE9 => (false, 4),
            0x6A | 0x70..=0x7F | 0xA8 | 0xB0..=0xB7 | 0xEB => (false, 1),
            0x69 | 0x81 | 0xC7 => (true, wide),
            0x6B | 0x80 | 0x83 | 0xC0 | 0xC1 | 0xC6 => (true, 1),
            0xB8..=0xBF => (false, if rex & 8 != 0 { 8 } else { wide }),
            0xC2 => (false, 2),
            0x0F05 | 0x0F0B | 0x0F31 | 0x0F77 | 0x0FA2 | 0x0FC8..=0x0FCF => (false, 0),
            0x3800..=0x38FF => (true, 0),
            0x3A00..=0x3AFF => (true, 1),
            0x0F80..=0x0F8F => (false, 4),
            0x0F70..=0x0F73 | 0x0FA4 | 0x0FAC | 0x0FBA | 0x0FC2 | 0x0FC4..=0x0FC6 => (true, 1),
            0x0F01
            | 0x0F10..=0x0F17
            | 0x0F1E
            | 0x0F1F
            | 0x0F28..=0x0F2F
            | 0x0F40..=0x0F6F
            | 0x0F74..=0x0F76
            | 0x0F7E
            | 0x0F7F
            | 0x0F90..=0x0F9F
            | 0x0FA3
            | 0x0FAB
            | 0x0FAE
            | 0x0FAF
            | 0x0FB0
            | 0x0FB1
            | 0x0FB6..=0x0FB8
            | 0x0FBC..=0x0FBF
            | 0x0FC0
            | 0x0FC1
            | 0x0FD0..=0x0FFE => (true, 0),
            _ => panic!("x86-64 opcode {op:#x} at {at:#x}: {code:02x?}"),
        };
        let (mut modrm, mut sib, mut disp) = (None, None, 0i64);
        if has_modrm {
            let m = code[i];
            i += 1;
            modrm = Some(m);
            let (md, rm) = (m >> 6, m & 7);
            if md != 3 && rm == 4 {
                sib = Some(code[i]);
                i += 1;
            }
            let disp_len = match md {
                0 if rm == 5 || sib.is_some_and(|s| s & 7 == 5) => 4,
                1 => 1,
                2 => 4,
                _ => 0,
            };
            disp = match disp_len {
                1 => i64::from(code[i] as i8),
                4 => i64::from(i32::from_le_bytes(code[i..i + 4].try_into().unwrap())),
                _ => 0,
            };
            i += disp_len;
            // `test r/m, imm` is the /0 and /1 rows of the 0xF6 / 0xF7 groups.
            if (m >> 3) & 7 < 2 {
                imm_len += match op {
                    0xF6 => 1,
                    0xF7 => wide,
                    _ => 0,
                };
            }
        }
        let mut raw = [0u8; 8];
        raw[..imm_len].copy_from_slice(&code[i..i + imm_len]);
        let shift = 64 - 8 * imm_len as u32;
        let imm = if imm_len == 0 {
            0
        } else {
            (i64::from_le_bytes(raw) << shift) >> shift
        };
        i += imm_len;
        out.push(X64Insn {
            at,
            len: i - at,
            rex,
            op,
            modrm,
            sib,
            imm,
            disp,
            vex,
            l256,
        });
    }
    assert_eq!(i, code.len(), "x86-64 walk overran the function");
    out
}

/// The decoder's lengths over one instruction of each operand layout.
#[test]
fn x64_walk_finds_instruction_boundaries() {
    let code: &[u8] = &[
        0x55, // push rbp
        0x48, 0x89, 0xE5, // mov rbp, rsp
        0x48, 0x81, 0xEC, 0x10, 0x00, 0x00, 0x00, // sub rsp, 0x10
        0x48, 0x63, 0xD0, // movsxd rdx, eax
        0x48, 0x8D, 0x34, 0x17, // lea rsi, [rdi + rdx]
        0x48, 0x0F, 0xBE, 0x36, // movsx rsi, byte [rsi]
        0x4C, 0x89, 0x64, 0x24, 0x08, // mov [rsp + 8], r12
        0x48, 0x8B, 0x05, 0x00, 0x00, 0x00, 0x00, // mov rax, [rip + 0]
        0x41, 0xF6, 0xC0, 0x01, // test r8b, 1
        0x48, 0xF7, 0xD8, // neg rax
        0x49, 0xBA, 1, 2, 3, 4, 5, 6, 7, 8, // movabs r10, imm64
        0x66, 0x81, 0xC1, 0x34, 0x12, // add cx, 0x1234
        0x66, 0x0F, 0x3A, 0x0B, 0xC0, 0x09, // roundsd xmm0, xmm0, 9
        0xC4, 0xC2, 0x89, 0xB9, 0xC7, // vfmadd231sd xmm0, xmm14, xmm15
        0x75, 0x05, // jne +5
        0x0F, 0x8C, 0xFB, 0xFF, 0xFF, 0xFF, // jl -5
        0xEB, 0xFC, // jmp -4
        0xC9, // leave
        0xC3, // ret
    ];
    let lens: Vec<usize> = x64_insns(code).iter().map(|i| i.len).collect();
    assert_eq!(
        lens,
        [1, 3, 7, 3, 4, 4, 5, 7, 4, 3, 10, 5, 6, 5, 2, 6, 2, 1, 1]
    );
    let insns = x64_insns(code);
    assert_eq!(insns[12].op, 0x3A0B);
    assert_eq!((insns[13].op, insns[13].regs()), (0x38B9, (0, 15)));
    // `lea rsi, [rdi + rdx]` has base rdi and no displacement; `mov
    // [rsp + 8], r12` base rsp and 8; the RIP-relative load has no base.
    assert_eq!((insns[4].mem_base(), insns[4].disp), (Some(7), 0));
    assert_eq!((insns[6].mem_base(), insns[6].disp), (Some(4), 8));
    assert_eq!(insns[7].mem_base(), None);
    assert_eq!(insns[14].target(), insns[14].at + 2 + 5);
    assert_eq!(insns[16].target(), insns[16].at - 2);
}

fn sext(v: u32, bits: u32) -> i64 {
    i64::from(((v << (32 - bits)) as i32) >> (32 - bits))
}

/// `(target word index, unconditional)` of a direct branch at word `i`.
pub(super) fn a64_branch(w: u32, i: usize) -> Option<(i64, bool)> {
    let at = i as i64;
    if w & 0xFC00_0000 == 0x1400_0000 {
        Some((at + sext(w & 0x03FF_FFFF, 26), true))
    } else if w & 0xFF00_0010 == 0x5400_0000 || w & 0x7E00_0000 == 0x3400_0000 {
        Some((at + sext((w >> 5) & 0x7_FFFF, 19), false))
    } else if w & 0x7E00_0000 == 0x3600_0000 {
        Some((at + sext((w >> 5) & 0x3FFF, 14), false))
    } else {
        None
    }
}

/// `sxtw xd, wn`.
fn a64_is_sxtw(w: u32) -> bool {
    w & 0xFFFF_FC00 == 0x9340_7C00
}

/// `cset`: CSINC with both sources the zero register.
fn a64_is_cset(w: u32) -> bool {
    w & 0x7FFF_0FE0 == 0x1A9F_07E0
}

/// `sxtw`, or an access that sign-extends its index word.
fn a64_extends_word(w: u32) -> bool {
    a64_is_sxtw(w) || a64_reg_offset(w).is_some_and(|(option, _)| option == A64_SXTW)
}

/// The shapes a test misses, so one run reports both targets.
#[derive(Default)]
pub(super) struct Misses(Vec<String>);

impl Misses {
    pub(super) fn expect(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.0.push(what());
        }
    }
    pub(super) fn finish(self) {
        assert!(self.0.is_empty(), "\n{}", self.0.join("\n"));
    }
}

/// A contracted `a * b + c` is one fused operation, also under
/// `FENV_ACCESS` on, where a multiply left behind unread would still run and
/// raise the flags of a rounding the expression no longer has.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_contraction_leaves_no_multiply_under_fenv_access() {
    const SRC: &str = "#pragma STDC FENV_ACCESS ON\n\
        double fused(double a, double b, double c) { return a * b + c; }\n";
    let insns = x64(SRC, "fused");
    // `mulsd` / `vmulsd`, and a VEX `vfmadd`/`vfmsub` (0F38 map, 0x98-0xBF).
    assert!(!insns.iter().any(|i| i.op == 0x0F59), "{insns:x?}");
    assert!(
        insns
            .iter()
            .any(|i| i.vex && (0x3898..=0x38BF).contains(&i.op)),
        "{insns:x?}"
    );
    let ws = a64(SRC, "fused");
    // FMUL and FMADD, double precision.
    assert!(
        !ws.iter().any(|&w| w & 0xFFE0_FC00 == 0x1E60_0800),
        "{ws:08x?}"
    );
    assert!(
        ws.iter().any(|&w| w & 0xFFE0_8000 == 0x1F40_0000),
        "{ws:08x?}"
    );
}

/// Floating arithmetic of a loop's invariants and the conversion of an
/// invariant `long` run once ahead of the loop with `FENV_ACCESS` off, the
/// default; under the pragma they stay where the program performs them,
/// a quotient of constants is not evaluated at translation time, and a
/// quotient nothing reads is still performed (C17 7.6.1p2, F.8.4, F.9.1).
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn floating_invariants_move_unless_fenv_access_is_on() {
    const SRC: &str = "void f(double *a, const double *b, double x, double y, int n)\n\
        { for (int i = 0; i < n; i++) a[i] = b[i] * (x * y); }\n\
        void g(double *a, const double *b, long k, int n)\n\
        { for (int i = 0; i < n; i++) a[i] = b[i] + (double)k; }\n\
        double third(void) { double a = 1.0, b = 3.0; return a / b; }\n\
        void unread(double x) { double q = x / 0.0; (void)q; }\n\
        #pragma STDC FENV_ACCESS ON\n\
        void f_on(double *a, const double *b, double x, double y, int n)\n\
        { for (int i = 0; i < n; i++) a[i] = b[i] * (x * y); }\n\
        void g_on(double *a, const double *b, long k, int n)\n\
        { for (int i = 0; i < n; i++) a[i] = b[i] + (double)k; }\n\
        double third_on(void) { double a = 1.0, b = 3.0; return a / b; }\n\
        void unread_on(double x) { double q = x / 0.0; (void)q; }\n";
    let mut m = Misses::default();
    let x_obj = object_at(SRC, Target::LinuxX64, true);
    // Scalar `mulsd` / `vmulsd` (`0xF2` / `VEX.pp == 3`, distinct from packed
    // `vmulpd` `VEX.pp == 1` in vectorized loops), `cvtsi2sd`, `divsd` / `vdivsd`.
    let x_scalar_mul = |bytes: &[u8], i: &X64Insn| {
        i.op == 0x0F59
            && i.reg_form()
            && if i.vex {
                let pp = if bytes[i.at] == 0xC5 {
                    bytes[i.at + 1] & 3
                } else {
                    bytes[i.at + 2] & 3
                };
                pp == 3
            } else {
                bytes[i.at] == 0xF2
            }
    };
    let x_cvt = |i: &X64Insn| i.op == 0x0F2A;
    let x_div = |i: &X64Insn| i.op == 0x0F5E;
    // FMUL of the two parameters `d0 * d1`, SCVTF from a 64-bit register and
    // FDIV, double precision.
    let a_mul =
        |w: u32| w & 0xFFE0_FC00 == 0x1E60_0800 && (w >> 5) & 31 == 0 && (w >> 16) & 31 == 1;
    let a_cvt = |w: u32| w & 0xFFFF_FC00 == 0x9E62_0000;
    let a_div = |w: u32| w & 0xFFE0_FC00 == 0x1E60_1800;
    for (suffix, on) in [("", false), ("_on", true)] {
        let f = format!("f{suffix}");
        let f_bytes = function_bytes(&x_obj, &f);
        let insns = x64_insns(&f_bytes);
        m.expect(
            x64_in_loop(&insns, |i| x_scalar_mul(&f_bytes, i)) == on,
            || format!("x86-64 {f}: {insns:x?}"),
        );
        let ws = a64(SRC, &f);
        m.expect(a64_in_loop(&ws, a_mul) == on, || {
            format!("aarch64 {f}: {ws:08x?}")
        });
        let g = format!("g{suffix}");
        let insns = x64(SRC, &g);
        m.expect(x64_in_loop(&insns, x_cvt) == on, || {
            format!("x86-64 {g}: {insns:x?}")
        });
        let ws = a64(SRC, &g);
        m.expect(a64_in_loop(&ws, a_cvt) == on, || {
            format!("aarch64 {g}: {ws:08x?}")
        });
        for name in [format!("third{suffix}"), format!("unread{suffix}")] {
            let insns = x64(SRC, &name);
            m.expect(insns.iter().any(x_div) == on, || {
                format!("x86-64 {name}: {insns:x?}")
            });
            let ws = a64(SRC, &name);
            m.expect(ws.iter().any(|&w| a_div(w)) == on, || {
                format!("aarch64 {name}: {ws:08x?}")
            });
        }
    }
    m.finish();
}

/// A square root only defines its result, so that two equal ones are computed
/// once, one of a value that a loop leaves alone ahead of the loop, and one that
/// nothing reads not at all. Under `FENV_ACCESS` on it is an operation on the
/// environment, and each stays (C17 7.6.1p2, F.10.4.5).
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_square_root_is_an_expression() {
    const BODIES: &str = "double twice(double x, double y)\n\
        { return __builtin_sqrt(x + y) * __builtin_sqrt(x + y); }\n\
        double unread(double x) { double q = __builtin_sqrt(x); (void)q; return x; }\n\
        void scale(double *a, double x, int n)\n\
        { for (int i = 0; i < n; i++) a[i] *= __builtin_sqrt(x); }\n";
    let on = format!("#pragma STDC FENV_ACCESS ON\n{BODIES}");
    let mut m = Misses::default();
    let x_root = |i: &X64Insn| i.op == 0x0F51;
    // FSQRT of a double.
    let a_root = |w: u32| w & 0xFFFF_FC00 == 0x1E61_C000;
    for (src, counts) in [(BODIES, [1, 0]), (on.as_str(), [2, 1])] {
        for (name, count) in ["twice", "unread"].into_iter().zip(counts) {
            let insns = x64(src, name);
            m.expect(insns.iter().filter(|i| x_root(i)).count() == count, || {
                format!("x86-64 {name}, {count}: {insns:x?}")
            });
            let ws = a64(src, name);
            m.expect(ws.iter().filter(|&&w| a_root(w)).count() == count, || {
                format!("aarch64 {name}, {count}: {ws:08x?}")
            });
        }
        let insns = x64(src, "scale");
        m.expect(x64_in_loop(&insns, x_root) == (src != BODIES), || {
            format!("x86-64 scale: {insns:x?}")
        });
        let ws = a64(src, "scale");
        m.expect(a64_in_loop(&ws, a_root) == (src != BODIES), || {
            format!("aarch64 scale: {ws:08x?}")
        });
    }
    m.finish();
}

/// A call of `sqrt` is the instruction where the argument is not less than zero, the domain error of
/// the function (C17 7.12.7.5p2), as is one of `fabs`, which has no error.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_root_of_a_number_that_is_not_negative_is_no_call() {
    const SRC: &str = "double sqrt(double), fabs(double); float sqrtf(float);\n\
        double length(double x, double y) { return sqrt(x * x + y * y); }\n\
        float widened(float x) { return sqrt(1 + (double)(x * x)); }\n\
        float narrow(float x, unsigned long n) { return sqrtf(x * x * (float)n); }\n\
        double norm(const double *a, int n) { double s = 0;\n\
        for (int i = 0; i < n; i++) { double x = a[i]; s += x * x; } return sqrt(s); }\n\
        double fourth(double x) { return sqrt(sqrt(fabs(x))); }\n\
        double any(double x) { return sqrt(x); }\n\
        double less(double x) { return sqrt(x * x - 1); }\n\
        double product(double x, double y) { return sqrt(x * y); }\n\
        double counted(long n) { return sqrt((double)n); }\n\
        double sum(const double *a, int n) { double s = 0;\n\
        for (int i = 0; i < n; i++) s += a[i]; return sqrt(s); }\n";
    let mut m = Misses::default();
    let functions = [
        ("length", 1),
        ("widened", 1),
        ("narrow", 1),
        ("norm", 1),
        ("fourth", 2),
        ("any", 0),
        ("less", 0),
        ("product", 0),
        ("counted", 0),
        ("sum", 0),
    ];
    for (name, roots) in functions {
        let insns = x64(SRC, name);
        let is_call = |i: &X64Insn| matches!(i.op, 0xE8 | 0xE9);
        let found = insns.iter().filter(|i| i.op == 0x0F51).count();
        m.expect(
            found == roots && insns.iter().any(is_call) == (roots == 0),
            || format!("x86-64 {name}, {roots}: {insns:x?}"),
        );
        let ws = a64(SRC, name);
        // BL, and FSQRT of a double or a float.
        let is_call = |w: u32| w >> 26 == 0x25 || w >> 26 == 0x05;
        let is_root = |w: u32| w & 0xFFBF_FC00 == 0x1E21_C000;
        let found = ws.iter().filter(|&&w| is_root(w)).count();
        m.expect(found == roots, || {
            format!("aarch64 {name}, {roots}: {ws:08x?}")
        });
        let calls = ws.last().is_some_and(|&w| is_call(w)) || ws.iter().any(|&w| w >> 26 == 0x25);
        m.expect(calls == (roots == 0), || {
            format!("aarch64 {name}: {ws:08x?}")
        });
    }
    m.finish();
}

/// Every direct branch lands on an instruction that is neither the next one
/// nor an unconditional branch.
pub(super) fn a64_branches_land_on_code(ws: &[u32]) -> bool {
    ws.iter().enumerate().all(|(i, &w)| {
        let Some((t, _)) = a64_branch(w, i) else {
            return true;
        };
        let lands_on_b = usize::try_from(t)
            .ok()
            .and_then(|t| ws.get(t))
            .is_some_and(|&tw| matches!(a64_branch(tw, 0), Some((_, true))));
        t != i as i64 + 1 && !lands_on_b
    })
}

pub(super) fn x64_branches_land_on_code(insns: &[X64Insn]) -> bool {
    insns.iter().filter(|i| i.is_jmp() || i.is_jcc()).all(|b| {
        let lands_on_jmp = insns.iter().any(|t| t.at == b.target() && t.is_jmp());
        b.target() != b.at + b.len && !lands_on_jmp
    })
}

/// `sieve.c`'s counting loop: the skip edge of the `if` is a split critical
/// edge whose phi moves the allocator coalesces away.
const COUNT_ZERO: &str = "long count_zero(const char *p, int n) {\n\
    long c = 0;\n\
    for (int i = 0; i < n; i++) { if (!p[i]) c++; }\n\
    return c;\n}\n";

/// `qsort.c`'s partition step: two nested scans and an `if` closing the body.
const STEP: &str = "void step(int *a, int i, int j, int pivot) {\n\
    while (i <= j) {\n\
        while (a[i] < pivot) i++;\n\
        while (a[j] > pivot) j--;\n\
        if (i <= j) { int t = a[i]; a[i] = a[j]; a[j] = t; i++; j--; }\n\
    }\n}\n";

/// `munchausen.c`'s driver: an inlined predicate with an early `return 0`
/// and a final comparison, both reaching the caller's `if`.
const TALLY: &str = "static _Bool same(int a, int b) {\n\
    int t = 0;\n\
    while (a > 0) { t += a % 10; if (t > b) return 0; a = a / 10; }\n\
    return t == b;\n}\n\
    long tally(int n) {\n\
    long c = 0;\n\
    for (int i = 0; i < n; i++) { if (same(i, i)) c++; }\n\
    return c;\n}\n";

/// A recursion with two calls that do not repeat.
const WALK: &str = "long walk(int n) {\n\
    if (n < 2) return (long)n;\n\
    return walk(n - 1) + walk(n / 2);\n}\n";

const SUM: &str = "long sum(const int *a, int n) {\n\
    long s = 0;\n\
    for (int i = 0; i < n; i++) s += a[i];\n\
    return s;\n}\n";

const SUM1000: &str = "long sum1000(const int *a) {\n\
    long s = 0;\n\
    for (int i = 0; i < 1000; i++) s += a[i];\n\
    return s;\n}\n";

const DIGITS: &str = "extern int table[10];\n\
    int digits(int n) {\n\
    int total = 0;\n\
    while (n > 0) { int digit = n % 10; total += table[digit]; n = n / 10; }\n\
    return total;\n}\n";

const CHAIN: &str = "unsigned chain(unsigned seed, int n) {\n\
    unsigned s = seed;\n\
    for (int i = 0; i < n; i++) s = s * 1103515245u + 12345u;\n\
    return s;\n}\n";

const MARK: &str = "void mark(char *p, int i, int n) {\n\
    for (int j = i * i; j < n; j += i) p[j] = 1;\n}\n";

const DROP: &str = "#include <stdlib.h>\nvoid drop(void *p) { free(p); }\n";

const MID: &str = "int mid(int lo, int hi) { return (lo + hi) / 2; }\n";

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn codeless_blocks_cost_no_branch() {
    let mut m = Misses::default();
    for (src, name) in [(COUNT_ZERO, "count_zero"), (STEP, "step"), (TALLY, "tally")] {
        let ws = a64(src, name);
        m.expect(a64_branches_land_on_code(&ws), || {
            format!("aarch64 {name}: a branch to a branch or to the next: {ws:08x?}")
        });
        let insns = x64(src, name);
        m.expect(x64_branches_land_on_code(&insns), || {
            format!("x86-64 {name}: a branch to a branch or to the next: {insns:x?}")
        });
    }
    m.finish();
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn counted_loop_is_entered_through_its_guard() {
    let mut m = Misses::default();
    let ws = a64(SUM, "sum");
    let first = ws.iter().enumerate().find_map(|(i, &w)| a64_branch(w, i));
    m.expect(matches!(first, Some((_, false))), || {
        format!("aarch64: the first branch is not the guard: {ws:08x?}")
    });
    let insns = x64(SUM, "sum");
    let first = insns.iter().find(|i| i.is_jmp() || i.is_jcc());
    m.expect(first.is_some_and(X64Insn::is_jcc), || {
        format!("x86-64: the first branch is not the guard: {insns:x?}")
    });
    m.finish();
}

/// Under `n >= 2` the decrement `n - 2` stays inside `int`, so only the
/// parameter's entry extension remains. The early return after the body
/// extends its own result.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn guarded_decrement_is_not_renormalized() {
    let mut m = Misses::default();
    let ws = a64(WALK, "walk");
    let body = ws
        .iter()
        .position(|&w| w == 0xD65F_03C0)
        .map_or(ws.len(), |r| r + 1);
    let n = ws[..body].iter().filter(|&&w| a64_is_sxtw(w)).count();
    m.expect(n <= 1, || format!("aarch64: {n} sxtw: {ws:08x?}"));
    let insns = x64(WALK, "walk");
    let body = insns
        .iter()
        .position(|i| i.op == 0xC3)
        .map_or(insns.len(), |r| r + 1);
    let n = insns[..body].iter().filter(|i| i.is_movsxd_rr()).count();
    m.expect(n <= 1, || format!("x86-64: {n} movslq: {insns:x?}"));
    m.finish();
}

/// `i` stays in `[0, 1000]`, so no use of it needs a sign extension.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn bounded_counter_is_not_renormalized() {
    let mut m = Misses::default();
    let ws = a64(SUM1000, "sum1000");
    m.expect(!ws.iter().any(|&w| a64_is_sxtw(w)), || {
        format!("aarch64: sxtw of the counter: {ws:08x?}")
    });
    let insns = x64(SUM1000, "sum1000");
    m.expect(!insns.iter().any(X64Insn::is_movsxd_rr), || {
        format!("x86-64: movslq of the counter: {insns:x?}")
    });
    m.finish();
}

/// Whether an instruction in the span of a backward branch satisfies `pred`.
fn a64_in_loop(ws: &[u32], pred: impl Fn(u32) -> bool) -> bool {
    ws.iter().enumerate().any(|(i, &w)| {
        matches!(a64_branch(w, i), Some((t, _)) if t >= 0 && t as usize <= i
            && ws[t as usize..=i].iter().any(|&x| pred(x)))
    })
}

pub(super) fn x64_in_loop(insns: &[X64Insn], pred: impl Fn(&X64Insn) -> bool) -> bool {
    insns
        .iter()
        .filter(|b| (b.is_jmp() || b.is_jcc()) && b.target() <= b.at)
        .any(|b| {
            insns
                .iter()
                .any(|i| i.at >= b.target() && i.at <= b.at && pred(i))
        })
}

/// Whether the control flow of `insns` has a cycle, which a backward branch
/// from a block placed past the return does not make.
pub(super) fn x64_has_cycle(insns: &[X64Insn]) -> bool {
    let index = |at: usize| insns.iter().position(|i| i.at == at);
    let successors = |k: usize| {
        let i = &insns[k];
        let next = (i.op != 0xC3 && !i.is_jmp())
            .then_some(k + 1)
            .filter(|&n| n < insns.len());
        let taken = (i.is_jmp() || i.is_jcc())
            .then(|| index(i.target()))
            .flatten();
        next.into_iter().chain(taken)
    };
    let (mut on_path, mut seen) = (vec![false; insns.len()], vec![false; insns.len()]);
    let mut stack = vec![(0usize, false)];
    while let Some((k, leaving)) = stack.pop() {
        if leaving {
            on_path[k] = false;
            continue;
        }
        if seen[k] {
            continue;
        }
        (seen[k], on_path[k]) = (true, true);
        stack.push((k, true));
        for n in successors(k) {
            if on_path[n] {
                return true;
            }
            if !seen[n] {
                stack.push((n, false));
            }
        }
    }
    false
}

/// `mov wd, wm`, the zero extension of a low word.
fn a64_is_mask(w: u32) -> bool {
    w & 0xFFE0_FFE0 == 0x2A00_03E0
}

/// `movl r32, r32`.
fn x64_is_mask(i: &X64Insn) -> bool {
    matches!(i.op, 0x89 | 0x8B) && !i.rex_w() && i.reg_form()
}

/// Counters no bound keeps inside `int`: a disequality, `i <= n`, a
/// variable step, a bound behind the step, and a variable second step.
const UNBOUNDED_COUNTERS: [&str; 6] = [
    "long f(const int *a, int n) { long s = 0; for (int i = 0; i != n; i++) s += a[i]; return s; }",
    "long f(const int *a, int n) { long s = 0; for (int i = 0; i <= n; i++) s += a[i]; return s; }",
    "long f(const int *a, int n, int k) { long s = 0; for (int i = 0; i < n; i += k) s += a[i]; return s; }",
    "long f(const int *a, int n) { long s = 0; for (int i = n; i > 0; i++) s += a[i]; return s; }",
    "long f(const int *a, int n) { long s = 0; for (int i = n; i < 0; i--) s += a[i]; return s; }",
    "long f(const int *a, int n, int k) { long s = 0; int i = 0;\n\
     while (i < n) { if (a[i] & 1) { i += 1; continue; } s += a[i]; i += k; } return s; }",
];

/// Under `-fwrapv` the step wraps, so such a counter keeps its extension.
/// On aarch64 the subscript's access may perform it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn counter_that_can_leave_int_keeps_its_extension_under_wrapv() {
    let mut m = Misses::default();
    for src in UNBOUNDED_COUNTERS {
        let ws = a64_wrapv(src, "f");
        m.expect(a64_in_loop(&ws, a64_extends_word), || {
            format!("aarch64: no sxtw in the loop of `{src}`: {ws:08x?}")
        });
        let insns = x64_wrapv(src, "f");
        m.expect(x64_in_loop(&insns, X64Insn::is_movsxd_rr), || {
            format!("x86-64: no movslq in the loop of `{src}`: {insns:x?}")
        });
    }
    m.finish();
}

/// Without `-fwrapv` the overflow is undefined, so the loop holds none.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn counter_whose_overflow_is_undefined_holds_no_extension() {
    let mut m = Misses::default();
    for src in UNBOUNDED_COUNTERS {
        let ws = a64(src, "f");
        m.expect(!a64_in_loop(&ws, a64_extends_word), || {
            format!("aarch64: an extension in the loop of `{src}`: {ws:08x?}")
        });
        let insns = x64(src, "f");
        m.expect(!x64_in_loop(&insns, X64Insn::is_movsxd_rr), || {
            format!("x86-64: a movslq in the loop of `{src}`: {insns:x?}")
        });
    }
    m.finish();
}

/// The bounded twins: the guard keeps the step inside the type, so the
/// loop holds no extension. `i < n` leaves room for `i + 1` whatever `n`
/// is; the decreasing counter ends at -1; an unsigned counter below an
/// unsigned bound cannot reach 2^32.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn bounded_counters_hold_no_extension_in_their_loops() {
    const SRCS: [&str; 4] = [
        "long f(const int *a, int n) { long s = 0; for (int i = 0; i < n; i++) s += a[i]; return s; }",
        "long f(const int *a) { long s = 0; for (int i = 999; i >= 0; i--) s += a[i]; return s; }",
        "long f(const int *a, unsigned n) { long s = 0; for (unsigned i = 0; i < n; i++) s += a[i]; return s; }",
        "long f(const int *a, int n) { long s = 0; int i = 0;\n\
         while (i < n) { if (a[i] & 1) { i += 1; continue; } s += a[i]; i += 1; } return s; }",
    ];
    let mut m = Misses::default();
    for src in SRCS {
        let ws = a64(src, "f");
        m.expect(
            !a64_in_loop(&ws, |w| a64_is_sxtw(w) || a64_is_mask(w)),
            || format!("aarch64: an extension in the loop of `{src}`: {ws:08x?}"),
        );
        let insns = x64(src, "f");
        m.expect(
            !x64_in_loop(&insns, |i| i.is_movsxd_rr() || x64_is_mask(i)),
            || format!("x86-64: an extension in the loop of `{src}`: {insns:x?}"),
        );
    }
    m.finish();
}

/// Two vectors of one iteration are loaded and stored as pairs. In the last
/// loop the second vector reads what the first one writes, so each is stored
/// ahead of the next load.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_loop_of_two_vectors_takes_them_in_pairs() {
    const SRC: &str = "
        void scale(double *restrict c, const double *restrict b, double a, long n)
        { for (long j = 0; j < n; j++) c[j] += a * b[j]; }
        void copy(long *restrict c, const long *restrict b, long n)
        { for (long j = 0; j < n; j++) c[j] = b[j]; }
        void ahead(double *c, double a, long n)
        { for (long j = 0; j < n; j++) c[j + 2] = a * c[j]; }";
    let obj = object_at(SRC, Target::LinuxAarch64, true);
    for (name, loads, stores) in [("scale", 2, 1), ("copy", 1, 1), ("ahead", 0, 0)] {
        let ws = function_words(&obj, name);
        // `ldp` and `stp` of Q registers with an offset.
        let count = |form: u32| ws.iter().filter(|&&w| w & 0xFFC0_0000 == form).count();
        let pairs = (count(0xAD40_0000), count(0xAD00_0000));
        assert_eq!(pairs, (loads, stores), "{name}: {ws:08x?}");
    }
}

/// A 32-bit subscript that can wrap (C17 6.2.5p9, and `int` ones under
/// `-fwrapv`) leaves the loop one of vectors, which ends ahead of the wrap.
/// Subscripts a constant apart, less than a vector, do not, and neither does
/// one that takes a read of memory ahead of the test of the trip count.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_loop_of_vectors_ends_ahead_of_a_subscript_that_wraps() {
    const SRCS: [(&str, bool); 6] = [
        (
            "void f(long n, const float *restrict x, float *restrict z, float s)\n\
             { for (long i = 0; i < n; i++) z[(int)i] = s * x[(int)i]; }",
            true,
        ),
        (
            "void f(int n, int k, int j, const double *restrict x, double *restrict z, double s)\n\
             { for (int i = 0; i < n; i++) z[i + j * n] += s * x[i + k * n]; }",
            true,
        ),
        (
            "void f(unsigned n, unsigned k, float *z, float s)\n\
             { for (unsigned i = 0; i < n; i++) z[i + k] *= s; }",
            true,
        ),
        (
            "void f(unsigned n, unsigned k, float *z, float s)\n\
             { for (unsigned i = 0; i < n; i++) z[i + k] = z[i + k + 64] * s; }",
            true,
        ),
        (
            "void f(unsigned n, unsigned k, float *z, float s)\n\
             { for (unsigned i = 0; i < n; i++) z[i + k + 1] = z[i + k] * s; }",
            false,
        ),
        (
            "void f(unsigned n, const unsigned *k, float *z, float s)\n\
             { for (unsigned i = 0; i < n; i++) z[i + *k] *= s; }",
            false,
        ),
    ];
    // `ldr q` and `ldp q`; an instruction on 32 bytes.
    let a64_loads_vector = |w: u32| {
        w & 0xFFC0_0000 == 0x3DC0_0000
            || w & 0xFFE0_0000 == 0x3CE0_0000
            || w & 0xFFC0_0000 == 0xAD40_0000
    };
    let mut m = Misses::default();
    for (src, is_vector) in SRCS {
        let ws = a64_wrapv(src, "f");
        m.expect(a64_in_loop(&ws, a64_loads_vector) == is_vector, || {
            format!("aarch64: vectors {}: `{src}`: {ws:08x?}", !is_vector)
        });
        let caps = (usize::MAX, usize::MAX);
        let object = object_with(src, Target::LinuxX64, true, caps, true);
        let insns = x64_insns(&function_bytes(&object, "f"));
        m.expect(x64_in_loop(&insns, |i| i.l256) == is_vector, || {
            format!("x86-64: vectors {}: `{src}`: {insns:x?}", !is_vector)
        });
    }
    m.finish();
}

/// A guard on another value, and a guard whose block has ended, say
/// nothing about `i + 1`: the sum is renormalized past the increment for
/// its 64-bit read. Under a guard on `i` itself it is not, and the one
/// extension is the parameter's, ahead of the increment.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn unguarded_increment_keeps_its_renormalization() {
    const SRCS: [(&str, bool); 3] = [
        (
            "long f(int i, int j) { long s = 0; if (j < 100) s += (long)(i + 1); return s; }",
            true,
        ),
        (
            "long f(int i) { long s = 0; if (i < 100) s = 1; s += (long)(i + 1); return s; }",
            true,
        ),
        (
            "long f(int i) { long s = 0; if (i < 100) s += (long)(i + 1); return s; }",
            false,
        ),
    ];
    let mut m = Misses::default();
    for (src, renormalized) in SRCS {
        let ws = a64(src, "f");
        // `add xd, xn, #1`.
        let inc = ws
            .iter()
            .position(|&w| w & 0xFFFF_FC00 == 0x9100_0400)
            .expect("an increment");
        // ADD Xd, Xn, Wm, SXTW can extend the increment in place
        // of a separate SXTW. Check that Wm is the increment result.
        let incremented = ws[inc] & 31;
        let extends = ws[inc..].iter().any(|&w| {
            a64_is_sxtw(w) || (w & 0xFFE0_FC00 == 0x8B20_C000 && (w >> 16) & 31 == incremented)
        });
        m.expect(extends == renormalized, || {
            format!("aarch64 `{src}`: {ws:08x?}")
        });
        let insns = x64(src, "f");
        // `lea r, [r + 1]`, `add r, 1` or `inc r`.
        let reg_op = |i: &X64Insn| i.modrm.map(|m| (m >> 3) & 7);
        let inc = insns
            .iter()
            .position(|i| {
                (i.op == 0x8d && i.disp == 1)
                    || (i.op == 0x83 && reg_op(i) == Some(0) && i.imm == 1)
                    || (i.op == 0xff && reg_op(i) == Some(0))
            })
            .expect("an increment");
        m.expect(
            insns[inc..].iter().any(X64Insn::is_movsxd_rr) == renormalized,
            || format!("x86-64 `{src}`: {insns:x?}"),
        );
    }
    m.finish();
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_an_alu_write_can_supply_the_zero_extension() {
    const SRC: &str = "
        unsigned long step(unsigned x) { return ((x << 6) ^ x) >> 13; }
        unsigned long mix(unsigned long x) { return (unsigned)(x * 0x85ebca6bU); }
        unsigned long sum(unsigned long x, unsigned long y) { return (unsigned)(x + y); }
        unsigned long wide(unsigned long x, unsigned long *p) {
            unsigned long t = x << 11;
            *p = t;
            return (unsigned)t;
        }";
    for name in ["step", "mix", "sum"] {
        let insns = x64(SRC, name);
        assert!(
            !insns
                .iter()
                .any(|i| x64_is_mask(i) && i.regs().0 == i.regs().1),
            "{name}: redundant movl: {insns:x?}"
        );
    }
    let insns = x64(SRC, "wide");
    assert!(insns.iter().any(x64_is_mask), "{insns:x?}");
}

/// An unsigned renormalization read above bit 31 stays: a conversion to
/// `unsigned long`, a right shift, a division, a 64-bit comparison, an
/// 8-byte store and a call argument.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn unsigned_renormalization_read_at_64_bits_is_kept() {
    const SRCS: [&str; 6] = [
        "unsigned long f(unsigned long a, unsigned long b) { return (unsigned)(a + b); }",
        "unsigned long f(unsigned long a, unsigned long b) { return (unsigned)(a + b) >> 4; }",
        "unsigned long f(unsigned long a, unsigned long b) { return (unsigned)(a + b) / 3u; }",
        "int f(unsigned long a, unsigned long b, long c) { return (long)(unsigned)(a + b) < c; }",
        "void f(unsigned long a, unsigned long b, unsigned long *p) { *p = (unsigned)(a + b); }",
        "extern unsigned long sink(unsigned long);\n\
         unsigned long f(unsigned long a, unsigned long b) { return sink((unsigned)(a + b)); }",
    ];
    let mut m = Misses::default();
    for src in SRCS {
        let ws = a64(src, "f");
        // ADD w0, w0, w1 itself clears bits 32..63 of the sum.
        let clears = ws.iter().any(|&w| a64_is_mask(w) || w == 0x0B01_0000);
        m.expect(clears, || {
            format!("aarch64: no zero extension in `{src}`: {ws:08x?}")
        });
        let insns = x64(src, "f");
        // A 32-bit add or lea also clears the upper word.
        let clears = insns
            .iter()
            .any(|i| x64_is_mask(i) || (!i.rex_w() && matches!(i.op, 0x01 | 0x03 | 0x8D)));
        m.expect(clears, || {
            format!("x86-64: no zero extension in `{src}`: {insns:x?}")
        });
    }
    m.finish();
}

/// `a + b` wraps to zero for a = b = INT_MIN. Its zero test reads the low
/// word; a test of the whole register sees the carry above it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn zero_test_of_a_wrapped_sum_reads_the_low_word() {
    const SRC: &str = "int f(int a, int b) { if ((a + b) != 0) return 1; return 0; }";
    let mut m = Misses::default();
    let ws = a64(SRC, "f");
    // `cbz xN` / `cbnz xN`.
    m.expect(!ws.iter().any(|&w| w & 0xFE00_0000 == 0xB400_0000), || {
        format!("aarch64: a 64-bit zero test: {ws:08x?}")
    });
    let insns = x64(SRC, "f");
    // `test r64, r64`.
    m.expect(
        !insns
            .iter()
            .any(|i| i.op == 0x85 && i.rex_w() && i.reg_form()),
        || format!("x86-64: a 64-bit zero test: {insns:x?}"),
    );
    m.finish();
}

/// `n % 10` lies in `(-10, 10)`: the promoted `digit` needs no extension
/// past the one of `n` at the loop head and the one of the `int` result.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn remainder_by_a_constant_is_not_renormalized() {
    let mut m = Misses::default();
    let ws = a64(DIGITS, "digits");
    let n = ws.iter().filter(|&&w| a64_is_sxtw(w)).count();
    m.expect(n <= 2, || format!("aarch64: {n} sxtw: {ws:08x?}"));
    let insns = x64(DIGITS, "digits");
    let n = insns.iter().filter(|i| i.is_movsxd_rr()).count();
    m.expect(n <= 2, || format!("x86-64: {n} movslq: {insns:x?}"));
    m.finish();
}

/// `qsort.c`'s `qs`. The recursive call in the enclosing loop lies on no
/// path from the swap's extension of `j` to its second one that does not
/// run the first again, so the second reads the first: x86-64 extends
/// nothing between the swap's two stores.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn swap_extends_an_index_once() {
    const QS: &str = "void qs(int *a, int lo, int hi) {\n\
        if (lo >= hi) return;\n\
        int pivot = a[(lo + hi) / 2];\n\
        int i = lo, j = hi;\n\
        while (i <= j) {\n\
            while (a[i] < pivot) i++;\n\
            while (a[j] > pivot) j--;\n\
            if (i <= j) { int t = a[i]; a[i] = a[j]; a[j] = t; i++; j--; }\n\
        }\n\
        qs(a, lo, j);\n\
        qs(a, i, hi);\n}\n";
    let insns = x64(QS, "qs");
    let stores: Vec<usize> = (0..insns.len())
        .filter(|&k| insns[k].op == 0x89 && !insns[k].rex_w() && !insns[k].reg_form())
        .collect();
    assert_eq!(stores.len(), 2, "{insns:x?}");
    assert!(
        !insns[stores[0]..stores[1]]
            .iter()
            .any(X64Insn::is_movsxd_rr),
        "x86-64: an extension between the swap's stores: {insns:x?}"
    );
}

/// The stores to a local array, the copy of it, and the loop over it read one
/// address of it, though the values of the loop take every register.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn the_address_of_a_local_array_is_formed_once() {
    const CHECK: &str = "typedef short vec __attribute__((vector_size(8)));\n\
        int check(const unsigned char *a) {\n\
        short x[4], y[4];\n\
        for (int i = 0; i < 4; i++) {\n\
            x[i] = (short)(a[i] * 3 + 1);\n\
            y[i] = (short)(a[15 - i] * 5 + 2);\n\
        }\n\
        vec p, q;\n\
        __builtin_memcpy(&p, x, sizeof p);\n\
        __builtin_memcpy(&q, y, sizeof q);\n\
        vec r[6] = {p, q, p + q, p - q, p ^ q, p & q};\n\
        for (int i = 0; i < 4; i++) {\n\
            int h = i / 2, odd = i % 2, k = 2 * i;\n\
            short want[6] = {odd ? y[h] : x[h], odd ? y[2 + h] : x[2 + h],\n\
                k < 4 ? x[k] : y[k - 4], k + 1 < 4 ? x[k + 1] : y[k + 1 - 4],\n\
                odd ? y[i - 1] : x[i], odd ? y[i] : x[i + 1]};\n\
            for (int j = 0; j < 6; j++)\n\
                if (r[j][i] != want[j]) return 1;\n\
        }\n\
        return 0;\n}\n";
    // `add xd, sp, #imm12` but for the frame pointer and the end of the frame.
    let mut at: Vec<u32> = a64(CHECK, "check")
        .into_iter()
        .filter(|w| w & 0xFFC0_03E0 == 0x9100_03E0 && w & 31 < 29)
        .map(|w| w >> 10 & 0xFFF)
        .collect();
    let formed = at.len();
    at.sort_unstable();
    at.dedup();
    assert!(formed > 1 && formed == at.len(), "{formed}: {at:x?}");
}

/// Of the two masks in `s * K + C`, only the second one's result is read
/// above bit 31; the parameter's entry conversion is one more.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn unsigned_chain_masks_once_per_iteration() {
    let mut m = Misses::default();
    // `mov wd, wm`.
    let ws = a64(CHAIN, "chain");
    let n = ws
        .iter()
        .filter(|&&w| w & 0xFFE0_FFE0 == 0x2A00_03E0)
        .count();
    m.expect(n <= 2, || format!("aarch64: {n} masks: {ws:08x?}"));
    let insns = x64(CHAIN, "chain");
    let mask = |i: &&X64Insn| matches!(i.op, 0x89 | 0x8B) && !i.rex_w() && i.reg_form();
    let n = insns.iter().filter(mask).count();
    m.expect(n <= 2, || format!("x86-64: {n} masks: {insns:x?}"));
    m.finish();
}

/// The 32-bit value a store forwards to a later read of its location is
/// not masked where every reader sees only the low word: the extension
/// standing for the read is removed after store forwarding runs.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn forwarded_word_read_at_32_bits_is_not_masked() {
    const SRC: &str = "unsigned twice(unsigned *s, unsigned x) { s[0] = x * 3; return s[0] + 1; }\n\
        void accumulate(unsigned *s, unsigned x) { s[0] = x ^ s[1]; s[2] += s[0]; }\n";
    // x86-64 `mov r32, r32`; AArch64 `mov wd, wm` (`orr wd, wzr, wm`).
    let x64_mask = |i: &X64Insn| matches!(i.op, 0x89 | 0x8B) && !i.rex_w() && i.reg_form();
    let a64_mask = |w: u32| w & 0xFFE0_FFE0 == 0x2A00_03E0;
    let mut m = Misses::default();
    for name in ["twice", "accumulate"] {
        let insns = x64(SRC, name);
        m.expect(!insns.iter().any(x64_mask), || {
            format!("x86-64 {name}: {insns:x?}")
        });
        let ws = a64(SRC, name);
        m.expect(!ws.iter().any(|&w| a64_mask(w)), || {
            format!("aarch64 {name}: {ws:08x?}")
        });
    }
    m.finish();
}

/// A parameter's home is written at the object's width, as the body's
/// stores of it are, so an assigned one leaves its slot whatever its type:
/// unsigned, `_Bool`, an enumeration, and `long` where it is 32 bits wide.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn assigned_narrow_parameter_is_promoted() {
    const SRC: &str = "enum tone { LOW, HIGH };\n\
        unsigned u32(unsigned s, int n) { for (int i = 0; i < n; i++) s = s * 3u + 1u; return s; }\n\
        unsigned char u8(unsigned char s, int n) { for (int i = 0; i < n; i++) s = s * 3 + 1; return s; }\n\
        _Bool flag(_Bool s, int n) { for (int i = 0; i < n; i++) s = !s; return s; }\n\
        enum tone tone(enum tone s, int n) { for (int i = 0; i < n; i++) s = (enum tone)(s ^ 1); return s; }\n\
        long wide(long s, int n) { for (int i = 0; i < n; i++) s = s * 3 + 1; return s; }\n\
        unsigned long uwide(unsigned long s, int n) { for (int i = 0; i < n; i++) s = s * 3 + 1; return s; }\n";
    let mut m = Misses::default();
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64] {
        for name in ["u32", "u8", "flag", "tone", "wide", "uwide"] {
            let (body, insts) = optimized_function_full_pool(SRC, name, target);
            let in_memory = insts
                .iter()
                .any(|(_, i)| i.starts_with("LoadLocal") || i.starts_with("StoreLocal"));
            m.expect(!in_memory, || {
                format!("{target:?} {name}: the parameter stays in its slot: {body}")
            });
        }
    }
    m.finish();
}

/// `a /= 10` divides by the same constant as `a = a / 10`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn compound_division_by_a_constant_takes_no_divide() {
    const SRC: &str = "int tenth(int a) { a /= 10; return a; }\n\
        unsigned rem7(unsigned a) { a %= 7; return a; }\n";
    let mut m = Misses::default();
    for name in ["tenth", "rem7"] {
        let ws = a64(SRC, name);
        // `sdiv` / `udiv`, either width.
        m.expect(!ws.iter().any(|&w| w & 0x7FE0_F800 == 0x1AC0_0800), || {
            format!("aarch64 {name}: a hardware divide: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        // `div` / `idiv` are the /6 and /7 rows of the 0xF7 group.
        let divides = |i: &X64Insn| i.op == 0xF7 && i.modrm.is_some_and(|b| (b >> 3) & 7 >= 6);
        m.expect(!insns.iter().any(divides), || {
            format!("x86-64 {name}: a hardware divide: {insns:x?}")
        });
    }
    m.finish();
}

/// A signed dividend a dominating branch bounds above zero divides by a
/// constant as an unsigned one: no arithmetic shift and no sign fix-up
/// (`>> 63` added back), under an `if` and as a digit loop's condition,
/// at 32 and 64 bits.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn guarded_positive_dividend_takes_no_sign_fix_up() {
    const SRC: &str = "int pos(int n) { if (n > 0) return n / 10; return 0; }\n\
        int digits(int n) { int s = 0; while (n > 0) { s += n % 10; n /= 10; } return s; }\n\
        long lpos(long n) { if (n > 0) return n / 10; return 0; }\n\
        long ldigits(long n) { long s = 0; while (n > 0) { s += n % 10; n /= 10; } return s; }\n";
    // `sar` is the /7 row of the shift groups; `shr $63` the /5 row.
    let row = |i: &X64Insn| i.modrm.map(|m| (m >> 3) & 7);
    let x64_signed = |i: &X64Insn| {
        matches!(i.op, 0xC1 | 0xD1 | 0xD3)
            && (row(i) == Some(7) || (row(i) == Some(5) && i.imm == 63))
    };
    // `asr #k` (`sbfm` to the top bit) at either width, and an add or
    // subtract of a register shifted `lsr #63`.
    let a64_signed = |w: u32| {
        matches!(w & 0xFFC0_FC00, 0x9340_FC00 | 0x1300_7C00) || w & 0xBFE0_FC00 == 0x8B40_FC00
    };
    let mut m = Misses::default();
    for name in ["pos", "digits", "lpos", "ldigits"] {
        let insns = x64(SRC, name);
        m.expect(!insns.iter().any(x64_signed), || {
            format!("x86-64 {name}: {insns:x?}")
        });
        let ws = a64(SRC, name);
        m.expect(!ws.iter().any(|&w| a64_signed(w)), || {
            format!("aarch64 {name}: {ws:08x?}")
        });
    }
    m.finish();
}

/// Above half the range the quotient is a comparison, and the remainder
/// reads it (C17 6.5.5p6): the comparison the remainder's lowering writes
/// takes the 32-bit form the quotient's has, so the two are one.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn quotient_and_remainder_by_a_large_divisor_share_a_compare() {
    const SRC: &str = "unsigned both(const unsigned *p) {\n\
        unsigned x = *p; return x / 2147483649u ^ x % 2147483649u; }\n";
    let ws = a64(SRC, "both");
    // `cmp`: `subs` into the zero register, of a register or an immediate.
    let compares = (ws.iter())
        .filter(|&&w| w & 0x7F20_001F == 0x6B00_001F || w & 0x7F00_001F == 0x7100_001F)
        .count();
    assert_eq!(compares, 1, "aarch64: {ws:08x?}");
}

/// Every 128-bit division form steps by one `div` on x86-64 and by two
/// 32-bit quotient digits over `udiv` on aarch64; none loops over bits.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn int128_division_takes_no_bit_loop() {
    const SRC: &str = "typedef unsigned long long u64;\n\
        typedef unsigned __int128 u128;\n\
        u64 div128(u64 hi, u64 lo, u64 d) {\n\
            u128 hl = ((u128)hi << 64) + lo;\n\
            return (u64)(hl / d);\n\
        }\n\
        u128 udiv(u128 a, u128 b) { return a / b; }\n\
        u128 umod(u128 a, u128 b) { return a % b; }\n\
        __int128 sdiv(__int128 a, __int128 b) { return a / b; }\n\
        __int128 smod(__int128 a, __int128 b) { return a % b; }\n";
    // `lsl #1` and `lsr #63` (UBFM), `extr #63`: a 128-bit shift by one.
    let one_bit = |w: u32| {
        matches!(w & 0xFFFF_FC00, 0xD37F_F800 | 0xD37F_FC00) || w & 0xFFE0_FC00 == 0x93C0_FC00
    };
    let udiv = |w: &&u32| **w & 0xFFE0_FC00 == 0x9AC0_0800;
    // `div r/m64`, the /6 row of the 0xF7 group.
    let div =
        |i: &&X64Insn| i.op == 0xF7 && i.rex_w() && i.modrm.is_some_and(|b| (b >> 3) & 7 == 6);
    let mut m = Misses::default();
    for name in ["div128", "udiv", "umod", "sdiv", "smod"] {
        let ws = a64(SRC, name);
        m.expect(!a64_in_loop(&ws, one_bit), || {
            format!("aarch64 {name}: a loop shifts by one bit: {ws:08x?}")
        });
        m.expect(ws.iter().filter(udiv).count() >= 4, || {
            format!(
                "aarch64 {name}: no `udiv` for a 64-bit pair, a high word and two digits: {ws:08x?}"
            )
        });
        let insns = x64(SRC, name);
        m.expect(!x64_has_cycle(&insns), || {
            format!("x86-64 {name}: a loop: {insns:x?}")
        });
        m.expect(insns.iter().filter(div).count() >= 3, || {
            format!("x86-64 {name}: no `div` for a 64-bit pair, a high word and a step: {insns:x?}")
        });
    }
    m.finish();
}

/// A byte access through an `int` index addresses `base + index` in the
/// access itself.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn byte_index_folds_into_the_access() {
    let mut m = Misses::default();
    for (src, name) in [(COUNT_ZERO, "count_zero"), (MARK, "mark")] {
        let ws = a64(src, name);
        // `ldrb` / `strb` with a register offset.
        m.expect(ws.iter().any(|&w| w & 0xFFA0_0C00 == 0x3820_0800), || {
            format!("aarch64 {name}: no register-offset byte access: {ws:08x?}")
        });
        let insns = x64(src, name);
        let indexed = |i: &X64Insn| {
            i.op != 0x8D && i.sib.is_some_and(|s| (s >> 3) & 7 != 4 || i.rex & 2 != 0)
        };
        m.expect(insns.iter().any(indexed), || {
            format!("x86-64 {name}: no base + index access: {insns:x?}")
        });
    }
    m.finish();
}

/// `ldrsw x0, [x0, w1, sxtw #2]` extends the index inside the access.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_int_index_extends_inside_the_access() {
    const SRC: &str = "long at(const int *a, int i) { return a[i]; }\n";
    let ws = a64(SRC, "at");
    assert!(
        !ws.iter().any(|&w| a64_is_sxtw(w)),
        "a separate sxtw: {ws:08x?}"
    );
}

/// `(option, S)` of an integer load or store with a register offset.
fn a64_reg_offset(w: u32) -> Option<(u32, bool)> {
    (w & 0x3F20_0C00 == 0x3820_0800).then_some(((w >> 13) & 7, w & 0x1000 != 0))
}

const A64_LSL: u32 = 0b011;
const A64_UXTW: u32 = 0b010;
const A64_SXTW: u32 = 0b110;

/// Every element size and both signednesses of the load take an `int`
/// index as `sxtw` and an `unsigned` one as `uxtw`, with no extension left
/// outside the access; a store does the same.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_word_index_extends_at_every_element_size() {
    let mut m = Misses::default();
    let elements = [
        ("signed char", false),
        ("unsigned char", false),
        ("short", true),
        ("unsigned short", true),
        ("int", true),
        ("unsigned", true),
        ("long", true),
    ];
    for (index, option) in [("int", A64_SXTW), ("unsigned", A64_UXTW)] {
        for (ty, scaled) in elements {
            let src = format!(
                "long get(const {ty} *a, {index} i) {{ return a[i]; }}\n\
                 void put({ty} *a, {index} i, {ty} v) {{ a[i] = v; }}\n"
            );
            for name in ["get", "put"] {
                let ws = a64(&src, name);
                let forms: Vec<_> = ws.iter().filter_map(|&w| a64_reg_offset(w)).collect();
                m.expect(forms == [(option, scaled)], || {
                    format!("{ty}[{index}] {name}: {forms:?} in {ws:08x?}")
                });
                // `sxtw xd, wn` / `mov wd, wm` into the access's index register.
                let rm = ws.iter().find(|&&w| a64_reg_offset(w).is_some());
                let rm = rm.map_or(32, |w| (w >> 16) & 31);
                let widens =
                    |w: u32| (a64_is_sxtw(w) || w & 0xFFE0_FFE0 == 0x2A00_03E0) && w & 31 == rm;
                m.expect(!ws.iter().any(|&w| widens(w)), || {
                    format!("{ty}[{index}] {name}: widened outside: {ws:08x?}")
                });
            }
        }
    }
    m.finish();
}

/// The index also reaches a 64-bit addition: the extension keeps its
/// register for that reader, and the access reads the register whole.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_index_extension_with_a_full_width_reader_stays_in_a_register() {
    const SRC: &str = "long keep(const int *a, int n) { int i = n * 3; return a[i] + (long)i; }\n";
    let ws = a64(SRC, "keep");
    assert_eq!(
        ws.iter().filter(|&&w| a64_is_sxtw(w)).count(),
        1,
        "{ws:08x?}"
    );
    let forms: Vec<_> = ws.iter().filter_map(|&w| a64_reg_offset(w)).collect();
    assert_eq!(forms, [(A64_LSL, true)], "{ws:08x?}");
}

/// A `long` index has no extension to take.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_full_width_index_keeps_lsl() {
    const SRC: &str = "long atl(const int *a, long i) { return a[i]; }\n\
        void putl(char *a, long i) { a[i] = 1; }\n";
    for (name, form) in [("atl", (A64_LSL, true)), ("putl", (A64_LSL, false))] {
        let ws = a64(SRC, name);
        let forms: Vec<_> = ws.iter().filter_map(|&w| a64_reg_offset(w)).collect();
        assert_eq!(forms, [form], "{name}: {ws:08x?}");
    }
}

/// x86-64 has no extending index: the same subscripts lower with the
/// index extended in a register, and a floating element, which takes no
/// indexed form, lowers on both targets.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn word_index_lowers_where_no_access_extends_it() {
    const SRC: &str = "long at(const int *a, int i) { return a[i]; }\n\
        void put(short *a, unsigned i, short v) { a[i] = v; }\n\
        double atd(const double *a, int i) { return a[i]; }\n";
    let insns = x64(SRC, "at");
    assert!(insns.iter().any(X64Insn::is_movsxd_rr), "{insns:x?}");
    assert!(!x64(SRC, "put").is_empty() && !x64(SRC, "atd").is_empty());
    let ws = a64(SRC, "atd");
    assert!(ws.iter().all(|&w| a64_reg_offset(w).is_none()), "{ws:08x?}");
}

/// x86-64 stores an immediate byte without a register.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_constant_store_takes_an_immediate() {
    let insns = x64(MARK, "mark");
    assert!(
        insns.iter().any(|i| i.op == 0xC6 && !i.reg_form()),
        "no `mov byte [mem], imm8`: {insns:x?}"
    );
}

/// Every store form writes a constant from the instruction, at each width,
/// through a segment and for a floating constant's bits, with no register
/// loaded. The encodings are clang's.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_constant_store_is_one_instruction_in_every_form() {
    const SRC: &str = "struct s { long a; int b; short c; char d; };\n\
        void fields(struct s *s) { s->a = -5; s->b = 7; s->c = 300; s->d = 'x'; }\n\
        void at(int *a, long i) { a[i] = 42; }\n\
        void frame(void) { volatile int v = 3; }\n\
        void seg(__seg_gs long *p) { *p = -2; }\n\
        void flt(float *f, double *d) { *f = 1.5f; *d = 0.0; }\n";
    let mut m = Misses::default();
    for (name, stores) in [
        (
            "fields",
            &[
                &[0x48u8, 0xC7, 0x07, 0xFB, 0xFF, 0xFF, 0xFF][..],
                &[0xC7, 0x47, 0x08, 0x07, 0x00, 0x00, 0x00],
                &[0x66, 0xC7, 0x47, 0x0C, 0x2C, 0x01],
                &[0xC6, 0x47, 0x0E, 0x78],
            ][..],
        ),
        ("at", &[&[0xC7, 0x04, 0xB7, 0x2A, 0x00, 0x00, 0x00]]),
        (
            "frame",
            &[&[0xC7, 0x44, 0x24, 0x08, 0x03, 0x00, 0x00, 0x00]],
        ),
        ("seg", &[&[0x65, 0x48, 0xC7, 0x07, 0xFE, 0xFF, 0xFF, 0xFF]]),
        (
            "flt",
            &[
                &[0xC7, 0x07, 0x00, 0x00, 0xC0, 0x3F],
                &[0x48, 0xC7, 0x06, 0x00, 0x00, 0x00, 0x00],
            ],
        ),
    ] {
        let insns = x64_encodings(SRC, name);
        for store in stores {
            m.expect(insns.iter().any(|i| i == store), || {
                format!("{name}: no {store:02x?}: {insns:02x?}")
            });
        }
        // `mov r, imm` in either form, `xor r, r`, `movq xmm, r`.
        let builds_a_register = |i: &X64Insn| {
            matches!(i.op, 0xB8..=0xBF | 0x0F6E)
                || (matches!(i.op, 0xC6 | 0xC7 | 0x31 | 0x33) && i.reg_form())
        };
        let decoded = x64(SRC, name);
        m.expect(!decoded.iter().any(builds_a_register), || {
            format!("{name}: a register is built: {decoded:x?}")
        });
    }
    m.finish();
}

/// A constant keeps its register where the store cannot carry it -- a
/// quadword beyond a sign-extended imm32 -- and where it has another
/// reader, here the returned value.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_constant_store_keeps_a_register_the_constant_needs() {
    const SRC: &str = "void wide(long *p) { *p = 0x80000000L; }\n\
        long twice(long *p, long *q) { return *p = *q = 9; }\n";
    for name in ["wide", "twice"] {
        let insns = x64(SRC, name);
        let imm_store = |i: &X64Insn| matches!(i.op, 0xC6 | 0xC7) && !i.reg_form();
        assert!(!insns.iter().any(imm_store), "{name}: {insns:x?}");
        let reg_store = |i: &X64Insn| i.op == 0x89 && !i.reg_form();
        assert!(insns.iter().any(reg_store), "{name}: {insns:x?}");
    }
}

/// The zero test of a loaded byte a branch reads takes the byte from
/// memory in the compare. The arm stores, so the branch stays.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_zero_test_of_a_loaded_byte_reads_memory() {
    const SRC: &str = "void mark_zero(const char *p, char *q, int n) {\n\
    for (int i = 0; i < n; i++) { if (!p[i]) q[i] = 1; }\n}\n";
    let insns = x64(SRC, "mark_zero");
    // `cmp byte [mem], imm8` is the /7 row of the 0x80 group.
    let cmp_mem =
        |i: &X64Insn| i.op == 0x80 && !i.reg_form() && i.modrm.is_some_and(|b| (b >> 3) & 7 == 7);
    assert!(
        insns.iter().any(cmp_mem),
        "no `cmp byte [mem], 0`: {insns:x?}"
    );
}

/// The bytes of each instruction of `name`, in order.
fn x64_encodings(src: &str, name: &str) -> Vec<Vec<u8>> {
    let code = function_bytes(&object_at(src, Target::LinuxX64, true), name);
    x64_insns(&code)
        .iter()
        .map(|i| code[i.at..i.at + i.len].to_vec())
        .collect()
}

/// A load that only a branch reads is compared in memory at its own
/// width, whatever its signedness and addressing form; AArch64 keeps the
/// load and its `cbz`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_zero_test_compares_memory_at_the_load_width() {
    const SRC: &str = "struct s { long a; short b; };\n\
        long z8(const signed char *p) { if (*p) return 1; return 2; }\n\
        long zu8(const unsigned char *p) { if (!*p) return 1; return 2; }\n\
        long z16(const short *p) { if (*p) return 1; return 2; }\n\
        long zu16(const unsigned short *p) { if (*p) return 1; return 2; }\n\
        long z32(const int *p) { if (*p) return 1; return 2; }\n\
        long zu32(const unsigned *p) { if (*p) return 1; return 2; }\n\
        long z64(const long *p) { if (*p) return 1; return 2; }\n\
        long zidx(const int *a, long i) { if (a[i]) return 1; return 2; }\n\
        long zfield(const struct s *s) { if (s->b) return 1; return 2; }\n";
    let mut m = Misses::default();
    for (name, cmp) in [
        ("z8", &[0x80u8, 0x3F, 0x00][..]),
        ("zu8", &[0x80, 0x3F, 0x00]),
        ("z16", &[0x66, 0x83, 0x3F, 0x00]),
        ("zu16", &[0x66, 0x83, 0x3F, 0x00]),
        ("z32", &[0x83, 0x3F, 0x00]),
        ("zu32", &[0x83, 0x3F, 0x00]),
        ("z64", &[0x48, 0x83, 0x3F, 0x00]),
        ("zidx", &[0x83, 0x3C, 0xB7, 0x00]),
        ("zfield", &[0x66, 0x83, 0x7F, 0x08, 0x00]),
    ] {
        let insns = x64_encodings(SRC, name);
        let at = insns.iter().position(|i| i == cmp);
        // The branch follows at once and no register is loaded or tested.
        let jcc = at.and_then(|at| insns.get(at + 1));
        m.expect(jcc.is_some_and(|j| matches!(j[0], 0x74 | 0x75)), || {
            format!("{name}: no `cmp $0, mem; jcc`: {insns:02x?}")
        });
        let loads_or_tests = |i: &Vec<u8>| {
            let op = i.iter().find(|&&b| b != 0x66 && b & 0xF0 != 0x40);
            matches!(op, Some(0x85 | 0x8B | 0x63 | 0x0F))
        };
        m.expect(!insns.iter().any(loads_or_tests), || {
            format!("{name}: a load or a test is left: {insns:02x?}")
        });
        let ws = a64(SRC, name);
        // `cbz` / `cbnz`.
        m.expect(ws.iter().any(|&w| w & 0x7E00_0000 == 0x3400_0000), || {
            format!("aarch64 {name}: {ws:08x?}")
        });
    }
    m.finish();
}

/// The load stays a load when its value has another reader, when it is
/// volatile, and when an instruction between it and the branch writes the
/// flags.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_zero_test_keeps_the_load_where_memory_cannot_stand_in() {
    const SRC: &str = "long other_reader(const signed char *p) {\n\
            signed char c = *p; if (c) return c; return 2; }\n\
        long is_volatile(const volatile char *p) { if (*p) return 1; return 2; }\n\
        long flags_between(const char *p, long a, long b) {\n\
            char c = *p; long s = a + b; if (c) return s; return 2; }\n";
    for name in ["other_reader", "is_volatile", "flags_between"] {
        let insns = x64(SRC, name);
        let cmp_mem = |i: &X64Insn| {
            matches!(i.op, 0x80 | 0x83)
                && !i.reg_form()
                && i.modrm.is_some_and(|b| (b >> 3) & 7 == 7)
        };
        assert!(!insns.iter().any(cmp_mem), "{name}: {insns:x?}");
        // `movsx r64, m8` and `test r, r`.
        assert!(
            insns.iter().any(|i| i.op == 0x0FBE && !i.reg_form())
                && insns.iter().any(|i| i.op == 0x85 && i.reg_form()),
            "{name}: {insns:x?}"
        );
    }
}

/// A branch or a select on the zero test of a non-volatile `__seg_gs` /
/// `__seg_fs` load compares memory under the segment prefix at the load's
/// width: no register load and no `test`. A volatile load keeps its load
/// and `test`, and a 32-bit test of a quadword load never compares the
/// quadword.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_zero_test_of_a_segment_load_compares_memory() {
    const SRC: &str = "long z64(const long __seg_gs *p) { if (*p) return 1; return 2; }\n\
        long z32(const int __seg_fs *p) { if (!*p) return 1; return 2; }\n\
        long z8(const char __seg_gs *p) { if (*p) return 1; return 2; }\n\
        long s64(const long __seg_gs *p, long a, long b) { return *p ? a : b; }\n\
        long s32(const int __seg_fs *p, long a, long b) { return *p == 0 ? a : b; }\n\
        long vol(const volatile long __seg_gs *p) { if (*p) return 1; return 2; }\n\
        long low(const long __seg_gs *p, long a, long b) { return (int)*p ? a : b; }\n";
    // `cmp $0, %gs:(%rdi)` / `cmp $0, %fs:(%rdi)`: the segment prefix,
    // then the /7 row of the 0x80 / 0x83 groups.
    let (gs, fs) = (0x65u8, 0x64u8);
    let mut m = Misses::default();
    for (name, cmp) in [
        ("z64", &[gs, 0x48, 0x83, 0x3F, 0x00][..]),
        ("z32", &[fs, 0x83, 0x3F, 0x00]),
        ("z8", &[gs, 0x80, 0x3F, 0x00]),
        ("s64", &[gs, 0x48, 0x83, 0x3F, 0x00]),
        ("s32", &[fs, 0x83, 0x3F, 0x00]),
    ] {
        let code = x64_encodings(SRC, name);
        let test = |i: &Vec<u8>| i.iter().find(|&&b| b & 0xF0 != 0x40) == Some(&0x85);
        m.expect(
            code.iter().any(|i| i == cmp) && !code.iter().any(test),
            || format!("{name}: {code:02x?}"),
        );
    }
    let cmp_mem = |i: &X64Insn| {
        matches!(i.op, 0x80 | 0x83) && !i.reg_form() && i.modrm.is_some_and(|b| (b >> 3) & 7 == 7)
    };
    let vol = x64(SRC, "vol");
    m.expect(
        !vol.iter().any(cmp_mem) && vol.iter().any(|i| i.op == 0x85),
        || format!("vol: {vol:x?}"),
    );
    let low = x64(SRC, "low");
    m.expect(!low.iter().any(|i| cmp_mem(i) && i.rex_w()), || {
        format!("low: {low:x?}")
    });
    m.finish();
}

/// A comparison that reaches its branch through a one-input phi -- the
/// second operand of `&&`, the return of an inlined predicate -- decides
/// the branch through the flags.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn comparison_behind_a_join_branches_on_the_flags() {
    const BOTH: &str = "int g(int);\n\
        int both(int a, int b) { if (a < 3 && b < 7) return g(a); return 0; }\n";
    let mut m = Misses::default();
    for (src, name) in [(TALLY, "tally"), (BOTH, "both")] {
        let ws = a64(src, name);
        // `cset`: `csinc rd, zr, zr, cond`.
        m.expect(!ws.iter().any(|&w| w & 0x7FFF_0FE0 == 0x1A9F_07E0), || {
            format!("aarch64 {name}: cset: {ws:08x?}")
        });
        let insns = x64(src, name);
        m.expect(
            !insns.iter().any(|i| matches!(i.op, 0x0F90..=0x0F9F)),
            || format!("x86-64 {name}: setcc: {insns:x?}"),
        );
    }
    m.finish();
}

/// The SSA dump of `name`, at `-O` or at the default level.
pub(super) fn ssa_dump(src: &str, name: &str, optimize: bool) -> String {
    ssa_dump_for(src, name, super::test_elf_target(), optimize)
}

/// The SSA dump of `name` lowered for `target`.
pub(super) fn ssa_dump_for(src: &str, name: &str, target: Target, optimize: bool) -> String {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(optimize),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let native = if optimize {
        NativeOptions::new().with_optimize()
    } else {
        NativeOptions::new()
    };
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..native.with_dump_ssa()
    };
    let dump = crate::badc_codegen::lower_for(&program, target, opts)
        .unwrap_or_else(|e| panic!("lower: {e:?}"))
        .ssa_dump;
    let head = format!("; name={name}\n");
    let start = dump.find(&head).expect("function in the dump") + head.len();
    let body = &dump[start..];
    body.split("\n; ").next().unwrap_or(body).to_string()
}

/// The `-O` pipeline hands the allocator no one-input phi and no block
/// that only continues its single predecessor; the default level keeps
/// the blocks the walker made.
#[cfg(feature = "optimizer")]
#[test]
fn straight_line_blocks_are_merged_at_o_only() {
    const BOTH: &str = "int g(int);\n\
        int both(int a, int b) { if (a < 3 && b < 7) return g(a); return 0; }\n";
    let blocks = |dump: &str| dump.matches("\n  block ").count();
    // A phi whose incoming list closes after its first entry.
    let one_input = |dump: &str| {
        dump.lines().any(|l| {
            l.split_once("Phi { incoming=[")
                .is_some_and(|(_, rest)| !rest.split(']').next().unwrap_or("").contains(','))
        })
    };
    for (src, name) in [(TALLY, "tally"), (BOTH, "both")] {
        let dump = ssa_dump(src, name, true);
        assert!(!one_input(&dump), "{name}: a one-input phi:\n{dump}");
    }
    // Entry test, second test, the call, `return 0`.
    let dump = ssa_dump(BOTH, "both", true);
    assert_eq!(blocks(&dump), 4, "{dump}");
    let dump = ssa_dump(BOTH, "both", false);
    assert_eq!(blocks(&dump), 5, "{dump}");
}

/// The divisor is a constant once `dv` is inlined.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn division_by_an_inlined_constant_takes_no_divide() {
    const SRC: &str = "static int dv(int a, int d) { return a / d; }\n\
        int tenth(int a) { return dv(a, 10); }\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "tenth");
    m.expect(!ws.iter().any(|&w| w & 0x7FE0_F800 == 0x1AC0_0800), || {
        format!("aarch64: a hardware divide: {ws:08x?}")
    });
    let insns = x64(SRC, "tenth");
    let divides = |i: &X64Insn| i.op == 0xF7 && i.modrm.is_some_and(|b| (b >> 3) & 7 >= 6);
    m.expect(!insns.iter().any(divides), || {
        format!("x86-64: a hardware divide: {insns:x?}")
    });
    m.finish();
}

/// `a[i] * a[i]` reads the element once.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn repeated_indexed_load_reads_memory_once() {
    const SRC: &str = "long sq(const int *a, int i) { return (long)a[i] * a[i]; }\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "sq");
    // `ldrsw` with a register offset.
    let n = ws
        .iter()
        .filter(|&&w| w & 0xFFE0_0C00 == 0xB8A0_0800)
        .count();
    m.expect(n == 1, || format!("aarch64: {n} loads: {ws:08x?}"));
    let insns = x64(SRC, "sq");
    let n = insns
        .iter()
        .filter(|i| i.op == 0x63 && !i.reg_form())
        .count();
    m.expect(n == 1, || format!("x86-64: {n} loads: {insns:x?}"));
    m.finish();
}

/// `free` returns nothing, so its call site has no result to extend.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn void_external_call_result_is_not_extended() {
    let mut m = Misses::default();
    let ws = a64(DROP, "drop");
    // `uxtb w0, w0`.
    m.expect(!ws.contains(&0x5300_1C00), || {
        format!("aarch64: uxtb w0: {ws:08x?}")
    });
    let insns = x64(DROP, "drop");
    // `movzx rax, al`.
    let movzx_al = |i: &X64Insn| i.op == 0x0FB6 && i.modrm == Some(0xC0);
    m.expect(!insns.iter().any(movzx_al), || {
        format!("x86-64: movzbq %al: {insns:x?}")
    });
    m.finish();
}

/// A `void` prototype reaches the binding as `void`, not as the `unsigned
/// char` whose band the tag shares, and asks for no extension; the
/// `unsigned char` of the same band asks for its own.
#[test]
fn void_binding_asks_for_no_extension() {
    use crate::badc_codegen::types::is_void_ty;
    use crate::badc_codegen::{ReturnExt, return_extension};
    let program = crate::Compiler::with_target(
        "#pragma dylib(libc, \"libc.so.6\")\n\
         #pragma binding(libc::ext_void, \"ext_void\")\n\
         #pragma binding(libc::ext_uchar, \"ext_uchar\")\n\
         void ext_void(void);\n\
         unsigned char ext_uchar(void);\n\
         int main(void) { ext_void(); return ext_uchar(); }\n"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let tag = |name: &str| {
        program
            .dylibs
            .iter()
            .flat_map(|d| d.bindings.iter())
            .find(|b| b.local_name == name)
            .unwrap_or_else(|| panic!("binding {name}"))
            .return_type_tag
            .expect("prototype on record")
    };
    assert!(is_void_ty(tag("ext_void")));
    assert!(!is_void_ty(tag("ext_uchar")));
    for target in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        assert_eq!(return_extension(tag("ext_void"), target), ReturnExt::None);
        assert_eq!(return_extension(tag("ext_uchar"), target), ReturnExt::Zero8);
    }
}

/// A binding's `signed char` prototype is recorded as that type and asks for
/// a sign extension; a binding with no prototype records none.
#[test]
fn a_signed_char_binding_is_told_from_one_without_a_prototype() {
    use crate::badc_codegen::types::Ty;
    use crate::badc_codegen::{ReturnExt, return_extension};
    let program = crate::Compiler::with_target(
        "#pragma dylib(libc, \"libc.so.6\")\n\
         #pragma binding(libc::ext_schar, \"ext_schar\")\n\
         #pragma binding(libc::ext_unseen, \"ext_unseen\")\n\
         signed char ext_schar(void);\n\
         int main(void) { return ext_schar(); }\n"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let tag = |name: &str| {
        program
            .dylibs
            .iter()
            .flat_map(|d| d.bindings.iter())
            .find(|b| b.local_name == name)
            .unwrap_or_else(|| panic!("binding {name}"))
            .return_type_tag
    };
    assert_eq!(tag("ext_schar"), Some(Ty::Char as i64));
    assert_eq!(tag("ext_unseen"), None);
    for target in [Target::LinuxX64, Target::WindowsX64, Target::LinuxAarch64] {
        assert_eq!(return_extension(Ty::Char as i64, target), ReturnExt::Sign8);
    }
}

/// A return rides the low word for the integer types narrower than the
/// register at the target: those below `long` everywhere, and `long` where
/// it is 4 bytes (LLP64).
#[test]
fn a_return_narrower_than_the_register_at_the_target_rides_the_low_word() {
    use crate::badc_codegen::return_rides_low_word;
    use crate::badc_codegen::types::Ty;
    use crate::badc_codegen::types::{unsigned_ty, void_ty};
    let targets = [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
    ];
    for target in targets {
        assert!(return_rides_low_word(
            crate::badc_codegen::types::plain_char_ty(true),
            target
        ));
        for ty in [Ty::Bool, Ty::Char, Ty::Short, Ty::Int] {
            assert!(return_rides_low_word(ty as i64, target), "{ty:?}");
            assert!(return_rides_low_word(unsigned_ty(ty as i64), target));
            assert!(!return_rides_low_word(
                crate::badc_codegen::types::add_ptr_level(ty as i64),
                target
            ));
        }
        for ty in [Ty::LongLong, Ty::Float, Ty::Double] {
            assert!(!return_rides_low_word(ty as i64, target), "{ty:?}");
        }
        let long = target.is_windows();
        assert_eq!(return_rides_low_word(Ty::Long as i64, target), long);
        assert_eq!(
            return_rides_low_word(unsigned_ty(Ty::Long as i64), target),
            long
        );
        assert!(!return_rides_low_word(void_ty(), target));
    }
}

/// A function returning a 32-bit `long` (LLP64) leaves the bits above it
/// unwritten, as one returning `int` does; under LP64 the conversion from
/// `int` widens. Both exits of a recursive one alike.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_32_bit_long_return_takes_no_widening() {
    use super::codegen::function_bytes;
    const SRC: &str = "long id(int n) { return n; }\n\
long f(int n) { if (n < 2) return n; return f(n - 1) + f(n - 2); }\n";
    // movsxd r64, r/m32.
    let widen = |i: &X64Insn| i.op == 0x63 && i.rex & 0x08 != 0;
    for (target, want) in [(Target::WindowsX64, 0), (Target::LinuxX64, 1)] {
        let obj = object_at(SRC, target, true);
        let insns = x64_insns(&function_bytes(&obj, "id"));
        assert_eq!(
            insns.iter().filter(|i| widen(i)).count(),
            want,
            "{target:?} id: {insns:x?}"
        );
    }
    let obj = object_at(SRC, Target::WindowsX64, true);
    let insns = x64_insns(&function_bytes(&obj, "f"));
    assert!(!insns.iter().any(widen), "f: {insns:x?}");
}

/// Imports returning each narrow integer type, read (`read_*`) and called for
/// effect (`drop_*`).
const NARROW_RESULTS: &str = "#pragma dylib(libc, \"libc.so.6\")\n\
    #pragma binding(libc::ext_bool, \"ext_bool\")\n\
    #pragma binding(libc::ext_uchar, \"ext_uchar\")\n\
    #pragma binding(libc::ext_short, \"ext_short\")\n\
    #pragma binding(libc::ext_ushort, \"ext_ushort\")\n\
    _Bool ext_bool(void);\n\
    unsigned char ext_uchar(void);\n\
    short ext_short(void);\n\
    unsigned short ext_ushort(void);\n\
    int read_bool(void) { return ext_bool(); }\n\
    int read_uchar(void) { return ext_uchar(); }\n\
    int read_short(void) { return ext_short(); }\n\
    int read_ushort(void) { return ext_ushort(); }\n\
    void drop_bool(void) { ext_bool(); }\n\
    void drop_uchar(void) { ext_uchar(); }\n\
    void drop_short(void) { ext_short(); }\n\
    void drop_ushort(void) { ext_ushort(); }\n";

/// `(function suffix, AArch64 word, x86-64 two-byte opcode)` of the extension
/// each narrow result takes in the return register: `uxtb w0`, `sxth x0`,
/// `uxth w0`; `movzx` / `movsx` of `al` / `ax` into `rax`.
const NARROW_EXTENSIONS: [(&str, u32, u16); 4] = [
    ("bool", 0x5300_1C00, 0x0FB6),
    ("uchar", 0x5300_1C00, 0x0FB6),
    ("short", 0x9340_3C00, 0x0FBF),
    ("ushort", 0x5300_3C00, 0x0FB7),
];

/// The host ABIs leave the bits above a narrow result unspecified, so a
/// result that is read is extended at the call site.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn read_narrow_external_result_keeps_its_extension() {
    let mut m = Misses::default();
    for (ty, word, op) in NARROW_EXTENSIONS {
        let name = format!("read_{ty}");
        let ws = a64(NARROW_RESULTS, &name);
        m.expect(ws.contains(&word), || {
            format!("aarch64 {name}: no {word:08x}: {ws:08x?}")
        });
        let insns = x64(NARROW_RESULTS, &name);
        let extends = |i: &X64Insn| i.op == op && i.rex_w() && i.modrm == Some(0xC0);
        m.expect(insns.iter().any(extends), || {
            format!("x86-64 {name}: no {op:#x} on rax: {insns:x?}")
        });
    }
    m.finish();
}

/// A result nothing reads takes no extension, whatever its width.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn unread_narrow_external_result_is_not_extended() {
    let mut m = Misses::default();
    for (ty, word, op) in NARROW_EXTENSIONS {
        let name = format!("drop_{ty}");
        let ws = a64(NARROW_RESULTS, &name);
        m.expect(!ws.contains(&word), || {
            format!("aarch64 {name}: {word:08x}: {ws:08x?}")
        });
        let insns = x64(NARROW_RESULTS, &name);
        let extends = |i: &X64Insn| i.op == op && i.modrm == Some(0xC0);
        m.expect(!insns.iter().any(extends), || {
            format!("x86-64 {name}: {op:#x} on rax: {insns:x?}")
        });
    }
    m.finish();
}

/// One function per return width, plus a callee defined here and the three
/// ways a caller reads its result: at 32 bits, at 64, and as a zero test.
const RETURN_WIDTHS: &str = "int ret_int(int n) { return n * 3; }\n\
    unsigned ret_uint(unsigned n) { return n * 3u; }\n\
    long ret_long(long n) { return n * 3; }\n\
    long widen_int(int n) { return n * 3; }\n\
    short ret_short(short n) { return (short)(n * 3); }\n\
    signed char ret_char(signed char n) { return (signed char)(n * 3); }\n\
    __attribute__((noinline)) static int callee(int n) { return n + 1; }\n\
    int caller_low(int n) { return callee(n) + 1; }\n\
    long caller_wide(int n) { return callee(n); }\n\
    int caller_test(int n) { if (callee(n)) return 7; return 9; }\n";

/// An `int` / `unsigned` result occupies the low word of the return
/// register and bits 32..63 carry none of it, so the epilogue renormalizes
/// nothing. A `long` return reads the whole register and keeps its
/// extension, and a `short` / `char` return keeps the narrowing to its own
/// width -- that width is part of the result.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_low_word_return_is_not_renormalized() {
    let mut m = Misses::default();
    // `sxth x0, w0` / `sxtb x0, w0`, and `movsx rax, ax` / `movsx rax, al`.
    for (name, extended, word, op) in [
        ("ret_int", false, 0x9340_7C00u32, 0x63u16),
        ("ret_uint", false, 0x2A00_03E0, 0x89),
        ("ret_long", false, 0x9340_7C00, 0x63),
        ("widen_int", true, 0x9340_7C00, 0x63),
        ("ret_short", true, 0x9340_3C00, 0x0FBF),
        ("ret_char", true, 0x9340_1C00, 0x0FBE),
    ] {
        let ws = a64(RETURN_WIDTHS, name);
        // Every shape here extends the return register, so the word is exact.
        let a64_has = ws.contains(&word);
        m.expect(a64_has == extended, || {
            format!("aarch64 {name}: {word:08x} present={a64_has}: {ws:08x?}")
        });
        let insns = x64(RETURN_WIDTHS, name);
        let x64_has = insns
            .iter()
            .any(|i| i.op == op && i.modrm == Some(0xC0) && (op == 0x89 || i.rex_w()));
        m.expect(x64_has == extended, || {
            format!("x86-64 {name}: {op:#x} present={x64_has}: {insns:x?}")
        });
    }
    m.finish();
}

/// The reading side widens the result instead: a caller that reads a
/// same-unit `int` call at 64 bits extends it, one that reads its low word
/// or tests it against zero does not.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_call_result_is_extended_where_it_is_read_wide() {
    let mut m = Misses::default();
    for (name, extended) in [
        ("caller_low", false),
        ("caller_wide", true),
        ("caller_test", false),
    ] {
        let ws = a64(RETURN_WIDTHS, name);
        // The argument's own entry extension sits ahead of the `bl`.
        let after_call = ws.iter().position(|&w| w & 0xFC00_0000 == 0x9400_0000);
        let tail = &ws[after_call.map_or(0, |i| i + 1)..];
        m.expect(tail.iter().any(|&w| a64_is_sxtw(w)) == extended, || {
            format!("aarch64 {name}: sxtw after the call != {extended}: {ws:08x?}")
        });
        let insns = x64(RETURN_WIDTHS, name);
        let after = insns.iter().position(|i| i.op == 0xE8).map_or(0, |i| i + 1);
        m.expect(
            insns[after..].iter().any(X64Insn::is_movsxd_rr) == extended,
            || format!("x86-64 {name}: movslq after the call != {extended}: {insns:x?}"),
        );
    }
    m.finish();
}

/// No lowering in `drop` writes x19, so the frame has no slot for it.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_external_call_alone_does_not_save_x19() {
    let ws = a64(DROP, "drop");
    let saves = |w: u32| {
        let str_sp = w & 0xFFC0_03FF == 0xF900_03F3 || w & 0xFFE0_0FFF == 0xF800_0FF3;
        let pair = w & 0x7E40_0000 == 0x2800_0000 && (w & 31 == 19 || (w >> 10) & 31 == 19);
        str_sp || pair
    };
    assert!(!ws.iter().any(|&w| saves(w)), "x19 saved: {ws:08x?}");
}

/// x19 is saved in exactly the functions a lowering writes it in. Capped to
/// one or two registers per bank, a modulo's dividend, divisor and result all
/// spill and the quotient takes x19; with a register to spare it does not.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_x19_is_saved_exactly_where_it_is_written() {
    const SRC: &str = "long rem(long a, long b, long c, long d, long n) {\n\
        long acc = 0;\n\
        for (long i = 0; i < n; i++) {\n\
            long r = a % b;\n\
            acc = (acc ^ i) + (acc * 3) + (i * 5) + r;\n\
        }\n\
        return acc + a + b + c + d;\n}\n";
    // `sdiv` / `udiv` into x19; `str x19, [sp, #imm]` or the pre-indexed form.
    let divides_into_x19 = |w: u32| w & 0xFFE0_F81F == 0x9AC0_0813;
    let saves_x19 = |w: u32| w & 0xFFC0_03FF == 0xF900_03F3 || w & 0xFFE0_0FFF == 0xF800_0FF3;
    let mut written = 0;
    for caps in [(1, 1), (2, 2), (3, 3), (usize::MAX, usize::MAX)] {
        let ws = function_words(&object_with_pool(SRC, Target::LinuxAarch64, caps), "rem");
        let writes = ws.iter().any(|&w| divides_into_x19(w));
        let saves = ws.iter().any(|&w| saves_x19(w));
        assert_eq!(writes, saves, "caps {caps:?}: {ws:08x?}");
        written += usize::from(writes);
    }
    assert!(written > 0, "no cap reached the spilled modulo");
}

/// The bias of a signed division by 2 is the sign bit: one logical shift.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn signed_halving_reads_the_sign_bit_once() {
    let mut m = Misses::default();
    let ws = a64(MID, "mid");
    // `asr xd, xn, #63`.
    m.expect(!ws.iter().any(|&w| w & 0xFFFF_FC00 == 0x937F_FC00), || {
        format!("aarch64: asr #63: {ws:08x?}")
    });
    let insns = x64(MID, "mid");
    let sar63 = |i: &X64Insn| {
        i.op == 0xC1 && i.rex_w() && i.imm == 63 && i.modrm.is_some_and(|b| (b >> 3) & 7 == 7)
    };
    m.expect(!insns.iter().any(sar63), || {
        format!("x86-64: sar $63: {insns:x?}")
    });
    m.finish();
}

/// The words of the return a function's first conditional branch takes,
/// when that branch comes ahead of the frame and the return touches no
/// memory.
fn a64_early_return(ws: &[u32]) -> Option<&[u32]> {
    let guard = ws
        .iter()
        .enumerate()
        .position(|(i, &w)| matches!(a64_branch(w, i), Some((_, false))))?;
    let t = usize::try_from(a64_branch(ws[guard], guard)?.0).ok()?;
    let r = t + ws.get(t..)?.iter().position(|&w| w == 0xD65F_03C0)?;
    // Loads and stores have op0 bits 27 and 25 as 1 and 0.
    if ws[t..r].iter().any(|&w| (w >> 25) & 0b101 == 0b100) {
        return None;
    }
    // A pre-indexed store or pair through sp, or `sub sp, sp, #imm`.
    let moves_sp = |w: u32| {
        let rn_sp = (w >> 5) & 31 == 31;
        (w & 0x3B20_0C00 == 0x3800_0C00 && rn_sp)
            || (w & 0x3FC0_0000 == 0x2980_0000 && rn_sp)
            || w & 0xFF80_03FF == 0xD100_03FF
    };
    let frame = ws.iter().position(|&w| moves_sp(w));
    frame.is_none_or(|f| guard < f).then(|| &ws[t..=r])
}

/// The base case of `walk` reaches its `ret` without building the frame: the
/// test comes ahead of the frame and the return it branches to touches no
/// memory.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn early_return_precedes_the_frame() {
    let mut m = Misses::default();
    let ws = a64(WALK, "walk");
    m.expect(a64_early_return(&ws).is_some(), || {
        format!("aarch64: no bare return ahead of the frame: {ws:08x?}")
    });
    let insns = x64(WALK, "walk");
    let guard = insns.iter().position(X64Insn::is_jcc);
    let bare =
        guard.and_then(|g| {
            let t = insns.iter().position(|i| i.at == insns[g].target())?;
            let r = t + insns[t..].iter().position(|i| i.op == 0xC3)?;
            Some(!insns[t..r].iter().any(|i| {
                matches!(i.op, 0x50..=0x5F | 0xC9) || i.modrm.is_some_and(|m| m >> 6 != 3)
            }))
        });
    m.expect(bare == Some(true), || {
        format!("x86-64: the test's target is no bare return: {insns:x?}")
    });
    let frame = insns.iter().position(|i| matches!(i.op, 0x50..=0x57));
    m.expect(guard.is_some_and(|g| frame.is_none_or(|f| g < f)), || {
        format!("x86-64: the frame precedes the guard: {insns:x?}")
    });
    m.finish();
}

/// Under FENV_ACCESS the multiply's overflow flag is the program's to test
/// (C17 7.6.1p2), so the early return does not skip the multiply: it runs
/// ahead of the test, whatever the function returns.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn fenv_access_keeps_floating_work_ahead_of_an_early_return() {
    const SRC: &str = "\
#pragma STDC FENV_ACCESS ON
extern double g(double x);
int fi(double a, double b, int n) {
    double t = a * b;
    if (n == 0) return 0;
    return (int)g(t) * n;
}
double fd(double a, double b, int n) {
    double t = a * b;
    if (n == 0) return 0;
    return g(t) * n;
}
";
    for name in ["fi", "fd"] {
        let x = x64(SRC, name);
        let mul = (x.iter()).position(|i| i.op == 0x0F59).expect("mulsd");
        let jcc = (x.iter())
            .position(|i| (0x70..=0x7F).contains(&i.op) || (0x0F80..=0x0F8F).contains(&i.op))
            .expect("the test's branch");
        assert!(
            mul < jcc,
            "{name} x64: mulsd ({mul}) after the branch ({jcc}): {x:x?}"
        );
        let a = a64(SRC, name);
        let mul = (a.iter())
            .position(|&w| w & 0xFFE0_FC00 == 0x1E60_0800)
            .expect("fmul");
        let br = (a.iter())
            .position(|&w| w & 0xFF00_0010 == 0x5400_0000 || w & 0x7E00_0000 == 0x3400_0000)
            .expect("the test's branch");
        assert!(
            mul < br,
            "{name} a64: fmul ({mul}) after the branch ({br}): {a:08x?}"
        );
    }
}

/// `b - t` with `t` already in the result register needs no staging copy.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_reversed_subtract_takes_no_staging_copy() {
    const SRC: &str = "long sub_rev(long a, long b) { long t = a * 3; return b - t; }\n";
    let insns = x64(SRC, "sub_rev");
    assert!(insns.len() <= 4, "{} instructions: {insns:x?}", insns.len());
}

/// A reversed floating quotient keeps the divisor out of the result's
/// register, so `divsd` reads it where it was computed, not from one of
/// the scratch registers xmm13..xmm15.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_reversed_fp_quotient_takes_no_staging_copy() {
    const SRC: &str = "double fdiv_rev(double a, double b) { double t = a * 3.0; return b / t; }\n";
    let insns = x64(SRC, "fdiv_rev");
    let div = insns.iter().find(|i| i.op == 0x0F5E);
    assert!(div.is_some_and(|d| d.regs().1 < 13), "{insns:x?}");
}

fn saves_rcx(i: &X64Insn) -> bool {
    matches!(i.op, 0x51 | 0x59) && i.rex & 1 == 0
}

/// A variable shift in a loop takes `shlx` / `shrx`, which read the
/// count in whatever register holds it and write no flags (BMI2, the
/// x86-64-v3 baseline), so rcx is neither saved nor reserved.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_variable_shift_saves_no_rcx() {
    const SRC: &str = "unsigned long ones(unsigned long v, int n) {\n\
        unsigned long acc = 0;\n\
        for (int i = 0; i < n; i++) acc += (v >> i) & 1;\n\
        return acc;\n}\n";
    let insns = x64(SRC, "ones");
    assert!(!insns.iter().any(saves_rcx), "{insns:x?}");
    assert!(insns.iter().any(|i| i.op == 0x38F7), "no shrx: {insns:x?}");
}

/// A value that arrives in rcx and is read after a variable shift -- a
/// fourth parameter -- stays in rcx: the shift's count rides its own
/// register, so nothing is saved or moved.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_variable_shift_leaves_a_live_value_in_rcx() {
    const SRC: &str =
        "long past_fourth(long x, long c, long z, long k) { return (x << c) + k + z; }\n";
    let insns = x64(SRC, "past_fourth");
    assert!(!insns.iter().any(saves_rcx), "{insns:x?}");
    assert!(insns.iter().any(|i| i.op == 0x38F7), "no shlx: {insns:x?}");
}

/// `push r` or `pop r` of a low register `r`.
fn saves(i: &X64Insn, r: u16) -> bool {
    (i.op == 0x50 + r || i.op == 0x58 + r) && i.rex & 1 == 0
}

/// A one-operand `mul`, `imul`, `div` or `idiv`: the F7 group, /4 to /7.
fn uses_rdx_rax(i: &X64Insn) -> bool {
    i.op == 0xF7 && i.modrm.is_some_and(|m| (m >> 3) & 7 >= 4)
}

/// A division, a remainder and a division by a constant (a high multiply)
/// save neither rax nor rdx when neither holds a value across them, on
/// either x86-64 convention and at either width.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_division_saves_nothing_it_does_not_clobber() {
    const SRC: &str = "long q2(long a, long b) { return a / b * 3; }\n\
        long r2(long a, long b) { return a % b + 1; }\n\
        unsigned long uq(unsigned long a, unsigned long b) { return a / b; }\n\
        int iq(int a, int b, int c) { return a / b + c; }\n\
        unsigned ur(unsigned a, unsigned b) { return a % b; }\n\
        long long by7(long long a) { return a / 7; }\n";
    let mut m = Misses::default();
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let obj = object_at(SRC, target, true);
        for name in ["q2", "r2", "uq", "iq", "ur", "by7"] {
            let insns = x64_insns(&function_bytes(&obj, name));
            let saved = insns.iter().any(|i| saves(i, 0) || saves(i, 2));
            m.expect(insns.iter().any(uses_rdx_rax) && !saved, || {
                format!("{target:?} {name}: {insns:x?}")
            });
        }
    }
    m.finish();
}

/// Eight values live across a division, one more than the seven
/// caller-saved registers outside rdx:rax, leave one in rax or rdx, which
/// the division keeps around itself -- pushed, or stored below rsp in a
/// frame with no pointer -- and it keeps nothing in the other.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_division_saves_the_one_of_rdx_rax_a_live_value_holds() {
    const SRC: &str = "long keep(long a, long b, long c, long d, long e, const long *p) {\n\
        long x = p[0], y = p[1], z = p[2];\n\
        long q = a / b;\n\
        return q + a + b + c + d + e + x + y + z;\n}\n";
    let insns = x64(SRC, "keep");
    let Some(div) = insns.iter().position(uses_rdx_rax) else {
        panic!("no division: {insns:x?}");
    };
    // `mov [rsp + d], r` / `mov r, [rsp + d]` of a low register `r`.
    let sp_move = |i: &X64Insn, op: u16, r: u8| {
        i.op == op
            && i.rex & 4 == 0
            && i.modrm
                .is_some_and(|m| (m >> 3) & 7 == r && m & 7 == 4 && m >> 6 != 3)
            && i.sib.is_some_and(|s| s & 7 == 4)
    };
    let kept = |r: u8| {
        let (before, after) = insns.split_at(div);
        let pushed = before
            .iter()
            .any(|i| i.op == 0x50 + u16::from(r) && i.rex & 1 == 0)
            && after
                .iter()
                .any(|i| i.op == 0x58 + u16::from(r) && i.rex & 1 == 0);
        let stored =
            before.iter().any(|i| sp_move(i, 0x89, r)) && after.iter().any(|i| sp_move(i, 0x8B, r));
        pushed || stored
    };
    assert!(kept(0) != kept(2), "{insns:x?}");
}

/// The parameter's entry extension reads the incoming register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn parameter_entry_extension_is_one_instruction() {
    let mut m = Misses::default();
    let ws = a64(WALK, "walk");
    let copy_then_extend = ws.windows(2).any(|p| {
        let mov = p[0] & 0xFFE0_FFE0 == 0xAA00_03E0;
        let rd = p[0] & 31;
        mov && a64_is_sxtw(p[1]) && p[1] & 31 == rd && (p[1] >> 5) & 31 == rd
    });
    m.expect(!copy_then_extend, || {
        format!("aarch64: mov + sxtw: {ws:08x?}")
    });
    let insns = x64(WALK, "walk");
    let copy_then_extend = insns.windows(2).any(|p| {
        let mov = matches!(p[0].op, 0x89 | 0x8B) && p[0].rex_w() && p[0].reg_form();
        let rd = if p[0].op == 0x89 {
            p[0].regs().1
        } else {
            p[0].regs().0
        };
        mov && p[1].is_movsxd_rr() && p[1].regs() == (rd, rd)
    });
    m.expect(!copy_then_extend, || {
        format!("x86-64: mov + movslq: {insns:x?}")
    });
    m.finish();
}

/// Each narrow kind converts in its entry move, also where the home is the
/// incoming register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn narrow_parameter_converts_in_its_entry_move() {
    const SRC: &str = "long w8(signed char c) { return c; }\n\
        long w16(short s) { return s; }\n\
        long w32(int n) { return n; }\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    // `sxtb` / `sxth` / `sxtw x0, w0`; `movsbq %dil` / `movswq %di` /
    // `movslq %edi` into %rax.
    for (name, sbfm, op) in [
        ("w8", 0x9340_1C00, 0x0FBE),
        ("w16", 0x9340_3C00, 0x0FBF),
        ("w32", 0x9340_7C00, 0x63),
    ] {
        let ws = a64(SRC, name);
        m.expect(ws == [sbfm, RET], || format!("aarch64 {name}: {ws:08x?}"));
        let insns = x64(SRC, name);
        let one = insns.len() == 2
            && insns[0].op == op
            && insns[0].rex_w()
            && insns[0].regs() == (0, 7)
            && insns[1].op == 0xC3;
        m.expect(one, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// No `int` extension or `unsigned` mask precedes a direct, indirect,
/// library or variadic call taking the argument in the low word (`wrap` of
/// `tail_call_outside_return_block.c`); a narrower argument keeps its
/// extension to 32 bits.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_32_bit_argument_is_passed_without_extension() {
    const SRC: &str = "#include <stdio.h>\n\
        #include <string.h>\n\
        struct node;\n\
        struct node *make(unsigned flags, unsigned order, void *policy,\n\
                          unsigned long index, int slot);\n\
        struct node *wrap(unsigned flags, unsigned order, void *policy,\n\
                          unsigned long index, int slot) {\n\
            return make(flags | 0x40000, order, policy, index, slot);\n\
        }\n\
        struct ops { long (*op)(unsigned, int); };\n\
        long through(const struct ops *o, unsigned a, int b) { return o->op(a | 1, b); }\n\
        void fill(char *p, unsigned c, unsigned long n) { memset(p, c | 1, n); }\n\
        long take8(signed char c);\n\
        long narrow(long v) { return take8((signed char)v); }\n\
        int show(int x) { return printf(\"%d\\n\", x + 1); }\n";
    // SBFM of either width, the `sxt*` forms; `movsx` of each width.
    let sbfm = |ws: &[u32]| {
        ws.iter()
            .filter(|&&w| w & 0x7F80_0000 == 0x1300_0000)
            .count()
    };
    let movsx = |insns: &[X64Insn]| {
        insns
            .iter()
            .filter(|i| matches!(i.op, 0x63 | 0x0FBE | 0x0FBF))
            .count()
    };
    let mut m = Misses::default();
    for (name, extends) in [
        ("wrap", 0),
        ("through", 0),
        ("fill", 0),
        ("narrow", 1),
        ("show", 0),
    ] {
        let ws = a64(SRC, name);
        let masks = ws.iter().filter(|&&w| a64_is_mask(w)).count();
        m.expect(sbfm(&ws) == extends && masks == 0, || {
            format!("aarch64 {name}: {extends} sxt* and no mask expected: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        let masks = insns.iter().filter(|i| x64_is_mask(i)).count();
        m.expect(movsx(&insns) == extends && masks == 0, || {
            format!("x86-64 {name}: {extends} movsx and no mask expected: {insns:x?}")
        });
    }
    m.finish();
}

/// The `int` entry conversion is left out where only the low word is read;
/// a `signed char` one is not, since it sets the low word too.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn parameter_conversion_follows_the_bits_read() {
    const SRC: &str = "void put(int n, int *p) { *p = n; }\n\
        void put8(signed char c, int *p) { *p = c; }\n";
    // SBFM of either width: the `sxt*` forms.
    let sbfm = |ws: &[u32]| {
        ws.iter()
            .filter(|&&w| w & 0x7F80_0000 == 0x1300_0000)
            .count()
    };
    let movsx = |insns: &[X64Insn]| {
        insns
            .iter()
            .filter(|i| matches!(i.op, 0x63 | 0x0FBE | 0x0FBF))
            .count()
    };
    let mut m = Misses::default();
    let ws = a64(SRC, "put");
    m.expect(sbfm(&ws) == 0, || format!("aarch64 put: {ws:08x?}"));
    let ws = a64(SRC, "put8");
    m.expect(sbfm(&ws) == 1, || format!("aarch64 put8: {ws:08x?}"));
    let insns = x64(SRC, "put");
    m.expect(movsx(&insns) == 0, || format!("x86-64 put: {insns:x?}"));
    let insns = x64(SRC, "put8");
    m.expect(movsx(&insns) == 1, || format!("x86-64 put8: {insns:x?}"));
    m.finish();
}

/// Nothing reads the counter above bit 31: the multiply, the increment and
/// the 32-bit compare use its low word. The one extension left is the result's.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn unread_block_exit_value_keeps_no_extension() {
    const SRC: &str = "int low_only(int n) {\n\
        int s = 0;\n\
        for (int i = 0; i < n; i++) s += i * 3;\n\
        return s;\n}\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "low_only");
    let n = ws.iter().filter(|&&w| a64_is_sxtw(w)).count();
    m.expect(n <= 1, || format!("aarch64: {n} sxtw: {ws:08x?}"));
    let insns = x64(SRC, "low_only");
    let n = insns.iter().filter(|i| i.is_movsxd_rr()).count();
    m.expect(n <= 1, || format!("x86-64: {n} movslq: {insns:x?}"));
    m.finish();
}

/// `sqrt` lowers to one instruction, which needs no frame and no scratch.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn inline_intrinsic_keeps_the_leaf_frameless() {
    const SRC: &str = "#include <math.h>\ndouble root(double x) { return sqrt(x); }\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "root");
    m.expect(ws.len() == 2, || format!("aarch64: {ws:08x?}"));
    let insns = x64(SRC, "root");
    m.expect(insns.len() == 2, || format!("x86-64: {insns:x?}"));
    m.finish();
}

/// `stp x29, x30, [sp, #imm]`, pre-indexed or at an offset: the frame record.
fn a64_is_frame_record(w: u32) -> bool {
    matches!(w & 0xFFC0_0000, 0xA980_0000 | 0xA900_0000)
        && w & 31 == 29
        && (w >> 10) & 31 == 30
        && (w >> 5) & 31 == 31
}

fn a64_has_frame_record(ws: &[u32]) -> bool {
    ws.iter().any(|&w| a64_is_frame_record(w))
}

/// `push rbp`.
fn x64_has_frame_record(insns: &[X64Insn]) -> bool {
    insns.iter().any(|i| i.op == 0x55 && i.rex == 0)
}

/// `munchausen.c`'s predicate: the loop's values fit the caller-saved
/// registers once the reads of instructions no emitter lowers -- the
/// division's pieces the value numbering merged away -- keep nothing live,
/// so neither target saves a register or takes a frame.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn munchausen_predicate_is_a_frameless_leaf() {
    const SRC: &str = "int cache[10];\n\
        _Bool is_munchausen(const int number) {\n\
        int n = number;\n\
        int total = 0;\n\
        while (n > 0) {\n\
            int digit = n % 10;\n\
            total += cache[digit];\n\
            if (total > number) return 0;\n\
            n = n / 10;\n\
        }\n\
        return total == number;\n}\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "is_munchausen");
    m.expect(!a64_has_frame_record(&ws), || format!("aarch64: {ws:08x?}"));
    let insns = x64(SRC, "is_munchausen");
    let pushes = insns.iter().any(|i| matches!(i.op, 0x50..=0x57));
    m.expect(!pushes, || format!("x86-64: {insns:x?}"));
    m.finish();
}

/// Intrinsics that lower to register and memory instructions leave a leaf
/// without a frame record: the rounding and absolute-value forms, a trap, a
/// `va_list` walked by the cursor or System V forms, and a thread-local
/// access that is no call.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn register_only_intrinsics_keep_the_leaf_frameless() {
    const SRC: &str = "#include <math.h>\n\
        _Thread_local int tv;\n\
        double rounds(double x) { return floor(x) + ceil(x) + trunc(x) + fabs(x); }\n\
        float rootf(float x) { return sqrtf(x); }\n\
        void trap(void) { __builtin_trap(); }\n\
        int tls(void) { return tv; }\n";
    let mut m = Misses::default();
    for name in ["rounds", "rootf", "trap", "tls"] {
        let ws = a64(SRC, name);
        m.expect(!a64_has_frame_record(&ws), || {
            format!("aarch64 {name}: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        m.expect(!x64_has_frame_record(&insns), || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// An intrinsic whose lowering reads the frame pointer, the stack pointer or
/// the return slot, or moves the stack pointer, keeps the frame record in a
/// function that holds nothing else. The stack pointer a function reads is
/// then not above the frame pointer another reads at the same depth, which
/// `register_var_stack_pointer.c` checks at run time.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn frame_bound_intrinsics_keep_the_frame_record() {
    const SRC: &str = "#include <stdarg.h>\n\
        #if defined(__x86_64__)\n\
        #define SP \"rsp\"\n\
        #else\n\
        #define SP \"sp\"\n\
        #endif\n\
        void *frame(void) { return __builtin_frame_address(0); }\n\
        void *ret(void) { return __builtin_return_address(0); }\n\
        unsigned long stack(void) { register unsigned long sp asm(SP); return sp; }\n\
        void copy(va_list *d, va_list *s) { va_copy(*d, *s); }\n\
        long first(int n, ...) { va_list ap; va_start(ap, n); long r = va_arg(ap, long);\n\
            va_end(ap); return r; }\n";
    let mut m = Misses::default();
    for name in ["frame", "ret", "stack", "copy", "first"] {
        let ws = a64(SRC, name);
        m.expect(a64_has_frame_record(&ws), || {
            format!("aarch64 {name}: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        m.expect(x64_has_frame_record(&insns), || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// The Mach-O thread-local access calls the descriptor's routine through
/// `blr`, which overwrites x30: the same function that is a frameless leaf on
/// ELF keeps its frame record there.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn macho_thread_local_access_keeps_the_frame_record() {
    const SRC: &str = "_Thread_local int tv;\nint tls(void) { return tv; }\n";
    let ws = function_words(&object_at(SRC, Target::MacOSAarch64, true), "tls");
    // `blr xn`.
    assert!(
        ws.iter().any(|&w| w & 0xFFFF_FC1F == 0xD63F_0000),
        "{ws:08x?}"
    );
    assert!(a64_has_frame_record(&ws), "{ws:08x?}");
}

/// The x86-64 frame of `walk`: a 16-byte `sub` fits the imm8 form, a
/// callee-saved register is saved by `push`, and zeroing a low register
/// needs no REX.W.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_frame_takes_the_short_encodings() {
    let mut m = Misses::default();
    let insns = x64(WALK, "walk");
    let long_sub =
        |i: &X64Insn| i.op == 0x81 && i.modrm == Some(0xEC) && i8::try_from(i.imm).is_ok();
    m.expect(!insns.iter().any(long_sub), || {
        format!("`sub rsp, imm32` for a small frame: {insns:x?}")
    });
    // `push rbx`.
    m.expect(insns.iter().any(|i| i.op == 0x53 && i.rex == 0), || {
        format!("rbx saved by a store: {insns:x?}")
    });
    let insns = x64(COUNT_ZERO, "count_zero");
    let wide_zero =
        |i: &X64Insn| i.op == 0x31 && i.rex == 0x48 && i.reg_form() && i.regs().0 == i.regs().1;
    m.expect(!insns.iter().any(wide_zero), || {
        format!("`xor r64, r64` on a low register: {insns:x?}")
    });
    m.finish();
}

/// A 32-bit zero test of a sum whose high half nothing else reads branches
/// on the low word: `cbz w` / `test r32`, with no compare and no entry
/// extension of the operands.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn wrapped_zero_test_branches_on_the_low_word() {
    const SRC: &str = "int nz(int a, int b) { if ((a + b) != 0) return 1; return 0; }\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "nz");
    // `cbz` / `cbnz` with sf = 0.
    let cbz_w = |w: u32| w & 0xFE00_0000 == 0x3400_0000;
    m.expect(ws.iter().any(|&w| cbz_w(w)), || {
        format!("aarch64: no cbz w: {ws:08x?}")
    });
    m.expect(
        !ws.iter()
            .any(|&w| a64_is_sxtw(w) || w & 0xFF20_001F == 0x7100_001F),
        || format!("aarch64: an extension or a compare: {ws:08x?}"),
    );
    let insns = x64(SRC, "nz");
    let test32 = |i: &X64Insn| i.op == 0x85 && !i.rex_w() && i.reg_form();
    m.expect(insns.iter().any(test32), || {
        format!("x86-64: no test r32: {insns:x?}")
    });
    m.expect(!insns.iter().any(X64Insn::is_movsxd_rr), || {
        format!("x86-64: an entry extension: {insns:x?}")
    });
    m.finish();
}

/// A branch on a 32-bit conversion of a 64-bit value tests the low word:
/// `cbz w` / `test r32`, with no sign or zero extension into a scratch
/// register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn zero_test_of_a_32_bit_conversion_branches_on_the_low_word() {
    const SRC: &str = "\
long long ls32(long long k, long long x) { long long n = 0; for (; (int)k; k += x) n++; return n; }\n\
long long lu32(long long k, long long x) { long long n = 0; for (; (unsigned)k; k += x) n++; return n; }\n";
    let mut m = Misses::default();
    for name in ["ls32", "lu32"] {
        let ws = a64(SRC, name);
        // `cbz` / `cbnz`, sf = 0 and sf = 1.
        let cbz = |w: u32, sf: u32| w & 0xFE00_0000 == 0x3400_0000 | sf << 31;
        m.expect(
            ws.iter().any(|&w| cbz(w, 0)) && !ws.iter().any(|&w| cbz(w, 1)),
            || format!("aarch64 {name}: not cbz w: {ws:08x?}"),
        );
        m.expect(
            !ws.iter().any(|&w| a64_is_sxtw(w) || a64_is_mask(w)),
            || format!("aarch64 {name}: an extension: {ws:08x?}"),
        );
        let insns = x64(SRC, name);
        let test = |i: &X64Insn| i.op == 0x85 && i.reg_form();
        m.expect(
            insns.iter().any(test) && !insns.iter().any(|i| test(i) && i.rex_w()),
            || format!("x86-64 {name}: not test r32: {insns:x?}"),
        );
        m.expect(
            !insns.iter().any(|i| i.is_movsxd_rr() || x64_is_mask(i)),
            || format!("x86-64 {name}: an extension: {insns:x?}"),
        );
    }
    m.finish();
}

/// Unoptimized, the low words of two `int` reloads decide their compare.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn unoptimized_int_compare_reads_the_low_words() {
    const SRC: &str =
        "int count(int n) { int c = 0; for (int i = 0; i < n; i++) c++; return c; }\n";
    let cmp_reg_sf_bits: Vec<u32> = a64_at(SRC, "count", false)
        .into_iter()
        .filter(|&w| w & 0x7F20_001F == 0x6B00_001F)
        .map(|w| w >> 31)
        .collect();
    assert_eq!(cmp_reg_sf_bits, [0], "aarch64: one 32-bit compare");
    let cmp_rex_w: Vec<bool> = x64_at(SRC, "count", false)
        .iter()
        .filter(|i| matches!(i.op, 0x39 | 0x3B))
        .map(|i| i.rex_w())
        .collect();
    assert_eq!(cmp_rex_w, [false], "x86-64: one 32-bit compare");
}

/// An `int` loads with a plain 32-bit `mov` unless a reader takes its high
/// word (an index, a `long` return, store or argument, a division): a local
/// unoptimized, an absolute-base table element at -O.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_int_reload_widens_only_for_a_high_word_reader() {
    const SRC: &str = "int count(int n) { int c = 0; for (int i = 0; i < n; i++) c++; return c; }\n\
long index_of(long *a, int i) { return a[i]; }\n\
long to_long(int i) { return i; }\n\
void store_long(long *p, int i) { *p = i; }\n\
long takes_long(long x);\n\
long passes(int i) { return takes_long(i); }\n\
int div2(int i) { return i / 2; }\n\
static int tab[16];\n\
int abs_get(unsigned i) { return tab[i] + 1; }\n\
long abs_get_long(unsigned i) { return tab[i]; }\n";
    let loads_at = |name: &str, optimize: bool| {
        let insns = x64_at(SRC, name, optimize);
        let movslq = insns
            .iter()
            .filter(|i| i.op == 0x63 && i.rex_w() && !i.reg_form())
            .count();
        let movl = insns
            .iter()
            .filter(|i| i.op == 0x8B && !i.rex_w() && !i.reg_form())
            .count();
        (movslq, movl)
    };
    let loads = |name: &str| loads_at(name, false);
    // The reloads an update in place leaves.
    let (movslq, movl) = loads("count");
    assert!(
        movslq == 0 && movl >= 2,
        "count: {movslq} movslq, {movl} movl"
    );
    for name in ["index_of", "to_long", "store_long", "passes", "div2"] {
        assert_eq!(loads(name).0, 1, "{name}: the reload sign-extends");
    }
    assert_eq!(
        loads_at("abs_get", true),
        (0, 1),
        "abs_get: `movl tab(,%rax,4)`"
    );
    assert_eq!(
        loads_at("abs_get_long", true),
        (1, 0),
        "abs_get_long: `movslq`"
    );
}

/// Unoptimized, `k` lives in its frame slot and the branch on `(int)k`
/// reads that slot once. It compares the low word (the loop runs while
/// bits 0..31 are not all zero), never the quadword: `cmpq $0, mem` loops
/// forever on `k = 1 << 32`.
#[cfg(badc_x86_64)]
#[test]
fn x64_low_word_test_of_a_slot_compares_four_bytes() {
    const SRC: &str = "long long lw(long long x) { long long n = 0;\n\
for (long long k = 1LL << 32; (int)k; k += x) n++; return n; }\n";
    let insns = x64_at(SRC, "lw", false);
    // `cmp r/m64, imm8` (83 /7) against 0 on a memory operand.
    let quad_zero_cmp = |i: &X64Insn| {
        i.op == 0x83
            && i.rex_w()
            && !i.reg_form()
            && i.modrm.is_some_and(|m| (m >> 3) & 7 == 7)
            && i.imm == 0
    };
    assert!(
        !insns.iter().any(quad_zero_cmp),
        "the low-word test compares the quadword: {insns:x?}"
    );
}

/// An aarch64 indirect call whose target sits in a register no argument
/// lands in calls through it; a target in a register an argument takes
/// moves out of the way first, and the call reads the copy.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_indirect_call_takes_its_target_where_the_arguments_leave_it() {
    const SRC: &str = "long call1(long (*f)(long), long a) { return f(a) + 1; }\n\
int g_x, g_y, g_out; void (*g_adder)(int *, int, int);\n\
int driver(void) { g_x = 7; g_y = 35; g_adder(&g_out, g_x, g_y); return g_out; }\n";
    let blr = |ws: &[u32]| {
        ws.iter()
            .find(|&&w| w & 0xFFFF_FC1F == 0xD63F_0000)
            .map(|&w| (w >> 5) & 31)
    };
    // `mov xd, xm` (`orr xd, xzr, xm`) into the called register.
    let copied_into = |ws: &[u32], rd: u32| {
        ws.iter()
            .any(|&w| w & 0xFFE0_FFE0 == 0xAA00_03E0 && w & 31 == rd)
    };
    let ws = a64(SRC, "driver");
    let r = blr(&ws).expect("driver calls through a register");
    assert!(
        !copied_into(&ws, r),
        "driver: the target is copied: {ws:08x?}"
    );
    let ws = a64(SRC, "call1");
    let r = blr(&ws).expect("call1 calls through a register");
    assert!(
        r != 0 && copied_into(&ws, r),
        "call1: the call reads x0 or no copy: {ws:08x?}"
    );
}

/// A call target that is also its first argument branches through that
/// register; one reloaded while every argument sits in its register, x16.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn indirect_call_targets_need_no_move() {
    const SRC: &str = "typedef long (*fself)(void *, long);\n\
long self_arg(fself f, long x) { return f((void *)f, x) + 1; }\n\
long other(long x);\n\
long spilled(long (*fp)(long, long), long a, long b) {\n\
long v0 = other(a), v1 = other(v0), v2 = other(v1), v3 = other(v2);\n\
long v4 = other(v3), v5 = other(v4), v6 = other(v5), v7 = other(v6);\n\
long v8 = other(v7), v9 = other(v8), v10 = other(v9), v11 = other(v10);\n\
long r = fp(a + v0, b - v1);\n\
return r + v0 + v1 * 2 + v2 * 3 + v3 * 4 + v4 * 5 + v5 * 6 + v6 * 7 + v7 * 8 + v8 * 9 +\n\
v9 * 10 + v10 * 11 + v11 * 12 + a + b;\n}\n";
    let blr = |ws: &[u32]| {
        ws.iter()
            .find(|&&w| w & 0xFFFF_FC1F == 0xD63F_0000)
            .map(|&w| (w >> 5) & 31)
    };
    // `mov xd, xm` (`orr xd, xzr, xm`).
    let moves = |ws: &[u32]| ws.iter().any(|&w| w & 0xFFE0_FFE0 == 0xAA00_03E0);
    let ws = a64(SRC, "self_arg");
    assert!(blr(&ws) == Some(0) && !moves(&ws), "self_arg: {ws:08x?}");
    let ws = a64(SRC, "spilled");
    assert_eq!(blr(&ws), Some(16), "spilled: {ws:08x?}");
    let call_through = |insns: &[X64Insn]| {
        insns
            .iter()
            .find(|i| i.op == 0xFF && i.reg_form() && i.modrm.is_some_and(|m| (m >> 3) & 7 == 2))
            .map(|i| i.regs().1)
    };
    // A register move other than the frame setup's `movq %rsp, %rbp`.
    let reg_move = |i: &X64Insn| matches!(i.op, 0x89 | 0x8B) && i.reg_form() && i.regs() != (4, 5);
    let insns = x64(SRC, "self_arg");
    assert!(
        call_through(&insns) == Some(7) && !insns.iter().any(reg_move),
        "x86-64 self_arg: {insns:x?}"
    );
}

/// A value whose own register hint is taken leaves the hints of the
/// values still to be colored alone, so the arguments of a call land in
/// their registers: no rotation through x16 ahead of the call.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn call_arguments_need_no_rotation() {
    const SRC: &str = "int g_x, g_y, g_out; void (*g_adder)(int *, int, int);\n\
int driver(void) { g_x = 7; g_y = 35; g_adder(&g_out, g_x, g_y); return g_out; }\n";
    let ws = a64(SRC, "driver");
    // `mov x16, xN` (`orr x16, xzr, xN`).
    let to_x16 = |w: u32| w & 0xFFE0_FFFF == 0xAA00_03F0;
    assert!(
        !ws.iter().any(|&w| to_x16(w)),
        "the arguments rotate through x16: {ws:08x?}"
    );
}

/// A self tail call under a constant accumulator -- `1 + f(x)`,
/// `f(x) - k`, `f(x) * 2` folded to a shift -- becomes a loop: the
/// functions call nothing, whether they return in each arm or once.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn tail_call_under_a_constant_accumulator_becomes_a_loop() {
    const SRC: &str = "long depth(const unsigned char *pc) { if (*pc) return 1 + depth(pc + 1); return 0; }\n\
long down(long n) { if (n) return down(n - 1) - 3; return 100; }\n\
long twice(long n) { if (n) return twice(n - 1) * 2; return 1; }\n\
long sum(long n) { return n ? n + sum(n - 1) : 0; }\n\
int narrow(int n) { int r = 0; if (n > 0) r = n + narrow(n - 1); return r; }\n";
    let mut m = Misses::default();
    for name in ["depth", "down", "twice", "sum", "narrow"] {
        let ws = a64(SRC, name);
        // `bl`
        m.expect(!ws.iter().any(|&w| w & 0xFC00_0000 == 0x9400_0000), || {
            format!("aarch64 {name}: a call: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        m.expect(!insns.iter().any(|i| i.op == 0xE8), || {
            format!("x86-64 {name}: a call: {insns:x?}")
        });
    }
    m.finish();
}

/// A branch on a mask it alone reads tests the bits in place: aarch64
/// `tbz` / `tbnz` for one bit in either half, x86-64 `test $imm` at the
/// narrowest width that holds the mask, or `bt` for a bit above them. No
/// `and` into a scratch register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn zero_test_of_a_mask_tests_the_bits_in_place() {
    const SRC: &str = "int m1(long k) { if (k & 1) return 3; return 5; }\n\
int m40(long k) { if (k & (1L << 40)) return 3; return 5; }\n\
int mneg(long k) { if (k & -8) return 3; return 5; }\n";
    let mut m = Misses::default();
    let and_imm = |w: u32| w & 0x7F80_0000 == 0x1200_0000;
    for (name, bit) in [("m1", 0), ("m40", 40)] {
        let ws = a64(SRC, name);
        let tb =
            |w: u32| w & 0x7E00_0000 == 0x3600_0000 && ((w >> 31) << 5 | (w >> 19) & 31) == bit;
        m.expect(
            ws.iter().any(|&w| tb(w)) && !ws.iter().any(|&w| and_imm(w)),
            || format!("aarch64 {name}: not tbz #{bit}: {ws:08x?}"),
        );
    }
    let slash = |i: &X64Insn| i.modrm.map_or(8, |m| (m >> 3) & 7);
    let and = |i: &X64Insn| {
        matches!(i.op, 0x21 | 0x23 | 0x24 | 0x25) || (matches!(i.op, 0x81 | 0x83) && slash(i) == 4)
    };
    type Form = fn(&X64Insn) -> bool;
    let cases: [(&str, Form); 3] = [
        ("m1", |i| i.op == 0xF6 && i.imm == 1 && !i.rex_w()),
        ("m40", |i| i.op == 0x0FBA && i.imm == 40 && i.rex_w()),
        ("mneg", |i| i.op == 0xF7 && i.imm == -8 && i.rex_w()),
    ];
    for (name, form) in cases {
        let insns = x64(SRC, name);
        m.expect(
            insns.iter().any(|i| form(i) && matches!(slash(i), 0 | 4)) && !insns.iter().any(and),
            || format!("x86-64 {name}: the mask is not tested in place: {insns:x?}"),
        );
    }
    m.finish();
}

/// A volatile element at a constant index, and a packed field at an
/// unaligned offset, are one access through the base with the offset in
/// the instruction, as a plain field is: no separate `lea` / `add`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn volatile_or_packed_access_takes_its_offset_in_the_instruction() {
    const SRC: &str = "void g(volatile unsigned *r) { r[4] = 0; }\n\
unsigned h(volatile unsigned *r) { return r[3]; }\n\
struct __attribute__((packed)) P { char c; int x; long y; };\n\
int gx(struct P *p) { return p->x; }\n\
void sy(struct P *p, long v) { p->y = v; }\n";
    let mut m = Misses::default();
    for name in ["g", "h", "gx", "sy"] {
        let ws = a64(SRC, name);
        let add_imm = |w: u32| w & 0xFF00_0000 == 0x9100_0000;
        // A load or store of one register with a non-zero immediate
        // offset: the scaled form (bit 24) or the unscaled one.
        let at_offset = |w: u32| {
            (w & 0x3B00_0000 == 0x3900_0000 && (w >> 10) & 0xFFF != 0)
                || (w & 0x3B20_0C00 == 0x3800_0000 && (w >> 12) & 0x1FF != 0)
        };
        m.expect(
            ws.iter().any(|&w| at_offset(w)) && !ws.iter().any(|&w| add_imm(w)),
            || format!("aarch64 {name}: the offset is not in the access: {ws:08x?}"),
        );
        let insns = x64(SRC, name);
        m.expect(!insns.iter().any(|i| i.op == 0x8D), || {
            format!("x86-64 {name}: a lea: {insns:x?}")
        });
    }
    m.finish();
}

/// A constant passed before and after a call is set again after it, not
/// kept across it in a callee-saved register: the registers that survive
/// the calls hold the target, `x` and the first result only.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn constant_is_not_kept_across_a_call() {
    const SRC: &str = "long twice(long (*f)(long, long, long, long, long, long, long), long x) {\n\
long a = f(x, 1, 2, 3, 4, 5, 6);\n\
return a + f(x, 6, 5, 4, 3, 2, 1);\n}\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "twice");
    // `movz` / `movn` of either width into x19..x28.
    let imm_to_saved = |w: u32| {
        w & 0x1F80_0000 == 0x1280_0000 && (w >> 29) & 3 != 3 && (19..=28).contains(&(w & 31))
    };
    m.expect(!ws.iter().any(|&w| imm_to_saved(w)), || {
        format!("aarch64: a constant in a callee-saved register: {ws:08x?}")
    });
    let insns = x64(SRC, "twice");
    let callee_saved = |r: u8| matches!(r, 3 | 12..=15);
    let imm_dst = |i: &X64Insn| match i.op {
        0xB8..=0xBF => Some((i.op as u8 & 7) | ((i.rex & 1) << 3)),
        0xC7 if i.reg_form() => Some(i.regs().1),
        _ => None,
    };
    m.expect(
        !insns.iter().any(|i| imm_dst(i).is_some_and(callee_saved)),
        || format!("x86-64: a constant in a callee-saved register: {insns:x?}"),
    );
    // rbp is a saved register where the frame keeps no frame pointer.
    let pointerless = x64_frame_reg(&insns) != RBP;
    let saves = (insns.iter())
        .filter(|i| x64_is_save(i) || pointerless && i.op == 0x55 && i.rex == 0)
        .count();
    m.expect(saves == 3, || {
        format!("x86-64: {saves} saves, not three: {insns:x?}")
    });
    m.finish();
}

/// The allocation header of `name` in `src` at `-O` on `target`: spill
/// slots and the callee-saved GPRs the prologue saves.
fn allocation_of(src: &str, name: &str, target: Target) -> (u32, Vec<u8>) {
    let (body, _) = optimized_function_full_pool(src, name, target);
    let field = |key: &str, end: char| -> &str {
        let at = body
            .find(key)
            .unwrap_or_else(|| panic!("no `{key}`: {body}"));
        let rest = &body[at + key.len()..];
        &rest[..rest.find(end).unwrap_or(rest.len())]
    };
    let spills = field("spill_count=", ' ').parse().expect("spill_count");
    let gprs = field("gpr_used=[", ']')
        .split(',')
        .filter_map(|r| r.trim().parse().ok())
        .collect();
    (spills, gprs)
}

/// The fixtures whose frames once grew on AArch64 while shrinking on
/// x86-64 spill no more on AArch64 than on x86-64, and a value spills there
/// only once every callee-saved register x20..x28 is in the prologue's
/// save list: `main` of the int128 and FMA fixtures holds every value in
/// a caller-saved register on both targets, and `main` of the vfork one,
/// whose values each take a slot of their own, fills the callee-saved
/// bank before it spills.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn aarch64_frames_spill_only_past_the_callee_saved_bank() {
    let fixture = |name: &str| {
        std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/c")
                .join(name),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let mut m = Misses::default();
    for name in ["int128_overflow_builtin.c", "fma_numeric_kernels.c"] {
        let src = fixture(name);
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let (spills, gprs) = allocation_of(&src, "main", target);
            m.expect(spills == 0 && gprs.is_empty(), || {
                format!("{name} main on {target:?}: {spills} spill slots, saves {gprs:?}")
            });
        }
    }
    let src = fixture("vfork_shared_stack_slot_reuse.c");
    let (a64_spills, a64_gprs) = allocation_of(&src, "main", Target::LinuxAarch64);
    let (x64_spills, _) = allocation_of(&src, "main", Target::LinuxX64);
    m.expect(a64_spills <= x64_spills, || {
        format!("vfork main: {a64_spills} spill slots on aarch64, {x64_spills} on x86-64")
    });
    m.expect(
        a64_spills == 0 || (20..=28).all(|r| a64_gprs.contains(&r)),
        || format!("vfork main on aarch64: {a64_spills} spill slots while saving {a64_gprs:?}"),
    );
    m.finish();
}

/// A loop body that issues every lane's loads, then every lane's operations
/// keeps more vectors live than the register file holds; reordered to keep
/// a lane's values together, it spills none and saves no callee-saved vector
/// register: the eight-lane NEON syndrome on AArch64, and a four-lane one in
/// GNU vectors on x86-64.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn a_body_issued_lane_by_stage_is_reordered_to_spill_nothing() {
    const SRC: &str = "typedef unsigned v4u __attribute__((vector_size(16)));\n\
void syndrome4(const v4u *src, v4u *out, int disks) {\n\
    v4u p0 = src[0], p1 = src[1], p2 = src[2], p3 = src[3];\n\
    v4u q0 = p0, q1 = p1, q2 = p2, q3 = p3;\n\
    const v4u k = {0x1d, 0x1d, 0x1d, 0x1d};\n\
    for (int z = 1; z < disks; z++) {\n\
        const v4u *d = src + 4 * z;\n\
        v4u d0 = d[0], d1 = d[1], d2 = d[2], d3 = d[3];\n\
        p0 ^= d0; p1 ^= d1; p2 ^= d2; p3 ^= d3;\n\
        v4u m0 = q0 >> 7, m1 = q1 >> 7, m2 = q2 >> 7, m3 = q3 >> 7;\n\
        v4u s0 = q0 << 1, s1 = q1 << 1, s2 = q2 << 1, s3 = q3 << 1;\n\
        m0 &= k; m1 &= k; m2 &= k; m3 &= k;\n\
        q0 = s0 ^ m0 ^ d0; q1 = s1 ^ m1 ^ d1; q2 = s2 ^ m2 ^ d2; q3 = s3 ^ m3 ^ d3;\n\
    }\n\
    out[0] = p0; out[1] = p1; out[2] = p2; out[3] = p3;\n\
    out[4] = q0; out[5] = q1; out[6] = q2; out[7] = q3;\n\
}\n";
    let header = |src: &str, name: &str, target: Target| {
        let (body, _) = optimized_function_full_pool(src, name, target);
        let field = |key: &str| {
            let at = body
                .find(key)
                .unwrap_or_else(|| panic!("no `{key}`: {body}"));
            let rest = &body[at + key.len()..];
            rest[..rest.find([' ', '\n']).unwrap_or(rest.len())].to_string()
        };
        (field("spill_count="), field("fp_used="))
    };
    let raid6 = super::load_fixture("neon_raid6_checksum.c");
    let mut m = Misses::default();
    for (src, name, target) in [
        (raid6.as_str(), "neon8_gen_syndrome", Target::LinuxAarch64),
        (SRC, "syndrome4", Target::LinuxX64),
    ] {
        let (spills, saved) = header(src, name, target);
        m.expect(spills == "0" && saved == "[]", || {
            format!("{name} on {target:?}: spill_count={spills} fp_used={saved}")
        });
    }
    m.finish();
}

/// The FMA form follows the operand that dies at the instruction: a
/// multiplicand whose register holds the result becomes the
/// overwritten operand of a 132/213 form (the addend then stays in
/// place), and a dying addend keeps the 231 form. No operand is
/// copied to a scratch register on the way.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_fma_form_follows_the_dying_operand() {
    const SRC: &str = "double f(double a, double b, double c) { return a * b + c; }\n\
        double acc(double x, double y) { double s = x + y; s = x * y + s; return s; }\n";
    let copies = |i: &X64Insn| matches!(i.op, 0x0F28 | 0x0F10 | 0x0F11 | 0x0F6E);
    let f = x64(SRC, "f");
    // a (xmm0) is the result register and dies at the FMA: the body is
    // one `vfmadd213sd` (dst = a, vvvv = b, rm = c) and the return.
    assert!(!f.iter().any(copies), "f copies an operand: {f:x?}");
    assert_eq!(f[0].op, 0x38A9, "{f:x?}");
    let acc = x64(SRC, "acc");
    // The addend s rides the 213 form's r/m slot in place: the fused
    // instruction directly follows the `addsd` that forms s, so no
    // operand is copied on the way.
    let fma_at = acc.iter().rposition(|i| i.op == 0x38A9).expect("the fma");
    assert_eq!(
        acc[fma_at - 1].op,
        0x0F58,
        "s forms ahead of the fma: {acc:x?}"
    );
}

/// Scalar FP arithmetic takes the VEX three-operand row when the result
/// register holds neither operand -- both stay live across the op, so
/// the two-operand row would stage a copy first -- and keeps the
/// two-operand row when the destination is the dying lhs register, the
/// copy-free case where both rows are four bytes.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_scalar_fp_arith_picks_the_vex_three_operand_row() {
    const SRC: &str = "double g, h, k;\n\
        void spread(double a, double b) {\n\
            double x = a + b; double y = a - b; double z = a * b;\n\
            g = x; h = y; k = z;\n}\n\
        double acc(double a, double b) { return a + b; }\n";
    let copies = |i: &X64Insn| matches!(i.op, 0x0F28 | 0x0F10 | 0x0F6E);
    let arith = |i: &X64Insn| matches!(i.op, 0x0F58 | 0x0F5C | 0x0F59);
    let spread = x64(SRC, "spread");
    // a and b are live across the first two ops, so their result
    // registers are distinct from both operands: the VEX rows read
    // them in place, where the two-operand rows would stage a copy.
    // The third may reuse a dying operand's register.
    assert!(
        !spread.iter().any(copies),
        "spread copies an operand: {spread:x?}"
    );
    let ops: Vec<&X64Insn> = spread.iter().filter(|i| arith(i)).collect();
    assert_eq!(ops.len(), 3, "{spread:x?}");
    assert!(ops[0].vex && ops[1].vex, "not the VEX rows: {spread:x?}");
    let acc = x64(SRC, "acc");
    // a dies at the add and the result returns in a's register: the
    // two-operand row writes in place.
    let add = acc.iter().find(|i| i.op == 0x0F58).expect("the add");
    assert!(
        !add.vex && add.len == 4,
        "not the two-operand row: {acc:x?}"
    );
}

/// A division or remainder whose operands are 32-bit values issues the
/// 32-bit form (`idiv` / `div` on the 32-bit registers, `cdq` seeding
/// edx), which is markedly faster on the x86-64-v3 baseline; a 64-bit
/// operand keeps `cqo` and the REX.W form.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_division_of_32_bit_operands_takes_the_32_bit_form() {
    const SRC: &str = "int q(int a, int b) { return a / b; }\n\
        unsigned r(unsigned a, unsigned b) { return a % b; }\n\
        long wq(long a, long b) { return a / b; }\n";
    let q = x64(SRC, "q");
    let cdq = q.iter().find(|i| i.op == 0x99).expect("cdq");
    assert_eq!(cdq.rex & 8, 0, "cdq takes no REX.W: {q:x?}");
    let idiv = q.iter().find(|i| i.op == 0xF7).expect("idiv");
    assert_eq!(idiv.rex & 8, 0, "the 32-bit idiv takes no REX.W: {q:x?}");
    let r = x64(SRC, "r");
    let div = r.iter().find(|i| i.op == 0xF7).expect("div");
    assert_eq!(div.rex & 8, 0, "the 32-bit div takes no REX.W: {r:x?}");
    let wq = x64(SRC, "wq");
    let cqo = wq.iter().find(|i| i.op == 0x99).expect("cqo");
    assert_eq!(cqo.rex & 8, 8, "cqo keeps REX.W: {wq:x?}");
    let widiv = wq.iter().find(|i| i.op == 0xF7).expect("idiv");
    assert_eq!(widiv.rex & 8, 8, "the 64-bit idiv keeps REX.W: {wq:x?}");
}

/// The divides of a function, true for the 64-bit form: x86-64's `div` /
/// `idiv` (F7 /6, /7) with REX.W, aarch64's `udiv` / `sdiv` with sf set.
fn x64_divides(insns: &[X64Insn]) -> Vec<bool> {
    let divide = |i: &&X64Insn| i.op == 0xF7 && i.modrm.is_some_and(|m| (m >> 3) & 6 == 6);
    insns.iter().filter(divide).map(X64Insn::rex_w).collect()
}

fn a64_divides(ws: &[u32]) -> Vec<bool> {
    let divide = |w: &&u32| *w & 0x7FE0_F800 == 0x1AC0_0800;
    ws.iter().filter(divide).map(|w| w >> 31 == 1).collect()
}

/// An `int` and an `unsigned` division and remainder pair each issue one
/// 32-bit divide on both targets (C99 6.5.5p6).
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_divmod_pair_shares_one_32_bit_divide() {
    const SRC: &str = "int si(int a, int b, int q, int r) {\n\
        if (a / b != q) return 1;\n\
        if (a % b != r) return 2;\n\
        if (a / b + a % b != q + r) return 3;\n\
        if (a / b * b + a % b != a) return 4;\n\
        return 0;\n}\n\
        int ui(unsigned a, unsigned b, unsigned q, unsigned r) {\n\
        if (a / b != q) return 1;\n\
        if (a % b != r) return 2;\n\
        if (a / b + a % b != q + r) return 3;\n\
        if (a / b * b + a % b != a) return 4;\n\
        return 0;\n}\n";
    for name in ["si", "ui"] {
        let insns = x64(SRC, name);
        assert_eq!(x64_divides(&insns), [false], "x86-64 {name}: {insns:x?}");
        let ws = a64(SRC, name);
        assert_eq!(a64_divides(&ws), [false], "aarch64 {name}: {ws:08x?}");
    }
}

/// A `long long` division of `int` values keeps the 64-bit `idiv`, its
/// INT_MIN / -1 being defined (C99 6.5.5p6); an `int` one under `-fwrapv`
/// does not.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_wider_division_of_int_values_keeps_the_64_bit_divide() {
    const SRC: &str = "int q(int a, int b) { return (int)((long long)a / (long long)b); }\n\
        int r(int a, int b) { return (int)((long long)a % (long long)b); }\n\
        int w(int a, int b) { return a / b; }\n";
    for name in ["q", "r"] {
        let insns = x64(SRC, name);
        assert_eq!(x64_divides(&insns), [true], "{name}: {insns:x?}");
    }
    let insns = x64_wrapv(SRC, "w");
    assert_eq!(x64_divides(&insns), [false], "{insns:x?}");
    let ws = a64_wrapv(SRC, "w");
    assert_eq!(a64_divides(&ws), [false], "{ws:08x?}");
}

/// Unoptimized, an `int` quotient and remainder take no renormalization:
/// the 64-bit divide of `int` operands leaves them in range.
#[test]
fn unoptimized_int_division_takes_no_renormalization() {
    const SRC: &str = "int h(int x, int y) { return x / y + x % y; }\n";
    let dump = ssa_dump(SRC, "h", false);
    let divides: Vec<&str> = dump
        .lines()
        .filter(|l| l.contains("op=div,") || l.contains("op=mod,"))
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert_eq!(divides.len(), 2, "{dump}");
    for v in divides {
        let read = format!("Extend {{ value={v},");
        assert!(!dump.contains(&read), "{v} renormalized: {dump}");
    }
}

/// An x86-64 two-address result takes the register of an operand that dies
/// at it, so no copy stages the operand: the timestamp halves pack with
/// `shl $32, %rdx; or %rdx, %rax`, and a chain whose operands die keeps one
/// copy, for the value read twice.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn x64_two_address_result_takes_a_dying_operand_register() {
    const SRC: &str = "unsigned long tick(void) {\n\
        unsigned long lo, hi;\n\
        __asm__ volatile(\"rdtsc\" : \"=a\"(lo), \"=d\"(hi));\n\
        return lo | (hi << 32);\n}\n\
        unsigned long mix(unsigned long a, unsigned long b, unsigned long c) {\n\
        unsigned long t = (a ^ b) * c;\n\
        return (t >> 7) ^ (t & 0xff);\n}\n";
    let copies = |insns: &[X64Insn]| {
        insns
            .iter()
            .filter(|i| matches!(i.op, 0x89 | 0x8B) && i.reg_form())
            .count()
    };
    let tick = x64(SRC, "tick");
    assert_eq!(copies(&tick), 0, "{tick:x?}");
    let mix = x64(SRC, "mix");
    assert_eq!(copies(&mix), 1, "{mix:x?}");
}

/// A register output of an inline asm statement into a scalar local is
/// the statement's own value, so the local takes no frame slot: a gsbase
/// read between two `swapgs` is `swapgs; rdgsbase %rax; swapgs; ret` and
/// nothing else, and a system-register read on AArch64
/// is `mrs; ret`. An output into a volatile local is still written to it.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn asm_register_output_keeps_the_local_out_of_the_frame() {
    const X64: &str = "__attribute__((noinline)) unsigned long rdgs(void) {\n\
unsigned long gsbase;\n\
asm volatile(\"swapgs\" ::: \"memory\");\n\
asm volatile(\"rdgsbase %0\" : \"=r\"(gsbase));\n\
asm volatile(\"swapgs\" ::: \"memory\");\n\
return gsbase;\n}\n\
__attribute__((noinline)) void keep(void) {\n\
volatile unsigned long v;\n\
asm volatile(\"rdgsbase %0\" : \"=r\"(v));\n}\n";
    const A64: &str = "__attribute__((noinline)) unsigned long tpid(void) {\n\
unsigned long v;\n\
asm volatile(\"mrs %0, tpidr_el0\" : \"=r\"(v));\n\
return v;\n}\n";
    let mut m = Misses::default();
    let bytes = function_bytes(&object_at(X64, Target::LinuxX64, true), "rdgs");
    let leaf: [u8; 12] = [
        0x0f, 0x01, 0xf8, 0xf3, 0x48, 0x0f, 0xae, 0xc8, 0x0f, 0x01, 0xf8, 0xc3,
    ];
    m.expect(bytes == leaf, || {
        format!("x86-64 rdgs: not the four-instruction leaf: {bytes:02x?}")
    });
    // `mov %rax, disp8(%rbp)` or `mov %rax, disp8(%rsp)` under omit-fp: the
    // volatile write stays. Raw bytes, since the decoder takes no `rdgsbase`.
    let bytes = function_bytes(&object_at(X64, Target::LinuxX64, true), "keep");
    m.expect(
        bytes.windows(3).any(|w| w == [0x48, 0x89, 0x45])
            || bytes.windows(4).any(|w| w == [0x48, 0x89, 0x44, 0x24]),
        || format!("x86-64 keep: no store to the volatile local: {bytes:02x?}"),
    );
    let ws = a64(A64, "tpid");
    // `mrs x0, tpidr_el0; ret`.
    m.expect(ws == [0xD53B_D040, 0xD65F_03C0], || {
        format!("aarch64 tpid: not the two-instruction leaf: {ws:08x?}")
    });
    m.finish();
}

/// Every register output of an inline asm statement is a value of its own.
/// An `rdtsc` wrapper joins its two halves in registers and `cpuid`'s
/// four outputs reach their sum, neither through the stack; outputs nothing
/// reads leave nothing past the template, so an asm `call` whose outputs
/// go unread is the call alone; on AArch64 two `mrs` outputs sum in their
/// registers, and a dead one takes x16. Every output past the first went
/// through a frame slot before.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn asm_outputs_past_the_first_are_values() {
    const X64: &str = "unsigned long rd(void) {\n\
        unsigned long low, high;\n\
        __asm__ volatile(\"rdtsc\" : \"=a\"(low), \"=d\"(high));\n\
        return low | high << 32;\n\
        }\n\
        extern void (*op)(void);\n\
        void f(void) {\n\
        unsigned long di, si;\n\
        __asm__ volatile(\"call *%[op]\" : \"=D\"(di), \"=S\"(si) : [op] \"m\"(op) : \"memory\");\n\
        }\n\
        unsigned int cpuid_sum(unsigned int leaf) {\n\
        unsigned int a, b, c, d;\n\
        __asm__ volatile(\"cpuid\" : \"=a\"(a), \"=b\"(b), \"=c\"(c), \"=d\"(d) : \"0\"(leaf), \"2\"(0));\n\
        return a + b + c + d;\n\
        }\n";
    const A64: &str = "unsigned long tp(void) {\n\
        unsigned long a, b;\n\
        __asm__ volatile(\"mrs %0, tpidr_el0\\n\\tmrs %1, tpidrro_el0\" : \"=r\"(a), \"=r\"(b));\n\
        return a + b;\n\
        }\n\
        unsigned long second(void) {\n\
        unsigned long a, b;\n\
        __asm__ volatile(\"mrs %0, tpidr_el0\\n\\tmrs %1, tpidrro_el0\" : \"=r\"(a), \"=r\"(b));\n\
        return b;\n\
        }\n";
    let obj = object_at(X64, Target::LinuxX64, true);
    let mut m = Misses::default();
    let f = function_bytes(&obj, "f");
    // call *op(%rip); ret
    m.expect(f == [0xff, 0x15, 0, 0, 0, 0, 0xc3], || {
        format!("x86-64 f: {f:02x?}")
    });
    for name in ["rd", "cpuid_sum"] {
        let insns = x64_insns(&function_bytes(&obj, name));
        let stack = insns
            .iter()
            .filter(|i| matches!(i.mem_base(), Some(4 | 5)))
            .count();
        m.expect(stack == 0, || {
            format!("x86-64 {name}: {stack} stack accesses: {insns:x?}")
        });
    }
    // rdtsc; the high half shifted and or'ed in; ret -- no frame.
    let rd = x64_insns(&function_bytes(&obj, "rd"));
    m.expect(rd.len() <= 5 && rd[0].op == 0x0F31, || {
        format!("x86-64 rd: {rd:x?}")
    });
    // mrs x0, tpidr_el0; mrs x1, tpidrro_el0; add x0, x0, x1; ret
    let ws = a64(A64, "tp");
    m.expect(
        ws == [0xD53B_D040, 0xD53B_D061, 0x8B01_0000, 0xD65F_03C0],
        || format!("aarch64 tp: {ws:08x?}"),
    );
    // mrs x16, tpidr_el0; mrs x0, tpidrro_el0; ret
    let ws = a64(A64, "second");
    m.expect(ws == [0xD53B_D050, 0xD53B_D060, 0xD65F_03C0], || {
        format!("aarch64 second: {ws:08x?}")
    });
    m.finish();
}

/// Two statements over `r` operands on x86-64: each operand is its value's
/// register, so `add2` is the read-write input's move into the return
/// register, the template and `ret`, and `mix` the template and `ret`.
/// Staged, each took a frame, a `%rbx` save and a move per operand.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn x86_asm_register_operands_bind_to_their_values() {
    const SRC: &str = "unsigned long add2(unsigned long x, unsigned long y) {\n\
        __asm__(\"add %1, %0\" : \"+r\"(x) : \"r\"(y));\n\
        return x;\n\
        }\n\
        unsigned long mix(unsigned long a, unsigned long b, unsigned long c) {\n\
        unsigned long r;\n\
        __asm__(\"lea (%1,%2), %0\\n\\txor %3, %0\" : \"=r\"(r) : \"r\"(a), \"r\"(b), \"r\"(c));\n\
        return r;\n\
        }\n";
    let obj = object_at(SRC, Target::LinuxX64, true);
    let mut m = Misses::default();
    let add2 = function_bytes(&obj, "add2");
    // mov %rdi,%rax; add %rsi,%rax; ret
    m.expect(add2 == [0x48, 0x89, 0xf8, 0x48, 0x01, 0xf0, 0xc3], || {
        format!("x86-64 add2: {add2:02x?}")
    });
    let mix = function_bytes(&obj, "mix");
    // lea (%rdi,%rsi),%rax; xor %rdx,%rax; ret
    m.expect(
        mix == [0x48, 0x8d, 0x04, 0x37, 0x48, 0x31, 0xd0, 0xc3],
        || format!("x86-64 mix: {mix:02x?}"),
    );
    m.finish();
}

/// An input in the vector register that it names (`Yz`, xmm0) leaves the other
/// operands in their values' registers: of four statements whose results feed
/// each other, each is the load of that input and its template. Staged, each
/// took two or three moves more.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn an_asm_input_in_a_named_vector_register_moves_alone() {
    const SRC: &str = "typedef long long v2di __attribute__((vector_size(16)));\n\
static inline v2di step(v2di a, v2di b, v2di k) {\n\
    __asm__(\"sha256rnds2 %2, %1, %0\" : \"+x\"(a) : \"x\"(b), \"Yz\"(k));\n\
    return a;\n\
}\n\
void rounds(v2di *s, const v2di *k) {\n\
    v2di a = s[0], b = s[1];\n\
    a = step(a, b, k[0]); b = step(b, a, k[1]);\n\
    a = step(a, b, k[2]); b = step(b, a, k[3]);\n\
    s[0] = a; s[1] = b;\n\
}\n";
    let insns = x64(SRC, "rounds");
    let moves = (insns.iter()).filter(|i| i.reg_form() && i.op != 0x38CB);
    assert_eq!((insns.len(), moves.count()), (13, 0), "{insns:x?}");
}

/// A non-volatile asm with one register output and no memory operand or
/// clobber writes no memory, so a load past it of the location just stored
/// takes the stored value: the store is the function's only memory access.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn load_past_a_register_only_asm_takes_the_stored_value() {
    const X64: &str = "long f(long *p, long x) {\n\
long y; *p = x; __asm__(\"bswap %0\" : \"=r\"(y) : \"0\"(x)); return *p + y; }\n";
    const A64: &str = "long f(long *p, long x) {\n\
long y; *p = x; __asm__(\"rev %0, %1\" : \"=r\"(y) : \"r\"(x)); return *p + y; }\n";
    let x = x64(X64, "f");
    let mem: Vec<&X64Insn> = x
        .iter()
        .filter(|i| i.modrm.is_some() && !i.reg_form())
        .collect();
    assert!(
        matches!(mem[..], [s] if s.op == 0x89),
        "x64: the load past the asm stays: {x:x?}"
    );
    // AArch64: `str` and `ldr xT, [xN, #imm]`.
    let ws = a64(A64, "f");
    assert!(
        ws.iter().any(|&w| w & 0xFFC0_0000 == 0xF900_0000)
            && !ws.iter().any(|&w| w & 0xFFC0_0000 == 0xF940_0000),
        "a64: the load past the asm stays: {ws:08x?}"
    );
}

/// A write of a D register or of a 64-bit arrangement clears bits 127:64, so
/// the low lane of a zero vector set from such a value moves nothing: the
/// fixture's `fmla .2s`, `fcvtn .2s` and `mov d, v.d[1]` results took a
/// `fmov dN, dN` each.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn low_lane_over_zero_takes_no_clear_after_a_d_register_write() {
    let src = include_str!("../../../tests/fixtures/c/arm_neon_float_vectors.c");
    let ws = a64(src, "main");
    let self_fmov_d = |w: u32| w & 0xFFFF_FC00 == 0x1E60_4000 && (w >> 5) & 31 == w & 31;
    assert!(
        !ws.iter().any(|&w| self_fmov_d(w)),
        "aarch64 main: a self `fmov d`: {ws:08x?}"
    );
}

/// A four-lane GF(2^8) syndrome over NEON intrinsics: the wrappers' asm
/// operands are their values' registers, so no memory access goes through
/// sp and the inner loop moves no vector. Staged through a frame scratch,
/// the function took 48 bytes.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn neon_intrinsic_chain_takes_no_frame() {
    const SRC: &str = "#include <arm_neon.h>\n\
void gen4(int disks, unsigned long bytes, unsigned char **dptr) {\n\
    int z0 = disks - 3;\n\
    unsigned char *p = dptr[z0 + 1], *q = dptr[z0 + 2];\n\
    uint8x16_t wd0, wq0, wp0, w10, w20, wd1, wq1, wp1, w11, w21;\n\
    uint8x16_t wd2, wq2, wp2, w12, w22, wd3, wq3, wp3, w13, w23;\n\
    const uint8x16_t x1d = vdupq_n_u8(0x1d);\n\
    for (unsigned long d = 0; d < bytes; d += 64) {\n\
        wq0 = wp0 = vld1q_u8(&dptr[z0][d + 0 * 16]); wq1 = wp1 = vld1q_u8(&dptr[z0][d + 1 * 16]); wq2 = wp2 = vld1q_u8(&dptr[z0][d + 2 * 16]); wq3 = wp3 = vld1q_u8(&dptr[z0][d + 3 * 16]);\n\
        for (int z = z0 - 1; z >= 0; z--) {\n\
            wd0 = vld1q_u8(&dptr[z][d + 0 * 16]); wd1 = vld1q_u8(&dptr[z][d + 1 * 16]); wd2 = vld1q_u8(&dptr[z][d + 2 * 16]); wd3 = vld1q_u8(&dptr[z][d + 3 * 16]);\n\
            wp0 = veorq_u8(wp0, wd0); wp1 = veorq_u8(wp1, wd1); wp2 = veorq_u8(wp2, wd2); wp3 = veorq_u8(wp3, wd3);\n\
            w20 = (uint8x16_t)vshrq_n_s8((int8x16_t)wq0, 7); w21 = (uint8x16_t)vshrq_n_s8((int8x16_t)wq1, 7); w22 = (uint8x16_t)vshrq_n_s8((int8x16_t)wq2, 7); w23 = (uint8x16_t)vshrq_n_s8((int8x16_t)wq3, 7);\n\
            w10 = vshlq_n_u8(wq0, 1); w11 = vshlq_n_u8(wq1, 1); w12 = vshlq_n_u8(wq2, 1); w13 = vshlq_n_u8(wq3, 1);\n\
            w20 = vandq_u8(w20, x1d); w21 = vandq_u8(w21, x1d); w22 = vandq_u8(w22, x1d); w23 = vandq_u8(w23, x1d);\n\
            w10 = veorq_u8(w10, w20); w11 = veorq_u8(w11, w21); w12 = veorq_u8(w12, w22); w13 = veorq_u8(w13, w23);\n\
            wq0 = veorq_u8(w10, wd0); wq1 = veorq_u8(w11, wd1); wq2 = veorq_u8(w12, wd2); wq3 = veorq_u8(w13, wd3);\n\
        }\n\
        vst1q_u8(&p[d + 0 * 16], wp0); vst1q_u8(&p[d + 1 * 16], wp1); vst1q_u8(&p[d + 2 * 16], wp2); vst1q_u8(&p[d + 3 * 16], wp3);\n\
        vst1q_u8(&q[d + 0 * 16], wq0); vst1q_u8(&q[d + 1 * 16], wq1); vst1q_u8(&q[d + 2 * 16], wq2); vst1q_u8(&q[d + 3 * 16], wq3);\n\
    }\n\
}\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "gen4");
    // A load or store whose base register is sp.
    let sp_access = |w: u32| w & 0x0A00_0000 == 0x0800_0000 && (w >> 5) & 31 == 31;
    m.expect(!ws.iter().any(|&w| sp_access(w)), || {
        format!("aarch64 gen4: the frame is used: {ws:08x?}")
    });
    // `orr vD.16b, vN.16b, vN.16b`: a vector move.
    let vmov = |w: u32| w & 0xFFE0_FC00 == 0x4EA0_1C00 && (w >> 16) & 31 == (w >> 5) & 31;
    let inner = ws
        .iter()
        .enumerate()
        .filter_map(|(i, &w)| match a64_branch(w, i) {
            Some((t, _)) if t >= 0 && t as usize <= i => Some(t as usize..=i),
            _ => None,
        })
        .min_by_key(|r| r.end() - r.start());
    m.expect(
        inner.is_some_and(|r| !ws[r].iter().any(|&w| vmov(w))),
        || format!("aarch64 gen4: the inner loop moves vectors: {ws:08x?}"),
    );
    m.finish();
}

/// The same syndrome step with each intrinsic's result passed straight to
/// the next: the statement-expression wrappers' vectors are values too, and
/// the function takes no frame.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn nested_neon_intrinsics_take_no_frame() {
    const SRC: &str = "#include <arm_neon.h>\n\
void step4(unsigned char *p, const unsigned char *d) {\n\
    const uint8x16_t x1d = vdupq_n_u8(0x1d);\n\
    uint8x16_t q0 = vld1q_u8(p), q1 = vld1q_u8(p + 16), q2 = vld1q_u8(p + 32), q3 = vld1q_u8(p + 48);\n\
    uint8x16_t m0 = vandq_u8((uint8x16_t)vshrq_n_s8((int8x16_t)q0, 7), x1d);\n\
    uint8x16_t m1 = vandq_u8((uint8x16_t)vshrq_n_s8((int8x16_t)q1, 7), x1d);\n\
    uint8x16_t m2 = vandq_u8((uint8x16_t)vshrq_n_s8((int8x16_t)q2, 7), x1d);\n\
    uint8x16_t m3 = vandq_u8((uint8x16_t)vshrq_n_s8((int8x16_t)q3, 7), x1d);\n\
    vst1q_u8(p, veorq_u8(veorq_u8(vshlq_n_u8(q0, 1), m0), vld1q_u8(d)));\n\
    vst1q_u8(p + 16, veorq_u8(veorq_u8(vshlq_n_u8(q1, 1), m1), vld1q_u8(d + 16)));\n\
    vst1q_u8(p + 32, veorq_u8(veorq_u8(vshlq_n_u8(q2, 1), m2), vld1q_u8(d + 32)));\n\
    vst1q_u8(p + 48, veorq_u8(veorq_u8(vshlq_n_u8(q3, 1), m3), vld1q_u8(d + 48)));\n\
}\n";
    let ws = a64(SRC, "step4");
    let sp_access = |w: u32| w & 0x0A00_0000 == 0x0800_0000 && (w >> 5) & 31 == 31;
    assert!(
        !ws.iter().any(|&w| sp_access(w)),
        "aarch64 step4: the frame is used: {ws:08x?}"
    );
}

/// Vector parameters and results travel in v registers (AAPCS64 6.4.2): a
/// function taking and returning `uint32x4_t` is its instructions and
/// `ret`, and a loop over parameters keeps them in registers. Stored to
/// the frame on entry and returned through it, the loop below took 49
/// instructions.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn vector_parameters_and_results_stay_in_registers() {
    const SRC: &str = "#include <arm_neon.h>\n\
uint32x4_t add2(uint32x4_t a, uint32x4_t b) { return vaddq_u32(a, b); }\n\
uint32x4_t round4(uint32x4_t a, uint32x4_t b, uint32x4_t c, uint32x4_t d, int n) {\n\
    for (int i = 0; i < n; i++) {\n\
        a = vaddq_u32(a, b); d = veorq_u32(d, a);\n\
        d = vorrq_u32(vshlq_n_u32(d, 16), vshrq_n_u32(d, 16));\n\
        c = vaddq_u32(c, d); b = veorq_u32(b, c);\n\
    }\n\
    return vaddq_u32(vaddq_u32(a, b), vaddq_u32(c, d));\n\
}\n";
    let add2 = a64(SRC, "add2");
    // `add v0.4s, v0.4s, v1.4s; ret`
    assert_eq!(
        add2,
        [0x4EA1_8400, 0xD65F_03C0],
        "aarch64 add2: {add2:08x?}"
    );
    let ws = a64(SRC, "round4");
    // Any load or store (the A64 encoding group op0 = x1x0).
    let access = |w: u32| w & 0x0A00_0000 == 0x0800_0000;
    assert!(
        !ws.iter().any(|&w| access(w)),
        "aarch64 round4: a vector goes through memory: {ws:08x?}"
    );
}

/// GNU vector arithmetic on 16-byte vectors is one SIMD instruction per
/// operator (`Inst::VecBinop`): `a * x + y` over `float` lanes is `fmul`,
/// `fadd` and `ret` on AArch64 and `mulps`, `addps` and `ret` on x86-64.
/// Lowered per lane, it took 59 instructions.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn vector_arithmetic_is_one_instruction_per_operator() {
    const SRC: &str = "typedef float v4f __attribute__((vector_size(16)));\n\
typedef int v4i __attribute__((vector_size(16)));\n\
v4f axpy(v4f a, v4f x, v4f y) { return a * x + y; }\n\
v4i mix(v4i a, v4i b) { return (a + b) ^ (a - b); }\n";
    let mut m = Misses::default();
    let axpy = a64(SRC, "axpy");
    // `fmul v0.4s, v0.4s, v1.4s; fadd v0.4s, v0.4s, v2.4s; ret`
    m.expect(axpy == [0x6E21_DC00, 0x4E22_D400, 0xD65F_03C0], || {
        format!("aarch64 axpy: {axpy:08x?}")
    });
    let mix = a64(SRC, "mix");
    m.expect(mix.len() == 4, || format!("aarch64 mix: {mix:08x?}"));
    for name in ["axpy", "mix"] {
        let insns = x64(SRC, name);
        m.expect(insns.len() <= 5, || format!("x86-64 {name}: {insns:x?}"));
        m.expect(
            insns.iter().all(|i| i.modrm.is_none() || i.reg_form()),
            || format!("x86-64 {name}: a memory operand: {insns:x?}"),
        );
    }
    // An 8-byte vector takes the 64-bit form: `add v0.4h, v0.4h, v1.4h`.
    const HALF: &str = "typedef short v4h __attribute__((vector_size(8)));\n\
v4h add4(v4h a, v4h b) { return a + b; }\n";
    let add4 = a64(HALF, "add4");
    m.expect(add4 == [0x0E61_8400, 0xD65F_03C0], || {
        format!("aarch64 add4: {add4:08x?}")
    });
    // `_mm_add_pi16` in the low half of the xmm registers: `paddw` and
    // `ret`, from 22 instructions.
    let m64 = x64(
        "#include <mmintrin.h>\n\
__m64 addw(__m64 a, __m64 b) { return _mm_add_pi16(a, b); }\n",
        "addw",
    );
    m.expect(m64.len() == 2, || format!("x86-64 addw: {m64:x?}"));
    // The SSE forms over __m64 are the instruction on the low halves:
    // `pavgb`, `pmaxsw` and `pmuludq` and `ret`, from 78, 38 and 14.
    const MMX: &str = "#include <emmintrin.h>\n\
__m64 avg(__m64 a, __m64 b) { return _mm_avg_pu8(a, b); }\n\
__m64 mx(__m64 a, __m64 b) { return _mm_max_pi16(a, b); }\n\
__m64 mu(__m64 a, __m64 b) { return _mm_mul_su32(a, b); }\n";
    for name in ["avg", "mx", "mu"] {
        let insns = x64(MMX, name);
        m.expect(insns.len() == 2, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A GNU vector wider than the SIMD registers takes each operator in
/// register-wide parts: a 32-byte `int` sum on AArch64 is two `add v.4s`
/// between the loads and the stores, a comparison, a shift and a negation
/// two of their SIMD rows, and a 64-byte sum four `add v.4s`; on x86-64
/// without AVX-512 the 64-byte sum is two `vpaddd ymm`. Each took a load,
/// an operation and a store per lane.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_wider_than_the_registers_takes_register_wide_parts() {
    const SRC: &str = "typedef int v8si __attribute__((vector_size(32)));\n\
typedef int v16si __attribute__((vector_size(64)));\n\
void add(v8si *r, const v8si *a, const v8si *b) { *r = *a + *b; }\n\
void cmp(v8si *r, const v8si *a, const v8si *b) { *r = *a < *b; }\n\
void shl(v8si *r, const v8si *a) { *r = *a << 3; }\n\
void neg(v8si *r, const v8si *a) { *r = -*a; }\n\
void add64(v16si *r, const v16si *a, const v16si *b) { *r = *a + *b; }\n";
    let mut m = Misses::default();
    // The operation's encoding with its register fields masked, its count,
    // and the function's length: the loads, the operations, the pairs of
    // stores, and `ret`.
    for (name, op, mask, ops, len) in [
        ("add", 0x4EA0_8400u32, 0xFFE0_FC00u32, 2, 8),
        ("cmp", 0x4EA0_3400, 0xFFE0_FC00, 2, 8),
        ("shl", 0x4F23_5400, 0xFFFF_FC00, 2, 6),
        ("neg", 0x6EA0_B800, 0xFFFF_FC00, 2, 6),
        ("add64", 0x4EA0_8400, 0xFFE0_FC00, 4, 15),
    ] {
        let words = a64(SRC, name);
        let n = words.iter().filter(|&&w| w & mask == op).count();
        m.expect(n == ops && words.len() == len, || {
            format!("aarch64 {name}: {words:08x?}")
        });
    }
    // Each half folds its second load into a memory-source `vpaddd`.
    let insns = x64(SRC, "add64");
    let adds = insns
        .iter()
        .filter(|i| i.vex && i.l256 && i.op == 0x0FFE && !i.reg_form())
        .count();
    m.expect(adds == 2 && insns.len() == 8, || {
        format!("x86-64 add64: {insns:x?}")
    });
    m.finish();
}

/// A 128-bit part of a wide vector spilled across a call loads from the
/// spill slot at the part's offset, from an extract
/// (`_mm256_extracti128_si256`) or a vector of the upper lanes. Each
/// loaded the whole vector into a scratch register and took the part from
/// it.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a_part_of_a_spilled_vector_loads_from_its_slot() {
    const SRC: &str = "#include <immintrin.h>\n\
typedef long long v4l __attribute__((vector_size(32)));\n\
typedef long long v2l __attribute__((vector_size(16)));\n\
void g(void);\n\
__m128i hi(__m256i v) { g(); return _mm256_extracti128_si256(v, 1); }\n\
v2l part(v4l a) { g(); return (v2l){a[2], a[3]}; }\n";
    let mut m = Misses::default();
    for name in ["hi", "part"] {
        let insns = x64(SRC, name);
        // `vmovdqu 0x10(...), %xmm0` (VEX 0F 6F) and no `vextracti128`.
        let part = insns
            .iter()
            .any(|i| i.vex && i.op == 0x0F6F && i.disp == 16);
        let extract = insns.iter().any(|i| i.vex && i.op == 0x3A39);
        m.expect(part && !extract, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A permute by a register of controls is its one instruction: `vpermilps`
/// and `vpermilpd` in their three-operand 0F38 form, and `ret`. Each was a
/// lane read per lane.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a_permute_by_a_register_is_one_instruction() {
    const SRC: &str = "#include <immintrin.h>\n\
__m256 ps(__m256 a, __m256i c) { return _mm256_permutevar_ps(a, c); }\n\
__m128d pd(__m128d a, __m128i c) { return _mm_permutevar_pd(a, c); }\n";
    let mut m = Misses::default();
    for (name, op) in [("ps", 0x380Cu16), ("pd", 0x380D)] {
        let insns = x64(SRC, name);
        m.expect(
            insns.len() == 2 && insns[0].vex && insns[0].op == op,
            || format!("x86-64 {name}: {insns:x?}"),
        );
    }
    m.finish();
}

/// SSE4.1's dot product, INSERTPS, PHMINPOSUW and MPSADBW intrinsics are
/// one instruction each, and `ret`: `vdpps` and `vinsertps` in their VEX
/// form, `phminposuw`, and `vmpsadbw`. Each was a C loop over the lanes.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn an_sse41_dot_insert_minpos_or_sad_is_one_instruction() {
    const SRC: &str = "#include <immintrin.h>\n\
__m128 dp(__m128 a, __m128 b) { return _mm_dp_ps(a, b, 0xf1); }\n\
__m128 ins(__m128 a, __m128 b) { return _mm_insert_ps(a, b, 0x5a); }\n\
__m128i mn(__m128i a) { return _mm_minpos_epu16(a); }\n\
__m128i sad(__m128i a, __m128i b) { return _mm_mpsadbw_epu8(a, b, 5); }\n";
    let mut m = Misses::default();
    for (name, op) in [
        ("dp", 0x3A40u16),
        ("ins", 0x3A21),
        ("mn", 0x3841),
        ("sad", 0x3A42),
    ] {
        let insns = x64(SRC, name);
        m.expect(insns.len() == 2 && insns[0].op == op, || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// The `__m64` forms run as their 128-bit instructions on the operands in
/// xmm registers: a lane-wise one on the operand widened by one `vmovq`, a
/// pairwise one, a pack and PALIGNR on the two operands paired by one
/// `vunpcklpd`, and the result is the low half where it stands. An
/// `__m64` widens to `__m128i` by one `vmovq` and narrows by none. Each
/// was a loop over the lanes, and the widening a trip through a general
/// register.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn the_m64_forms_are_their_128_bit_instructions() {
    const SRC: &str = "#include <tmmintrin.h>\n\
__m64 ab(__m64 a) { return _mm_abs_pi16(a); }\n\
__m64 ha(__m64 a, __m64 b) { return _mm_hadd_pi16(a, b); }\n\
__m64 al(__m64 a, __m64 b) { return _mm_alignr_pi8(a, b, 3); }\n\
__m64 pk(__m64 a, __m64 b) { return _mm_packs_pi16(a, b); }\n\
__m64 sw(__m64 a) { return _mm_shuffle_pi16(a, 0x1b); }\n\
int mm(__m64 a) { return _mm_movemask_pi8(a); }\n\
__m128i wide(__m64 a) { return _mm_movpi64_epi64(a); }\n\
__m64 lo(__m128i a) { return _mm_movepi64_pi64(a); }\n";
    let mut m = Misses::default();
    for (name, len) in [
        ("ab", 3),
        ("ha", 3),
        ("al", 3),
        ("pk", 3),
        ("sw", 3),
        ("mm", 3),
        ("wide", 2),
        ("lo", 1),
    ] {
        let insns = x64(SRC, name);
        m.expect(insns.len() == len, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// An integer SIMD intrinsic over constant vectors folds: a lane of
/// `_mm_packs_epi32` over constants is `mov $0x7fff, %eax` and `ret`, a
/// sum whose lanes agree is the splat constant, and an AArch64 lane read of
/// `vqaddq_s16` over constants is `mov` and `ret`. Each ran the instruction.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn an_integer_simd_row_over_constants_folds() {
    const X: &str = "#include <immintrin.h>\n\
int lane(void) { return _mm_extract_epi16(_mm_packs_epi32(_mm_setr_epi32(1, 70000, 3, 4), _mm_set1_epi32(9)), 1); }\n\
int mask(void) { return _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_set1_epi8(3), _mm_set1_epi8(3))); }\n\
__m128i sum(void) { return _mm_add_epi32(_mm_set1_epi32(40), _mm_set1_epi32(2)); }\n";
    let mut m = Misses::default();
    for name in ["lane", "mask"] {
        let insns = x64(X, name);
        m.expect(insns.len() == 2 && insns[0].op == 0xB8, || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    let sum = x64(X, "sum");
    let simd = |op: u16| sum.iter().any(|i| i.op == op);
    m.expect(!simd(0x0FFE), || format!("x86-64 sum: {sum:x?}"));
    const A: &str = "#include <arm_neon.h>\n\
int lane(void) { return vgetq_lane_s16(vqaddq_s16(vdupq_n_s16(30000), vdupq_n_s16(5000)), 2); }\n";
    let words = a64(A, "lane");
    // `mov x0, #0x7fff` (MOVZ) and `ret`.
    m.expect(words == [0xD28F_FFE0, 0xD65F_03C0], || {
        format!("aarch64 lane: {words:08x?}")
    });
    m.finish();
}

/// A lane of an uninitialized vector is indeterminate and reads as zero;
/// the branch it decides folds before the target passes, so the function
/// is `mov $3` and `ret` with no test, call or frame.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_branch_on_an_indeterminate_vector_lane_folds() {
    const SRC: &str = "typedef int v4 __attribute__((vector_size(16)));\n\
        void g(void);\n\
        int lane(void) { v4 x; x[1] = 3; if (x[0]) g(); return x[1]; }\n";
    let x = x64(SRC, "lane");
    assert!(x.len() == 2 && x[0].op == 0xB8, "x86-64: {x:x?}");
    let a = a64(SRC, "lane");
    assert_eq!(a.len(), 2, "aarch64: {a:08x?}");
}

/// A rounding intrinsic is its one instruction: `roundps` for
/// `_mm_floor_ps`, `vroundpd` on ymm for `_mm256_round_pd` and the
/// three-operand `vroundsd` for `_mm_ceil_sd`, and `ret`. Each was a C
/// emulation over the lane's bits.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a_rounding_intrinsic_is_one_instruction() {
    const SRC: &str = "#include <immintrin.h>\n\
__m128 fl(__m128 a) { return _mm_floor_ps(a); }\n\
__m256d rn(__m256d a) { return _mm256_round_pd(a, _MM_FROUND_TO_NEAREST_INT | _MM_FROUND_NO_EXC); }\n\
__m128d cs(__m128d d, __m128d a) { return _mm_ceil_sd(d, a); }\n";
    let mut m = Misses::default();
    // 0F3A 08 (`roundps`, legacy), 09 and 0B (VEX).
    for (name, op, vex) in [
        ("fl", 0x3A08u16, false),
        ("rn", 0x3A09, true),
        ("cs", 0x3A0B, true),
    ] {
        let insns = x64(SRC, name);
        m.expect(
            insns.len() == 2 && insns[0].vex == vex && insns[0].op == op,
            || format!("x86-64 {name}: {insns:x?}"),
        );
    }
    m.finish();
}

/// A blend intrinsic is its one instruction: `vpblendvb` and `vblendvps`
/// with the mask in the trailing register, `vblendpd` with its immediate,
/// and `ret`. Each took a select per lane.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a_blend_intrinsic_is_one_instruction() {
    const SRC: &str = "#include <immintrin.h>\n\
__m128i bv8(__m128i a, __m128i b, __m128i m) { return _mm_blendv_epi8(a, b, m); }\n\
__m256 bvps(__m256 a, __m256 b, __m256 m) { return _mm256_blendv_ps(a, b, m); }\n\
__m256d bpd(__m256d a, __m256d b) { return _mm256_blend_pd(a, b, 5); }\n";
    let mut m = Misses::default();
    // VEX 0F3A 4C, 4A and 0D.
    for (name, op) in [("bv8", 0x3A4Cu16), ("bvps", 0x3A4A), ("bpd", 0x3A0D)] {
        let insns = x64(SRC, name);
        m.expect(
            insns.len() == 2 && insns[0].vex && insns[0].op == op,
            || format!("x86-64 {name}: {insns:x?}"),
        );
    }
    m.finish();
}

/// A GNU vector shifted by a vector of counts is one shift: on x86-64 the
/// AVX2 shift by a count per lane, `vpsllvd`, `vpsravd` or `vpsrlvq`, and
/// `ret`; on AArch64 `ushl` for a left shift and `neg` and `sshl` or `ushl`
/// for a right one, and `ret`. Each took a scalar shift per lane.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_shifted_by_a_vector_is_one_shift() {
    const SRC: &str = "typedef int v4si __attribute__((vector_size(16)));\n\
typedef unsigned long long v2du __attribute__((vector_size(16)));\n\
v4si shl(v4si a, v4si c) { return a << c; }\n\
v4si sar(v4si a, v4si c) { return a >> c; }\n\
v2du shr(v2du a, v2du c) { return a >> c; }\n";
    let mut m = Misses::default();
    // VEX 0F38 47 (`vpsllv`), 46 (`vpsrav`) and 45 (`vpsrlv`).
    for (name, op) in [("shl", 0x3847u16), ("sar", 0x3846), ("shr", 0x3845)] {
        let insns = x64(SRC, name);
        m.expect(
            insns.len() == 2 && insns[0].vex && insns[0].op == op,
            || format!("x86-64 {name}: {insns:x?}"),
        );
    }
    // `ushl v0.4s, v0.4s, v1.4s`; `neg v1.4s, v1.4s` and `sshl`; `neg v1.2d`
    // and `ushl v0.2d`.
    for (name, words) in [
        ("shl", &[0x6EA1_4400u32, 0xD65F_03C0][..]),
        ("sar", &[0x6EA0_B821, 0x4EA1_4400, 0xD65F_03C0]),
        ("shr", &[0x6EE0_B821, 0x6EE1_4400, 0xD65F_03C0]),
    ] {
        let got = a64(SRC, name);
        m.expect(got == words, || format!("aarch64 {name}: {got:08x?}"));
    }
    m.finish();
}

/// A 256-bit vector of four 64-bit lanes is built in pairs: each lane a
/// load reads only for the vector goes straight into an xmm register
/// (`vmovq m64`), two pair up (`vunpcklpd`) and the pairs join
/// (`vinserti128`), with no move of the low pair over itself; lanes in
/// general registers take `vmovq` and `vpinsrq`. Each lane took a general
/// register, and the low pair a `vmovdqa` onto its own register.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a_vector_of_loaded_lanes_is_built_in_the_vector_registers() {
    const SRC: &str = "#include <immintrin.h>\n\
__m256i gather4(const long long *m, const unsigned char *s) {\n\
    return _mm256_set_epi64x(m[s[3]], m[s[2]], m[s[1]], m[s[0]]);\n\
}\n\
__m256i four(long long a, long long b, long long c, long long d) {\n\
    return _mm256_set_epi64x(d, c, b, a);\n\
}\n";
    let mut m = Misses::default();
    let count = |insns: &[X64Insn], op: u16| insns.iter().filter(|i| i.vex && i.op == op).count();
    // `vmovq m64, %xmm` (VEX F3 0F 7E), `vunpcklpd` (0F 14), `vinserti128`
    // (0F3A 38), and no `vmovdqa` (0F 6F) or general-register load.
    let g = x64(SRC, "gather4");
    m.expect(
        g.len() == 12
            && count(&g, 0x0F7E) == 4
            && count(&g, 0x0F14) == 2
            && count(&g, 0x3A38) == 1
            && count(&g, 0x0F6F) == 0,
        || format!("x86-64 gather4: {g:x?}"),
    );
    let f = x64(SRC, "four");
    m.expect(f.len() == 6 && count(&f, 0x0F6F) == 0, || {
        format!("x86-64 four: {f:x?}")
    });
    m.finish();
}

/// A vector that is loaded for some of its lanes alone is the loads of
/// those lanes, whatever its width.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn lanes_read_of_a_loaded_vector_are_loads() {
    const SRC: &str = "typedef int v4si __attribute__((vector_size(16)));\n\
typedef int v8si __attribute__((vector_size(32)));\n\
int one(const v4si *p) { v4si v = *p; return v[2]; }\n\
int two(const v4si *p) { v4si v = *p; return v[1] + v[3]; }\n\
int wide(const v8si *p) { v8si v = *p; return v[3] + v[6]; }\n";
    let mut m = Misses::default();
    for (name, arm, x86) in [("one", 2, 2), ("two", 4, 3), ("wide", 4, 3)] {
        let (a, x) = (a64(SRC, name), x64(SRC, name));
        m.expect(a.len() == arm, || format!("aarch64 {name}: {a:x?}"));
        m.expect(x.len() == x86, || format!("x86-64 {name}: {x:x?}"));
    }
    m.finish();
}

/// The first lane written into a vector of zeros clears the others: an
/// integer is `vmovd`, another one beside it `vpinsrd`, and a number from
/// memory is its load. Each zero took a write of its own. Over a vector of
/// other lanes it is an insert, also where the result takes its register.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_lane_beside_zeros_clears_the_vector() {
    const SRC: &str = "typedef int v4si __attribute__((vector_size(16)));\n\
typedef float v4sf __attribute__((vector_size(16)));\n\
typedef double v2df __attribute__((vector_size(16)));\n\
v4si one(int n) { return (v4si){n, 0, 0, 0}; }\n\
v4si two(int n, int m) { return (v4si){n, 0, m, 0}; }\n\
v4sf load(const float *p) { return (v4sf){*p, 0, 0, 0}; }\n\
v2df pair(const double *p) { return (v2df){*p, 0}; }\n\
v4sf over(float x, v4sf v) { v[0] = x; return v; }\n";
    let mut m = Misses::default();
    for name in ["one", "two", "load", "pair", "over"] {
        let (insns, count) = (x64(SRC, name), if name == "two" { 3 } else { 2 });
        m.expect(insns.len() == count, || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// An FMA3 intrinsic is its instruction over the whole vector, the result
/// in the accumulator's register: a step of `y = a * x + y` over 8 floats
/// is two loads, `vfmadd231ps` and a store. Each took a scalar fused
/// multiply-add per lane.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn an_fma_intrinsic_is_one_instruction() {
    const SRC: &str = "#include <immintrin.h>\n\
void axpy(float *y, const float *x, float a, int n) {\n\
    __m256 va = _mm256_set1_ps(a);\n\
    for (int i = 0; i + 8 <= n; i += 8)\n\
        _mm256_storeu_ps(y + i, _mm256_fmadd_ps(va, _mm256_loadu_ps(x + i), _mm256_loadu_ps(y + i)));\n\
}\n";
    let insns = x64(SRC, "axpy");
    // `vfmadd231ps` (0F38 B8, W0) and `vmovaps` (0F 28).
    let count = |op: u16| insns.iter().filter(|i| i.vex && i.op == op).count();
    assert!(
        count(0x38B8) == 1 && count(0x0F28) == 0 && insns.len() <= 18,
        "x86-64 axpy: {insns:x?}"
    );
}

/// An object of a GNU vector type is a vector though no SIMD operation
/// reads it: copied in from bytes and out through a pointer it is one load
/// and one store, through an inlined function's result too, and one value
/// in every lane is a broadcast and a store. Each took a frame copy, and
/// the broadcast a store per lane.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_object_moves_whole_without_a_simd_operation() {
    const SRC: &str = "typedef signed char v8c __attribute__((vector_size(8)));\n\
typedef signed char v16c __attribute__((vector_size(16)));\n\
void ld8(v8c *r, const signed char *p) { v8c x; __builtin_memcpy(&x, p, 8); *r = x; }\n\
void ld16(v16c *r, const signed char *p) { v16c x; __builtin_memcpy(&x, p, 16); *r = x; }\n\
void dup16(v16c *r, signed char c) {\n\
    *r = (v16c){c, c, c, c, c, c, c, c, c, c, c, c, c, c, c, c};\n\
}\n\
static inline __attribute__((always_inline)) v16c load(const signed char *p) {\n\
    v16c x; __builtin_memcpy(&x, p, 16); return x;\n\
}\n\
void wrap(v16c *r, const signed char *p) { *r = load(p); }\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    for (name, want) in [
        ("ld8", &[0xFD40_0020u32, 0xFD00_0000, RET][..]),
        ("ld16", &[0x3DC0_0020, 0x3D80_0000, RET]),
        ("wrap", &[0x3DC0_0020, 0x3D80_0000, RET]),
    ] {
        let words = a64(SRC, name);
        m.expect(words == want, || format!("aarch64 {name}: {words:08x?}"));
        let insns = x64(SRC, name);
        m.expect(insns.len() == 3, || format!("x86-64 {name}: {insns:x?}"));
    }
    // `sxtb`, `dup v0.16b, w1`, `str q0, [x0]` and `ret`.
    let dup = a64(SRC, "dup16");
    m.expect(
        dup.len() == 4 && dup[1] & 0xFFFF_FC00 == 0x4E01_0C00 && dup[2] == 0x3D80_0000,
        || format!("aarch64 dup16: {dup:08x?}"),
    );
    m.finish();
}

/// An object of a 32-byte vector type is a vector on x86-64 though only
/// copies read it: a copy is one load and one store.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_32_byte_vector_object_moves_whole() {
    const SRC: &str = "typedef int v8i __attribute__((vector_size(32)));\n\
void copy(v8i *to, const v8i *from) { v8i t = *from; *to = t; }\n";
    let insns = x64(SRC, "copy");
    let moves = |op: u16| insns.iter().filter(|i| i.op == op && i.l256).count();
    // `vmovups` twice, `vzeroupper`, and `ret`.
    let counts = (moves(0x0F10), moves(0x0F11), insns.len());
    assert_eq!(counts, (1, 1, 4), "{insns:x?}");
}

/// A half of a 16-byte vector parameter taken through `memcpy` is a lane of
/// its register, and two 8-byte halves stored side by side and read back
/// whole are one insert: nothing for the low half, `mov d0, v0.d[1]` and
/// `mov v0.d[1], v1.d[0]` on AArch64, each from a store to the frame and a
/// reload.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn vector_halves_move_in_registers() {
    const SRC: &str = "typedef signed char i8x16 __attribute__((vector_size(16)));\n\
typedef signed char i8x8 __attribute__((vector_size(8)));\n\
i8x8 lo(i8x16 a) { i8x8 r; __builtin_memcpy(&r, &a, 8); return r; }\n\
i8x8 hi(i8x16 a) { i8x8 r; __builtin_memcpy(&r, (char *)&a + 8, 8); return r; }\n\
i8x16 comb(i8x8 a, i8x8 b) {\n\
    i8x16 r;\n\
    __builtin_memcpy(&r, &a, 8);\n\
    __builtin_memcpy((char *)&r + 8, &b, 8);\n\
    return r;\n\
}\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    for (name, want) in [
        ("lo", &[RET][..]),
        ("hi", &[0x5E18_0400, RET]),
        ("comb", &[0x6E18_0420, RET]),
    ] {
        let words = a64(SRC, name);
        m.expect(words == want, || format!("aarch64 {name}: {words:08x?}"));
        let insns = x64(SRC, name);
        m.expect(insns.len() <= 3, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A 64-bit lane inserted between two registers is one instruction: `zip1`
/// or `vunpcklpd` pairs the low lanes into any register, and a low lane
/// written over the value's register copies the vector's high lane beside
/// it. A vector of two doubles needs no zero under its low half, and a
/// scalar read of lane 0 already in its register emits nothing.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_64_bit_lane_moves_in_one_instruction() {
    const SRC: &str = "typedef double d1 __attribute__((vector_size(8)));\n\
typedef double d2 __attribute__((vector_size(16)));\n\
d2 swap_comb(d1 a, d1 b) { return (d2){b[0], a[0]}; }\n\
d2 low_over(d1 a, d2 b) { d2 r = b; r[0] = a[0]; return r; }\n\
double lane0(d2 a) { return a[0]; }\n\
d2 pair(d2 a, d2 b) { return (d2){b[0], a[0]}; }\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    for (name, want) in [
        ("swap_comb", &[0x4EC0_3820u32, RET][..]),
        ("low_over", &[0x6E18_4420, RET]),
        ("lane0", &[RET]),
        ("pair", &[0x4EC0_3820, RET]),
    ] {
        let words = a64(SRC, name);
        m.expect(words == want, || format!("aarch64 {name}: {words:08x?}"));
    }
    for (name, n) in [("lane0", 1), ("pair", 2)] {
        let insns = x64(SRC, name);
        m.expect(insns.len() == n, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// An x86-64 select writes its result over an arm that dies at it: `cmov`
/// overwrites its destination, and the lowering inverts the condition when
/// the destination holds the other arm.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_select_writes_over_an_arm_it_consumes() {
    const SRC: &str = "long swap_if(long a, long b, int c) {\n\
        if (c & 1) { long t = a; a = b; b = t; }\n\
        return a * 10 + b;\n}\n";
    let insns = x64(SRC, "swap_if");
    // test, mov, cmov, cmov, imul, add, ret
    assert_eq!(insns.len(), 7, "{insns:x?}");
}

/// An initializer storing every byte of its object zeroes none first; one
/// leaving members or padding unnamed zeroes those bytes (C17 6.7.9p21).
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_initializer_naming_every_byte_zeroes_none() {
    const SRC: &str = "typedef signed char c8 __attribute__((vector_size(8)));\n\
typedef struct { c8 v[2]; } c8x2;\n\
struct P { int a, b; };\n\
struct Q { int a, b, c; };\n\
struct R { char c; int i; };\n\
void put(c8x2 *o, c8 a, c8 b) { *o = (c8x2){{a, b}}; }\n\
void put2(struct P *o, int a, int b) { *o = (struct P){a, b}; }\n\
void put3(struct Q *o, int a) { *o = (struct Q){a}; }\n\
void put4(struct R *o, char c, int i) { *o = (struct R){c, i}; }\n";
    let mut m = Misses::default();
    // Two member stores; the first member with the zeros beside it and the
    // zero last one; the byte with its zero padding and the int.
    let is_stp = |w: u32| {
        matches!(
            w & 0xFFC0_0000,
            0xA900_0000 | 0x2900_0000 | 0x6D00_0000 | 0x2D00_0000
        )
    };
    for (name, stores) in [("put", 2), ("put2", 2), ("put3", 2), ("put4", 2)] {
        let words = a64(SRC, name);
        let n: usize = words
            .iter()
            .map(|&w| {
                if is_stp(w) {
                    2
                } else if a64_mem_imm(w).is_some_and(|(_, st, _)| st) {
                    1
                } else {
                    0
                }
            })
            .sum();
        m.expect(n == stores, || format!("aarch64 {name}: {words:08x?}"));
        let insns = x64(SRC, name);
        let n = insns.iter().filter(|i| x64_is_store(i)).count();
        m.expect(n == stores, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A `continue` reaches the latch ahead of its header backward, one branch
/// per iteration, rather than forward to a latch below the body and back.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_continue_branches_back_to_a_latch_ahead_of_its_header() {
    const SRC: &str = "int count(const unsigned char *cell, const int *w) {\n\
    int s = 0;\n\
    for (int i = 0; i < 81; i++) {\n\
        if (cell[i] != 0)\n\
            continue;\n\
        s += w[i] * 3 + (s >> 1);\n\
    }\n\
    return s;\n\
}\n";
    let mut m = Misses::default();
    let insns = x64(SRC, "count");
    let jcc = |i: &X64Insn| matches!(i.op, 0x70..=0x7F | 0x0F80..=0x0F8F);
    let read = insns
        .iter()
        .position(|i| i.op == 0x0FB6 || (i.op == 0x80 && i.modrm.is_some_and(|m| m >> 6 != 3)));
    let test = read.and_then(|r| (r..insns.len()).find(|&k| jcc(&insns[k])));
    m.expect(test.is_some_and(|k| insns[k].imm < 0), || {
        format!("x86-64: {insns:x?}")
    });
    let words = a64(SRC, "count");
    let ldrb = |w: u32| w & 0xFFC0_0000 == 0x3940_0000 || w & 0xFFE0_0C00 == 0x3860_0800;
    let load = words.iter().position(|&w| ldrb(w));
    let test = load.and_then(|l| {
        (l..words.len()).find_map(|k| {
            a64_branch(words[k], k)
                .filter(|&(_, u)| !u)
                .map(|(t, _)| (k, t))
        })
    });
    m.expect(test.is_some_and(|(k, t)| t < k as i64), || {
        format!("aarch64: {words:08x?}")
    });
    m.finish();
}

/// Ten values used in one inner loop live through a second that never reads
/// them; they give their registers up for its duration, stored ahead of it
/// and loaded past it, so the second loop's own values touch no frame slot.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_loop_takes_the_registers_of_values_living_through_it() {
    const SRC: &str = "long f(const unsigned char *a, const unsigned char *b, long n, long m,\n\
        const long *o) {\n\
    long x0 = o[0], x1 = o[1], x2 = o[2], x3 = o[3], x4 = o[4], x5 = o[5], x6 = o[6];\n\
    long x7 = o[7], x8 = o[8], x9 = o[9];\n\
    long k = 0;\n\
    for (long r = 0; r < n; r++) {\n\
        for (long j = 0; j < m; j++)\n\
            k += (x0 * j) ^ (x1 + j) ^ (x2 - j) ^ (x3 | j) ^ (x4 & j) ^ (x5 << (j & 7))\n\
                ^ (x6 >> (j & 7)) ^ (x7 + x8 * j) ^ x9;\n\
        const unsigned char *p = a + r, *q = b;\n\
        long len = 0;\n\
        for (; len < m; len++)\n\
            if (*p++ != *q++)\n\
                break;\n\
        k += len;\n\
    }\n\
    return k;\n\
}\n";
    let mut m = Misses::default();
    // x86-64: from the back edge's target to the back edge that closes the
    // loop holding the first byte load.
    let insns = x64(SRC, "f");
    let frame = |i: &X64Insn| {
        let Some(modrm) = i.modrm.filter(|m| m >> 6 != 3) else {
            return false;
        };
        match modrm & 7 {
            4 => i.sib.is_some_and(|s| s & 7 == 4) && i.rex & 1 == 0,
            5 => modrm >> 6 != 0 && i.rex & 1 == 0,
            _ => false,
        }
    };
    let jcc = |i: &X64Insn| matches!(i.op, 0x70..=0x7F | 0x0F80..=0x0F8F);
    // The innermost back edge: of the backward branches past the load, the
    // one landing nearest ahead of it.
    let load = insns.iter().position(|i| i.op == 0x0FB6);
    let back = load.and_then(|l| {
        (l..insns.len())
            .filter(|&k| jcc(&insns[k]) && insns[k].target() <= insns[l].at)
            .max_by_key(|&k| insns[k].target())
    });
    let body = load.zip(back).map(|(_, b)| {
        let target = (insns[b].at + insns[b].len) as i64 + insns[b].imm;
        let head = insns
            .iter()
            .position(|i| i.at as i64 == target)
            .unwrap_or(b);
        &insns[head..=b]
    });
    m.expect(body.is_some_and(|body| !body.iter().any(frame)), || {
        format!("x86-64: {insns:x?}")
    });
    // AArch64: the same span between the byte load and its back edge.
    let words = a64(SRC, "f");
    // `ldrb` at an unsigned offset, or post-indexed.
    let ldrb = |w: u32| w & 0xFFC0_0000 == 0x3940_0000 || w & 0xFFE0_0C00 == 0x3840_0400;
    let off_frame = |w: u32| {
        let base = (w >> 5) & 31;
        let access = a64_mem_imm(w).is_some() || w & 0x3A00_0000 == 0x2800_0000;
        access && (base == 31 || base == 29)
    };
    let back = |k: usize| {
        let w = words[k];
        (w & 0xFF00_0010 == 0x5400_0000 && (w >> 23) & 1 == 1)
            || (w & 0x7E00_0000 == 0x3400_0000 && (w >> 23) & 1 == 1)
    };
    let target = |b: usize| b as i64 + ((((words[b] >> 5) & 0x7FFFF) as i64) - (1 << 19));
    let load = words.iter().position(|&w| ldrb(w));
    let closing = load.and_then(|l| {
        (l..words.len())
            .filter(|&k| back(k) && target(k) <= l as i64)
            .max_by_key(|&k| target(k))
    });
    let span = load
        .zip(closing)
        .map(|(_, b)| &words[target(b).max(0) as usize..=b]);
    m.expect(
        span.is_some_and(|s| !s.iter().any(|&w| off_frame(w))),
        || format!("aarch64: {words:08x?}"),
    );
    m.finish();
}

/// A dispatch loop holds eleven values its cases update, and one case reads
/// none of them and computes with temporaries of its own. The values give
/// their registers up for that case, stored at its entry and loaded at its
/// exit, so its products touch no frame slot. AArch64 runs over a pool of
/// eight registers a bank, which the loop's values fill as they fill
/// x86-64's.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_switch_case_takes_the_registers_of_values_living_through_it() {
    const SRC: &str = "typedef unsigned long u;\n\
u f(const unsigned char *ops, long n, const u *o, u *t) {\n\
    u a0 = o[0], a1 = o[1], a2 = o[2], a3 = o[3], a4 = o[4], a5 = o[5];\n\
    u a6 = o[6], a7 = o[7], a8 = o[8], a9 = o[9], a10 = o[10];\n\
    u acc = 0;\n\
    for (long pc = 0; pc < n; pc++) {\n\
        switch (ops[pc] & 3) {\n\
        case 0: a0 += a1 ^ pc; a2 ^= a0; a3 += a2 >> 1; a4 ^= a3; a5 += a4; break;\n\
        case 1: {\n\
            u t0 = t[0], t1 = t[1], t2 = t[2], t3 = t[3];\n\
            u p0 = t0 * t1, p1 = t2 * t3, p2 = t0 * t3;\n\
            u s = p0 + p1 + p2;\n\
            u d = (p0 ^ t3) + (p1 ^ t0) + (p2 ^ t1);\n\
            t[pc & 3] = s ^ d;\n\
            acc += s - d + p0;\n\
            break;\n\
        }\n\
        case 2: a6 += a7 ^ pc; a8 ^= a6; a9 += a8 >> 2; a10 ^= a9; break;\n\
        default: a1 += a3 ^ a6; a7 -= a10; acc += a0 ^ a8; break;\n\
        }\n\
    }\n\
    return acc ^ a0 ^ a1 ^ a2 ^ a3 ^ a4 ^ a5 ^ a6 ^ a7 ^ a8 ^ a9 ^ a10;\n\
}\n";
    let mut m = Misses::default();
    // x86-64: from the case's first `imul` to its last.
    let insns = x64(SRC, "f");
    let frame = |i: &X64Insn| {
        let Some(modrm) = i.modrm.filter(|m| m >> 6 != 3) else {
            return false;
        };
        match modrm & 7 {
            4 => i.sib.is_some_and(|s| s & 7 == 4) && i.rex & 1 == 0,
            5 => modrm >> 6 != 0 && i.rex & 1 == 0,
            _ => false,
        }
    };
    let muls: Vec<usize> = (0..insns.len())
        .filter(|&k| insns[k].op == 0x0FAF)
        .collect();
    let span = muls.first().zip(muls.last()).map(|(&a, &b)| &insns[a..=b]);
    m.expect(
        muls.len() == 3 && span.is_some_and(|s| !s.iter().any(frame)),
        || format!("x86-64: {insns:x?}"),
    );
    // AArch64: from the case's first `mul` / `madd` to its last.
    let words = function_words(&object_with_pool(SRC, Target::LinuxAarch64, (8, 8)), "f");
    let madd = |w: u32| w & 0xFFE0_8000 == 0x9B00_0000;
    let off_frame = |w: u32| {
        let base = (w >> 5) & 31;
        let access = a64_mem_imm(w).is_some() || w & 0x3A00_0000 == 0x2800_0000;
        access && (base == 31 || base == 29)
    };
    let muls: Vec<usize> = (0..words.len()).filter(|&k| madd(words[k])).collect();
    let span = muls.first().zip(muls.last()).map(|(&a, &b)| &words[a..=b]);
    m.expect(
        muls.len() == 3 && span.is_some_and(|s| !s.iter().any(|&w| off_frame(w))),
        || format!("aarch64: {words:08x?}"),
    );
    m.finish();
}

/// Twelve values carried around a loop with its counter, its bound and one
/// temporary hold fifteen general registers at once: the x86-64 banks give
/// r10 and r11 with the rest, so nothing reaches the frame.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_loop_holding_fifteen_values_keeps_them_in_registers() {
    const SRC: &str = "typedef unsigned long u;\n\
u f(const u *p, long n) {\n\
    u a = p[0], b = p[1], c = p[2], d = p[3], e = p[4], g = p[5];\n\
    u h = p[6], i = p[7], j = p[8], k = p[9], l = p[10], m = p[11];\n\
    for (long x = 0; x < n; x++) {\n\
        u t = a + (b ^ (u)x);\n\
        a = b + c; b = c ^ d; c = d + e; d = e ^ g; e = g + h; g = h ^ i;\n\
        h = i + j; i = j ^ k; j = k + l; k = l ^ m; l = m + t; m = t ^ (a >> 1);\n\
    }\n\
    return a ^ b ^ c ^ d ^ e ^ g ^ h ^ i ^ j ^ k ^ l ^ m;\n\
}\n";
    let insns = x64(SRC, "f");
    let frame = |i: &X64Insn| {
        let Some(modrm) = i.modrm.filter(|m| m >> 6 != 3) else {
            return false;
        };
        match modrm & 7 {
            4 => i.sib.is_some_and(|s| s & 7 == 4) && i.rex & 1 == 0,
            5 => modrm >> 6 != 0 && i.rex & 1 == 0,
            _ => false,
        }
    };
    assert!(!insns.iter().any(frame), "{insns:x?}");
}

/// A member of an element before the pointer is reached through the
/// access's own displacement, composed with the member's offset where the
/// element's address feeds several members: no `lea` on x86-64, an
/// unscaled `ldur` / `stur` and no `sub` on AArch64.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_negative_offset_is_the_access_displacement() {
    const SRC: &str = "typedef struct { long u; long tag; } V;\n\
long f(V *sp) { return sp[-2].tag + sp[1].tag; }\n\
void g(V *sp) { sp[-1].u += 3; }\n\
void put(V *sp, long r) { sp[-2] = (V){ r, 0 }; }\n\
long rd(V *sp) { V *p = sp - 3; return p->u + p->tag; }\n";
    let mut m = Misses::default();
    for name in ["f", "g", "put", "rd"] {
        let words = a64(SRC, name);
        m.expect(
            !words.iter().any(|&w| w & 0xFF00_0000 == 0xD100_0000),
            || format!("aarch64 {name}: {words:08x?}"),
        );
        let insns = x64(SRC, name);
        m.expect(!insns.iter().any(|i| i.op == 0x8D), || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// The arm `__builtin_expect` predicts against is laid out past the
/// function's return, in a loop, in straight-line code, and in a function
/// dispatching through computed `goto`, whose CFG is irreducible.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_arm_predicted_against_follows_the_return() {
    const SRC: &str = "#define unlikely(x) __builtin_expect(!!(x), 0)\n\
void slow(int);\n\
int sum(int *p, int n) {\n\
    int s = 0;\n\
    for (int i = 0; i < n; i++) {\n\
        if (unlikely(p[i] < 0)) { slow(i); continue; }\n\
        s += p[i];\n\
    }\n\
    return s;\n\
}\n\
int check(int *p, int x) { if (unlikely(x <= 0)) { slow(x); return 0; } return p[x] + 1; }\n\
int run(const unsigned char *pc, int acc) {\n\
    static void *ops[] = { &&inc, &&dec, &&end };\n\
    goto *ops[*pc++];\n\
inc: if (unlikely(acc == 100)) slow(acc); acc++; goto *ops[*pc++];\n\
dec: acc--; goto *ops[*pc++];\n\
end: return acc;\n\
}\n";
    let mut m = Misses::default();
    for name in ["sum", "check", "run"] {
        let words = a64(SRC, name);
        let ret = words.iter().position(|&w| w == 0xD65F_03C0);
        let call = words.iter().position(|&w| w & 0xFC00_0000 == 0x9400_0000);
        m.expect(ret < call, || format!("aarch64 {name}: {words:08x?}"));
        let insns = x64(SRC, name);
        let ret = insns.iter().position(|i| i.op == 0xC3);
        let call = insns.iter().position(|i| i.op == 0xE8);
        m.expect(ret < call, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// Stores that tile a word with one value and zeros beside it, or with
/// constants only, are one store of the word: a union written through a
/// narrower member, a flag beside its tag, and a constant initializer.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn stores_tiling_a_word_are_one_store() {
    const SRC: &str = "typedef union { int i; long l; } U;\n\
typedef struct { U u; long tag; } V;\n\
struct S { unsigned char a, b; unsigned short c; int d; };\n\
void push(V *sp, int v) { *sp = (V){ (U){ .i = v }, 0 }; }\n\
void flag(V *sp, int a, int b) { *sp = (V){ (U){ .i = a < b }, 1 }; }\n\
void consts(struct S *s) { *s = (struct S){ 1, 2, 3, 4 }; }\n";
    let mut m = Misses::default();
    for (name, stores) in [("push", 2), ("flag", 2), ("consts", 1)] {
        let words = a64(SRC, name);
        let n = words
            .iter()
            .filter(|&&w| a64_mem_imm(w).is_some_and(|(_, st, _)| st))
            .count();
        m.expect(n == stores, || format!("aarch64 {name}: {words:08x?}"));
        let insns = x64(SRC, name);
        let n = insns.iter().filter(|i| x64_is_store(i)).count();
        m.expect(n == stores, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A vector whose every lane is the lane at one shift of a wider vector is
/// that vector's part: a 128-bit half of a 256-bit one is its low register
/// or one `vextracti128`, an 8-byte half of a 16-byte one one lane move.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_of_another_vectors_lanes_is_its_part() {
    const SRC: &str = "typedef long long v4l __attribute__((vector_size(32)));\n\
typedef long long v2l __attribute__((vector_size(16)));\n\
typedef int i4 __attribute__((vector_size(16)));\n\
typedef int i2 __attribute__((vector_size(8)));\n\
static inline __attribute__((always_inline)) v2l lo(v4l a) { return (v2l){a[0], a[1]}; }\n\
static inline __attribute__((always_inline)) v2l hi(v4l a) { return (v2l){a[2], a[3]}; }\n\
v2l f(v4l a, v4l b) { return lo(a) + lo(b) + hi(a); }\n\
static inline __attribute__((always_inline)) i2 top(i4 a) { return (i2){a[2], a[3]}; }\n\
i2 g(i4 a, i2 b) { return top(a) + b; }\n";
    let mut m = Misses::default();
    // Two low-half moves folded into the adds, one extract, two adds,
    // vzeroupper, ret.
    let insns = x64(SRC, "f");
    m.expect(insns.len() <= 7, || format!("x86-64 f: {insns:x?}"));
    // The high lane moved down, the add, ret.
    let words = a64(SRC, "g");
    m.expect(words.len() == 3, || format!("aarch64 g: {words:08x?}"));
    let insns = x64(SRC, "g");
    m.expect(insns.len() == 3, || format!("x86-64 g: {insns:x?}"));
    m.finish();
}

/// A vector written lane by lane over every byte reads nothing under its
/// first lane: that lane loads into the result's register, which holds no
/// value yet, with no zero or copy ahead of it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_built_lane_by_lane_starts_from_nothing() {
    const SRC: &str = "typedef unsigned char u8x16 __attribute__((vector_size(16)));\n\
u8x16 load16(const unsigned char *p) {\n\
    u8x16 r;\n\
    for (int i = 0; i < 16; i++) r[i] = p[i];\n\
    return r;\n}\n";
    const LD1_B0_X0: u32 = 0x0D40_0000;
    let mut m = Misses::default();
    // ld1 of lane 0, a load and an insert per other lane, ret.
    let words = a64(SRC, "load16");
    m.expect(words.len() == 32 && words[0] == LD1_B0_X0, || {
        format!("aarch64: {words:08x?}")
    });
    // A load and an insert per lane, ret.
    let insns = x64(SRC, "load16");
    m.expect(insns.len() == 33, || format!("x86-64: {insns:x?}"));
    m.finish();
}

/// A vector whose lanes a loop writes in several blocks starts from nothing
/// too, and not from the vector of the iteration before: its first lane is a
/// move that clears the others.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_written_in_a_loop_starts_from_nothing() {
    const SRC: &str = "typedef long long v2di __attribute__((vector_size(16)));\n\
int sums(v2di *p, int n, const long long *k) {\n\
    v2di v;\n\
    for (int i = 0; i < n; i++) {\n\
        v[0] = k[i];\n\
        if (p[i][0] == k[i]) return i;\n\
        v[1] = k[i + 1];\n\
        p[i] += v;\n\
    }\n\
    return n;\n}\n";
    let mut m = Misses::default();
    // `mov v.d[0], x`, and `vpinsrq` with any lane.
    let words = a64(SRC, "sums");
    let into_old = |w: &&u32| *w & 0xFFFF_FC00 == 0x4E08_1C00;
    m.expect(words.iter().filter(into_old).count() == 0, || {
        format!("aarch64: {words:08x?}")
    });
    let insns = x64(SRC, "sums");
    m.expect(insns.iter().all(|i| i.op != 0x3A22), || {
        format!("x86-64: {insns:x?}")
    });
    m.finish();
}

/// The members of a structure of two 8-byte vectors, read back where it was
/// built, are the vectors' registers: the copy of the structure moves each
/// cell as an integer, and its bits come back to the vector file unchanged.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_pair_of_8_byte_vectors_reads_back_its_registers() {
    const SRC: &str = "typedef signed char c8 __attribute__((vector_size(8)));\n\
typedef struct { c8 v[2]; } c8x2;\n\
static inline __attribute__((always_inline)) c8x2 mk(c8 a, c8 b) { return (c8x2){{a + b, a - b}}; }\n\
c8 sum(c8 a, c8 b) { c8x2 r = mk(a, b); return r.v[0] + r.v[1]; }\n";
    let mut m = Misses::default();
    let words = a64(SRC, "sum");
    m.expect(words.len() == 4, || format!("aarch64: {words:08x?}"));
    let insns = x64(SRC, "sum");
    m.expect(insns.len() == 4, || format!("x86-64: {insns:x?}"));
    m.finish();
}

/// A pair of 8-byte vectors returned in a structure and copied out stores
/// each vector from its register: the copy's 64-bit reloads of the
/// doubles just stored read those registers.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_pair_of_8_byte_vectors_stores_from_its_registers() {
    const SRC: &str = "typedef signed char c8 __attribute__((vector_size(8)));\n\
typedef struct { c8 v[2]; } c8x2;\n\
static inline __attribute__((always_inline)) c8x2 mk(c8 a, c8 b) { return (c8x2){{a + b, a - b}}; }\n\
void pair(c8x2 *o, const c8 *a, const c8 *b) { *o = mk(*a, *b); }\n";
    let mut m = Misses::default();
    let words = a64(SRC, "pair");
    m.expect(words.len() <= 7, || format!("aarch64: {words:08x?}"));
    let insns = x64(SRC, "pair");
    m.expect(insns.len() == 7, || format!("x86-64: {insns:x?}"));
    m.finish();
}

/// A lane written from memory or written to it moves through the pointer
/// alone: `ld1` / `st1` of the lane, and `str` of the low lane's width.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a_lane_load_or_store_is_one_instruction() {
    const SRC: &str = "typedef unsigned short u16x8 __attribute__((vector_size(16)));\n\
typedef float f4 __attribute__((vector_size(16)));\n\
u16x8 ld(const unsigned short *p, u16x8 v) { v[6] = *p; return v; }\n\
void st(float *p, f4 v) { *p = v[3]; }\n\
void st0(float *p, f4 v) { *p = v[0]; }\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    for (name, want) in [
        ("ld", &[0x4D40_5000u32, RET][..]),
        ("st", &[0x4D00_9000, RET]),
        ("st0", &[0xBD00_0000, RET]),
    ] {
        let words = a64(SRC, name);
        m.expect(words == want, || format!("aarch64 {name}: {words:08x?}"));
    }
    m.finish();
}

/// A vector of one scalar lane over zeros is the scalar's move into the
/// vector register, which clears the bytes above it: the zero under it is
/// never materialized.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_scalar_in_a_zero_vector_is_one_move() {
    const SRC: &str = "typedef unsigned u4 __attribute__((vector_size(16)));\n\
typedef double d2 __attribute__((vector_size(16)));\n\
u4 one(unsigned x) { return (u4){x}; }\n\
d2 dz(double x) { return (d2){x}; }\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    for (name, want) in [
        ("one", &[0x1E27_0000u32, RET][..]),
        ("dz", &[0x1E60_4000, RET]),
    ] {
        let words = a64(SRC, name);
        m.expect(words == want, || format!("aarch64 {name}: {words:08x?}"));
        let insns = x64(SRC, name);
        m.expect(insns.len() == 2, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_signed_word_load_can_supply_its_only_unsigned_cast() {
    const SRC: &str = "
        typedef unsigned long long U;
        U one(volatile int *p) { return (unsigned)*p; }
        U two(int *p, U *q) { int x = *p; *q = x; return (unsigned)x; }
    ";
    // A single volatile load plus the return, with no self-move.
    assert_eq!(a64(SRC, "one"), [0xB940_0000, 0xD65F_03C0]);
    let x = x64(SRC, "one");
    assert_eq!(x.len(), 2, "{x:x?}");
    assert!(x[0].op == 0x8B && !x[0].rex_w());
    // The second reader needs a signed load for the wide store.
    assert_eq!(a64(SRC, "two")[0], 0xB980_0000);
    assert!(x64(SRC, "two").iter().any(|i| i.op == 0x63 && i.rex_w()));
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_index_add_extends_a_single_use_word() {
    const SRC: &str = "
        typedef unsigned long long U;
        U idx(U *p, unsigned x) { return (U)(p + x); }
        U idx4(U p, U x) { return p + ((U)(unsigned)x << 4); }
        U idx5(U p, U x) { return p + ((U)(unsigned)x << 5); }
        U sidx(U p, U x) { return p + ((U)(int)x << 2); }
        U ix(U p, U x) { return p + (unsigned)x; }
        U second(U p, U x, U *q) { U n = (unsigned)x; *q = n; return p + (n << 4); }
    ";
    for (name, word) in [
        ("idx", 0x8B21_4C00),
        ("idx4", 0x8B21_5000),
        ("sidx", 0x8B21_C800),
        ("ix", 0x8B21_4000),
    ] {
        assert_eq!(a64(SRC, name), [word, 0xD65F_03C0], "{name}");
    }
    for name in ["idx5", "second"] {
        assert_eq!(a64(SRC, name)[0], 0x2A01_03E1, "{name}");
    }
}

/// Volatile stores keep the producer and its only reader more than
/// four tape positions apart. The index and the multiply can still fold.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_in_place_folds_cross_independent_stores() {
    const SRC: &str = "
        typedef unsigned long long U;
        U si(U base, U v, volatile U *p) {
            long long i = (int)v;
            p[0] = base; p[1] = base; p[2] = base; p[3] = base; p[4] = base;
            return base + ((U)i << 2);
        }
        U ui(U base, U v, volatile U *p) {
            U i = (unsigned)v;
            p[0] = base; p[1] = base; p[2] = base; p[3] = base; p[4] = base;
            return base + (i << 4);
        }
        U product(U a, U b, volatile U *p) {
            U x = a * b;
            p[0] = b; p[1] = b; p[2] = b; p[3] = b; p[4] = b;
            return (unsigned)x;
        }
    ";
    for (name, word) in [
        ("si", 0x8B21_C800),
        ("ui", 0x8B21_5000),
        ("product", 0x1B01_7C00),
    ] {
        let words = a64(SRC, name);
        assert_eq!(words.len(), 7, "{name}: {words:x?}");
        assert!(words.contains(&word), "{name}: {words:x?}");
        assert_eq!(
            words
                .iter()
                .filter(|&&w| w & 0xFFC0_0000 == 0xF900_0000)
                .count(),
            5
        );
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_masked_arithmetic_with_a_materialized_constant() {
    const SRC: &str = "
        typedef unsigned long long U;
        U mul_mask(U x) { return (unsigned)(x * 0xcc9e2d51u); }
        U add_mask(U x) { return (unsigned)(x + 0x12345678u); }
        U mul_pair(U x) { return (unsigned)(x * 25); }
    ";
    for (name, op) in [("mul_mask", 0x1B11_7C00), ("add_mask", 0x0B11_0000)] {
        let words = a64(SRC, name);
        assert_eq!(&words[2..], &[op, 0xD65F_03C0], "{name}: {words:x?}");
    }
    // Two shifted adds still produce a full-width result.
    let pair = a64(SRC, "mul_pair");
    assert_eq!(&pair[..2], &[0x8B00_0800, 0x8B00_0800]);
    assert_eq!(pair[2], 0x2A00_03E0);
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_masked_arithmetic_writes_a_word_directly() {
    const SRC: &str = "
        typedef unsigned long long U;
        U low_add(U x, U y) { return (unsigned)(x + y); }
        U low_sub(U x, U y) { return (unsigned)(x - y); }
        U low_mul(U x, U y) { return (unsigned)(x * y); }
        U low_inc(U x) { return (unsigned)(x + 1); }
        U low_dec(U x) { return (unsigned)(x - 4095); }
        U low_shl(U x) { return (unsigned)(x << 31); }
        U wide(U x, U *p) { U v = x << 6; *p = v; return (unsigned)v; }
    ";
    const RET: u32 = 0xD65F_03C0;
    for (name, word) in [
        ("low_add", 0x0B01_0000),
        ("low_sub", 0x4B01_0000),
        ("low_mul", 0x1B01_7C00),
        ("low_inc", 0x1100_0400),
        ("low_dec", 0x513F_FC00),
        ("low_shl", 0x5301_0000),
    ] {
        assert_eq!(a64(SRC, name), [word, RET], "{name}");
    }
    // The store observes all 64 bits. Only the return truncates.
    assert_eq!(
        a64(SRC, "wide"),
        [0xD37A_E400, 0xF900_0020, 0x2A00_03E0, RET]
    );
}

/// A 32-bit unsigned rotate by a constant is the 32-bit rotate
/// instruction: `ror w0, w0, #2` and `rorl $2, %eax`; by a runtime count
/// to the left, the rotate right by its negation.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_32_bit_rotate_is_one_instruction() {
    const SRC: &str = "unsigned r(unsigned x) { return x << 30 | x >> 2; }\n\
unsigned l(unsigned x) { return (x << 13) | (x >> 19); }\n\
unsigned v(unsigned x, unsigned n) { return x << n | x >> (32 - n); }\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    // x86-64 takes the runtime count in cl.
    for (name, want, x86) in [
        ("r", &[0x1380_0800u32, RET][..], 3),
        ("l", &[0x1380_4C00, RET], 3),
        ("v", &[0xCB01_03E1, 0x1AC1_2C00, RET], 5),
    ] {
        let words = a64(SRC, name);
        m.expect(words == want, || format!("aarch64 {name}: {words:08x?}"));
        let insns = x64(SRC, name);
        m.expect(insns.len() <= x86, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A 16-byte vector operation on x86-64 is the VEX three-operand form, as
/// the code generator's x86-64-v3 baseline allows: the result forms in its
/// register with no copy of a source first, including a subtraction whose
/// result takes the second operand's register, and an SSE intrinsic's row.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a_vector_operation_writes_its_result_directly() {
    const SRC: &str = "#include <emmintrin.h>\n\
typedef int v4 __attribute__((vector_size(16)));\n\
typedef float f4 __attribute__((vector_size(16)));\n\
v4 add(v4 a, v4 b) { return a + b; }\n\
v4 sub(v4 a, v4 b) { return b - a; }\n\
f4 mul(f4 a, f4 b) { return a * b; }\n\
__m128i isub(__m128i a, __m128i b) { return _mm_sub_epi32(b, a); }\n";
    let mut m = Misses::default();
    for name in ["add", "sub", "mul", "isub"] {
        let insns = x64(SRC, name);
        m.expect(insns.len() == 2 && insns[0].vex, || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// An offset converted to `int` ahead of a loop is extended there once, and
/// the loop, whose index is a sum that cannot overflow, has the vector form.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a_loop_from_a_converted_offset_has_the_vector_form() {
    const SRC: &str = "void f(int *restrict p, const int *restrict q, long x)\n\
{ int n = (int)x; for (int i = 0; i < 256; i++) p[n + i] = q[n + i] + 1; }\n";
    let words = a64(SRC, "f");
    let count = |mask: u32, bits: u32| words.iter().filter(|&&w| w & mask == bits).count();
    let (sxtw, add_4s) = (
        count(0xFFFF_FC00, 0x9340_7C00),
        count(0xFFE0_FC00, 0x4EA0_8400),
    );
    assert!(sxtw == 1 && add_4s > 0, "aarch64 f: {words:08x?}");
}

/// A float converted to `int` is the 64-bit conversion's value, already
/// sign-extended for every float the conversion is defined on (C17
/// 6.3.1.4p1), and converted back for a comparison alone it is the float
/// truncated: the floor idiom `(a < (int)a) ? (int)a - 1 : (int)a` takes no
/// `sxtw`, and compares against `frintz` rather than `scvtf` of the
/// integer.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a_float_to_int_conversion_needs_no_sign_extension() {
    const SRC: &str = "int ff(float a) { int ai = (int)a; return (a < ai) ? ai - 1 : ai; }\n";
    let words = a64(SRC, "ff");
    let sxtw = |w: &u32| w & 0xFFFF_FC00 == 0x9340_7C00;
    let frintz = |w: &u32| w & 0xFFFF_FC00 == 0x1E25_C000;
    let scvtf = |w: &u32| w & 0x7F3F_FC00 == 0x1E22_0000;
    assert!(
        words.len() <= 6
            && !words.iter().any(sxtw)
            && words.iter().any(frintz)
            && !words.iter().any(scvtf),
        "aarch64 ff: {words:08x?}"
    );
}

/// A 16-byte vector built lane by lane from constants is its two 64-bit
/// halves -- the low one in both lanes and the high one inserted over it --
/// rather than an immediate move and an insert per lane; equal halves are
/// one broadcast.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_of_constant_lanes_is_its_two_halves() {
    const SRC: &str = "typedef unsigned char u8x16 __attribute__((vector_size(16)));\n\
typedef int v4 __attribute__((vector_size(16)));\n\
u8x16 bytes(void) { unsigned char b = 1; return (u8x16){b, b+1, b+2, b+3, b+4, b+5, b+6, b+7, b+8, b+9, b+10, b+11, b+12, b+13, b+14, b+15}; }\n\
v4 same(void) { int w = 5; return (v4){w, w + 1, w, w + 1}; }\n";
    let ins = |w: &u32| w & 0xBFE0_FC00 == 0x0E00_1C00;
    let mut m = Misses::default();
    let words = a64(SRC, "bytes");
    m.expect(words.len() <= 12 && !words.iter().any(ins), || {
        format!("aarch64 bytes: {words:08x?}")
    });
    let words = a64(SRC, "same");
    m.expect(words.len() <= 4, || format!("aarch64 same: {words:08x?}"));
    for (name, n) in [("bytes", 7), ("same", 4)] {
        let insns = x64(SRC, name);
        m.expect(insns.len() <= n, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A vector with a zero or all-ones operand is its other operand, and a
/// constant in every lane takes no general register: `movi` / `mvni` where
/// the lane has the modified-immediate form, `vpxor` for zero, `vpcmpeqd`
/// for all ones. Each was the operation on a vector built through a
/// general register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn constant_vectors_and_their_identities() {
    const SRC: &str = "typedef int v4 __attribute__((vector_size(16)));\n\
typedef unsigned char u8 __attribute__((vector_size(16)));\n\
typedef unsigned short u16 __attribute__((vector_size(16)));\n\
typedef unsigned u32 __attribute__((vector_size(16)));\n\
typedef unsigned long long u64 __attribute__((vector_size(16)));\n\
v4 z(v4 a) { return a + (v4){0}; }\n\
v4 andall(v4 a) { return a & (v4){-1, -1, -1, -1}; }\n\
v4 cpl(v4 a) { return ~a; }\n\
u8 b3(void) { unsigned char k = 3; return (u8){k, k, k, k, k, k, k, k, k, k, k, k, k, k, k, k}; }\n\
u16 h(void) { unsigned short k = 0x1200; return (u16){k, k, k, k, k, k, k, k}; }\n\
u32 s16(void) { unsigned k = 0x120000; return (u32){k, k, k, k}; }\n\
u32 inv(void) { unsigned k = 0xffffedff; return (u32){k, k, k, k}; }\n\
u64 pat(void) { unsigned long long k = 0xff00ff0000ff00ffULL; return (u64){k, k}; }\n\
u32 zero(unsigned x) { return (u32){x - x, x - x, x - x, x - x}; }\n";
    const RET: u32 = 0xD65F_03C0;
    let mut m = Misses::default();
    for (name, want) in [
        ("z", &[RET][..]),
        ("andall", &[RET]),
        ("cpl", &[0x6E20_5800, RET]),
        ("b3", &[0x4F00_E460, RET]),
        ("h", &[0x4F00_A640, RET]),
        ("s16", &[0x4F00_4640, RET]),
        ("inv", &[0x6F00_2640, RET]),
        ("pat", &[0x6F05_E4A0, RET]),
        ("zero", &[0x6F00_E400, RET]),
    ] {
        let words = a64(SRC, name);
        m.expect(words == want, || format!("aarch64 {name}: {words:08x?}"));
    }
    // An 8-byte vector of different constant lanes is one 64-bit literal:
    // `vmovq` and `ret`.
    let lanes = x64(
        "typedef signed char v8c __attribute__((vector_size(8)));\n\
v8c f(void) { signed char b = 1; return (v8c){b, 2, 3, 4, 5, 6, 7, (signed char)(b + 7)}; }\n",
        "f",
    );
    m.expect(lanes.len() == 2, || format!("x86-64 lanes: {lanes:x?}"));
    for (name, n) in [("z", 1), ("andall", 1), ("cpl", 3), ("zero", 2)] {
        let insns = x64(SRC, name);
        m.expect(insns.len() == n, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A GNU vector of one value in every lane is a broadcast of it: `dup`
/// from a general register or from an FP register's lane 0 and `ret` on
/// AArch64; on x86-64 `vmovd` and `vpbroadcastd`, or one `vbroadcastss`,
/// and `ret`, at 16 and 32 bytes, from an insert per lane. A lane read of
/// one is the value.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_of_one_value_is_a_broadcast() {
    const SRC: &str = "typedef int v4si __attribute__((vector_size(16)));\n\
typedef float v4sf __attribute__((vector_size(16)));\n\
typedef long long v2di __attribute__((vector_size(16)));\n\
typedef int v2si __attribute__((vector_size(8)));\n\
typedef int v8si __attribute__((vector_size(32)));\n\
typedef float v8sf __attribute__((vector_size(32)));\n\
v4si si(int x) { return (v4si){x, x, x, x}; }\n\
v4sf sf(float x) { return (v4sf){x, x, x, x}; }\n\
v2di di(long long x) { return (v2di){x, x}; }\n\
v2si si8(int x) { return (v2si){x, x}; }\n\
v8si si32(int x) { return (v8si){x, x, x, x, x, x, x, x}; }\n\
v8sf sf32(float x) { return (v8sf){x, x, x, x, x, x, x, x}; }\n\
int lane(int x) { v4si v = (v4si){x, x, x, x}; return v[2]; }\n";
    let mut m = Misses::default();
    for (name, dup) in [
        ("si", 0x4E04_0C00u32),
        ("sf", 0x4E04_0400),
        ("di", 0x4E08_0C00),
        ("si8", 0x0E04_0C00),
    ] {
        let words = a64(SRC, name);
        m.expect(words == [dup, 0xD65F_03C0], || {
            format!("aarch64 {name}: {words:08x?}")
        });
    }
    for (name, n) in [("si", 3), ("sf", 2), ("si32", 3), ("sf32", 2), ("lane", 2)] {
        let insns = x64(SRC, name);
        m.expect(insns.len() == n, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A `memcpy` between an 8-byte vector and bytes of any alignment is one
/// transfer, as a 16-byte one is: `ldr d0, [x0]` or `str d0, [x0]` and
/// `ret`, and on x86-64 a `movq` and `ret`, from a frame round trip.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_8_byte_vector_copied_from_bytes_is_one_transfer() {
    const SRC: &str = "typedef unsigned char u8x8 __attribute__((vector_size(8)));\n\
u8x8 ld(const unsigned char *p) { u8x8 r; __builtin_memcpy(&r, p, 8); return r; }\n\
void st(unsigned char *p, u8x8 v) { __builtin_memcpy(p, &v, 8); }\n";
    let mut m = Misses::default();
    for (name, want) in [("ld", 0xFD40_0000u32), ("st", 0xFD00_0000)] {
        let words = a64(SRC, name);
        m.expect(words == [want, 0xD65F_03C0], || {
            format!("aarch64 {name}: {words:08x?}")
        });
        let insns = x64(SRC, name);
        m.expect(insns.len() == 2, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// Under `-mstrict-align` a vector copied from or to bytes moves in the
/// pieces their alignment allows, `ldrb` and `strb` with no `ldr q` or
/// `str q`; a vector at its own alignment is one `ldr q`.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn strict_align_splits_a_vector_copy_to_its_alignment() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "typedef unsigned char u8x16 __attribute__((vector_size(16)));\n\
u8x16 ld(const unsigned char *p) { u8x16 r; __builtin_memcpy(&r, p, 16); return r; }\n\
void st(unsigned char *p, u8x16 v) { __builtin_memcpy(p, &v, 16); }\n\
u8x16 ldv(const u8x16 *p) { return *p; }\n";
    let target = Target::LinuxAarch64;
    let program = Compiler::with_options(
        SRC.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        strict_align: true,
        ..NativeOptions::new().with_optimize()
    };
    let obj = emit_native_with_options(&program, target, opts).expect("emit");
    let has = |name: &str, want: u32| {
        function_words(&obj, name)
            .iter()
            .any(|w| w & 0xFFC0_0000 == want)
    };
    let (ldr_q, str_q, ldrb, strb) = (0x3DC0_0000, 0x3D80_0000, 0x3940_0000, 0x3900_0000);
    let mut m = Misses::default();
    m.expect(has("ld", ldrb) && !has("ld", ldr_q), || {
        format!("ld: {:08x?}", function_words(&obj, "ld"))
    });
    m.expect(has("st", strb) && !has("st", str_q), || {
        format!("st: {:08x?}", function_words(&obj, "st"))
    });
    m.expect(has("ldv", ldr_q) && !has("ldv", ldrb), || {
        format!("ldv: {:08x?}", function_words(&obj, "ldv"))
    });
    m.finish();
}

/// GNU vector arithmetic on 32-byte vectors is one ymm instruction per
/// operator on x86-64, whose x86-64-v3 baseline has AVX2, with the value in
/// a ymm register. `*r = *a + *b` takes a load, a memory-source `vpaddd`,
/// a store, `vzeroupper` and `ret`. A sum over an array keeps
/// its accumulator in a register across the loop, with no store before the
/// one after it.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn ymm_vector_arithmetic_stays_in_registers() {
    const SRC: &str = "typedef int v8i __attribute__((vector_size(32)));\n\
void addi(v8i *r, const v8i *a, const v8i *b) { *r = *a + *b; }\n\
v8i acc(const v8i *p, int n) { v8i s = {0}; for (int i = 0; i < n; i++) s = s + p[i]; return s; }\n";
    let mut m = Misses::default();
    let addi = x64(SRC, "addi");
    m.expect(
        addi.len() == 5
            && addi[..4].iter().all(|i| i.vex)
            && addi[1].op == 0x0FFE
            && addi[1].l256
            && !addi[1].reg_form(),
        || format!("x86-64 addi: {addi:x?}"),
    );
    let acc = x64(SRC, "acc");
    // A store is `vmovups m256, ymm` (0F 11) or a general mov to memory.
    let stores = acc
        .iter()
        .filter(|i| i.op == 0x0F11 || (i.op == 0x89 && !i.reg_form()))
        .count();
    m.expect(stores <= 2, || format!("x86-64 acc: {acc:x?}"));
    m.finish();
}

/// A lane write or read of a GNU vector that is a value is an instruction on
/// its register: `(v2l){a, b}` is two `vpinsrq` (`ins` on AArch64),
/// `v[2] = x` of a float vector one `vpinsrd` (`mov v.s[2]`), and `v[3]` of
/// a short vector `vpextrw` and the sign extension (`smov`), with no stack
/// access; a lane of a ymm value is `vextracti128` and `vpextrd`. Each went
/// through the vector's stack slot, the lane stored and the whole vector
/// reloaded.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn vector_lanes_stay_in_registers() {
    const SRC: &str = "typedef long long v2l __attribute__((vector_size(16)));\n\
typedef int v8i __attribute__((vector_size(32)));\n\
typedef float v4f __attribute__((vector_size(16)));\n\
typedef short v8s __attribute__((vector_size(16)));\n\
v2l mk(long long a, long long b) { v2l r = {a, b}; return r; }\n\
int lane(const v8i *p) { v8i v = *p + *p; return v[5]; }\n\
v4f put(v4f v, float x) { v[2] = x; return v; }\n\
long sx(v8s v) { return v[3]; }\n";
    let mut m = Misses::default();
    for name in ["mk", "put", "sx"] {
        let x = x64(SRC, name);
        m.expect(x.iter().all(|i| i.modrm.is_none() || i.reg_form()), || {
            format!("x86-64 {name}: {x:x?}")
        });
        // Loads and stores: op0 bits 27 and 25 are 1 and 0.
        let a = a64(SRC, name);
        m.expect(
            a.len() <= 4 && a.iter().all(|w| w & 0x0A00_0000 != 0x0800_0000),
            || format!("AArch64 {name}: {a:08x?}"),
        );
    }
    // `vextracti128` (0F3A 39) and `vpextrd` (0F3A 16), the one load.
    let lane = x64(SRC, "lane");
    m.expect(
        lane.iter().any(|i| i.op == 0x3A39)
            && lane.iter().any(|i| i.op == 0x3A16)
            && lane
                .iter()
                .filter(|i| i.modrm.is_some() && !i.reg_form())
                .count()
                == 1,
        || format!("x86-64 lane: {lane:x?}"),
    );
    m.finish();
}

/// Lane writes into a ymm value chain on its 128-bit halves: `{a, b, c, d}`
/// of four `long long` is `vmovq` and `vpinsrq` per half and one
/// `vinserti128`, writes into both halves of a loaded vector take each half
/// out once and put it back once, and a read of the low half reads the
/// register. Each lane access took its half out (and a write put it back).
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn ymm_lane_writes_chain_per_half() {
    const SRC: &str = "typedef long long v4l __attribute__((vector_size(32)));\n\
typedef int v8i __attribute__((vector_size(32)));\n\
void mk(v4l *r, long long a, long long b, long long c, long long d) {\n\
    v4l v = {a, b, c, d};\n\
    *r = v + v;\n\
}\n\
void put(v8i *p, int x, int y) { v8i v = *p; v[1] = x; v[6] = y; v[7] = x; *p = v + v; }\n\
int none(const v4l *a, const v4l *b) {\n\
    v4l r = ~*a & *b;\n\
    return (r[0] | r[1] | r[2] | r[3]) == 0;\n\
}\n";
    let count = |f: &[X64Insn], op: u16| f.iter().filter(|i| i.op == op).count();
    let mut m = Misses::default();
    // `~` takes a vector of all-ones lanes, one `vpcmpeqd`; the reads take
    // the high half out once each and read the low one in place.
    let none = x64(SRC, "none");
    m.expect(
        count(&none, 0x3A38) == 0 && count(&none, 0x0F76) == 1 && count(&none, 0x3A39) == 2,
        || format!("x86-64 none: {none:x?}"),
    );
    // `vextracti128` is 0F3A 39, `vinserti128` 0F3A 38.
    let mk = x64(SRC, "mk");
    m.expect(count(&mk, 0x3A39) == 0 && count(&mk, 0x3A38) == 1, || {
        format!("x86-64 mk: {mk:x?}")
    });
    let put = x64(SRC, "put");
    m.expect(count(&put, 0x3A39) == 1 && count(&put, 0x3A38) == 2, || {
        format!("x86-64 put: {put:x?}")
    });
    m.finish();
}

/// The saturating packs of constant MMX vectors fold to their results: a
/// lane read through the parameter copies the inliner chains through one
/// frame region reads the template the constructor's literal was copied
/// from, a copy of a frame range one fill covers carrying that fill. The
/// packs clamped in line on lanes read from the stack.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn constant_mmx_packs_fold_through_parameter_copies() {
    const SRC: &str = "#include <pmmintrin.h>\n\
#define Q(m) ((unsigned long long)_mm_cvtm64_si64(m))\n\
__attribute__((noinline)) static int mmx(void) {\n\
    if (_mm_cvtsi64_si32(_mm_set_pi16(4, 3, 2, 1)) != 0x00020001) return 1;\n\
    if (Q(_mm_set_pi32(7, 5)) != 0x0000000700000005ULL) return 2;\n\
    if (Q(_mm_setr_pi8(1, 2, 3, 4, 5, 6, 7, 8)) != 0x0807060504030201ULL) return 3;\n\
    if (Q(_mm_packs_pi16(_mm_setr_pi16(300, -300, 5, -5), _mm_setr_pi16(127, -128, 32767, -32768)))\n\
        != 0x807F807FFB05807FULL) return 4;\n\
    if (Q(_mm_packs_pu16(_mm_setr_pi16(300, -300, 5, 255), _mm_setr_pi16(256, 0, 128, -1)))\n\
        != 0x008000FFFF0500FFULL) return 5;\n\
    if (Q(_mm_packs_pi32(_mm_setr_pi32(70000, -70000), _mm_setr_pi32(1, -1)))\n\
        != 0xFFFF000180007FFFULL) return 6;\n\
    return 0;\n\
}\n\
int main(void) { return mmx(); }\n";
    let mmx = x64(SRC, "mmx");
    // No call and no clamp: a signed-compare jump, `jl` / `jge` / `jle` / `jg`
    // (7C-7F, 0F8C-0F8F).
    assert!(
        mmx.iter().all(|i| i.op != 0xE8
            && !(0x7C..=0x7F).contains(&i.op)
            && !(0x0F8C..=0x0F8F).contains(&i.op)),
        "x86-64 mmx: {mmx:x?}"
    );
}

/// An 8-byte NEON vector parameter and result stay in their registers:
/// `vadd_s32(a, b)` returned is `add v0.2s, v0.2s, v1.2s` and `ret`. The
/// result went through the frame twice, once as a `double` and once as an
/// integer word.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn an_8_byte_neon_vector_crosses_calls_in_its_register() {
    const SRC: &str = "#include <arm_neon.h>\n\
int32x2_t add2(int32x2_t a, int32x2_t b) { return vadd_s32(a, b); }\n\
float32x4_t add4(float32x4_t a, float32x4_t b) { return vaddq_f32(a, b); }\n";
    let mut m = Misses::default();
    for name in ["add2", "add4"] {
        let f = a64(SRC, name);
        m.expect(f.len() == 2, || format!("AArch64 {name}: {f:08x?}"));
    }
    m.finish();
}

/// A vector of constants an operation reads is one load of read-only data:
/// `_mm256_setr_epi8` of 32 constants (a compound literal, as each of the
/// set / setr constructors is) and a constant compound literal held in a
/// local are a `vmovups` from their image, with no stack copy. The
/// constructor was a call building the vector byte by byte, and the local
/// took two 16-byte copies to the stack and a 32-byte load from it.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn constant_vectors_are_one_load() {
    const SRC: &str = "#include <immintrin.h>\n\
void k(__m256i *p) {\n\
    *p = _mm256_shuffle_epi8(*p, _mm256_setr_epi8(2, 3, 4, 5, 6, 7, 0, 1, 10, 11, 12, 13, 14, 15,\n\
                                                  8, 9, 2, 3, 4, 5, 6, 7, 0, 1, 10, 11, 12, 13,\n\
                                                  14, 15, 8, 9));\n\
}\n\
typedef char v32qi __attribute__((vector_size(32)));\n\
void x(__m256i *p, int n) {\n\
    const __m256i k = (__m256i)(v32qi){1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,\n\
                                       17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32};\n\
    for (int i = 0; i < n; i++) p[i] = p[i] ^ k;\n\
}\n";
    let mut m = Misses::default();
    let k = x64(SRC, "k");
    m.expect(
        k.iter().all(|i| i.op != 0xE8 && i.op >> 8 != 0x3A) && k.len() <= 7,
        || format!("x86-64 k: {k:x?}"),
    );
    // No store to the stack: no `vmovups` / `movups` or `mov` to memory based
    // on `%rsp` or `%rbp`.
    let x = x64(SRC, "x");
    let stack_stores = x
        .iter()
        .filter(|i| matches!(i.op, 0x0F11 | 0x89) && matches!(i.mem_base(), Some(4 | 5)))
        .count();
    m.expect(stack_stores == 0, || format!("x86-64 x: {x:x?}"));
    m.finish();
}

/// A helper computing `~a & b` over a ymm vector lane by lane and testing
/// the lanes is spliced at both of its call sites: the bodies the inliner
/// measures hold one instruction per lane write, the 128-bit part split
/// coming after it.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn lane_wise_vector_helpers_inline_before_the_part_split() {
    const SRC: &str = "typedef long long v4l __attribute__((vector_size(32)));\n\
static inline int tc(v4l a, v4l b) { v4l r = ~a & b; return (r[0] | r[1] | r[2] | r[3]) == 0; }\n\
static inline int tz(v4l a, v4l b) { v4l r = a & b; return (r[0] | r[1] | r[2] | r[3]) == 0; }\n\
static inline int tnzc(v4l a, v4l b) { return !tz(a, b) && !tc(a, b); }\n\
int f(const v4l *p) { return tc(p[0], p[1]) + tnzc(p[1], p[2]); }\n";
    let f = x64(SRC, "f");
    assert!(f.iter().all(|i| i.op != 0xE8), "x86-64 f: {f:x?}");
}

/// A branching helper taking a GNU vector by value and reading its lanes
/// through address arithmetic is spliced at each call site, also once a mandatory
/// splice has grown the caller's frame: the frame-growth bound counts its
/// parameter and the vectors it builds as values, as they are once
/// spliced, not as the frame cells they occupy before.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn by_value_vector_helpers_inline_at_every_site() {
    const SRC: &str = "typedef long long v4l __attribute__((vector_size(32)));\n\
typedef long long v2l __attribute__((vector_size(16)));\n\
static inline v2l lo(v4l a) { return (v2l){a[0], a[1]}; }\n\
static inline v2l half(v4l a, const int n) { return n & 1 ? (v2l){a[2], a[3]} : lo(a); }\n\
static inline v2l add(v2l a, v2l b) { return a + b; }\n\
static inline int low(v2l a) { return (int)a[0]; }\n\
static inline __attribute__((always_inline)) int hs(v4l v) { return low(add(lo(v), half(v, 1))); }\n\
int f(const v4l *p) { return hs(p[0]) + hs(p[1]); }\n";
    let f = x64(SRC, "f");
    assert!(f.iter().all(|i| i.op != 0xE8), "x86-64 f: {f:x?}");
}

/// The AVX2 intrinsics are their VEX instructions on ymm registers:
/// `_mm256_movemask_epi8(_mm256_shuffle_epi8(p[0], p[1]))` is the two
/// loads, `vpshufb`, `vpmovmskb`, `vzeroupper` and `ret`, and a sum of
/// `_mm256_adds_epu8` over an array keeps its accumulator in a register,
/// with no store in the loop. Each was the SSE instruction on each half,
/// its operands split and joined through memory.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn avx2_intrinsics_are_ymm_instructions() {
    const SRC: &str = "#include <immintrin.h>\n\
__m256i sum(const __m256i *p, int n) {\n\
    __m256i s = _mm256_setzero_si256();\n\
    for (int i = 0; i < n; i++) s = _mm256_adds_epu8(s, _mm256_loadu_si256(p + i));\n\
    return s;\n\
}\n\
int mask(const __m256i *p) { return _mm256_movemask_epi8(_mm256_shuffle_epi8(p[0], p[1])); }\n";
    let mut m = Misses::default();
    let mask = x64(SRC, "mask");
    m.expect(mask.len() == 6 && mask[..4].iter().all(|i| i.vex), || {
        format!("x86-64 mask: {mask:x?}")
    });
    let sum = x64(SRC, "sum");
    let stores = sum
        .iter()
        .filter(|i| i.op == 0x0F11 || (i.op == 0x89 && !i.reg_form()))
        .count();
    m.expect(stores <= 2, || format!("x86-64 sum: {sum:x?}"));
    m.finish();
}

/// SSE intrinsics keep their vectors in xmm registers (`SimdVal`): a
/// round loop over four `__m128i` parameters makes no memory access. Each
/// intrinsic read its operands from the frame and wrote its result back,
/// 85 instructions where it is now 19.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn sse_intrinsic_values_stay_in_registers() {
    const SRC: &str = "#include <emmintrin.h>\n\
__m128i round4(__m128i a, __m128i b, __m128i c, __m128i d, int n) {\n\
    for (int i = 0; i < n; i++) {\n\
        a = _mm_add_epi32(a, b); d = _mm_xor_si128(d, a);\n\
        d = _mm_or_si128(_mm_slli_epi32(d, 16), _mm_srli_epi32(d, 16));\n\
        c = _mm_add_epi32(c, d); b = _mm_xor_si128(b, c);\n\
    }\n\
    return _mm_add_epi32(_mm_add_epi32(a, b), _mm_add_epi32(c, d));\n\
}\n";
    let insns = x64(SRC, "round4");
    assert!(
        insns.iter().all(|i| i.modrm.is_none() || i.reg_form()),
        "x86-64 round4: a memory operand: {insns:x?}"
    );
    assert!(
        insns.len() <= 20,
        "x86-64 round4: {} instructions: {insns:x?}",
        insns.len()
    );
}

/// The 8-byte `<arm_neon.h>` forms and 4- and 8-byte `w` outputs pass their
/// values in SIMD registers: each function is its instructions and `ret`,
/// with no frame.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn eight_byte_simd_values_take_no_frame() {
    const SRC: &str = "#include <arm_neon.h>\n\
void axpy2(float *p, const float *q, float k) {\n\
    float32x2_t a = vld1_f32(p), b = vld1_f32(q);\n\
    vst1_f32(p, vadd_f32(vmul_f32(a, vdup_n_f32(k)), b));\n\
}\n\
void add1(double *p, const double *q) { vst1_f64(p, vadd_f64(vld1_f64(p), vld1_f64(q))); }\n\
void round2(float *p, const float *q) { vst1_f32(p, vcvt_f32_s32(vcvt_s32_f32(vld1_f32(q)))); }\n\
double sqrt_d(double x) { double r; __asm__(\"fsqrt %d0, %d1\" : \"=w\"(r) : \"w\"(x)); return r; }\n\
float sqrt_s(float x) { float r; __asm__(\"fsqrt %s0, %s1\" : \"=w\"(r) : \"w\"(x)); return r; }\n";
    const THREE: u32 = 0xFFE0_FC00;
    const TWO: u32 = 0xFFFF_FC00;
    const LDR_D: (u32, u32) = (0xFFC0_0000, 0xFD40_0000);
    const STR_D: (u32, u32) = (0xFFC0_0000, 0xFD00_0000);
    let mut m = Misses::default();
    for (name, insns) in [
        (
            "axpy2",
            &[
                LDR_D,
                LDR_D,
                (TWO, 0x0E04_0400),
                (THREE, 0x2E20_DC00),
                (THREE, 0x0E20_D400),
                STR_D,
            ][..],
        ),
        ("add1", &[LDR_D, LDR_D, (THREE, 0x1E60_2800), STR_D][..]),
        (
            "round2",
            &[LDR_D, (TWO, 0x0EA1_B800), (TWO, 0x0E21_D800), STR_D][..],
        ),
        ("sqrt_d", &[(TWO, 0x1E61_C000)][..]),
        ("sqrt_s", &[(TWO, 0x1E21_C000)][..]),
    ] {
        let ws = a64(SRC, name);
        let body = &ws[..ws.len().saturating_sub(1)];
        m.expect(
            body.len() == insns.len()
                && body
                    .iter()
                    .zip(insns)
                    .all(|(&w, &(mask, want))| w & mask == want),
            || {
                format!(
                    "aarch64 {name}: not its {} instructions: {ws:08x?}",
                    insns.len()
                )
            },
        );
    }
    m.finish();
}

/// A constant read past a call by a contracted multiply-add, by a return
/// and by a phi income through a split edge is set again after the call:
/// no callee-saved register holds one, `ret` and `flag` save none, and
/// `fm` builds its constant after the call.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn constant_read_past_a_call_is_set_again_after_it() {
    const SRC: &str = "long f(long);\n\
double fm(double a, double b) { double s = f((long)b); return s + a * 2.0; }\n\
long ret(long x) { long r = 7; f(x); return r; }\n\
int flag(long x) { int ok = 1; if (f(x)) ok = 0; return ok; }\n";
    let mut m = Misses::default();
    // `fmov Dd, #imm8`, and into d8..d15; `movz` / `movn` into x19..x28.
    let fp_imm = |w: u32| w & 0xFFE0_1FE0 == 0x1E60_1000;
    let fp_imm_to_saved = |w: u32| fp_imm(w) && (8..=15).contains(&(w & 31));
    let imm_to_saved = |w: u32| {
        w & 0x1F80_0000 == 0x1280_0000 && (w >> 29) & 3 != 3 && (19..=28).contains(&(w & 31))
    };
    for name in ["fm", "ret", "flag"] {
        let ws = a64(SRC, name);
        m.expect(
            !ws.iter().any(|&w| fp_imm_to_saved(w) || imm_to_saved(w)),
            || format!("aarch64 {name}: a constant in a callee-saved register: {ws:08x?}"),
        );
    }
    let ws = a64(SRC, "fm");
    let call = ws.iter().position(|&w| w & 0xFC00_0000 == 0x9400_0000);
    let fmov = ws.iter().position(|&w| fp_imm(w));
    m.expect(matches!((call, fmov), (Some(c), Some(k)) if k > c), || {
        format!("aarch64 fm: the constant is not set after the call: {ws:08x?}")
    });
    for (name, len) in [("ret", 6), ("flag", 8)] {
        let ws = a64(SRC, name);
        m.expect(ws.len() == len, || {
            format!(
                "aarch64 {name}: {} instructions, not {len}: {ws:08x?}",
                ws.len()
            )
        });
    }
    let callee_saved = |r: u8| matches!(r, 3 | 12..=15);
    let imm_dst = |i: &X64Insn| match i.op {
        0xB8..=0xBF => Some((i.op as u8 & 7) | ((i.rex & 1) << 3)),
        0xC7 if i.reg_form() => Some(i.regs().1),
        _ => None,
    };
    for name in ["fm", "ret", "flag"] {
        let insns = x64(SRC, name);
        m.expect(
            !insns.iter().any(|i| imm_dst(i).is_some_and(callee_saved)),
            || format!("x86-64 {name}: a constant in a callee-saved register: {insns:x?}"),
        );
        let pushes = insns.iter().filter(|i| x64_is_save(i)).count();
        m.expect(pushes == 0, || {
            format!("x86-64 {name}: {pushes} saves: {insns:x?}")
        });
    }
    let insns = x64(SRC, "fm");
    let call = insns.iter().position(|i| i.op == 0xE8);
    // A read of the constant's literal, `disp32(%rip)`: a load or the
    // multiply's memory operand.
    let literal = insns
        .iter()
        .position(|i| i.modrm.is_some_and(|m| m >> 6 == 0 && m & 7 == 5));
    m.expect(
        matches!((call, literal), (Some(c), Some(k)) if k > c),
        || format!("x86-64 fm: the constant is not set after the call: {insns:x?}"),
    );
    m.finish();
}

/// An indirect call whose target sits in a register the argument moves
/// leave alone calls through it: no copy to a scratch, no spill. Here the
/// target survives the first call in a callee-saved register.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_indirect_call_takes_its_target_in_place() {
    const SRC: &str = "long twice(long (*f)(long, long, long, long, long, long, long), long x) {\n\
long a = f(x, 1, 2, 3, 4, 5, 6);\n\
return a + f(x, 6, 5, 4, 3, 2, 1);\n}\n";
    let insns = x64(SRC, "twice");
    let callee_saved = |r: u8| matches!(r, 3 | 5 | 12..=15);
    let calls: Vec<u8> = insns
        .iter()
        .filter(|i| i.op == 0xFF && i.reg_form() && i.modrm.is_some_and(|m| (m >> 3) & 7 == 2))
        .map(|i| i.regs().1)
        .collect();
    assert!(
        calls.len() == 2 && calls.iter().all(|&r| callee_saved(r)),
        "the calls do not take the target where it lives: {insns:x?}"
    );
}

/// A negated floating constant is a constant: no sign flip at run time,
/// for a literal, a float, a stored zero and an inlined negation.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn negated_floating_constant_is_folded() {
    const SRC: &str = "double f(void) { return -2.5; }\n\
void g(double *d) { *d = -0.0; }\n\
float h(void) { return -2.5f; }\n\
static double neg(double x) { return -x; }\n\
double k(void) { return neg(1.5); }\n";
    let mut m = Misses::default();
    for name in ["f", "g", "h", "k"] {
        let ws = a64(SRC, name);
        // `fneg` of either precision.
        let fneg = |w: u32| w & 0xFF3F_FC00 == 0x1E21_4000;
        m.expect(!ws.iter().any(|&w| fneg(w)), || {
            format!("aarch64 {name}: fneg: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        // `xorps` / `xorpd`.
        m.expect(!insns.iter().any(|i| i.op == 0x0F57), || {
            format!("x86-64 {name}: a sign flip: {insns:x?}")
        });
    }
    m.finish();
}

/// A floating comparison that an `int` result carries into a branch
/// fuses into the branch: no flag materialized, masked and retested.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn floating_compare_through_an_int_result_fuses_into_the_branch() {
    const SRC: &str = "static int lt(double a, double b) { return a < b; }\n\
int flt(double a, double b) { if (lt(a, b)) return 2; return 3; }\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "flt");
    // `fcmp` or the signaling `fcmpe` the relational operator takes.
    let fcmp = |w: u32| w & 0xFF20_FC0F == 0x1E20_2000;
    // `cset` / `csinc` of either width.
    let cset = |w: u32| w & 0x7FE0_0C00 == 0x1A80_0400;
    m.expect(
        ws.iter().any(|&w| fcmp(w)) && !ws.iter().any(|&w| cset(w)),
        || format!("aarch64: the comparison is materialized: {ws:08x?}"),
    );
    let insns = x64(SRC, "flt");
    let setcc = |i: &X64Insn| matches!(i.op, 0x0F90..=0x0F9F);
    m.expect(
        insns.iter().any(|i| matches!(i.op, 0x0F2E | 0x0F2F)) && !insns.iter().any(setcc),
        || format!("x86-64: the comparison is materialized: {insns:x?}"),
    );
    m.finish();
}

/// `fmov <Dd>|<Sd>, #imm8`: `Some((single, imm8))`.
fn a64_fmov_imm(w: u32) -> Option<(bool, u8)> {
    (w & 0xFF20_1FE0 == 0x1E20_1000 && (w >> 22) & 3 < 2)
        .then_some(((w >> 22) & 3 == 0, (w >> 13) as u8))
}

/// `fmov <Dd>, <Xn>` or `fmov <Sd>, <Wn>`: a general register's bits
/// moved to an FP register.
fn a64_gpr_to_fp(w: u32) -> bool {
    w & 0xFFFF_FC00 == 0x9E67_0000 || w & 0xFFFF_FC00 == 0x1E27_0000
}

/// `movz` / `movn` / `movk` of either width.
fn a64_move_wide(w: u32) -> bool {
    w & 0x1F80_0000 == 0x1280_0000
}

/// `adrp` followed by an unsigned-offset `ldr` of a d (`single`: s)
/// register through the register the `adrp` wrote.
fn a64_literal_load(ws: &[u32], single: bool) -> bool {
    let ldr = if single { 0xBD40_0000 } else { 0xFD40_0000 };
    ws.windows(2).any(|p| {
        p[0] & 0x9F00_0000 == 0x9000_0000
            && p[1] & 0xFFC0_0000 == ldr
            && (p[1] >> 5) & 31 == p[0] & 31
    })
}

/// A floating constant only floating readers take is built in the FP
/// register they read: `fmov #imm8` in its own precision, `movi` for +0.0,
/// one integer move and a transfer for a pattern one move builds, and a
/// read-only literal past that -- also as a select's arm.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_floating_constants_are_built_in_fp_registers() {
    const SRC: &str = "double imm(double x) { return x * 2.5 + 1.0; }\n\
float immf(float x) { return x * 2.5f + 0.5f; }\n\
double zero(double x) { return x + 0.0; }\n\
double one_move(double x) { return x * 100.0; }\n\
double lit(double x) { return x > 0.001 ? x : 0.001; }\n\
float litf(float x) { return x * 0.1f; }\n\
double phi(int c) { return c ? 2.5 : 0.001; }\n";
    let mut m = Misses::default();
    let imm8s =
        |ws: &[u32]| -> Vec<(bool, u8)> { ws.iter().filter_map(|&w| a64_fmov_imm(w)).collect() };
    let crosses = |ws: &[u32]| ws.iter().any(|&w| a64_gpr_to_fp(w));
    let moves = |ws: &[u32]| ws.iter().filter(|&&w| a64_move_wide(w)).count();
    let ws = a64(SRC, "imm");
    m.expect(
        imm8s(&ws) == [(false, 0x04), (false, 0x70)] && !crosses(&ws) && moves(&ws) == 0,
        || format!("imm: not two double fmov #imm8: {ws:08x?}"),
    );
    let ws = a64(SRC, "immf");
    m.expect(
        imm8s(&ws) == [(true, 0x04), (true, 0x60)] && !crosses(&ws) && moves(&ws) == 0,
        || format!("immf: not two float fmov #imm8: {ws:08x?}"),
    );
    let ws = a64(SRC, "zero");
    m.expect(
        ws.iter().any(|&w| w & 0xFFFF_FFE0 == 0x2F00_E400) && !crosses(&ws) && moves(&ws) == 0,
        || format!("zero: not movi #0: {ws:08x?}"),
    );
    let ws = a64(SRC, "one_move");
    m.expect(
        moves(&ws) == 1 && crosses(&ws) && !a64_literal_load(&ws, false),
        || format!("one_move: not one move and a transfer: {ws:08x?}"),
    );
    for (name, single) in [("lit", false), ("litf", true)] {
        let ws = a64(SRC, name);
        m.expect(
            a64_literal_load(&ws, single) && !crosses(&ws) && moves(&ws) == 0,
            || format!("{name}: not a literal load: {ws:08x?}"),
        );
    }
    let ws = a64(SRC, "phi");
    m.expect(
        a64_literal_load(&ws, false) && imm8s(&ws) == [(false, 0x04)] && moves(&ws) == 0,
        || format!("phi: the incomes are not built in place: {ws:08x?}"),
    );
    m.finish();
}

/// A constant only a floating join reads -- rebuilt on a phi's edge, or an
/// arm of a select -- is built in the FP register file: nothing defines it
/// in a general register. `k` becomes a select; the three-way join of `k3`
/// keeps a phi over a select.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_constant_only_a_phi_reads_has_no_definition() {
    const SRC: &str = "double k(int c, double y) { double r = c ? 1.0 : 0.001; return r * y; }\n\
double k3(int c, double y) { double r = c == 1 ? 1.0 : c == 2 ? 0.5 : 0.001; return r * y; }\n";
    for name in ["k", "k3"] {
        let ws = a64(SRC, name);
        assert!(
            !ws.iter().any(|&w| a64_move_wide(w)),
            "{name}: a constant is built in a general register: {ws:08x?}"
        );
    }
}

/// The negative side: a constant an integer store also reads keeps its
/// general register, and the floating reader takes a transfer of it.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_constant_with_an_integer_reader_stays_in_a_general_register() {
    const SRC: &str = "double m(double x, long *p) { *p = 0x4004000000000000; return x * 2.5; }\n";
    let ws = a64(SRC, "m");
    assert!(
        ws.iter().any(|&w| a64_gpr_to_fp(w)) && !ws.iter().any(|&w| a64_fmov_imm(w).is_some()),
        "m: the shared constant left the general register: {ws:08x?}"
    );
}

/// Rd, Rn and Rm of an FP arithmetic instruction, two-source or fused,
/// of either precision.
fn a64_fp_arith_regs(w: u32) -> Option<[u32; 3]> {
    (w & 0xFF20_0C00 == 0x1E20_0800 || w & 0xFF00_0000 == 0x1F00_0000).then_some([
        w & 31,
        (w >> 5) & 31,
        (w >> 16) & 31,
    ])
}

/// Twelve floating values live at once take the volatile registers past
/// the argument ones -- d19..d31 on AArch64, xmm8..xmm12 on System V
/// x86-64 -- before a callee-saved register that costs a save, or a spill.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn floating_pressure_takes_the_volatile_registers_first() {
    const SRC: &str = "double spread(double a, double b) {\n\
double v0 = a + 1.0, v1 = a + 2.0, v2 = a + 3.0, v3 = a + 4.0;\n\
double v4 = b + 5.0, v5 = b + 6.0, v6 = b + 7.0, v7 = b + 8.0;\n\
double v8 = a * b, v9 = a - b, v10 = a * 3.0, v11 = b * 5.0;\n\
return v0 * v1 + v2 * v3 + v4 * v5 + v6 * v7 + v8 * v9 + v10 * v11;\n}\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "spread");
    // A SIMD&FP load or store: the body reads and writes no memory.
    let fp_mem = |w: u32| w & 0x0E00_0000 == 0x0C00_0000;
    let high = |w: u32| a64_fp_arith_regs(w).is_some_and(|rs| rs.iter().any(|&r| r >= 19));
    m.expect(
        !ws.iter().any(|&w| fp_mem(w)) && ws.iter().any(|&w| high(w)),
        || format!("aarch64: a save or a spill: {ws:08x?}"),
    );
    let insns = x64(SRC, "spread");
    // `movss` / `movsd` / `movaps` / `movq` to memory.
    let spill = |i: &X64Insn| matches!(i.op, 0x0F11 | 0x0F29 | 0x0FD6) && !i.reg_form();
    let high = |i: &X64Insn| {
        let (reg, rm) = i.regs();
        matches!(i.op, 0x0F58 | 0x0F59 | 0x0F5C)
            && ((8..=12).contains(&reg) || i.reg_form() && (8..=12).contains(&rm))
    };
    let spills = insns.iter().filter(|i| spill(i)).count();
    m.expect(spills == 0 && insns.iter().any(high), || {
        format!("x86-64: {spills} spills: {insns:x?}")
    });
    m.finish();
}

/// One function per count and width.
const COUNTS: &str = "int clz32(unsigned x) { return __builtin_clz(x); }\n\
int cls32(int x) { return __builtin_clrsb(x); }\n\
int cls64(long long x) { return __builtin_clrsbll(x); }\n\
int clz64(unsigned long long x) { return __builtin_clzll(x); }\n\
int ctz32(unsigned x) { return __builtin_ctz(x); }\n\
int ctz64(unsigned long long x) { return __builtin_ctzll(x); }\n\
int pop32(unsigned x) { return __builtin_popcount(x); }\n\
int pop64(unsigned long long x) { return __builtin_popcountll(x); }\n";

/// `clz Wd, Wn`, or `clz Xd, Xn` when `is64`.
fn a64_clz(w: u32, is64: bool) -> bool {
    w & 0xFFFF_FC00 == if is64 { 0xDAC0_1000 } else { 0x5AC0_1000 }
}

/// `cls Wd, Wn`, or `cls Xd, Xn` when `is64`.
fn a64_cls(w: u32, is64: bool) -> bool {
    w & 0xFFFF_FC00 == if is64 { 0xDAC0_1400 } else { 0x5AC0_1400 }
}

/// `rbit Wd, Wn`, or `rbit Xd, Xn` when `is64`.
fn a64_rbit(w: u32, is64: bool) -> bool {
    w & 0xFFFF_FC00 == if is64 { 0xDAC0_0000 } else { 0x5AC0_0000 }
}

/// A SIMD&FP data-processing instruction, or a load / store of a SIMD&FP
/// register.
fn a64_touches_simd_fp(w: u32) -> bool {
    (w >> 25) & 7 == 7 || ((w >> 25) & 5 == 4 && w & (1 << 26) != 0)
}

/// The walker lowers every bit-count builtin to one `Inst::BitCount` of the
/// builtin's width, with clrsb, ffs and parity built on the clz, ctz and
/// popcount of it.
#[test]
fn bit_count_builtins_lower_to_one_instruction() {
    use crate::badc_codegen::ir::{BitCountOp, Inst};
    const SRC: &str = "int a(unsigned x) { return __builtin_clz(x); }\n\
int b(unsigned long long x) { return __builtin_clzll(x); }\n\
int c(unsigned x) { return __builtin_ctz(x); }\n\
int d(unsigned long long x) { return __builtin_ctzll(x); }\n\
int e(unsigned x) { return __builtin_popcount(x); }\n\
int f(unsigned long long x) { return __builtin_popcountll(x); }\n\
int g(int x) { return __builtin_clrsb(x); }\n\
int h(long long x) { return __builtin_clrsbll(x); }\n\
int i(int x) { return __builtin_ffs(x); }\n\
int j(long long x) { return __builtin_ffsll(x); }\n\
int k(unsigned x) { return __builtin_parity(x); }\n\
int l(unsigned long long x) { return __builtin_parityll(x); }\n";
    let target = Target::LinuxX64;
    let program = crate::Compiler::with_options(
        SRC.to_string(),
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("produce_ssa_funcs");
    let mut m = Misses::default();
    for (name, want) in [
        ("a", (BitCountOp::Clz, 4)),
        ("b", (BitCountOp::Clz, 8)),
        ("c", (BitCountOp::Ctz, 4)),
        ("d", (BitCountOp::Ctz, 8)),
        ("e", (BitCountOp::Popcount, 4)),
        ("f", (BitCountOp::Popcount, 8)),
        ("g", (BitCountOp::Clrsb, 4)),
        ("h", (BitCountOp::Clrsb, 8)),
        ("i", (BitCountOp::Ctz, 4)),
        ("j", (BitCountOp::Ctz, 8)),
        ("k", (BitCountOp::Popcount, 4)),
        ("l", (BitCountOp::Popcount, 8)),
    ] {
        let f = funcs.iter().find(|f| f.name == name).expect(name);
        let counts: Vec<_> = f
            .insts
            .iter()
            .filter_map(|i| match *i {
                Inst::BitCount { op, width, .. } => Some((op, width)),
                _ => None,
            })
            .collect();
        m.expect(counts == [want] && f.insts.len() < 16, || {
            format!("{name}: {counts:?} in {:?}", f.insts)
        });
    }
    m.finish();
}

/// AArch64 counts with `clz`, `rbit` + `clz` and `cnt` + `addv` through a
/// SIMD register, in the `W` forms for the 32-bit builtins: a zero operand
/// gives the register width with no further instruction.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_bit_counts_take_the_count_instructions() {
    let mut m = Misses::default();
    for (name, is64) in [("clz32", false), ("clz64", true)] {
        let ws = a64(COUNTS, name);
        m.expect(ws.len() == 2 && a64_clz(ws[0], is64), || {
            format!("{name}: not one clz: {ws:08x?}")
        });
    }
    // `__builtin_clrsb` is `cls`, one instruction at both widths.
    for (name, is64) in [("cls32", false), ("cls64", true)] {
        let ws = a64(COUNTS, name);
        m.expect(ws.len() == 2 && a64_cls(ws[0], is64), || {
            format!("{name}: not one cls: {ws:08x?}")
        });
    }
    for (name, is64) in [("ctz32", false), ("ctz64", true)] {
        let ws = a64(COUNTS, name);
        m.expect(
            ws.len() == 3 && a64_rbit(ws[0], is64) && a64_clz(ws[1], is64),
            || format!("{name}: not rbit + clz: {ws:08x?}"),
        );
    }
    // `fmov s|d, w|x`; `cnt v.8b`; `addv b, v.8b`; `fmov w, s`.
    for (name, stage) in [("pop32", 0x1E27_0000), ("pop64", 0x9E67_0000)] {
        let ws = a64(COUNTS, name);
        let classes = [stage, 0x0E20_5800, 0x0E31_B800, 0x1E26_0000];
        m.expect(
            ws.len() == 5 && ws.iter().zip(classes).all(|(&w, c)| w & 0xFFFF_FC00 == c),
            || format!("{name}: not fmov + cnt + addv + fmov: {ws:08x?}"),
        );
    }
    m.finish();
}

/// x86-64 counts with `bsr` / `bsf` and `popcnt` at the builtin's operand
/// size, never `lzcnt` / `tzcnt`: a zero operand sets ZF, and `cmovz` then
/// takes `2 * bits - 1` into the `xor bits - 1` for clz, `bits` for ctz.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_bit_counts_take_the_base_instructions() {
    let obj = object_at(COUNTS, Target::LinuxX64, true);
    let mut m = Misses::default();
    for (name, wide, scan, zero, flip) in [
        ("clz32", false, 0x0FBD, 63, Some(31)),
        ("clz64", true, 0x0FBD, 127, Some(63)),
        ("ctz32", false, 0x0FBC, 32, None),
        ("ctz64", true, 0x0FBC, 64, None),
    ] {
        let bytes = function_bytes(&obj, name);
        let insns = x64_insns(&bytes);
        // `bsr` / `bsf` without the F3 prefix that makes `lzcnt` / `tzcnt`.
        let found = insns
            .iter()
            .find(|i| i.op == scan && bytes[i.at] != 0xF3 && i.rex_w() == wide);
        let ok = found.is_some_and(|s| {
            let dst = s.regs().0;
            let seeded = |r: u8| {
                insns.iter().any(|i| {
                    (0xB8..=0xBF).contains(&i.op)
                        && (i.op as u8 & 7) | ((i.rex & 1) << 3) == r
                        && i.imm == zero
                })
            };
            let cmov = insns
                .iter()
                .find(|i| i.op == 0x0F44 && i.reg_form() && i.regs().0 == dst);
            let xor = |k: i64| {
                insns.iter().any(|i| {
                    matches!(i.op, 0x81 | 0x83)
                        && i.modrm.is_some_and(|m| (m >> 3) & 7 == 6)
                        && i.regs().1 == dst
                        && i.imm == k
                })
            };
            cmov.is_some_and(|c| seeded(c.regs().1)) && flip.is_none_or(xor)
        });
        m.expect(ok && insns.len() <= 5, || {
            format!("{name}: not the zero-guarded scan: {insns:x?}")
        });
    }
    for (name, wide) in [("pop32", false), ("pop64", true)] {
        let bytes = function_bytes(&obj, name);
        let insns = x64_insns(&bytes);
        m.expect(
            insns.len() == 2
                && insns[0].op == 0x0FB8
                && bytes[insns[0].at] == 0xF3
                && insns[0].rex_w() == wide,
            || format!("{name}: not one popcnt: {insns:x?}"),
        );
    }
    // `clrsb` keeps the `clz((x ^ (x << 1)) | 1)` expansion -- x86-64 has
    // no leading-sign-bit count -- but the `or` makes the operand
    // non-zero, so no `cmovz` guards the scan.
    for (name, wide) in [("cls32", false), ("cls64", true)] {
        let insns = x64_insns(&function_bytes(&obj, name));
        m.expect(
            insns.iter().any(|i| i.op == 0x0FBD && i.rex_w() == wide)
                && !insns.iter().any(|i| i.op == 0x0F44)
                && insns.len() <= 7,
            || format!("{name}: not the unguarded expansion: {insns:x?}"),
        );
    }
    m.finish();
}

/// One function per negation shape, then the shapes the rewrite must
/// leave alone: unary plus, a multiply by a constant that is not -1, a
/// subtraction from a non-zero constant, and a floating negation.
const NEGATES: &str = "int negi(int n) { return -n; }\n\
long negl(long n) { return -n; }\n\
unsigned negu(unsigned n) { return -n; }\n\
long zero_minus(long n) { return 0 - n; }\n\
long times_minus_one(long n) { return n * -1; }\n\
long sub_of_neg(long a, long b) { return a - (-b); }\n\
long neg_minus_one(long n) { return -n - 1; }\n\
long negneg(long n) { return -(-n); }\n\
int posi(int n) { return +n; }\n\
long posl(long n) { return +n; }\n\
long times_minus_two(long n) { return n * -2; }\n\
long const_minus(long n) { return 5 - n; }\n\
double negd(double x) { return -x; }\n";

/// The same source with `+` in place of the unary minus, to compare the
/// two against each other rather than against a shape written down here.
const PLUSES: &str = "int posi(int n) { return +n; }\n\
long posl(long n) { return +n; }\n\
int idi(int n) { return n; }\n\
long idl(long n) { return n; }\n";

/// The walker lowers integer `-x` to one `Inst::Neg`: no multiply, no
/// subtraction, no constant to materialize. C99 6.5.3.3p2 makes unary
/// plus the promoted operand, so `+n` emits what `n` alone emits, and a
/// floating operand keeps `Inst::Fneg` (6.5.3.3p3).
#[test]
fn integer_negation_lowers_to_one_negate() {
    use crate::badc_codegen::ir::{BinOp, Inst};
    let target = Target::LinuxX64;
    let funcs = |src: &str| {
        let program = crate::Compiler::with_options(
            src.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
            .expect("produce_ssa_funcs")
    };
    let negates = funcs(NEGATES);
    let count = |name: &str, pick: fn(&Inst) -> bool| {
        negates
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("{name}"))
            .insts
            .iter()
            .filter(|i| pick(i))
            .count()
    };
    let negs = |i: &Inst| matches!(i, Inst::Neg(_));
    let muls = |i: &Inst| {
        matches!(
            i,
            Inst::Binop { op: BinOp::Mul, .. } | Inst::BinopI { op: BinOp::Mul, .. }
        )
    };
    let subs = |i: &Inst| {
        matches!(
            i,
            Inst::Binop { op: BinOp::Sub, .. } | Inst::BinopI { op: BinOp::Sub, .. }
        )
    };
    let mut m = Misses::default();
    for name in ["negi", "negl", "negu"] {
        m.expect(
            count(name, negs) == 1 && count(name, muls) == 0 && count(name, subs) == 0,
            || format!("{name}: not one negate and nothing else"),
        );
    }
    // The negative side: neither a multiply by another constant nor a
    // subtraction from a non-zero one is a negation, and the walker
    // leaves both alone.
    m.expect(
        count("times_minus_two", negs) == 0 && count("times_minus_two", muls) == 1,
        || "times_minus_two: the multiply is gone".to_string(),
    );
    m.expect(
        count("const_minus", negs) == 0 && count("const_minus", subs) == 1,
        || "const_minus: the subtraction is gone".to_string(),
    );
    m.expect(
        count("negd", negs) == 0 && count("negd", |i| matches!(i, Inst::Fneg(_))) == 1,
        || "negd: not a floating negation".to_string(),
    );
    // C99 6.5.3.3p2: `+n` is the promoted operand, nothing more.
    let pluses = funcs(PLUSES);
    let body = |name: &str| {
        pluses
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("{name}"))
            .insts
            .iter()
            .map(Inst::variant_name)
            .collect::<Vec<_>>()
    };
    m.expect(
        body("posi") == body("idi") && body("posl") == body("idl"),
        || {
            format!(
                "unary plus emits {:?} where the operand alone emits {:?}",
                body("posi"),
                body("idi")
            )
        },
    );
    m.finish();
}

/// `NEG <Xd>, <Xm>`, the `SUB Xd, XZR, Xm` alias with no shift.
fn a64_neg(w: u32) -> bool {
    w & 0xFFE0_FFE0 == 0xCB00_03E0
}

/// `MUL <Xd>, <Xn>, <Xm>` (`MADD` with `Ra = XZR`), either width.
fn a64_mul(w: u32) -> bool {
    w & 0x7FE0_FC00 == 0x1B00_7C00
}

/// AArch64 negates with one `neg`: no constant register, no multiply.
/// The folds that reach the same instruction -- `0 - x`, `x * -1` -- land
/// there too, and the ones that cancel it leave nothing behind.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_negation_takes_one_neg() {
    let mut m = Misses::default();
    // `neg x0, x0` then `ret`. An `int` / `unsigned` result rides the
    // low word of the return register, so the narrow forms renormalize
    // no more than the wide ones.
    for name in ["negl", "zero_minus", "times_minus_one", "negi", "negu"] {
        let ws = a64(NEGATES, name);
        m.expect(
            ws.len() == 2 && a64_neg(ws[0]) && !ws.iter().any(|&w| a64_mul(w)),
            || format!("{name}: not one neg: {ws:08x?}"),
        );
    }
    // `-(-x)` is `x`: the body is the return alone.
    let ws = a64(NEGATES, "negneg");
    m.expect(ws.len() == 1, || {
        format!("negneg: not just a return: {ws:08x?}")
    });
    // `a - -b` is `add`, `-x - 1` is `mvn`: neither keeps a negate.
    let ws = a64(NEGATES, "sub_of_neg");
    let a64_add = |w: u32| w & 0xFFE0_FC00 == 0x8B00_0000;
    m.expect(ws.len() == 2 && a64_add(ws[0]), || {
        format!("sub_of_neg: not one add: {ws:08x?}")
    });
    let ws = a64(NEGATES, "neg_minus_one");
    let a64_mvn = |w: u32| w & 0xFFE0_FFE0 == 0xAA20_03E0;
    m.expect(ws.len() == 2 && a64_mvn(ws[0]), || {
        format!("neg_minus_one: not one mvn: {ws:08x?}")
    });
    // `x * -2` lowers to a single shifted negate `sub x0, xzr, x0, lsl #1`.
    let ws = a64(NEGATES, "times_minus_two");
    m.expect(ws.len() == 2 && !ws.iter().any(|&w| a64_mul(w)), || {
        format!("times_minus_two: not one shifted sub: {ws:08x?}")
    });
    let ws = a64(NEGATES, "const_minus");
    m.expect(!ws.iter().any(|&w| a64_neg(w)), || {
        format!("const_minus: a negate: {ws:08x?}")
    });
    m.finish();
}

/// A live negation between a comparison and the choice that reads it:
/// x86-64 `neg` writes the flags, so the comparison cannot reach the
/// choice across it.
const NEG_IN_FLAG_WINDOW: &str = "long guard(long a, long b) {\n\
long c = (a > 0);\n\
long d = -b;\n\
return c ? d : 0;\n}\n";

/// The branch or conditional move reads flags a test or a compare set,
/// never the ones the intervening `negq` left.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_negation_does_not_fuse_a_comparison_into_the_branch() {
    let insns = x64(NEG_IN_FLAG_WINDOW, "guard");
    let reader = insns
        .iter()
        .position(|i| i.is_jcc() || (0x0F40..=0x0F4F).contains(&i.op))
        .expect("no conditional branch or move");
    let before = insns[reader - 1];
    // `85 /r` TEST r/m, r and the CMP forms: the flags the reader takes
    // must come from one of them, not from the negate.
    let mut m = Misses::default();
    m.expect(
        matches!(before.op, 0x85 | 0x39 | 0x3B | 0x81 | 0x83) && before.op != 0xF7,
        || format!("the reader takes the flags of {before:x?}: {insns:x?}"),
    );
    m.finish();
}

/// A short branch that only chooses values becomes a select: the
/// conditional increment is a `cinc` / `cmov` inside the loop, whose back
/// edge is its only conditional branch; a diamond's arms run ahead of the
/// compare; two values chosen by one compare or one bit test read its
/// flags; and x86-64 reads a floating `!=` with `cmovne` and `cmovp`. No
/// `cset` / `setcc` materializes a condition and no zero test reads one.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn short_branch_choosing_values_is_a_select() {
    const SRC: &str = "long count_below(const int *p, int n, int k) {\n\
    long c = 0;\n\
    for (int i = 0; i < n; i++) { if (p[c] < k) c++; }\n\
    return c;\n}\n\
long diamond(long x, long y) { long r; if (x < y) r = y - x; else r = x - y; return r; }\n\
void minmax(long a, long b, long *lo, long *hi) {\n\
    long l = a, h = b;\n\
    if (b < a) { l = b; h = a; }\n\
    *lo = l; *hi = h;\n}\n\
long swap_if(long a, long b, int c) {\n\
    if (c & 1) { long t = a; a = b; b = t; }\n\
    return a * 10 + b;\n}\n\
long pick_ne(double x, double y, long a, long b) { long r = b; if (x != y) r = a; return r; }\n";
    let csel = |w: u32| w & 0x7FE0_0C00 == 0x1A80_0000;
    // `cinc`: `csinc` reading one register twice.
    let cinc = |w: u32| w & 0x7FE0_0C00 == 0x1A80_0400 && (w >> 16) & 31 == (w >> 5) & 31;
    let cmov = |i: &X64Insn| (0x0F40..=0x0F4F).contains(&i.op);
    let setcc = |i: &X64Insn| (0x0F90..=0x0F9F).contains(&i.op);
    // `cmp Rn, #0` and `test r, r`.
    let a64_zero_test = |w: u32| w & 0x7FFF_FC1F == 0x7100_001F;
    let x64_zero_test = |i: &X64Insn| i.op == 0x85 && i.reg_form() && i.regs().0 == i.regs().1;
    let mut m = Misses::default();
    for (name, csels, cincs, cmovs) in [
        ("count_below", 0, 1, 1),
        ("diamond", 1, 0, 1),
        ("minmax", 2, 0, 2),
        ("swap_if", 2, 0, 2),
        ("pick_ne", 1, 0, 2),
    ] {
        let ws = a64(SRC, name);
        let conds: Vec<(usize, i64)> = (ws.iter().enumerate())
            .filter_map(|(i, &w)| match a64_branch(w, i) {
                Some((t, false)) => Some((i, t)),
                _ => None,
            })
            .collect();
        let body = conds
            .iter()
            .find(|&&(i, t)| t <= i as i64)
            .map_or(0..ws.len(), |&(i, t)| t as usize..i);
        m.expect(
            ws[body.clone()].iter().filter(|&&w| csel(w)).count() == csels
                && ws[body.clone()].iter().filter(|&&w| cinc(w)).count() == cincs
                && !conds.iter().any(|(i, _)| body.contains(i))
                && !ws.iter().any(|&w| a64_is_cset(w) || a64_zero_test(w)),
            || format!("aarch64 {name}: {ws:08x?}"),
        );
        let insns = x64(SRC, name);
        let body = (insns.iter())
            .find(|i| i.is_jcc() && i.target() <= i.at)
            .map_or(0..usize::MAX, |i| i.target()..i.at);
        let inside = |i: &&X64Insn| body.contains(&i.at);
        m.expect(
            insns.iter().filter(inside).filter(|i| cmov(i)).count() == cmovs
                && !insns.iter().filter(inside).any(X64Insn::is_jcc)
                && !insns.iter().any(|i| setcc(i) || x64_zero_test(i)),
            || format!("x86-64 {name}: {insns:x?}"),
        );
    }
    m.finish();
}

/// A parameter the caller passes as the address of a copy the callee owns
/// is used in place when the callee only reads it or lets its address
/// escape: `h` and `r` make no entry copy (an `ldp` / `stp` pair through
/// x16 / x17), and `r` stores nothing. `w` writes its parameter only
/// through its own accesses, so the copy stays and its loop touches no
/// memory.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_by_reference_parameter_is_used_in_place() {
    const SRC: &str = "struct S { long a, b, c; };\n\
long g(struct S *);\n\
long h(struct S s) { s.a = 5; return g(&s); }\n\
long r(struct S s) { return s.a + s.b + s.c; }\n\
long w(struct S s) { long t = 0; for (; s.a < s.b; s.a++) t += s.c; return t; }\n";
    let pair_copy = |w: u32| w & 0xFFC0_7C1F == 0xA900_4410;
    // The A64 loads-and-stores encoding group.
    let memory = |w: u32| w & 0x0A00_0000 == 0x0800_0000;
    let store = |w: u32| memory(w) && w & 0x0040_0000 == 0;
    let mut m = Misses::default();
    let h = a64(SRC, "h");
    m.expect(!h.iter().any(|&w| pair_copy(w)), || {
        format!("h copies: {h:08x?}")
    });
    let r = a64(SRC, "r");
    m.expect(!r.iter().any(|&w| store(w)), || {
        format!("r stores: {r:08x?}")
    });
    let w = a64(SRC, "w");
    let back = (w.iter().enumerate())
        .find_map(|(i, &x)| match a64_branch(x, i) {
            Some((t, false)) if t < i as i64 => Some(t as usize..i),
            _ => None,
        })
        .expect("w's loop");
    m.expect(!w[back].iter().any(|&x| memory(x)), || {
        format!("w's loop reaches memory: {w:08x?}")
    });
    m.finish();
}

/// An atomic read-modify-write whose prior contents nothing reads is one
/// locked operation on the object, a constant operand its immediate: no
/// `xadd`, no `cmpxchg` retry, and nothing else but the return.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_unread_atomic_update_is_one_locked_operation() {
    const SRC: &str = "void add1(long *p) { __atomic_fetch_add(p, 1, __ATOMIC_SEQ_CST); }\n\
void addv(long *p, long v) { __atomic_fetch_add(p, v, __ATOMIC_RELAXED); }\n\
void sub2(int *p) { __sync_fetch_and_sub(p, 2); }\n\
void and4(short *p) { __atomic_fetch_and(p, ~4, __ATOMIC_SEQ_CST); }\n\
void orv(long *p, long v) { __atomic_fetch_or(p, v, __ATOMIC_SEQ_CST); }\n\
void xorb(unsigned char *p) { __atomic_fetch_xor(p, 0x81, __ATOMIC_SEQ_CST); }\n";
    // The r/m, r and r/m, imm forms of `add`, `sub`, `and`, `or`, `xor`.
    let alu = |i: &X64Insn| {
        matches!(
            i.op,
            0x00 | 0x01 | 0x28 | 0x29 | 0x20 | 0x21 | 0x08 | 0x09 | 0x30 | 0x31
        ) || (matches!(i.op, 0x80 | 0x81 | 0x83) && !i.reg_form())
    };
    let mut m = Misses::default();
    for name in ["add1", "addv", "sub2", "and4", "orv", "xorb"] {
        let insns = x64(SRC, name);
        m.expect(
            insns.len() == 2 && alu(&insns[0]) && insns[1].op == 0xC3,
            || format!("{name}: {insns:x?}"),
        );
    }
    m.finish();
}

/// A constant whose register still holds it from an earlier definition of
/// the same constant in the block is not set again: `return a` after
/// `*p = 200` reads the 200 the store took from x0.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_constant_its_register_holds_is_not_set_again() {
    const SRC: &str = "int f(void) { int a; int *p; a = 100; p = &a; *p = 200; return a; }\n";
    let ws = a64(SRC, "f");
    // `movz xd, #200`.
    let set_200 = |w: u32| w & 0xFFFF_FFE0 == 0xD280_1900;
    assert_eq!(ws.iter().filter(|&&w| set_200(w)).count(), 1, "{ws:08x?}");
}

/// A floating comparison of two constants neither of which is a NaN folds,
/// since it raises no exception and its result is fixed, at either
/// precision; one with a NaN operand keeps its compare.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn floating_comparison_of_constants_folds() {
    const SRC: &str = "int gt(void) { return __builtin_isgreater(2.0, 1.0); }\n\
int eqf(void) { return 1.5f == 1.5f; }\n\
int zeros(void) { double z = 0.0; return z != -0.0; }\n\
int nan(void) { return __builtin_isless(__builtin_nan(\"\"), 1.0); }\n";
    // `fcmp` / `fcmpe` of either precision; `ucomis*` / `comis*`.
    let a64_fcmp = |w: u32| w & 0xFF20_FC07 == 0x1E20_2000;
    let x64_fcmp = |i: &X64Insn| matches!(i.op, 0x0F2E | 0x0F2F);
    let mut m = Misses::default();
    for (name, compares) in [
        ("gt", false),
        ("eqf", false),
        ("zeros", false),
        ("nan", true),
    ] {
        let ws = a64(SRC, name);
        m.expect(ws.iter().any(|&w| a64_fcmp(w)) == compares, || {
            format!("aarch64 {name}: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        m.expect(insns.iter().any(x64_fcmp) == compares, || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// The members of a by-value struct an inlined helper reads are constants
/// once sroa splits the object; they fold before the FMA matcher fuses the
/// multiply and add, so the function returns the constant.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn constant_members_of_an_inlined_by_value_struct_fold_before_fma() {
    const SRC: &str = "struct p { float a, b; };\n\
        static double take(struct p s, double x) { return s.a * 10 + s.b + x; }\n\
        double f(void) { struct p s; s.a = 1; s.b = 2; return take(s, 0.5); }\n";
    let x = x64(SRC, "f");
    assert_eq!(x.len(), 2, "a constant load and the return: {x:x?}");
    let a = a64(SRC, "f");
    assert_eq!(a.len(), 2, "fmov d0, #12.5 and the return: {a:08x?}");
}

/// A table address the call-free first loop reads is set before it, even
/// though setting the second loop's before it would hold a callee-saved
/// register across its calls, which rejects the whole plan.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_call_free_loop_keeps_its_hoisted_address() {
    const SRC: &str = "extern void g(int);\n\
static const unsigned char t1[256] = {1, 2, 3};\n\
static const unsigned char t2[256] = {4, 5, 6};\n\
int f(const unsigned char *p, int n) {\n\
    int s = 0;\n\
    for (int i = 0; i < n; i++) s += t1[p[i]];\n\
    for (int i = 0; i < n; i++) g(t2[p[i]]);\n\
    return s;\n}\n";
    let ws = a64(SRC, "f");
    let adrp = |w: u32| w & 0x9F00_0000 == 0x9000_0000;
    let first = (ws.iter().enumerate())
        .find_map(|(i, &w)| match a64_branch(w, i) {
            Some((t, false)) if t < i as i64 => Some(t as usize..i),
            _ => None,
        })
        .expect("the first loop");
    assert!(!ws[first].iter().any(|&w| adrp(w)), "{ws:08x?}");
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_movabs_reciprocal_hoists_out_of_a_call_free_loop() {
    const SRC: &str = "\
long long wide[8];
long long nested(int rows) {
    long long total = 0;
    for (int r = 0; r < rows; ++r)
        for (long long i = 0; i < 3000000LL; ++i) {
            if (i > 4) break;
            total += wide[(int)(i & 7)] / 1000000007LL;
        }
    return total;
}
";
    // No `movabs` (REX.W B8+r) lies within a backward branch's range.
    let x = x64(SRC, "nested");
    let loops: Vec<(usize, usize)> = x
        .iter()
        .filter(|i| (i.is_jcc() || i.is_jmp()) && i.target() <= i.at)
        .map(|i| (i.target(), i.at))
        .collect();
    assert!(!loops.is_empty(), "nested should loop: {x:x?}");
    let movabs: Vec<usize> = x
        .iter()
        .filter(|i| i.rex_w() && (0xB8..=0xBF).contains(&i.op) && i.len == 10)
        .map(|i| i.at)
        .collect();
    assert!(
        !movabs.is_empty(),
        "nested should build the reciprocal with movabs: {x:x?}"
    );
    assert!(
        movabs
            .iter()
            .all(|&m| loops.iter().all(|&(lo, hi)| m < lo || m > hi)),
        "nested: the reciprocal should be built outside the loops: {x:x?}"
    );
}

/// How much more thread CPU time compiling `source(large)` takes than
/// `source(small)`: four rounds alternate the two, the small one compiled
/// `large / small` times a round, and the sums compare, so linear work
/// comes out near that ratio and work quadratic in the input near its
/// square. The thread's clock leaves out the time spent waiting for a core.
fn compile_growth(
    source: impl Fn(usize) -> String,
    (small, large): (usize, usize),
    optimize: bool,
) -> f64 {
    use super::thread_cpu_time;
    let (a, b) = (source(small), source(large));
    let times = (large / small) as u32;
    let cost = |src: &str, reps: u32| {
        let start = thread_cpu_time();
        for _ in 0..reps {
            object_at(src, Target::LinuxX64, optimize);
        }
        thread_cpu_time() - start
    };
    super::cpu_growth((8, times), || cost(&a, times), || cost(&b, 1))
}

/// The tests that time a pass against a larger input; the test runner
/// runs them apart from the rest, one at a time.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
mod scaling {
    use super::*;

    /// A local array costs the compile the same whatever its size: the frame
    /// is packed over ranges of cells. One array is live through the function
    /// and two in disjoint scopes share storage at `-O`. 4,096 times the
    /// arrays take under 4 times the compile's thread CPU time.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn a_local_array_costs_the_same_whatever_its_size() {
        use super::super::thread_cpu_time;
        let source = |bytes: usize| {
            alloc::format!(
                "int g(char *);\nint f(int i) {{\n    char big[{bytes}];\n    big[i] = 1;\n    \
                 int r = big[i / 2];\n    {{ char a[{bytes}]; a[i] = 2; r += g(a); }}\n    \
                 {{ char b[{bytes}]; b[i] = 3; r += g(b); }}\n    return r;\n}}\n"
            )
        };
        let (small, large) = (source(1 << 12), source(1 << 24));
        for optimize in [false, true] {
            let cost = |src: &str| {
                let start = thread_cpu_time();
                for _ in 0..8 {
                    object_at(src, Target::LinuxX64, optimize);
                }
                thread_cpu_time() - start
            };
            let growth = super::super::cpu_growth((8, 1), || cost(&small), || cost(&large));
            assert!(
                growth < 4.0,
                "4,096x the arrays took {growth:.1}x the CPU time (optimize: {optimize})"
            );
        }
    }

    /// Branches on a merged constant whose value is also read past the
    /// branch: threading each predecessor past its merge places a phi where
    /// the value's two definitions meet. The placed phis take one tape rewrite
    /// per pass, not one each, so eight times the branches take under 24 times
    /// the compile's thread CPU time at `-O`.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn many_rethreaded_branches_take_one_tape_rewrite() {
        use core::fmt::Write;
        let source = |n: usize| {
            let mut src = String::from("int f(int a, int b) {\n    int s = 0;\n");
            for i in 0..n {
                let _ = writeln!(
                    src,
                    "    {{ int c = a > {i} ? 1 : 2; if (b) c = 3; \
                     if (c == 1) s += {i}; else s -= {i}; s ^= c; }}"
                );
            }
            src + "    return s;\n}\n"
        };
        let growth = compile_growth(source, (250, 2000), true);
        assert!(
            growth < 24.0,
            "8x the branches took {growth:.1}x the CPU time"
        );
    }

    /// A block of thousands of scalar locals, each stored once and read once.
    /// The walker finds a local's cached load by its slot, and the x86-64
    /// emitter counts the flag-setting instructions ahead of a store as it
    /// walks the block, where each searched a list as long as the block. Eight
    /// times the locals take under 24 times the compile's thread CPU time.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn a_wide_block_of_scalars_takes_no_search_per_local() {
        use core::fmt::Write;
        let source = |n: usize| {
            let mut src = String::from("int g(int *p) {\n");
            for i in 0..n {
                let _ = writeln!(src, "    int v{i} = p[{i}] * {};", i % 7 + 3);
            }
            src.push_str("    int s = 0;\n");
            for i in 0..n {
                let _ = writeln!(src, "    s += v{i};");
            }
            src + "    return s;\n}\n"
        };
        let growth = compile_growth(source, (1000, 8000), false);
        assert!(
            growth < 24.0,
            "8x the locals took {growth:.1}x the CPU time"
        );
    }

    /// Thousands of stores through one pointer, most past the displacement an
    /// access folds, so each has an address value of its own. The forwarding
    /// table finds the locations a store can overlap by their address form's
    /// constant, where it asked the alias analysis about every location it
    /// held. Eight times the stores take under 24 times the compile's thread
    /// CPU time at `-O`.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn many_stores_through_a_pointer_ask_only_of_the_bytes_near_them() {
        use core::fmt::Write;
        let source = |n: usize| {
            let mut src = String::from("void init(int *p, int a) {\n");
            for i in 0..n {
                let _ = writeln!(src, "    p[{}] = a + {i};", 5000 + i);
            }
            src + "}\n"
        };
        let growth = compile_growth(source, (1000, 8000), true);
        assert!(
            growth < 24.0,
            "8x the stores took {growth:.1}x the CPU time"
        );
    }

    /// A switch of thousands of cases. The parser finds a label's overlap in
    /// the ranges ordered by start, the walker a case's block by its value,
    /// and the successors of a jump table drop repeated targets through a
    /// set, where each searched every earlier label or target. Eight times
    /// the cases take under 24 times the compile's thread CPU time.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn a_switch_of_many_cases_takes_no_search_per_case() {
        use core::fmt::Write;
        let source = |n: usize| {
            let mut src = String::from("int f(int x) {\n    switch (x) {\n");
            for i in 0..n {
                let _ = writeln!(src, "    case {i}: return {};", i * 7 % 1000);
            }
            src + "    }\n    return -1;\n}\n"
        };
        for optimize in [false, true] {
            let growth = compile_growth(source, (2000, 16000), optimize);
            assert!(growth < 24.0, "8x the cases took {growth:.1}x the CPU time");
        }
    }

    /// Here every case feeds a single phi. Both newly live predecessors
    /// and changed SSA inputs used to rescan the full list of cases.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn a_switch_with_a_shared_result_joins_its_cases_once_per_round() {
        use core::fmt::Write;
        let source = |n: usize| {
            let mut src = String::from("int f(int x) { int y = 0; switch (x) {\n");
            for i in 0..n {
                let _ = writeln!(src, "case {i}: y = {}; break;", i * 7 % 1000 + 1);
            }
            src + "} return y; }\n"
        };
        let growth = compile_growth(source, (1000, 8000), true);
        assert!(growth < 24.0, "8x the cases took {growth:.1}x the CPU time");
    }

    /// A `||` of thousands of operands. The parser's integer fold and the
    /// walker's branch prediction keep what they found for an operand, where
    /// each asked again about the whole left operand at every operator after
    /// it. Eight times the operands take under 24 times the compile's thread
    /// CPU time.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn a_long_logical_chain_folds_each_operand_once() {
        let source = |n: usize| {
            let terms: Vec<String> = (0..n).map(|i| format!("p[{}]", i % 4000)).collect();
            format!("int f(int *p) {{ return {}; }}\n", terms.join(" || "))
        };
        // The tree is as deep as the chain: the walk takes the driver's stack.
        let growth = std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || compile_growth(source, (500, 4000), false))
            .expect("spawn the compile thread")
            .join()
            .expect("join the compile thread");
        assert!(
            growth < 24.0,
            "8x the operands took {growth:.1}x the CPU time"
        );
    }

    /// Thousands of adjacent string literals: a text written a line a
    /// literal. Each part is a token, and the lexer surveyed the rest of the
    /// run at each for an encoding prefix; it remembers a run it found none
    /// in. Eight times the parts take under 24 times the compile's thread CPU
    /// time.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn adjacent_string_literals_are_surveyed_once_a_run() {
        let source = |n: usize| {
            let parts: Vec<String> = (0..n)
                .map(|i| format!("\"line {i} of the text\\n\""))
                .collect();
            format!("const char *text = {};\n", parts.join("\n    "))
        };
        let growth = compile_growth(source, (2000, 16000), false);
        assert!(growth < 24.0, "8x the parts took {growth:.1}x the CPU time");
    }

    /// `s->n->n->...`, thousands of links. Lowering a link asks what
    /// alignment the object it reaches has and whether it is volatile, each
    /// through the chain under it; the walker keeps both answers, where every
    /// link walked the whole chain again. Eight times the links take under 24
    /// times the compile's thread CPU time.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn a_member_chain_asks_about_each_link_once() {
        let source = |n: usize| {
            format!(
                "struct S {{ struct S *n; int v; }};\nint f(struct S *s) {{ return s{}->v; }}\n",
                "->n".repeat(n)
            )
        };
        // The tree is as deep as the chain: the walk takes the driver's stack.
        let growth = std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn(move || compile_growth(source, (2000, 16000), false))
            .expect("spawn the compile thread")
            .join()
            .expect("join the compile thread");
        assert!(growth < 24.0, "8x the links took {growth:.1}x the CPU time");
    }

    /// Run-once loops: threading each loop's entry past its test retires the
    /// loop, whose phis' readers then read the entry values. The pass goes on
    /// past each retired loop, so eight times the loops take under 24 times
    /// the compile's thread CPU time at `-O`.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn many_retired_run_once_loops_take_one_threading_pass() {
        use core::fmt::Write;
        let source = |n: usize| {
            let mut src = String::from("int f(int a) {\n    int s = 0;\n");
            for i in 0..n {
                let _ = writeln!(src, "    for (int done = 0; !done; done = 1) s += a + {i};");
            }
            src + "    return s;\n}\n"
        };
        let growth = compile_growth(source, (250, 2000), true);
        assert!(growth < 24.0, "8x the loops took {growth:.1}x the CPU time");
    }

    /// The -O0 slot coalescing of a block with thousands of vectors live at
    /// once builds its interference a word of 64 bits at a time and colors
    /// each object through the shorter of its row and the row's complement.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn slot_coalescing_a_wide_block_is_not_quadratic() {
        let growth = wide_block_growth(
            false,
            (250, 2000),
            |_| {},
            |f| {
                crate::badc_codegen::ssa::slot_coalesce::run(
                    core::slice::from_mut(f),
                    false,
                    Default::default(),
                );
            },
        );
        assert!(
            growth < 32.0,
            "8x the vectors took {growth:.1}x the CPU time"
        );
    }

    /// The vector-slot promotion of a block with thousands of vector objects
    /// looks each object up rather than scanning every multi-cell object.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn vector_slots_of_a_wide_block_are_not_quadratic() {
        let growth = wide_block_growth(
            true,
            (250, 4000),
            |_| {},
            |f| {
                crate::badc_codegen::ssa::vector_slots::run(f);
            },
        );
        assert!(
            growth < 64.0,
            "16x the vectors took {growth:.1}x the CPU time"
        );
    }

    /// `n` times `part`, with its number for `#`, in a function.
    fn parts(part: &str) -> impl Fn(usize) -> String + '_ {
        move |n| {
            let parts: String = (0..n).map(|i| part.replace('#', &i.to_string())).collect();
            format!(
                "int h(int); struct s {{ long a, b, c; }};\n\
                 long f(int *p, unsigned x, unsigned y, int n, struct s *z) {{\n\
                 long s = 0; struct s r = *z;\n{parts}return s + r.a + r.b; }}\n"
            )
        }
    }

    /// What repeats in a function costs a pass the same each time: eight times
    /// the parts take under 24 times its thread CPU time. Going along the chain
    /// of the values that gave way to one another, or through all loops for
    /// those inside of each, took a step for each part ahead of it.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn parts_in_sequence_cost_a_pass_the_same_each() {
        use crate::badc_codegen::ir::FunctionSsa;
        use crate::badc_codegen::passes::{constfold, cse, sroa, unroll};
        use crate::badc_codegen::ssa::{mem2reg, pressure};
        let fold = |f: &mut FunctionSsa| {
            mem2reg::run(f);
            constfold::run_one(f);
        };
        let split = |f: &mut FunctionSsa| {
            fold(f);
            let budget = sroa::Budget {
                usable: 12,
                fields: 12,
                caller: 8,
                unaligned: true,
            };
            sroa::run(f, budget, &Default::default());
        };
        let merge = |f: &mut FunctionSsa| {
            let limits = pressure::Limits::new(Target::LinuxX64, crate::FixedRegs::NONE);
            cse::run(core::slice::from_mut(f), limits, &Default::default());
        };
        let copy_loops = |f: &mut FunctionSsa| unroll::run(core::slice::from_mut(f));
        type Pass<'a> = &'a dyn Fn(&mut FunctionSsa);
        let cases: [(&str, Pass<'_>, Pass<'_>); 3] = [
            ("p[(int)(x + y) + #] = #;\n", &fold, &merge),
            (
                "{ struct s u = r; u.a += #; if (u.b > #) r = u; }\n",
                &split,
                &constfold::run_one,
            ),
            (
                "for (int i = 0; i < n; i++) s += h(s + #);\n",
                &fold,
                &copy_loops,
            ),
        ];
        for (part, prep, pass) in cases {
            let growth = pass_growth(("f", &parts(part)), true, (1000, 8000), prep, pass);
            assert!(growth < 24.0, "8x `{part}` took {growth:.1}x the CPU time");
        }
    }

    /// The vectorizer looks up what reads the sum of a loop behind it. Eight
    /// times the loops take under 24 times the thread CPU time to plan, where
    /// a walk over the function for each loop took about 64.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn loops_in_sequence_cost_the_vectorizer_the_same_each() {
        use crate::badc_codegen::passes::{constfold, drop_redundant_extend, vectorize};
        use crate::badc_codegen::{X86Features, ssa::mem2reg};
        let source = |n: usize| {
            let loops = (0..n).map(|i| format!("for (int i = 0; i < n; i++) s += p[i] ^ {i};\n"));
            let loops: String = loops.collect();
            format!("int f(int *p, int n) {{ int s = 0;\n{loops}return s; }}\n")
        };
        let opts = vectorize::Options {
            target: Target::LinuxX64,
            x86_features: X86Features::NONE,
            wasm_simd128: false,
            fixed_regs: crate::FixedRegs::NONE,
            strict_align: false,
            no_fp_regs: false,
            loops: true,
            slp: true,
        };
        let growth = pass_growth(
            ("f", &source),
            true,
            (250, 2000),
            |f| {
                mem2reg::run(f);
                constfold::run_one(f);
                drop_redundant_extend::run(core::slice::from_mut(f));
            },
            |f| {
                let planned = vectorize::loop_vec::planned_headers(f, &opts, &[]);
                assert!(planned.len() >= 250, "{} loops", planned.len());
            },
        );
        assert!(growth < 24.0, "8x the loops took {growth:.1}x the CPU time");
    }

    /// A chain of loads from a constant table, each indexed by the one
    /// before, folds in one sweep: a load whose index a folded load gives
    /// folds in the same sweep, so eight times the chain takes under 24 times
    /// the compile's thread CPU time at `-O`, and the function returns a
    /// constant.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn a_chain_of_constant_table_loads_folds_in_one_sweep() {
        use core::fmt::Write;
        let source = |n: usize| {
            let table: Vec<String> = (0..=n).map(|i| ((i + 1) % (n + 1)).to_string()).collect();
            let mut src = alloc::format!(
                "static const int t[{}] = {{{}}};\nint f(void) {{\n    int v = t[0];\n",
                n + 1,
                table.join(",")
            );
            for _ in 0..n {
                let _ = writeln!(src, "    v = t[v];");
            }
            src + "    return v;\n}\n"
        };
        let growth = compile_growth(source, (125, 1000), true);
        assert!(growth < 24.0, "8x the chain took {growth:.1}x the CPU time");
        let loads = x64(&source(1000), "f")
            .iter()
            .filter(|i| i.op == 0x8B)
            .count();
        assert_eq!(loads, 0, "every load folds");
    }

    /// A function calling an always-inline body of two blocks many times: the
    /// splices of a round take one rebuild of the caller, not one each, so
    /// eight times the calls take under 24 times the compile's thread CPU time
    /// at `-O0`, where only the mandatory splices run.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn many_multi_block_splices_compile_in_time_linear_in_their_number() {
        use core::fmt::Write;
        let source = |n: usize| {
            let mut s = String::from(
                "static inline __attribute__((always_inline)) int helper(int x) \
                 { if (x > 3) return x * 2; return x + 1; }\n\
                 int f(int a) {\n    int s = 0;\n",
            );
            for i in 0..n {
                let _ = writeln!(s, "    s += helper(a + {i});");
            }
            s + "    return s;\n}\n"
        };
        let growth = compile_growth(source, (250, 2000), false);
        assert!(growth < 24.0, "8x the calls took {growth:.1}x the CPU time");
        let calls = (x64_at(&source(2000), "f", false).iter())
            .filter(|i| i.op == 0xE8)
            .count();
        assert_eq!(calls, 0, "every call is spliced");
    }

    /// A function of conditional updates, each a branch if-conversion turns
    /// into a select: the conversions take one sweep and one tape rewrite,
    /// not a pass over the function each, so eight times the updates take
    /// under 24 times the compile's thread CPU time at `-O`.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn many_convertible_branches_compile_in_time_linear_in_their_number() {
        use core::fmt::Write;
        const N: usize = 3000;
        let source = |n: usize| {
            let mut src = String::from("long f(long a, long b) {\n    long x = 0;\n");
            for i in 0..n {
                let _ = if i % 2 == 1 {
                    writeln!(src, "    if (a > {i}) x += {};", i % 7 + 1)
                } else {
                    writeln!(src, "    if (b < {i}) x -= {};", i % 5 + 1)
                };
            }
            src + "    return x;\n}\n"
        };
        let growth = compile_growth(source, (N / 8, N), true);
        assert!(
            growth < 24.0,
            "8x the updates took {growth:.1}x the CPU time"
        );
        let cmov = |i: &&X64Insn| matches!(i.op, 0x0F40..=0x0F4F);
        assert_eq!(x64(&source(N), "f").iter().filter(cmov).count(), N);
    }

    /// A function whose returns all meet in one block, each with the result
    /// of a call: they leave the phi there together, so eight times the calls
    /// take under 14 times the compile's thread CPU time at `-O`.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "release builds run it")]
    fn many_calls_that_end_an_arm_compile_in_time_linear_in_their_number() {
        use core::fmt::Write;
        const N: usize = 6000;
        let source = |n: usize| {
            let mut src = String::from("long g(long);\nlong f(long k) {\n    switch (k) {\n");
            for i in 0..n {
                let _ = writeln!(src, "    case {i}: return k > 3 ? g({i}) : g(k + {i});");
            }
            src + "    }\n    return 0;\n}\n"
        };
        let growth = compile_growth(source, (N / 8, N), true);
        assert!(growth < 14.0, "8x the calls took {growth:.1}x the CPU time");
        let calls = |i: &&X64Insn| i.op == 0xE8;
        assert_eq!(x64(&source(N / 8), "f").iter().filter(calls).count(), 0);
    }
}

/// A function of thousands of statements, each with a local of its own
/// that a few of its blocks read and write. A local is live in those
/// blocks alone, and the frame-slot liveness finds them by walks from the
/// loads. Only the locals of the whole function take a sweep over it: they
/// are in the first and the last of 71 words of slots.
#[test]
fn block_scoped_locals_take_no_sweep_at_o0() {
    use core::fmt::Write;
    let mut src = String::from("int f(int a, int b) {\n    int s = 0;\n");
    for i in 0..4500 {
        let _ = writeln!(
            src,
            "    {{ int c = a > {i} ? 1 : 2; if (b) c = 3; \
             if (c == 1) s += {i}; else s -= {i}; s ^= c; }}"
        );
    }
    src.push_str("    return s;\n}\n");
    let before = thread_state::work().coalesce_swept;
    assert!(!object_at(&src, super::test_elf_target(), false).is_empty());
    let swept = thread_state::work().coalesce_swept - before;
    assert!((1..=2).contains(&swept), "{swept} words of slots");
}

/// 18,000 scalar locals at function scope, more than the slot interference
/// matrix is built for: 9,000 read once more at the end, 9,000 written and
/// read at once. Colored by spans, the first keep their values across every
/// other store, and the sums match a loop's.
#[cfg(any(
    all(
        target_os = "linux",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ),
    all(target_os = "macos", target_arch = "aarch64"),
))]
#[test]
fn locals_colored_by_spans_keep_their_values() {
    use crate::{Compiler, NativeOptions, jit_run_with_options};
    let each = |line: &dyn Fn(usize) -> String| (1000..10000).map(line).collect::<String>();
    let src = format!(
        "static long unrolled(const long *p) {{\n    long r = 0, s = 0;\n{}{}{}{}\
         \x20   return r * 31 + s;\n}}\n\
         static long looped(const long *p) {{\n    long r = 0, s = 0;\n\
         \x20   for (long k = 1000; k < 10000; k++) {{\n\
         \x20       long a = p[k & 63] + k;\n        long t = a * 3;\n\
         \x20       r += t ^ k;\n        s += a;\n    }}\n    return r * 31 + s;\n}}\n\
         int main(void) {{\n    long p[64];\n\
         \x20   for (int i = 0; i < 64; i++) p[i] = i * 7 + 1;\n\
         \x20   return unrolled(p) != looped(p);\n}}\n",
        each(&|k| format!("    long a{k} = p[{k} & 63] + {k};\n")),
        each(&|k| format!("    long t{k};\n")),
        each(&|k| format!("    t{k} = a{k} * 3; r += t{k} ^ {k};\n")),
        each(&|k| format!("    s += a{k};\n")),
    );
    let program = Compiler::new(src).compile().expect("compile");
    let before = thread_state::work().coalesce_spanned;
    let args = ["p".to_string()];
    let exit = jit_run_with_options(&program, &args, NativeOptions::new(), &mut |_| {});
    assert_eq!(
        thread_state::work().coalesce_spanned - before,
        1,
        "colored by spans"
    );
    assert_eq!(exit.expect("run"), 0);
}

/// Thousands of loops one after another. For each, the invariant-code
/// motion asks which blocks lie between a hoist's destination and the
/// loop's header: it walks back from the header and ahead only through
/// what that reached, so the walks stay in the loop's own blocks, where
/// each covered the rest of the function.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn the_blocks_between_a_hoist_and_its_loop_are_found_inside_the_loop() {
    use core::fmt::Write;
    const LOOPS: u64 = 1000;
    let mut src = String::from("int f(int *p, int n) {\n    int s = 0;\n");
    for i in 0..LOOPS {
        let _ = writeln!(
            src,
            "    for (int i = 0; i < n; i++) s += p[i] * {};",
            i + 1
        );
    }
    src.push_str("    return s;\n}\n");
    let before = thread_state::work().licm_between_visits;
    assert!(!object_at(&src, Target::LinuxX64, true).is_empty());
    let visited = thread_state::work().licm_between_visits - before;
    assert!(
        (1..=32 * LOOPS).contains(&visited),
        "{visited} blocks visited for {LOOPS} loops"
    );
}

/// `&&` under `__builtin_expect` is a line of merges, each feeding the
/// next, that threads from its last link to its first. The scan went
/// forward only, so each link took a pass of its own and the analyses
/// built for it: 4,000 links took 7.7 s at -O. The scan returns to a
/// threaded predecessor, and the passes do not grow with the chain.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_chain_of_merges_threads_in_one_pass() {
    let passes = |n: usize| {
        let terms: Vec<String> = (0..n).map(|i| format!("p[{i}]")).collect();
        let src = format!(
            "int g(void);\nint f(int *p) {{ if (__builtin_expect({}, 1)) return g(); return 0; }}\n",
            terms.join(" && ")
        );
        thread_state::count(|w| w.thread_phi_runs = 0);
        object_at(&src, Target::LinuxX64, true);
        thread_state::work().thread_phi_runs
    };
    let (short, long) = (passes(8), passes(64));
    assert!(
        long <= short + 2,
        "{short} passes for 8 links, {long} for 64"
    );
}

/// A line of blocks, each reached by the one before it alone, hands store
/// forwarding's tables along. Each block copied what the last one ended
/// with, a copy that grew with the line: 8,000 `&&` operands took 1.55 s
/// at -O and take 0.31 s. The copies left are those of a block with two
/// heirs, and do not grow with the line.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_line_of_blocks_hands_its_forwarding_state_along() {
    let copies = |n: usize| {
        let terms: Vec<String> = (0..n).map(|i| format!("p[{i}]")).collect();
        let src = format!(
            "int g(void);\nint f(int *p) {{ if (__builtin_expect({}, 1)) return g(); return 0; }}\n",
            terms.join(" && ")
        );
        thread_state::count(|w| w.store_forward_state_copies = 0);
        object_at(&src, Target::LinuxX64, true);
        thread_state::work().store_forward_state_copies
    };
    let (short, long) = (copies(8), copies(64));
    assert!(
        long <= short + 2,
        "{short} copies for 8 links, {long} for 64"
    );
}

/// A switch whose cases all reach one merge gives it a predecessor a label
/// and a phi a variable. Walked for each edge, its lists cost the square of
/// the labels (8,000 of 16 variables: 20.2 s at -O, now 3.74 s); the entries
/// searched, read, and asked about grow with the labels.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_wide_merge_is_not_walked_for_each_edge() {
    const VARS: usize = 16;
    let counts = |n: usize| {
        let vars: Vec<String> = (0..VARS).map(|j| format!("v{j}")).collect();
        let mut src = format!("int f(int x) {{\n    int {} = 0;\n", vars.join(" = 0, "));
        src += "    switch (x) {\n";
        for i in 0..n {
            let sets: Vec<String> = (vars.iter().enumerate())
                .map(|(j, v)| format!("{v} = {};", i * (j + 3) % 1000))
                .collect();
            src += &format!("    case {}: {} break;\n", i * 1000 + i % 7, sets.join(" "));
        }
        src += &format!("    }}\n    return {};\n}}\n", vars.join(" ^ "));
        thread_state::take_work();
        object_at(&src, Target::LinuxX64, true);
        let w = thread_state::work();
        [
            w.mem2reg_incoming_searches,
            w.split_phi_entries,
            w.loop_saves_preds_asked,
        ]
    };
    let (short, long) = (counts(64), counts(512));
    for (what, (s, l)) in ["searched", "read", "asked"]
        .iter()
        .zip(short.iter().zip(long))
    {
        assert!(
            *s > 0 || *what == "searched",
            "nothing {what} for 64 labels"
        );
        assert!(
            l <= 16 * s.max(&64),
            "{s} {what} for 64 labels, {l} for 512"
        );
    }
}

/// `n` values a loop rotates in threes and folds; `arrays` does it in memory.
fn values_carried_around_a_loop(n: usize) -> String {
    let mut s = String::from("static unsigned long carried(const unsigned long *p, int n) {\n");
    for k in 0..n {
        s += &format!("    unsigned long a{k} = {};\n", k * 3 + 1);
    }
    s += "    for (int i = 0; i < n; i++) {\n";
    for k in (0..n).step_by(3) {
        s += &format!(
            "        {{ unsigned long t = a{k}; a{k} = a{} + p[i & 15]; a{} = a{} ^ t; a{} = t + i; }}\n",
            k + 1,
            k + 1,
            k + 2,
            k + 2
        );
    }
    s += "    }\n    unsigned long r = 0;\n";
    for k in 0..n {
        s += &format!("    r = r * 31 + a{k};\n");
    }
    s += "    return r;\n}\n";
    s += &format!(
        "static unsigned long arrays(const unsigned long *p, int n) {{\n\
         \x20   static unsigned long a[{n}];\n\
         \x20   for (int k = 0; k < {n}; k++) a[k] = k * 3 + 1;\n\
         \x20   for (int i = 0; i < n; i++)\n\
         \x20       for (int k = 0; k < {n}; k += 3) {{\n\
         \x20           unsigned long t = a[k]; a[k] = a[k + 1] + p[i & 15];\n\
         \x20           a[k + 1] = a[k + 2] ^ t; a[k + 2] = t + i;\n\
         \x20       }}\n\
         \x20   unsigned long r = 0;\n\
         \x20   for (int k = 0; k < {n}; k++) r = r * 31 + a[k];\n\
         \x20   return r;\n}}\n\
         int main(void) {{\n    unsigned long p[16];\n\
         \x20   for (int i = 0; i < 16; i++) p[i] = i * 0x9e3779b9ul + 7;\n\
         \x20   return carried(p, 5) != arrays(p, 5);\n}}\n"
    );
    s
}

/// Past 1,024 values live at once, a loop's phis and their incomes take
/// slots ahead of the coloring, and come out as an array version has them.
#[cfg(any(
    all(
        target_os = "linux",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ),
    all(target_os = "macos", target_arch = "aarch64"),
))]
#[cfg(feature = "optimizer")]
#[test]
fn values_carried_around_a_loop_keep_their_values_out_of_the_graph() {
    use crate::{Compiler, NativeOptions, jit_run_with_options};
    let src = values_carried_around_a_loop(1500);
    let program = Compiler::new(src).compile().expect("compile");
    thread_state::count(|w| w.alloc_phis_crowded = 0);
    let opts = NativeOptions::new().with_optimize();
    let exit = jit_run_with_options(&program, &["p".to_string()], opts, &mut |_| {});
    assert!(
        thread_state::work().alloc_phis_crowded > 0,
        "no phi left the graph"
    );
    assert_eq!(exit.expect("run"), 0);
}

/// A loop carrying thousands of values had an edge for each pair (4,000:
/// 5.46 s, 1.9 GB). Four times the values list at most eight times the pairs.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
#[cfg_attr(debug_assertions, ignore = "release builds run it")]
fn the_graph_of_a_loop_grows_with_the_values_it_carries() {
    let pairs = |n: usize| {
        thread_state::count(|w| w.interference_pairs = 0);
        object_at(&values_carried_around_a_loop(n), Target::LinuxX64, true);
        thread_state::work().interference_pairs
    };
    let (short, long) = (pairs(1200), pairs(4800));
    assert!(
        long <= 8 * short,
        "{short} pairs for 1,200 values, {long} for 4,800"
    );
}

/// With more live values than x86-64 has registers, sites starve for scratch
/// and the allocator colors in rounds. A round repeats the coloring alone:
/// 12 colorings here, which took 12 analyses and take 1.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn scratch_rounds_color_over_one_analysis() {
    let vars: Vec<String> = (0..64).map(|j| format!("v{j}")).collect();
    let mut src = format!("int f(int x) {{\n    int {} = 0;\n", vars.join(" = 0, "));
    src += "    switch (x) {\n";
    for i in 0..250 {
        let sets: Vec<String> = (vars.iter().enumerate())
            .map(|(j, v)| format!("{v} = {};", i * (j + 3) % 1000))
            .collect();
        src += &format!("    case {}: {} break;\n", i * 1000 + i % 7, sets.join(" "));
    }
    src += &format!("    }}\n    return {};\n}}\n", vars.join(" ^ "));
    thread_state::count(|w| (w.alloc_analyses, w.alloc_colorings) = (0, 0));
    object_at(&src, Target::LinuxX64, true);
    let thread_state::Work {
        alloc_analyses: analyses,
        alloc_colorings: colorings,
        ..
    } = thread_state::work();
    assert!(
        analyses <= 4 && colorings >= 2 * analyses,
        "{analyses} analyses, {colorings} colorings"
    );
}

/// A transformation in a function of 8000 instructions or more takes one
/// trial allocation, kept or dropped on it. A loop whose invariant
/// arithmetic outnumbers the registers retries its pure hoists with fewer
/// copies; past the bound the function is allocated once, then once per
/// transformation: on x86-64 the loads, the pure copies and the split,
/// and on AArch64 the materials, the loads and the pure copies.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_large_function_takes_one_trial_per_transformation() {
    use core::fmt::Write;
    let src = |calls: usize| {
        let ks: Vec<String> = (0..8).map(|j| format!("int k{j}")).collect();
        let mut s = format!(
            "int g(int);\nint f(int *a, int n, {}) {{\n    int s = 0;\n",
            ks.join(", ")
        );
        for p in 0..calls {
            let _ = writeln!(s, "    s += g(s + {p});");
        }
        s += "    for (int i = 0; i < n; i++) {\n";
        for j in 0..40 {
            let (k, l) = (j % 8, (j + 1) % 8);
            let _ = writeln!(
                s,
                "        s += a[i] ^ ((k{k} * {}) + (k{l} << {}));",
                j + 3,
                j % 5 + 1
            );
        }
        s + "    }\n    return s;\n}\n"
    };
    let allocations = |calls: usize, target: Target| {
        thread_state::count(|w| (w.alloc_analyses, w.alloc_colorings) = (0, 0));
        object_at(&src(calls), target, true);
        thread_state::work().alloc_analyses
    };
    let small = allocations(0, Target::LinuxX64);
    assert!(small > 4, "{small} allocations below the bound: no retry");
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let large = allocations(2000, target);
        assert_eq!(large, 4, "{target:?}: {large} allocations past the bound");
    }
}

/// A call drops the operand-free values of the block's value cache, and
/// only those: over a thousand calls in one block, each with a value of
/// its own computed ahead of it, the calls visit one entry in all, where a
/// scan of the cache per call visits every value the block computed
/// before it (two million here). Counted in cache entries visited.
#[cfg(badc_x86_64)]
#[test]
fn a_call_drops_only_the_cached_operand_free_values() {
    use core::fmt::Write;
    const N: u64 = 1000;
    let mut src = String::from(
        "static inline __attribute__((always_inline)) int helper(int x) \
         { if (x > 3) return x * 2; return x + 1; }\nint f(int a) {\n    int s = 0;\n",
    );
    for i in 0..N {
        let _ = writeln!(src, "    s += helper(a + {i});");
    }
    src.push_str("    return s;\n}\n");
    let before = thread_state::work().build_call_cache_visits;
    object_at(&src, Target::LinuxX64, false);
    let visits = thread_state::work().build_call_cache_visits - before;
    assert!(
        visits < 8 * N,
        "{N} calls visited {visits} cache entries: the cache is scanned per call"
    );
}

/// One block of `n` vector loads, `n` products of two of them and `n`
/// stores: `n` vectors live at once.
fn wide_vectors(n: usize) -> String {
    use core::fmt::Write;
    let mut s = String::from(
        "typedef unsigned v4u __attribute__((vector_size(16)));\n\
         void wide(const v4u *p, v4u *q) {\n",
    );
    for k in 0..n {
        let _ = writeln!(s, "    v4u a{k} = p[{k}];");
    }
    for k in 0..n {
        let _ = writeln!(s, "    v4u b{k} = a{k} * a{};", (k * 7 + 1) % n);
    }
    for k in 0..n {
        let _ = writeln!(s, "    q[{k}] = b{k};");
    }
    s.push_str("}\n");
    s
}

/// [`pass_growth`] over the function `wide` of [`wide_vectors`].
fn wide_block_growth(
    optimize: bool,
    sizes: (usize, usize),
    prep: impl Fn(&mut crate::badc_codegen::ir::FunctionSsa),
    pass: impl Fn(&mut crate::badc_codegen::ir::FunctionSsa),
) -> f64 {
    pass_growth(("wide", &wide_vectors), optimize, sizes, prep, pass)
}

/// How much more thread CPU time `pass` takes over the walked function `name`
/// of `source(large)` than of `source(small)`, each after `prep`:
/// [`super::cpu_growth`] of the pass alone, the small one run `large / small`
/// times a round.
fn pass_growth(
    (name, source): (&str, &dyn Fn(usize) -> String),
    optimize: bool,
    (small, large): (usize, usize),
    prep: impl Fn(&mut crate::badc_codegen::ir::FunctionSsa),
    pass: impl Fn(&mut crate::badc_codegen::ir::FunctionSsa),
) -> f64 {
    use super::thread_cpu_time;
    use core::time::Duration;
    const ROUNDS: u32 = 8;
    let batch = (large / small) as u32;
    let walk = |n: usize| {
        use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
        let opts = crate::CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(optimize);
        let program = crate::Compiler::with_options(source(n), Target::LinuxX64, opts)
            .compile()
            .expect("compile");
        let mut f = (produce_ssa_funcs(&program, Target::LinuxX64, optimize, true))
            .expect("walk")
            .into_iter()
            .find(|f| f.name == name)
            .expect(name);
        prep(&mut f);
        f
    };
    let (small, large) = (walk(small), walk(large));
    let cost = |f: &crate::badc_codegen::ir::FunctionSsa, reps: u32| {
        let mut total = Duration::ZERO;
        for _ in 0..reps {
            let mut g = f.clone();
            let start = thread_cpu_time();
            pass(&mut g);
            total += thread_cpu_time() - start;
        }
        total
    };
    super::cpu_growth((ROUNDS, batch), || cost(&small, batch), || cost(&large, 1))
}

/// Splitting a block's objects finds the ones nothing reads through sets
/// built once, not by scanning every value and copy per object: over a
/// block of 300 vectors live at once the search examines about 19000
/// entries, where a scan per object examined 16 million. Counted in
/// entries examined, which no host load moves.
/// Either target's -O build sizes the frame for both 8-byte units of each
/// crowded vector's slot, which a debug build checks as it computes the
/// slot's offset.
#[cfg(feature = "optimizer")]
#[test]
fn crowded_vectors_take_slots_the_frame_holds() {
    let src = super::crowded_vectors_across_a_call_source();
    for &target in super::ELF_TARGETS {
        object_at(&src, target, true);
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn splitting_a_wide_block_examines_each_value_once() {
    let before = thread_state::work().sroa_unread_scan;
    object_at(&wide_vectors(300), Target::LinuxX64, true);
    let examined = thread_state::work().sroa_unread_scan - before;
    assert!(
        examined < 200 * 300,
        "300 vectors took {examined} entries: the objects are scanned for one by one"
    );
}

/// Each threaded edge settles what stays reachable from the head's
/// strongly connected component rather than by a walk of the function:
/// over a thousand rethreaded merges and a thousand retired loops, the
/// visits stay within a few per site (1 and 12 here), where a walk per
/// edge visits every block of the function per site. Counted in blocks
/// visited, which no host load moves.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn threaded_edges_settle_reachability_per_component() {
    use core::fmt::Write;
    const N: u64 = 1000;
    let mut merges = String::from("int f(int a, int b) {\n    int s = 0;\n");
    let mut loops = String::from("int g(int a) {\n    int s = 0;\n");
    for i in 0..N {
        let _ = writeln!(
            merges,
            "    {{ int c = a > {i} ? 1 : 2; if (b) c = 3; \
             if (c == 1) s += {i}; else s -= {i}; s ^= c; }}"
        );
        let _ = writeln!(
            loops,
            "    for (int done = 0; !done; done = 1) s += a + {i};"
        );
    }
    for src in [&mut merges, &mut loops] {
        src.push_str("    return s;\n}\n");
        let before = thread_state::work().thread_phi_reach_visits;
        object_at(src, Target::LinuxX64, true);
        let visits = thread_state::work().thread_phi_reach_visits - before;
        assert!(
            visits < 32 * N,
            "{N} sites took {visits} block visits: reachability is walked per edge"
        );
    }
}

/// `while (next(&i, n, &x))` inside another loop: each return of the inlined
/// `next` decides the test of its result, although the exit comes back to that
/// test through the outer loop. Each loop keeps one branch.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_inlined_iterator_in_a_nest_is_tested_once() {
    const SRC: &str = "static inline int next(long *i, long n, long *x) {\n\
    if (*i < n) { *x = (*i)++; return 1; }\n\
    return 0;\n\
}\n\
void grid(double (*a)[64], double (*b)[64]) {\n\
    for (long y = 1; y < 63; y++) {\n\
        long i = 1;\n\
        for (;;) {\n\
            long x;\n\
            if (!next(&i, 63, &x)) break;\n\
            a[y][x] = a[y][x - 1] + b[y][x + 1];\n\
        }\n\
    }\n\
}\n";
    let mut m = Misses::default();
    let insns = x64(SRC, "grid");
    let tests = insns.iter().filter(|i| i.is_jcc()).count();
    m.expect(tests == 2, || format!("x86-64: {tests} in {insns:x?}"));
    let words = a64(SRC, "grid");
    let is_test = |&(i, w): &(usize, &u32)| a64_branch(*w, i).is_some_and(|(_, always)| !always);
    let tests = words.iter().enumerate().filter(is_test).count();
    m.expect(tests == 2, || format!("aarch64: {tests} in {words:08x?}"));
    m.finish();
}

/// Helpers that take and return structures of a few words are weighed with
/// the words in registers, where they end up, so `static inline` ones go into
/// each of two callers whole.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn helpers_that_pass_small_structures_are_spliced() {
    const HELPERS: &str = "typedef struct { const unsigned *p; unsigned long n; } Span;\n\
typedef struct { int some; Span span; } Maybe;\n\
typedef struct { Span rest; unsigned long size; } Windows;\n\
static inline Maybe part(Span s, unsigned long from, unsigned long to) {\n\
    Maybe r = { 0, { 0, 0 } };\n\
    if (from <= to && to <= s.n) { r.some = 1; r.span.p = s.p + from; r.span.n = to - from; }\n\
    return r;\n\
}\n\
static inline Maybe next(Windows *w) {\n\
    Maybe first = part(w->rest, 0, w->size);\n\
    if (!first.some) return first;\n\
    Maybe rest = part(w->rest, 1, w->rest.n);\n\
    w->rest = rest.span;\n\
    return first;\n\
}\n\
static inline Maybe nth(Windows *w, unsigned long k) {\n\
    Maybe rest = part(w->rest, k < w->rest.n ? k : w->rest.n, w->rest.n);\n\
    w->rest = rest.span;\n\
    return next(w);\n\
}\n";
    let walk = |name: &str, size: u32| {
        format!(
            "unsigned long {name}(const unsigned *p, unsigned long n, unsigned long step) {{\n\
    Windows w = {{ {{ p, n }}, {size} }};\n\
    unsigned long sum = 0;\n\
    for (Maybe m = next(&w); m.some; m = nth(&w, step)) sum += m.span.p[0] ^ m.span.p[3];\n\
    return sum;\n\
}}\n"
        )
    };
    let src = [HELPERS, &walk("fours", 4), &walk("fives", 5)].concat();
    let mut m = Misses::default();
    for name in ["fours", "fives"] {
        let insns = x64(&src, name);
        let calls = insns.iter().filter(|i| i.op == 0xE8).count();
        m.expect(calls == 0, || format!("x86-64 {name}: {calls} calls"));
        let words = a64(&src, name);
        let calls = words
            .iter()
            .filter(|&&w| w & 0xFC00_0000 == 0x9400_0000)
            .count();
        m.expect(calls == 0, || format!("aarch64 {name}: {calls} calls"));
    }
    m.finish();
}

/// A computed-goto dispatch is a cycle entered at every label, no natural
/// loop. The table address its dispatches read is set once, ahead of the
/// cycle, where the entry's own dispatch reads it too.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn computed_goto_dispatch_sets_its_table_address_once() {
    const SRC: &str = "int run(const unsigned char *pc, int acc) {\n\
    static void *const t[] = {&&add, &&sub, &&dbl, &&halt};\n\
    goto *t[*pc++];\n\
add: acc += *pc++; goto *t[*pc++];\n\
sub: acc -= *pc++; goto *t[*pc++];\n\
dbl: acc *= 2; goto *t[*pc++];\n\
halt: return acc;\n}\n";
    let adrp = |w: &&u32| **w & 0x9F00_0000 == 0x9000_0000;
    let ws = a64(SRC, "run");
    assert_eq!(ws.iter().filter(adrp).count(), 1, "{ws:08x?}");
}

/// A select or a branch on an `int` parameter tests its low word, so the
/// parameter takes no entry sign extension; one the function also reads
/// at 64 bits keeps it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn int_condition_is_tested_in_its_low_word() {
    const SRC: &str = "long sel(long x, int c) { long r = x + 1; if (c) r = x; return r; }\n\
long br(long x, int c) { if (c) return x; return x * 3; }\n\
long both(long x, int c) { long y = c ? x : 5; return y + c; }\n";
    let mut m = Misses::default();
    for (name, extended) in [("sel", false), ("br", false), ("both", true)] {
        let ws = a64(SRC, name);
        m.expect(ws.iter().any(|&w| a64_is_sxtw(w)) == extended, || {
            format!("aarch64 {name}: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        m.expect(insns.iter().any(X64Insn::is_movsxd_rr) == extended, || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// A select on a loaded value's zero test reads it from memory in the
/// compare on x86-64, at the load's width, as a branch does: no register
/// load and `test`. In `count` the load precedes the arm's increment and
/// moves with the comparison past it.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_select_on_a_loaded_zero_test_compares_memory() {
    const SRC: &str = "long nz(const int *p, long a, long b) { return *p ? a : b; }\n\
long z(const long *p, long a, long b) { return *p == 0 ? a : b; }\n\
long zb(const signed char *p, long a, long b) { return !*p ? a : b; }\n\
long count(const char *p, int n) {\n\
    long c = 0;\n\
    for (int i = 0; i < n; i++) { if (!p[i]) c++; }\n\
    return c;\n}\n";
    let cmp_mem = |i: &X64Insn| matches!(i.op, 0x80 | 0x83) && !i.reg_form();
    let test = |i: &X64Insn| i.op == 0x85;
    let mut m = Misses::default();
    for name in ["nz", "z", "zb", "count"] {
        let insns = x64(SRC, name);
        m.expect(insns.iter().any(cmp_mem) && !insns.iter().any(test), || {
            format!("{name}: {insns:x?}")
        });
    }
    m.finish();
}

/// A table that a function only reads is its initializer: no copy, no frame. One that is
/// written, or whose address another function gets, is an object of the call.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_table_of_constants_is_read_where_its_initializer_is() {
    const SRC: &str = "\
int number(int i) { const int t[] = {1,20,3,4,5,6,7,8,9,10,11,12,13,14,15,16}; return t[i]; }\n\
char digit(int i) { const char d[] = \"0123456789abcdef\"; return d[i & 15]; }\n\
long copied(int i) { const struct { long a[6]; } k = {{1,2,3,4,5,6}}; __typeof__(k) c = k; return c.a[i]; }\n\
static int get(const int *t, int i) { return t[i]; }\n\
int helped(int i) { const int t[] = {1,20,3,4,5,6,7,8,9,10,11,12}; return get(t, i); }\n\
int written(int i, int j) { int t[] = {1,20,3,4,5,6,7,8,9,10,11,12}; t[i] = 0; return t[j]; }\n\
int use(const int *);\n\
int given(int i) { const int t[] = {1,20,3,4,5,6,7,8,9,10,11,12}; return use(t) + t[i]; }\n\
int compared(const int *p, int i) { const int t[] = {1,2,3,4,5,6,7,8}; return p == t ? 0 : t[i]; }\n\
int watched(int i) { const volatile int t[] = {1,2,3,4,5,6,7,8}; return t[i]; }\n";
    // The A64 stores: the loads-and-stores group with the load bit clear, but for the loads
    // that extend the sign.
    let extends = |w: u32| w & 0x3E80_0000 == 0x3880_0000;
    let store = |w: u32| w & 0x0A40_0000 == 0x0800_0000 && !extends(w);
    let mut m = Misses::default();
    for (name, is_data) in [
        ("number", true),
        ("digit", true),
        ("copied", true),
        ("helped", true),
        ("written", false),
        ("given", false),
        ("compared", false),
        ("watched", false),
    ] {
        let ws = a64(SRC, name);
        m.expect(!ws.iter().any(|&w| store(w)) == is_data, || {
            format!("aarch64 {name}: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        // Padding follows the return.
        let len = insns.iter().take_while(|i| i.op != 0xC3).count();
        m.expect((len <= 4) == is_data, || {
            format!("x86-64 {name}: {insns:x?}")
        });
    }
    m.finish();
}

/// A comparison that is a condition and a number is made once: `cinc` adds it from the flags
/// that `csel` reads, too. What the conversion of the branch puts into one block loads the
/// element once. Where the number is needed in a register, a `cset` forms it.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_comparison_in_a_choice_and_in_a_sum_is_made_once() {
    const SRC: &str = "typedef unsigned long U;\n\
U divide(const U *v, const U *end, U p, U *low, U *high) {\n\
    U left = 0;\n\
    for (; v != end; v++) {\n\
        int goes_left = *v < p;\n\
        high--;\n\
        (goes_left ? low : high)[left] = *v;\n\
        left += goes_left;\n\
    }\n\
    return left;\n}\n\
U count(const int *v, U n, int p) { U c = 0; do c += v[n] < p; while (n--); return c; }\n\
int kept(int a, int b, int *p) { int c = a < b; *p = c; return c + b; }\n";
    let csel = |w: u32| w & 0x7FE0_0C00 == 0x1A80_0000;
    let cinc = |w: u32| {
        w & 0x7FE0_0C00 == 0x1A80_0400 && (w >> 16) & 31 == (w >> 5) & 31 && w >> 5 & 31 != 31
    };
    // The A64 loads and stores of 32 or 64 bits.
    let load = |w: u32| w & 0x8A00_0000 == 0x8800_0000 && w & 0x00C0_0000 != 0;
    let mut m = Misses::default();
    for (name, csels, cincs, csets, loads) in [
        ("divide", 1, 1, 0, 1),
        ("count", 0, 1, 0, 1),
        ("kept", 0, 0, 1, 0),
    ] {
        let ws = a64(SRC, name);
        let count = |is: &dyn Fn(u32) -> bool| ws.iter().filter(|&&w| is(w)).count();
        let found = (
            count(&csel),
            count(&cinc),
            count(&a64_is_cset),
            count(&load),
        );
        m.expect(found == (csels, cincs, csets, loads), || {
            format!("{name}: {found:?} {ws:08x?}")
        });
    }
    m.finish();
}

/// A branch on `islessgreater` reads the `fcmp` flags with two `b.cond`,
/// one for each condition that takes it: no `cset` / `csinc` and no `cbz`.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_islessgreater_branches_on_the_flags() {
    const SRC: &str = "extern void hit(void);\n\
void f(double a, double b) { if (__builtin_islessgreater(a, b)) hit(); }\n\
void g(double a, double b) { if (!__builtin_islessgreater(a, b)) hit(); }\n";
    // `b.cond`, and `csinc` (which `cset` is).
    let bcond = |w: u32| w & 0xFF00_0010 == 0x5400_0000;
    let csinc = |w: u32| w & 0x7FE0_0C00 == 0x1A80_0400;
    let cbz = |w: u32| w & 0x7E00_0000 == 0x3400_0000;
    let mut m = Misses::default();
    for name in ["f", "g"] {
        let ws = a64(SRC, name);
        m.expect(
            ws.iter().filter(|&&w| bcond(w)).count() == 2
                && !ws.iter().any(|&w| csinc(w) || cbz(w)),
            || format!("{name}: {ws:08x?}"),
        );
    }
    m.finish();
}

/// A store to a local nothing reads once the forwarding replaced its load
/// goes, and the frame with it; a local whose address a call receives
/// keeps its stores.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_store_to_a_local_nothing_reads_goes() {
    const SRC: &str = "int f(void) { int a; int *p; a = 100; p = &a; *p = 200; return a; }\n\
long use(long *);\n\
long g(void) { long a[2]; a[0] = 1; a[1] = 2; return use(a); }\n";
    // The A64 stores: the loads-and-stores group with the load bit clear.
    let store = |w: u32| w & 0x0A00_0000 == 0x0800_0000 && w & 0x0040_0000 == 0;
    let f = a64(SRC, "f");
    assert!(!f.iter().any(|&w| store(w)), "{f:08x?}");
    let g = a64(SRC, "g");
    assert!(g.iter().filter(|&&w| store(w)).count() >= 2, "{g:08x?}");
}

/// A multiply by `2^k + 1` is one `add xd, xn, xn, lsl #k` on AArch64,
/// with no constant to build and no `mul`.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_multiply_by_power_of_two_plus_one_is_a_shifted_add() {
    const SRC: &str = "long m3(long x) { return x * 3; }\n\
long m9(long x) { return x * 9; }\n\
int m33(int x) { return x * 33; }\n";
    let mul = |w: u32| w & 0x7FE0_FC00 == 0x1B00_7C00;
    let movz = |w: u32| w & 0x7F80_0000 == 0x5280_0000;
    let mut m = Misses::default();
    for (name, k) in [("m3", 1), ("m9", 3), ("m33", 5)] {
        let ws = a64(SRC, name);
        // `add xd, xn, xn, lsl #k`: rn == rm.
        let shifted_add = |w: u32| {
            w & 0xFFE0_0000 == 0x8B00_0000 && (w >> 10) & 63 == k && (w >> 5) & 31 == (w >> 16) & 31
        };
        m.expect(
            ws.iter().any(|&w| shifted_add(w)) && !ws.iter().any(|&w| mul(w) || movz(w)),
            || format!("{name}: {ws:08x?}"),
        );
    }
    m.finish();
}

/// x86-64 negates with `neg`, never the three-operand `imul` by -1.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_negation_takes_neg() {
    // `F7 /3` is NEG r/m; `69` / `6B` / `0F AF` are the IMUL forms.
    let neg = |i: &X64Insn| i.op == 0xF7 && i.modrm.is_some_and(|m| (m >> 3) & 7 == 3);
    let imul = |i: &X64Insn| matches!(i.op, 0x69 | 0x6B | 0x0FAF);
    let mut m = Misses::default();
    for name in ["negi", "negl", "negu", "zero_minus", "times_minus_one"] {
        let insns = x64(NEGATES, name);
        m.expect(
            insns.iter().filter(|i| neg(i)).count() == 1
                && !insns.iter().any(imul)
                && insns.len() <= 4,
            || format!("{name}: not one neg: {insns:x?}"),
        );
    }
    for name in ["negneg", "sub_of_neg", "neg_minus_one", "const_minus"] {
        let insns = x64(NEGATES, name);
        m.expect(!insns.iter().any(&neg), || {
            format!("{name}: a negate the folds should have removed: {insns:x?}")
        });
    }
    let insns = x64(NEGATES, "times_minus_two");
    m.expect(insns.iter().any(imul) && !insns.iter().any(neg), || {
        format!("times_minus_two: not a multiply: {insns:x?}")
    });
    m.finish();
}

/// x86-64 complements a register with `not`, never `xor` by -1, whether
/// the source spells `~x` or `x ^ -1`.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_complement_takes_not() {
    const SRC: &str = "long cpl(long x) { return ~x; }\n\
        long xor_ones(long x) { return x ^ -1; }\n\
        int cpl32(int x) { return ~x; }\n\
        unsigned long cpl_add(unsigned long x, unsigned long y) { return ~x + y; }\n";
    // `F7 /2` is NOT r/m; `81 /6` and `83 /6` are XOR r/m, imm.
    let row = |i: &X64Insn| i.modrm.map(|m| (m >> 3) & 7);
    let not = |i: &X64Insn| i.op == 0xF7 && i.reg_form() && row(i) == Some(2);
    let xor_imm = |i: &X64Insn| matches!(i.op, 0x81 | 0x83) && row(i) == Some(6);
    let mut m = Misses::default();
    for name in ["cpl", "xor_ones", "cpl32", "cpl_add"] {
        let insns = x64(SRC, name);
        m.expect(insns.iter().any(not) && !insns.iter().any(xor_imm), || {
            format!("{name}: {insns:x?}")
        });
    }
    m.finish();
}

/// Counts whose operand carries a set bit in the counted width, and the
/// same counts over an operand that may be zero.
const COUNT_GUARDS: &str = "int ctz_set(unsigned x) { return __builtin_ctz(x | 1u); }\n\
int clz_set(unsigned x) { return __builtin_clz(x | 1u); }\n\
int ctz64_set(unsigned long long x) { return __builtin_ctzll(x | 1ull); }\n\
int ctz_any(unsigned x) { return __builtin_ctz(x); }\n\
int clz_any(unsigned x) { return __builtin_clz(x); }\n";

/// The x86-64 zero guard -- the width constant and the `cmovz` that takes
/// it when `bsf` / `bsr` leave the destination undefined -- is emitted
/// only where the operand can be zero.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_count_drops_the_zero_guard_over_a_nonzero_operand() {
    let obj = object_at(COUNT_GUARDS, Target::LinuxX64, true);
    let cmovz = |i: &X64Insn| i.op == 0x0F44;
    let mov_imm = |i: &X64Insn| (0xB8..=0xBF).contains(&i.op);
    let mut m = Misses::default();
    for name in ["ctz_set", "clz_set", "ctz64_set"] {
        let insns = x64_insns(&function_bytes(&obj, name));
        m.expect(
            !insns.iter().any(cmovz) && !insns.iter().any(mov_imm),
            || format!("{name}: the guard is still emitted: {insns:x?}"),
        );
    }
    for name in ["ctz_any", "clz_any"] {
        let insns = x64_insns(&function_bytes(&obj, name));
        m.expect(insns.iter().any(cmovz) && insns.iter().any(mov_imm), || {
            format!("{name}: the guard is gone over an operand that can be zero: {insns:x?}")
        });
    }
    m.finish();
}

/// AArch64's `clz` / `rbit` + `clz` are total, so the non-zero fact
/// changes nothing there: both operand shapes take the same count.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_counts_are_the_same_over_a_nonzero_operand() {
    let mut m = Misses::default();
    for (set, any, is64) in [("ctz_set", "ctz_any", false), ("clz_set", "clz_any", false)] {
        let a = a64(COUNT_GUARDS, set);
        let b = a64(COUNT_GUARDS, any);
        let counts = |ws: &[u32]| {
            ws.iter()
                .filter(|&&w| a64_clz(w, is64) || a64_rbit(w, is64))
                .count()
        };
        m.expect(counts(&a) == counts(&b), || {
            format!("{set} {a:08x?} vs {any} {b:08x?}")
        });
    }
    m.finish();
}

/// A function whose locals all come from the callees it inlines has its
/// frame compacted like any other: the spliced slots the promotion leaves
/// unreferenced are dropped and the live-disjoint ones share.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_frame_built_only_by_inlining_is_compacted() {
    let mut src = String::from(
        "extern int parse(const char *s, unsigned base, unsigned long long *res);\n\
         extern void report(const char *fmt, ...);\n\
         extern const char *const names[8];\n",
    );
    for k in 0..12 {
        src.push_str(&format!(
            "static void test{k}(void) {{\n\
               for (unsigned i = 0; i < 8; i++) {{\n\
                 unsigned long long res;\n\
                 int rv = parse(names[i], {k} + 2, &res);\n\
                 if (rv < 0 || res != i) report(\"%u %d %llu\", i, rv, res);\n\
               }}\n\
             }}\n"
        ));
    }
    src.push_str("int init(void) {\n");
    for k in 0..12 {
        src.push_str(&format!("    test{k}();\n"));
    }
    src.push_str("    return 0;\n}\n");
    let code = function_bytes(&object_at(&src, Target::LinuxX64, true), "init");
    // push %rbp; mov %rsp, %rbp; then `sub $imm, %rsp` sizes the frame.
    let frame = match code[4..] {
        [0x48, 0x83, 0xec, imm8, ..] => u32::from(imm8),
        [0x48, 0x81, 0xec, a, b, c, d, ..] => u32::from_le_bytes([a, b, c, d]),
        _ => 0,
    };
    assert!(
        frame <= 32,
        "init's frame is {frame} bytes: {:02x?}",
        &code[..16]
    );
}

/// Two escaped objects of disjoint blocks in a loop body share a slot,
/// declared there or inlined there: each one's end marker ends the value a
/// read in the next iteration could see (C17 6.2.4p6). An object read
/// after the loop keeps its own slot, and in straight-line code two
/// instances of one callee's object around another's share with it. The
/// callees are `always_inline`, as their frames are past the
/// large-stack-frame bound of the caller's.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn escaped_block_scope_objects_in_a_loop_share_a_slot() {
    const SRC: &str = "struct big { char buf[600]; };\n\
        extern void use(struct big *);\n\
        static inline __attribute__((always_inline)) int a(void) { struct big b; __builtin_memset(&b, 0, sizeof b); \
        use(&b); return b.buf[0]; }\n\
        static inline __attribute__((always_inline)) int c(void) { struct big d; __builtin_memset(&d, 0, sizeof d); \
        use(&d); return d.buf[1]; }\n\
        int inlined(int n) { int s = 0; for (int i = 0; i < n; i++) { s += a(); s += c(); } \
        return s; }\n\
        int blocks(int n) { int s = 0; for (int i = 0; i < n; i++) {\n\
          { struct big b; __builtin_memset(&b, 0, sizeof b); use(&b); s += b.buf[0]; }\n\
          { struct big d; __builtin_memset(&d, 0, sizeof d); use(&d); s += d.buf[1]; } }\n\
          return s; }\n\
        int kept(int n) { struct big k; __builtin_memset(&k, 1, sizeof k); use(&k);\n\
          int s = 0; for (int i = 0; i < n; i++) {\n\
          struct big d; __builtin_memset(&d, 0, sizeof d); use(&d); s += d.buf[1]; }\n\
          return s + k.buf[2]; }\n\
        int alternating(int n) { return a() + c() + a() + n; }\n";
    let obj = object_at(SRC, Target::LinuxX64, true);
    // The first `sub $imm, %rsp` sizes the frame.
    let frame = |name: &str| {
        x64_insns(&function_bytes(&obj, name))
            .iter()
            .find(|i| matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC))
            .map_or(0, |i| i.imm)
    };
    let mut m = Misses::default();
    for name in ["inlined", "blocks", "alternating"] {
        let size = frame(name);
        m.expect((600..1200).contains(&size), || {
            format!("{name}: frame of {size} bytes")
        });
    }
    let size = frame("kept");
    m.expect(size >= 1200, || format!("kept: frame of {size} bytes"));
    m.finish();
}

/// A call's aggregate result temporary ends with its full expression
/// (C17 6.2.4p8), so the temporaries of successive statements share
/// storage even where an address of one reaches a phi.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn call_result_temporaries_of_successive_statements_share_a_slot() {
    const SRC: &str = "struct fx { long v; };\n\
        struct fx mul(struct fx a, struct fx b);\n\
        static inline struct fx max2(struct fx a, struct fx b) { return b.v <= a.v ? a : b; }\n\
        void calc4(struct fx *x) {\n\
          x[0] = max2(mul(x[0], x[1]), mul(x[1], x[0]));\n\
          x[1] = max2(mul(x[1], x[2]), mul(x[2], x[1]));\n\
          x[2] = max2(mul(x[2], x[3]), mul(x[3], x[2]));\n\
          struct fx last = max2(mul(x[3], x[0]), mul(x[0], x[3]));\n\
          x[3] = last;\n\
        }\n";
    let insns = x64_insns(&function_bytes(
        &object_at(SRC, Target::LinuxX64, true),
        "calc4",
    ));
    // The first `sub $imm, %rsp` sizes the frame: two results are live at once.
    let frame = insns
        .iter()
        .find(|i| matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC))
        .map_or(0, |i| i.imm);
    assert!(frame <= 24, "calc4: frame of {frame} bytes");
}

/// Splicing a member of a call cycle leaves the member's own call back
/// into the cycle a call: a caller that walks a tree through two mutually
/// recursive helpers takes one level of them, not the recursion unrolled
/// to the round limit.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn an_inlined_call_cycle_is_not_unrolled() {
    const SRC: &str = "struct node { struct node *next, *child; int type, start, num; };\n\
        static void in_prio(struct node *p, int acc);\n\
        static int in_ns(struct node *ns, int acc) {\n\
          for (struct node *p = ns->child; p; p = p->next) { in_prio(p, acc); acc += p->num; }\n\
          return acc; }\n\
        static void in_prio(struct node *p, int acc) {\n\
          int accns = acc; p->start = acc;\n\
          for (struct node *ns = p->child; ns; ns = ns->next) {\n\
            accns = in_ns(ns, acc); if (p->type == 3) acc = accns; }\n\
          if (!p->num) p->num = accns - p->start; }\n\
        void set_attrs(struct node *root) { int start = 0;\n\
          for (struct node *p = root->child; p; p = p->next) { in_prio(p, start); start += p->num; } }\n";
    let obj = object_at(SRC, Target::LinuxX64, true);
    let insns = x64_insns(&function_bytes(&obj, "set_attrs"));
    assert!(insns.len() < 200, "set_attrs: {} instructions", insns.len());
}

/// A constant passed on the stack is set from its encoding by the call's
/// marshaling, so a call with more constant arguments than registers holds
/// none of them in a register ahead of it and spills none.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn constant_stack_arguments_take_no_register() {
    let args: String = (0..128).map(|i| format!(", {}", i % 64)).collect();
    let src = format!(
        "struct par {{ void (*w)(struct par *p, int len, ...); }};\n\
         int init(struct par *par) {{ par->w(par, 129{args}); return 0; }}\n\
         int zeros(struct par *par) {{ par->w(par, 9, 1, 2, 3, 4, 5, 6, 0, 0, 0); return 0; }}\n"
    );
    // x86-64: below the frame record, room for the one callee-saved push.
    let insns = x64_insns(&function_bytes(
        &object_at(&src, Target::LinuxX64, true),
        "init",
    ));
    let frame = insns
        .iter()
        .find(|i| matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC))
        .map_or(0, |i| i.imm);
    assert!(frame <= 16, "x86-64 frame of {frame} bytes");
    // Each of the 124 stack slots takes `mov m64, imm32`, the four whose
    // constant (0 to 3) a register argument also reads included.
    let stores = insns
        .iter()
        .filter(|i| i.op == 0xC7 && i.rex & 0x08 != 0)
        .count();
    assert_eq!(stores, 124, "immediate stores");
    // AArch64: the outgoing area of 123 stack slots, nothing past it.
    let sub_sp = |w: u32| {
        (w & 0xFF80_03FF == 0xD100_03FF)
            .then(|| ((w >> 10) & 0xFFF) << if w & (1 << 22) != 0 { 12 } else { 0 })
    };
    let words = a64(&src, "init");
    let frame = words.iter().copied().filter_map(sub_sp).max().unwrap_or(0);
    assert!(frame <= 123 * 8 + 16, "aarch64 frame of {frame} bytes");
    // A zero no register argument takes goes to its slot from the zero
    // register: `str xzr / wzr, [sp, #imm]`.
    let zr = a64(&src, "zeros");
    let zr_stores = zr
        .iter()
        .filter(|&&w| w & 0xBFC0_03FF == 0xB900_03FF)
        .count();
    assert_eq!(zr_stores, 3, "{zr:08x?}");
}

/// A constant or a local's address read only as a register argument is set
/// by the call's marshaling into its argument register. With two registers
/// per bank and the parameters live across the call, they took spill slots,
/// a store each and a reload into the argument register; now none is
/// loaded ahead of the call.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn register_arguments_the_call_sets_take_no_slot() {
    const SRC: &str = "void sink(char *p, char *q, char *r, long k, long j, long v);\n\
        long f(long a, long b, long c, long d) {\n\
            char p[16], q[16], r[16];\n\
            sink(p, q, r, 7, 9, a + 3);\n\
            return a + b + c + d + p[0] + q[0] + r[0];\n\
        }\n";
    let caps = (2, 2);
    // x86-64: rdi, rsi, rdx by `lea` off rsp, rcx and r8 by `mov r32, imm32`.
    let insns = x64_insns(&function_bytes(
        &object_with_pool(SRC, Target::LinuxX64, caps),
        "f",
    ));
    let call = insns.iter().position(|i| i.op == 0xE8).expect("call");
    let before = &insns[..call];
    for (reg, k) in [(1u8, 7i64), (8, 9)] {
        assert!(
            before
                .iter()
                .any(|i| i.op == 0xB8 + u16::from(reg & 7) && i.rex & 1 == reg >> 3 && i.imm == k),
            "x86-64: {k} set into register {reg}: {before:x?}"
        );
    }
    for reg in [7u8, 6, 2] {
        assert!(
            before
                .iter()
                .any(|i| i.op == 0x8D && i.regs().0 == reg && i.mem_base() == Some(4)),
            "x86-64: address set into register {reg}: {before:x?}"
        );
        assert!(
            !before
                .iter()
                .any(|i| i.op == 0x8B && !i.reg_form() && i.regs().0 == reg),
            "x86-64: register {reg} loaded ahead of the call: {before:x?}"
        );
    }
    // AArch64: x0-x2 by `sub xN, x29, #imm`, x3 and x4 by `movz`, and no
    // `ldr` into x0-x4 ahead of the call.
    let words = function_words(&object_with_pool(SRC, Target::LinuxAarch64, caps), "f");
    let call = words
        .iter()
        .position(|&w| w & 0xFC00_0000 == 0x9400_0000)
        .expect("bl");
    let before = &words[..call];
    for rd in 0..3u32 {
        assert!(
            before.iter().any(|&w| {
                w & 0xFF80_03FF == 0xD100_03A0 | rd || w & 0xFF80_03FF == 0x9100_03E0 | rd
            }),
            "aarch64: address set into x{rd}: {before:08x?}"
        );
    }
    for (rd, k) in [(3u32, 7u32), (4, 9)] {
        assert!(
            before.contains(&(0xD280_0000 | k << 5 | rd)),
            "aarch64: {k} set into x{rd}: {before:08x?}"
        );
    }
    let ldr_x = |w: u32| w & 0xFFC0_0000 == 0xF940_0000 && w & 0x1F < 5;
    assert!(
        !before.iter().any(|&w| ldr_x(w)),
        "aarch64: an argument register loaded ahead of the call: {before:08x?}"
    );
}

/// A data or code address of this unit read only as a register argument is
/// set by the call's marshaling, RIP-relative on x86-64 and by an `adrp` /
/// `add` pair on AArch64, with nothing loaded into an argument register
/// ahead of the call, under two registers per bank.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn address_arguments_the_call_sets_take_no_slot() {
    const SRC: &str = "int table[4];\n\
        static int helper(void) { return 1; }\n\
        void sink(int *t, int (*f)(void), char *p, long k, long v);\n\
        long f(long a, long b, long c, long d) {\n\
            char p[16];\n\
            sink(table, helper, p, 7, a + 3);\n\
            return a + b + c + d + p[0];\n\
        }\n";
    let caps = (2, 2);
    let insns = x64_insns(&function_bytes(
        &object_with_pool(SRC, Target::LinuxX64, caps),
        "f",
    ));
    let call = insns.iter().position(|i| i.op == 0xE8).expect("call");
    let before = &insns[..call];
    // `lea reg, [rip + disp32]`: ModRM mod 00, rm 101.
    let rip_lea = |reg: u8| {
        before
            .iter()
            .any(|i| i.op == 0x8D && i.regs().0 == reg && i.modrm.is_some_and(|m| m & 0xC7 == 0x05))
    };
    assert!(rip_lea(7) && rip_lea(6), "x86-64: {before:x?}");
    for reg in [7u8, 6] {
        assert!(
            !before
                .iter()
                .any(|i| i.op == 0x8B && !i.reg_form() && i.regs().0 == reg),
            "x86-64: register {reg} loaded ahead of the call: {before:x?}"
        );
    }
    let words = function_words(&object_with_pool(SRC, Target::LinuxAarch64, caps), "f");
    let call = words
        .iter()
        .position(|&w| w & 0xFC00_0000 == 0x9400_0000)
        .expect("bl");
    let before = &words[..call];
    for rd in 0..2u32 {
        let adrp = |w: u32| w & 0x9F00_001F == 0x9000_0000 | rd;
        assert!(
            before.iter().any(|&w| adrp(w)),
            "aarch64: x{rd}: {before:08x?}"
        );
    }
    let ldr_x = |w: u32| w & 0xFFC0_0000 == 0xF940_0000 && w & 0x1F < 2;
    assert!(
        !before.iter().any(|&w| ldr_x(w)),
        "aarch64: an argument register loaded ahead of the call: {before:08x?}"
    );
}

/// AArch64: a local's address one `sub` from fp reaches, read by a call
/// ahead of a loop and by one inside it, is set by each call; no
/// callee-saved register holds it across the loop.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a_near_local_address_is_set_by_each_call() {
    const SRC: &str = "void use(char *p, int i);\nvoid init(char *p);\n\
        void f(int n) { char buf[32]; init(buf); for (int i = 0; i < n; i++) use(buf, i); }\n";
    let words = function_words(&object_at(SRC, Target::LinuxAarch64, true), "f");
    // `sub xd, x29, #imm12` or `add xd, sp, #imm12` (excluding `mov x29, sp`).
    let from_fp = |w: u32| {
        w & 0xFFC0_03E0 == 0xD100_03A0
            || (w & 0xFFC0_03E0 == 0x9100_03E0 && !matches!(w & 31, 29 | 31))
    };
    let calls: Vec<usize> = (words.iter().enumerate())
        .filter(|&(_, &w)| w & 0xFC00_0000 == 0x9400_0000)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(calls.len(), 2, "{words:08x?}");
    for &c in &calls {
        assert!(
            words[..c]
                .iter()
                .rev()
                .take(2)
                .any(|&w| from_fp(w) && w & 31 == 0),
            "the address is not set ahead of the call at {c}: {words:08x?}"
        );
    }
    assert!(
        !words
            .iter()
            .any(|&w| from_fp(w) && (19..=28).contains(&(w & 31))),
        "a callee-saved register holds the address: {words:08x?}"
    );
}

/// x86-64: a scratch register a site borrowed stays in its slot past an
/// instruction that does not read it, and the next site borrowing it into
/// the same slot uses it as it is: no load of a slot into a register is
/// followed, across one instruction naming neither, by a store of that
/// register back into the slot. The fixture's vector lanes keep the
/// scratch pair borrowed from one lane to the next.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_borrowed_scratch_is_not_reloaded_to_be_stored_back() {
    const SRC: &str = include_str!("../../../tests/fixtures/c/values_saved_around_calls.c");
    let insns = x64_insns(&function_bytes(
        &object_at(SRC, Target::LinuxX64, true),
        "main",
    ));
    // `mov r64, [rsp + disp]` / `mov [rsp + disp], r64`.
    let slot_mov = |i: &X64Insn, op: u16| {
        (i.op == op && i.rex_w() && !i.reg_form() && i.mem_base() == Some(4))
            .then(|| (i.regs().0, i.disp))
    };
    for w in insns.windows(3) {
        let (Some((r, d)), Some(back)) = (slot_mov(&w[0], 0x8B), slot_mov(&w[2], 0x89)) else {
            continue;
        };
        let (a, b) = w[1].regs();
        assert!(
            back != (r, d) || w[1].modrm.is_none() || a == r || b == r,
            "r{r} reloaded from [rsp + {d:#x}] and stored back at {:#x}: {insns:x?}",
            w[0].at
        );
    }
}

/// x86-64: a function that holds 256-bit values has no legacy SSE
/// instruction. One merges the upper half of its destination while 256-bit
/// code has it in use: a single `addsd` at the end of a vectorized loop's
/// body took the loop from 160 ms to 1,100 on a Ryzen 7 3700X. The loops
/// here end in a sum taken in order, keep a zero vector across a nest, and
/// convert, compare, round, copy, and call in between.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_function_with_256_bit_values_has_no_legacy_sse_instruction() {
    const SRC: &str = "double sqrt(double), floor(double), ext(double);\n\
        double g; float h; struct pair { double a, b; };\n\
        double f(double *a, float *b, int *c, int n, double x, struct pair *p) {\n\
        double s = 0.0; float t = 0.0f; long k = 0;\n\
        for (int i = 0; i < n; i++)\n\
          s += 1.0 + a[i] * (0.5 + a[i] * (0.25 + a[i] * (x + a[i] * 0.125)));\n\
        for (int i = 0; i < n; i++) {\n\
          double y = (double)c[i]; float z = (float)c[i];\n\
          if (y < s) s -= y / x; else s = sqrt(s) + floor(y);\n\
          if (z >= t) t = -z * 0.5f + (float)s;\n\
          k += (long)s + (int)t; b[i] = t; p[i] = p[i + n];\n\
        }\n\
        g = ext(s) * s; h = t;\n\
        return s + g + (double)t + (double)k;\n}\n\
        void m(int n, const double *x, const double *y, double *z) {\n\
        for (int j = 0; j < 64; j++) {\n\
          for (int i = 0; i < 64; i++) z[i + j * 64] = 0.0;\n\
          for (int k = 0; k < n; k++)\n\
            for (int i = 0; i < 64; i++) z[i + j * 64] += y[k + j * n] * x[i + k * 64];\n\
          z[j] /= (double)(j * n);\n\
        }\n}\n";
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let object = object_at(SRC, target, true);
        for name in ["f", "m"] {
            let insns = x64_insns(&function_bytes(&object, name));
            assert!(
                insns.iter().any(|i| i.l256),
                "{target:?} {name}: no 256-bit code"
            );
            let legacy: Vec<_> = (insns.iter())
                .filter(|i| !i.vex)
                .filter(|i| {
                    matches!(i.op, 0x0F10..=0x0F17 | 0x0F28..=0x0F2F | 0x0F50..=0x0F76
                        | 0x0F7C..=0x0F7F | 0x0FC2 | 0x0FC4..=0x0FC6 | 0x0FD0..=0x0FFE | 0x3A08..=0x3A17)
                })
                .map(|i| (i.at, i.op))
                .collect();
            assert!(
                legacy.is_empty(),
                "{target:?} {name}: legacy SSE at {legacy:x?}"
            );
        }
    }
}

/// x86-64: the register of a returned zero vector of 256 bits is cleared
/// whole. A legacy SSE instruction leaves its upper half as the caller had it.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_returned_zero_vector_clears_the_upper_half() {
    const SRC: &str = "typedef int v8si __attribute__((vector_size(32)));\n\
typedef struct { v8si v; } holder;\n\
v8si zero(void) { v8si z = {0}; return z; }\n\
holder held(void) { holder z = {{0}}; return z; }\n\
v8si chosen(int c, const v8si *p) { v8si z = {0}; if (c) z = *p; return z; }\n";
    let is_sse = |i: &&X64Insn| !i.vex && matches!(i.op, 0x0F10..=0x0F17 | 0x0F51..=0x0F7F);
    for name in ["zero", "held", "chosen"] {
        let insns = x64(SRC, name);
        let sse = insns.iter().find(is_sse);
        assert!(sse.is_none(), "{name}: {sse:x?}");
    }
}

/// A vector among the arguments of a call moves from register to register,
/// also where two change places, and not through memory.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn vector_arguments_move_between_registers() {
    const SRC: &str = "typedef int v4si __attribute__((vector_size(16)));\n\
typedef int v8si __attribute__((vector_size(32)));\n\
v4si callee(v4si, float, v4si);\n\
v8si wide_callee(v8si, int, v8si);\n\
v4si swap(v4si a, float x, v4si b) { return callee(b, x, a); }\n\
v8si wide(v8si a, int n, v8si b) { return wide_callee(b, n, a + b); }\n";
    let mut m = Misses::default();
    for name in ["swap", "wide"] {
        let x = x64_at(SRC, name, true);
        let in_memory = x.iter().any(|i| i.mem_base().is_some());
        m.expect(!in_memory, || format!("x86-64 {name}: {x:x?}"));
    }
    // A load or store of a SIMD register. A vector of 32 bytes is in memory.
    let a = a64_at(SRC, "swap", true);
    let in_memory = a.iter().any(|w| w & 0x0E00_0000 == 0x0C00_0000);
    m.expect(!in_memory, || format!("AArch64 swap: {a:08x?}"));
    m.finish();
}

/// Windows x64 takes vectors of 16 and 32 bytes and `__int128` by address and
/// returns them in xmm0 or ymm0, as a function with `ms_abi` does on System V.
/// Without a hidden pointer the argument's address is in rcx.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn vectors_and_wide_integers_are_returned_in_registers_on_windows_x64() {
    const SRC: &str = "typedef float v4sf __attribute__((vector_size(16)));\n\
typedef float v8sf __attribute__((vector_size(32)));\n\
__attribute__((ms_abi)) v4sf vector(v4sf a) { return a; }\n\
__attribute__((ms_abi)) v8sf wide(v8sf a) { return a; }\n\
__attribute__((ms_abi)) __int128 integer(__int128 a) { return a; }\n";
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let obj = object_at(SRC, target, true);
        for (name, ymm) in [("vector", false), ("integer", false), ("wide", true)] {
            let insns = x64_insns(&function_bytes(&obj, name));
            // movups (%rcx), %xmm0 or vmovups (%rcx), %ymm0
            let load =
                |i: &X64Insn| (i.rex & 15, i.op, i.modrm, i.l256) == (0, 0xF10, Some(1), ymm);
            let load = insns.iter().any(load);
            assert!(load, "{target:?} {name}: {insns:x?}");
        }
    }
}

/// x86-64: a vector loop's accumulator is a phi of 256 bits, which its
/// predecessors' edge moves have set when the loop header is entered: no
/// `vzeroupper` stands inside a loop running 256-bit code, where it would
/// clear the upper lanes of the running sum on every iteration.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn no_upper_clear_falls_inside_a_vector_loop() {
    const SRC: &str = "int sum(const int *a, int n) {\n\
        int s = 0;\n\
        for (int i = 0; i < n; i++) s += a[i];\n\
        return s;\n}\n";
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let insns = x64_insns(&function_bytes(&object_at(SRC, target, true), "sum"));
        assert!(insns.iter().any(|i| i.l256), "{target:?}: no 256-bit code");
        for back in insns
            .iter()
            .filter(|i| (i.is_jcc() || i.is_jmp()) && i.target() < i.at)
        {
            let body = insns
                .iter()
                .filter(|i| (back.target()..back.at).contains(&i.at));
            let (wide, clear) = body.fold((false, None), |(w, c), i| {
                (w || i.l256, c.or((i.vex && i.op == 0x0F77).then_some(i.at)))
            });
            assert!(
                !(wide && clear.is_some()),
                "{target:?}: vzeroupper at {:#x} in the 256-bit loop {:#x}..{:#x}",
                clear.unwrap_or(0),
                back.target(),
                back.at
            );
        }
    }
}

/// x86-64: no loop runs a `vzeroupper`. The 256-bit code ahead of a scalar
/// remainder loop clears the upper halves on its way out, after its last
/// 256-bit instruction; a vector loop with no running sum, dirty again on
/// every iteration, clears at its exit, outside the remainder loop it runs
/// into. Each function clears once.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn no_loop_runs_an_upper_clear() {
    const SRC: &str = "long long f(const long long *x, int n) {\n\
        long long s = 0;\n\
        for (int i = 0; i < n; i++) s += x[i] ^ 0x123456789abcLL;\n\
        return s;\n}\n\
        void g(float *a, const float *b, const float *c, int n) {\n\
        for (int i = 0; i < n; i++) a[i] = b[i] + c[i];\n}\n\
        void h(int *restrict a, const int *restrict b, const int *restrict c, int n) {\n\
        for (int i = 0; i < n; i++) { int x = a[i]; a[i] = b[i] > c[i] ? x : 7; }\n}\n";
    for (target, name) in [Target::LinuxX64, Target::WindowsX64]
        .into_iter()
        .flat_map(|t| [(t, "f"), (t, "g"), (t, "h")])
    {
        let insns = x64_insns(&function_bytes(&object_at(SRC, target, true), name));
        assert!(
            insns.iter().any(|i| i.l256),
            "{target:?} {name}: no 256-bit code"
        );
        let clears: Vec<usize> = (insns.iter())
            .filter(|i| i.vex && i.op == 0x0F77)
            .map(|i| i.at)
            .collect();
        assert_eq!(clears.len(), 1, "{target:?} {name}: {insns:x?}");
        for back in insns
            .iter()
            .filter(|i| (i.is_jcc() || i.is_jmp()) && i.target() < i.at)
        {
            assert!(
                !clears.iter().any(|c| (back.target()..back.at).contains(c)),
                "{target:?} {name}: vzeroupper in the loop {:#x}..{:#x}: {insns:x?}",
                back.target(),
                back.at
            );
        }
    }
}

/// AArch64: a select's zero arm is `xzr`: no register holds the constant
/// and no instruction sets it, so each function is the compare, the
/// `csel` reading `xzr`, and the return, with the subtraction ahead.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a_zero_select_arm_reads_the_zero_register() {
    const SRC: &str = "long clamp(long a, long b) { return a > b ? 0 : a - b; }\n\
        long pick(long a, long b, long c) { return a < b ? 0 : c; }\n";
    let obj = object_at(SRC, Target::LinuxAarch64, true);
    for (name, len) in [("clamp", 4), ("pick", 3)] {
        let words = function_words(&obj, name);
        let csel = |w: &u32| w & 0xFFE0_0C00 == 0x9A80_0000 && (w >> 5) & 31 == 31;
        assert!(
            words.len() == len && words.iter().any(csel),
            "{name}: {words:08x?}"
        );
    }
}

/// AArch64: a data address evaluated ahead of a conditional argument and
/// read by the call alone is set by the call, an `adrp` / `add` pair into
/// x0 just before the `bl`, not held in a register across the branch.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn an_address_one_call_reads_is_set_by_it() {
    const SRC: &str = "void sink(const char *a, const char *b, long k);\n\
        long f(long a, long b, const char *p) {\n\
            sink(\"first\", p ? p : \"\", a + b);\n\
            return a;\n\
        }\n";
    let words = function_words(&object_at(SRC, Target::LinuxAarch64, true), "f");
    let bl = words
        .iter()
        .position(|&w| w & 0xFC00_0000 == 0x9400_0000)
        .expect("bl");
    let adrp_x0 = |w: &u32| w & 0x9F00_001F == 0x9000_0000;
    let branch = words
        .iter()
        .position(|&w| w & 0x7E00_0000 == 0x3400_0000)
        .expect("cbz");
    assert!(
        !words[..branch].iter().any(adrp_x0) && adrp_x0(&words[bl - 2]),
        "{words:08x?}"
    );
}

/// A stack argument read from a local array, with nothing between the read
/// and the call that writes memory, is read by the call's marshaling into
/// its slot: the 63 elements take no register ahead of the call and spill
/// none, so the stack is the array, the frame's own 16 bytes, and the
/// call target, which a variadic call filling every argument register
/// keeps in a pushed callee-saved register or in a slot.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn local_array_stack_arguments_take_no_register() {
    let args: String = (0..63).map(|i| format!(", tmp[{i}]")).collect();
    let src = format!(
        "struct par {{ void (*w)(struct par *p, int len, ...); }};\n\
         int set_gamma(struct par *par, const unsigned *curves) {{\n\
           unsigned long tmp[63]; int i, acc = 0;\n\
           for (i = 0; i < 63; i++) {{ acc += curves[i]; tmp[i] = acc; if (acc > 180) return -22; }}\n\
           par->w(par, 0xB8{args}); return 0; }}\n"
    );
    let insns = x64_insns(&function_bytes(
        &object_at(&src, Target::LinuxX64, true),
        "set_gamma",
    ));
    let frame = insns
        .iter()
        .find(|i| matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC))
        .map_or(0, |i| i.imm);
    // `push r` past the frame pointer's own.
    let pushes = insns.iter().filter(|i| matches!(i.op, 0x50..=0x57)).count() as i64 - 1;
    let stack = frame + 8 * pushes;
    assert!(stack <= 504 + 16 + 8, "x86-64 stack of {stack} bytes");
}

/// Arithmetic on floating-point constants is evaluated at translation
/// time, as an integer argument or result computed from it is: a function
/// that computes no floating-point value at run time compiles under
/// `-mno-sse` / `-mgeneral-regs-only`, at -O0 and -O.
#[cfg(feature = "optimizer")]
#[test]
fn constant_floating_point_arithmetic_needs_no_fp_registers() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "static inline __attribute__((always_inline)) unsigned long \
                       ms(const unsigned int m) { return m; }\n\
                       unsigned long delay(void) { return ms(1.5 * 3000); }\n\
                       unsigned int half(void) { return 9.0 / 2 - 0.25f * 2; }\n";
    for &target in super::ELF_TARGETS {
        for optimize in [false, true] {
            let program = Compiler::with_options(
                SRC.to_string(),
                target,
                CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_optimize(optimize),
            )
            .compile()
            .expect("compile");
            let base = if optimize {
                NativeOptions::new().with_optimize()
            } else {
                NativeOptions::new()
            };
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                no_fp_regs: true,
                ..base
            };
            let r = emit_native_with_options(&program, target, opts);
            assert!(r.is_ok(), "{target:?} -O={optimize}: {:?}", r.err());
        }
    }
}

/// `-mgeneral-regs-only` keeps the AArch64 population count off the SIMD
/// registers: the general-register reduction, at both widths. `-mno-sse`
/// leaves x86-64 its `popcnt`, a general-register instruction.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn popcount_without_fp_registers_uses_none() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let obj = |target: Target| {
        let program = Compiler::with_options(
            COUNTS.to_string(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            no_fp_regs: true,
            ..NativeOptions::new().with_optimize()
        };
        emit_native_with_options(&program, target, opts).expect("emit")
    };
    let mut m = Misses::default();
    let a = obj(Target::LinuxAarch64);
    // `mul` of either width, then `lsr` by the top byte's position.
    for (name, is64) in [("pop32", false), ("pop64", true)] {
        let ws = function_words(&a, name);
        let mul = if is64 { 0x9B00_7C00 } else { 0x1B00_7C00 };
        let top = if is64 { 0xD378_FC00 } else { 0x5318_7C00 };
        m.expect(
            !ws.iter().any(|&w| a64_touches_simd_fp(w))
                && ws.iter().any(|&w| w & 0xFFE0_FC00 == mul)
                && ws.iter().any(|&w| w & 0xFFFF_FC00 == top),
            || format!("{name}: not the general-register count: {ws:08x?}"),
        );
    }
    let x = obj(Target::LinuxX64);
    for name in ["pop32", "pop64"] {
        let insns = x64_insns(&function_bytes(&x, name));
        m.expect(insns.iter().any(|i| i.op == 0x0FB8), || {
            format!("{name}: no popcnt: {insns:x?}")
        });
    }
    m.finish();
}

/// A count reads its operand at its width: the conversion of a wider value
/// to the 32-bit operand leaves no mask, while a mask inside the width, a
/// mask feeding the 64-bit count, and the zero extension of a 32-bit
/// parameter into it all stay.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_count_reads_its_operand_at_its_width() {
    const SRC: &str = "int word(unsigned long long x) { return __builtin_popcount(x); }\n\
int low16(unsigned x) { return __builtin_popcount(x & 0xffff); }\n\
int low32(unsigned long long x) { return __builtin_popcountll(x & 0xffffffff); }\n\
int wide(unsigned x) { return __builtin_popcountll(x); }\n";
    let mut m = Misses::default();
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        for (name, mask) in [
            ("word", None),
            ("low16", Some(0xffff_i64)),
            ("low32", Some(0xffff_ffff)),
            ("wide", Some(0xffff_ffff)),
        ] {
            let (body, insts) = super::codegen::optimized_function_full_pool(SRC, name, target);
            let text = |head: &str| {
                insts
                    .iter()
                    .find(|(_, i)| i.starts_with(head))
                    .map(|(id, i)| (*id, i.clone()))
            };
            let (Some((param, _)), Some((_, count))) = (text("ParamRef(0"), text("BitCount"))
            else {
                m.expect(false, || format!("{target:?} {name}: no count: {body}"));
                continue;
            };
            let operand = match mask {
                None => param,
                Some(k) => text(&format!("BinopI {{ op=and, lhs=v{param}, rhs_imm={k} }}"))
                    .map_or(u32::MAX, |(id, _)| id),
            };
            m.expect(count.contains(&format!("value=v{operand},")), || {
                format!("{target:?} {name}: the operand's mask: {body}")
            });
        }
    }
    m.finish();
}

/// The count's range is `0..=bits`: a comparison with the width stays, one
/// past it folds, and an inlined count of a constant folds to the width at
/// 0 and to the width's set bits at all-ones.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_count_ranges_over_zero_to_the_width() {
    const SRC: &str = "int full(unsigned x) { return __builtin_clz(x) == 32; }\n\
int never(unsigned long long x) { return __builtin_ctzll(x) > 64; }\n\
static int clz(unsigned x) { return __builtin_clz(x); }\n\
static int ctz(unsigned x) { return __builtin_ctz(x); }\n\
static int clzll(unsigned long long x) { return __builtin_clzll(x); }\n\
static int ctzll(unsigned long long x) { return __builtin_ctzll(x); }\n\
static int pop(unsigned x) { return __builtin_popcount(x); }\n\
static int popll(unsigned long long x) { return __builtin_popcountll(x); }\n\
long zeros(void) {\n\
    return clz(0) | ctz(0) << 8 | clzll(0) << 16 | (long)ctzll(0) << 24\n\
        | (long)pop(~0u) << 32 | (long)popll(~0ull) << 40;\n}\n";
    let mut m = Misses::default();
    // The instruction the function returns.
    let returned = |body: &str, insts: &[(u32, String)]| {
        let v = body
            .split("terminator Return(v")
            .nth(1)?
            .split(')')
            .next()?
            .parse::<u32>()
            .ok()?;
        insts
            .iter()
            .find(|(id, _)| *id == v)
            .map(|(_, i)| i.clone())
    };
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let (body, insts) = super::codegen::optimized_function_full_pool(SRC, "full", target);
        m.expect(
            returned(&body, &insts).is_some_and(|i| i.starts_with("BinopI { op=eq, ")),
            || format!("{target:?} full: `clz == 32` folded: {body}"),
        );
        let (body, insts) = super::codegen::optimized_function_full_pool(SRC, "never", target);
        m.expect(
            returned(&body, &insts).is_some_and(|i| i == "Imm(0)"),
            || format!("{target:?} never: `ctzll > 64` kept: {body}"),
        );
        let (body, insts) = super::codegen::optimized_function_full_pool(SRC, "zeros", target);
        m.expect(
            insts.iter().any(|(_, i)| i == "Imm(70507261075488)")
                && !insts.iter().any(|(_, i)| i.starts_with("BitCount")),
            || format!("{target:?} zeros: not the folded widths: {body}"),
        );
    }
    m.finish();
}

/// A count between a comparison and its branch: AArch64's count instructions
/// leave the flags alone, so the comparison still feeds the branch; x86-64's
/// write them, so the comparison is materialized ahead of the count.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_count_keeps_the_flags_only_on_aarch64() {
    const SRC: &str = "long pick(long a, long b, unsigned x) {\n\
    int less = a < b;\n\
    int n = __builtin_clz(x);\n\
    if (less) return n;\n\
    return n + 7;\n}\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "pick");
    let cmp = ws.iter().position(|&w| w & 0xFF20_001F == 0xEB00_001F);
    let bcc = ws.iter().position(|&w| w & 0xFF00_0010 == 0x5400_0000);
    let clz = ws.iter().position(|&w| a64_clz(w, false));
    m.expect(
        matches!((cmp, clz, bcc), (Some(c), Some(z), Some(b)) if c < z && z < b)
            && !ws.iter().any(|&w| w & 0x7FE0_0C00 == 0x1A80_0400),
        || format!("aarch64: the comparison does not feed the branch: {ws:08x?}"),
    );
    let bytes = function_bytes(&object_at(SRC, Target::LinuxX64, true), "pick");
    let insns = x64_insns(&bytes);
    let scan = insns.iter().position(|i| i.op == 0x0FBD);
    let jcc = insns.iter().position(|i| i.is_jcc());
    let setcc = insns.iter().position(|i| (0x0F90..=0x0F9F).contains(&i.op));
    m.expect(
        matches!((setcc, scan, jcc), (Some(s), Some(z), Some(j)) if s < z && z < j),
        || format!("x86-64: the flags cross the scan: {insns:x?}"),
    );
    m.finish();
}

/// Counts of one value keep their operators: the builder's cache and the
/// value numbering key the operator, so a leading, trailing and set-bit
/// count of one operand stay three instructions.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn counts_of_one_value_do_not_merge() {
    const SRC: &str = "int trio(unsigned x) {\n\
    return __builtin_clz(x) * 1000000 + __builtin_ctz(x) * 1000 + __builtin_popcount(x);\n}\n";
    let mut m = Misses::default();
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let (body, insts) = super::codegen::optimized_function_full_pool(SRC, "trio", target);
        let counts = insts
            .iter()
            .filter(|(_, i)| i.starts_with("BitCount"))
            .count();
        m.expect(counts == 3, || {
            format!("{target:?} trio: {counts} counts: {body}")
        });
    }
    m.finish();
}

/// `(rn, stores, fp)` of a load or store at an immediate offset, scaled
/// (`ldr` / `str`) or unscaled (`ldur` / `stur`); `None` for anything else.
/// `opc` 0 is a store at every width, and 2 the 128-bit vector store.
fn a64_mem_imm(w: u32) -> Option<(u32, bool, bool)> {
    let scaled = w & 0x3B00_0000 == 0x3900_0000;
    let unscaled = w & 0x3B20_0C00 == 0x3800_0000;
    if !scaled && !unscaled {
        return None;
    }
    let fp = (w >> 26) & 1 == 1;
    let opc = (w >> 22) & 3;
    Some(((w >> 5) & 31, opc == 0 || (fp && opc == 2), fp))
}

/// `add` / `sub` of an immediate off x29 or sp into a general register: a frame
/// address materialized instead of folded into the access that reads it.
/// `sp` / `x29` as the destination is the frame mechanism, not an access address.
fn a64_frame_address(w: u32) -> bool {
    matches!(w & 0xFF80_0000, 0x9100_0000 | 0xD100_0000)
        && matches!((w >> 5) & 31, 29 | 31)
        && !matches!(w & 31, 29 | 31)
}

/// `fmov <Xd>, <Dn>`: the 64-bit vector-to-general transfer.
fn a64_fmov_d_to_x(w: u32) -> bool {
    w & 0xFFFE_0000 == 0x9E66_0000
}

/// The x86-64 stores the backend emits: a store opcode with a memory
/// operand, not the register form of the same opcode.
fn x64_is_store(i: &X64Insn) -> bool {
    matches!(
        i.op,
        0x88 | 0x89 | 0xC6 | 0xC7 | 0x0F11 | 0x0F29 | 0x0FD6 | 0x0F7F
    ) && i.modrm.is_some_and(|m| m >> 6 != 3)
}

const RBP: u8 = 5;

/// The register `insns` address their frame from: rbp where the prologue
/// sets it (`mov rbp, rsp`), else rsp, in a frame with no pointer.
fn x64_frame_reg(insns: &[X64Insn]) -> u8 {
    let sets_rbp = |i: &X64Insn| i.op == 0x89 && i.rex_w() && i.modrm == Some(0xE5);
    if insns.iter().any(sets_rbp) { RBP } else { 4 }
}

/// An access to the frame addressed from `fr` ([`x64_frame_reg`]): through
/// rsp, at or above it, past the red zone below.
fn x64_in_frame(i: &X64Insn, fr: u8) -> bool {
    i.mem_base() == Some(fr) && (fr == RBP || i.disp >= 0)
}

/// A `push` of rbx or r12-r15: a callee-saved register's save.
fn x64_is_save(i: &X64Insn) -> bool {
    i.op == 0x53 && i.rex & 1 == 0 || matches!(i.op, 0x54..=0x57) && i.rex & 1 == 1
}

/// Type punning through the address of a parameter (#1159's shape): one
/// store of the incoming register into the slot and one read of it back.
const BITS: &str = "unsigned long long bits(double d) { return *(unsigned long long *)&d; }\n";

/// A parameter is a constant when every call passes that constant, but not in
/// a function that code outside the unit calls: the startup code a constructor
/// and the exit code a destructor, or a caller for which `used` or an alias
/// stands. The calls such a function makes count as well.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_function_called_from_outside_the_unit_keeps_its_parameters() {
    const SRC: &str = "static int last;\n\
#define APART __attribute__((noinline)) static void\n\
APART inner(int n) { last ^= n; }\n\
APART shared(int n) { last *= n; }\n\
__attribute__((constructor)) APART starts(int n) { last = n; }\n\
__attribute__((destructor)) APART ends(int n) { last -= n; shared(3); }\n\
__attribute__((used)) APART named(int n) { last += n; }\n\
APART aliased(int n) { last |= n; }\n\
void other(int n) __attribute__((alias(\"aliased\")));\n\
int main(void) { starts(5); inner(7); shared(4); named(6); aliased(9); ends(8); return last; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        for (name, is_read) in [
            ("inner", false),
            ("shared", true),
            ("starts", true),
            ("ends", true),
            ("named", true),
            ("aliased", true),
        ] {
            let dump = ssa_dump_for(SRC, name, target, true);
            assert_eq!(
                dump.contains("ParamRef(0"),
                is_read,
                "{target:?} {name}\n{dump}"
            );
        }
    }
}

/// The address of a parameter escaping into a call: the home store and the
/// address materialization both have to survive.
const KEEP: &str = "void sink(double *);\n\
    double keep(double d) { sink(&d); return d; }\n";

/// A load through the address of a local slot reads the slot directly: the
/// frame offset folds into the load, so no address is materialized.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_load_through_a_local_address_folds_the_frame_offset() {
    let mut m = Misses::default();
    let ws = a64(BITS, "bits");
    m.expect(!ws.iter().any(|&w| a64_frame_address(w)), || {
        format!("aarch64 bits: a frame address is materialized: {ws:08x?}")
    });
    let insns = x64(BITS, "bits");
    let fr = x64_frame_reg(&insns);
    m.expect(
        !insns
            .iter()
            .any(|i| i.op == 0x8D && i.mem_base() == Some(fr)),
        || format!("x86-64 bits: a frame address is materialized: {insns:x?}"),
    );
    // The address the call takes is not an access, so it still materializes.
    let ws = a64(KEEP, "keep");
    m.expect(ws.iter().any(|&w| a64_frame_address(w)), || {
        format!("aarch64 keep: the escaping address is gone: {ws:08x?}")
    });
    let insns = x64(KEEP, "keep");
    let fr = x64_frame_reg(&insns);
    m.expect(
        insns
            .iter()
            .any(|i| i.op == 0x8D && i.mem_base() == Some(fr)),
        || format!("x86-64 keep: the escaping address is gone: {insns:x?}"),
    );
    m.finish();
}

/// An address-taken parameter whose slot the body writes first is stored
/// once: the prologue's home store has no reader and is dropped.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_address_taken_parameter_is_homed_once() {
    let mut m = Misses::default();
    let ws = a64(BITS, "bits");
    let stores = ws
        .iter()
        .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, st, _)| matches!(rn, 29 | 31) && st))
        .count();
    m.expect(stores == 1, || {
        format!("aarch64 bits: {stores} stores into the frame: {ws:08x?}")
    });
    let insns = x64(BITS, "bits");
    let fr = x64_frame_reg(&insns);
    let stores = insns
        .iter()
        .filter(|i| x64_is_store(i) && x64_in_frame(i, fr))
        .count();
    m.expect(stores == 1, || {
        format!("x86-64 bits: {stores} stores into the frame: {insns:x?}")
    });
    // The escaping address leaves the body no store of its own, so the
    // prologue's home store is the one that survives.
    let ws = a64(KEEP, "keep");
    let stores = ws
        .iter()
        .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, st, _)| matches!(rn, 29 | 31) && st))
        .count();
    m.expect(stores == 1, || {
        format!("aarch64 keep: {stores} stores into the frame: {ws:08x?}")
    });
    // A read of the slot wider than the parameter keeps the prologue's
    // home store, and the body stores nothing of its own.
    let insns = x64(WIDE, "wide");
    let fr = x64_frame_reg(&insns);
    let stores = insns
        .iter()
        .filter(|i| x64_is_store(i) && x64_in_frame(i, fr))
        .count();
    m.expect(stores == 1, || {
        format!("x86-64 wide: {stores} stores into the frame: {insns:x?}")
    });
    m.finish();
}

/// A parameter read wider than the body's own store of it: the prologue's
/// home store keeps a reader, so it is the store under test below.
const WIDE: &str = "long double wide(double d) { return *(long double *)&d; }\n";

/// The prologue stores a floating parameter out of its own register bank;
/// the general bank is not a stop on the way to the cell.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_floating_parameter_homes_from_its_own_bank() {
    let mut m = Misses::default();
    let ws = a64(WIDE, "wide");
    let home = ws
        .iter()
        .position(|&w| a64_mem_imm(w).is_some_and(|(rn, st, _)| matches!(rn, 29 | 31) && st));
    m.expect(
        match home {
            Some(h) => {
                a64_mem_imm(ws[h]).is_some_and(|(_, _, fp)| fp)
                    && !ws[..h].iter().any(|&w| a64_fmov_d_to_x(w))
            }
            None => false,
        },
        || format!("aarch64 wide: the home store crosses banks: {ws:08x?}"),
    );
    let insns = x64(WIDE, "wide");
    let fr = x64_frame_reg(&insns);
    let home = insns
        .iter()
        .find(|i| x64_is_store(i) && x64_in_frame(i, fr));
    m.expect(home.is_some_and(|i| i.op == 0x0F11), || {
        format!("x86-64 wide: the home store crosses banks: {insns:x?}")
    });
    m.finish();
}

/// The cases the frame-offset fold and the home-store elision must leave
/// alone: a store narrower than the cell the prologue fills, a volatile
/// access, and an object whose alignment puts it in the realigned region.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_local_access_folds_only_where_the_slot_form_says_the_same_thing() {
    // `p`'s address escapes and the body writes 4 of the 8 bytes the
    // prologue homes, so the prologue's store keeps its reader.
    const NARROW: &str = "void sinki(int *);\n\
        long narrow(int p) { sinki(&p); return p; }\n";
    // Each volatile access is performed once, in its own instruction.
    const VOL: &str = "int vol(int x) { volatile int v = x; return v + v; }\n";
    // The object lives in the over-aligned region, not at its slot; the
    // call reads it, so its store and the reload after the call stay.
    const OVER: &str = "void sinkd(double *);\n\
        unsigned long long over(double x) {\n\
        _Alignas(32) double d = x;\n\
        sinkd(&d);\n\
        return *(unsigned long long *)&d;\n}\n";
    let mut m = Misses::default();

    let ws = a64(NARROW, "narrow");
    let stores = ws
        .iter()
        .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, st, _)| matches!(rn, 29 | 31) && st))
        .count();
    m.expect(stores == 2, || {
        format!("aarch64 narrow: {stores} stores into the frame: {ws:08x?}")
    });
    let insns = x64(NARROW, "narrow");
    let fr = x64_frame_reg(&insns);
    let stores = insns
        .iter()
        .filter(|i| x64_is_store(i) && x64_in_frame(i, fr))
        .count();
    m.expect(stores == 2, || {
        format!("x86-64 narrow: {stores} stores into the frame: {insns:x?}")
    });

    let ws = a64(VOL, "vol");
    let (stores, loads) = ws.iter().fold((0, 0), |(s, l), &w| match a64_mem_imm(w) {
        Some((29 | 31, true, _)) => (s + 1, l),
        Some((29 | 31, false, _)) => (s, l + 1),
        _ => (s, l),
    });
    m.expect((stores, loads) == (1, 2), || {
        format!("aarch64 vol: {stores} stores, {loads} loads: {ws:08x?}")
    });
    let insns = x64(VOL, "vol");
    let fr = x64_frame_reg(&insns);
    let frame = |i: &&X64Insn| x64_in_frame(i, fr);
    let stores = insns.iter().filter(|i| x64_is_store(i) && frame(i)).count();
    let loads = insns
        .iter()
        .filter(|i| !x64_is_store(i) && frame(i))
        .count();
    m.expect((stores, loads) == (1, 2), || {
        format!("x86-64 vol: {stores} stores, {loads} loads: {insns:x?}")
    });

    // Both accesses reach the realigned region off sp, neither off x29.
    let ws = a64(OVER, "over");
    let region = ws
        .iter()
        .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, _, _)| rn == 31))
        .count();
    let fp_addr = |w: u32| {
        matches!(w & 0xFF80_0000, 0x9100_0000 | 0xD100_0000) && (w >> 5) & 31 == 29 && w & 31 != 31
    };
    m.expect(region == 2 && !ws.iter().any(|&w| fp_addr(w)), || {
        format!("aarch64 over: {region} accesses off sp: {ws:08x?}")
    });
    m.finish();
}

/// `(rd, rn)` of a 64-bit `add` / `sub` (immediate), either shift.
fn a64_add_sub_imm(w: u32) -> Option<(u32, u32)> {
    matches!(w & 0xFF80_0000, 0x9100_0000 | 0xD100_0000).then_some((w & 31, (w >> 5) & 31))
}

/// Loads and stores at an immediate offset from a register built off `base`
/// by the instruction ahead of them, and those whose register took two. An
/// access off sp follows the frame allocation, not an address build.
fn a64_built_accesses(ws: &[u32], base: u32) -> (usize, usize) {
    let mut built = (0, 0);
    for i in 1..ws.len() {
        let Some((rn, _, _)) = a64_mem_imm(ws[i]).filter(|&(rn, _, _)| rn != 31) else {
            continue;
        };
        match a64_add_sub_imm(ws[i - 1]) {
            Some((rd, src)) if rd == rn && src == base => built.0 += 1,
            Some((rd, src))
                if rd == rn
                    && src == rn
                    && i >= 2
                    && a64_add_sub_imm(ws[i - 2]) == Some((rn, base)) =>
            {
                built.1 += 1
            }
            _ => {}
        }
    }
    built
}

/// Twelve volatile accesses to locals the layout places past a 4 KiB array,
/// more than 4 KiB below fp -- written as a volatile object, it keeps
/// storage of its own ahead of them; `moving` also calls alloca, and
/// `switched` moves sp to another stack, as a coroutine launch does.
const FAR_SLOTS: &str = "void use(void *);\n\
    long fixed(long n) {\n\
        volatile char pad[4096];\n\
        pad[0] = 1;\n\
        volatile long v = n; volatile int w = (int)n; volatile double d = (double)n;\n\
        use((void *)pad);\n\
        v += 3; w += 5; d *= 2.0;\n\
        return v + w + (long)d;\n\
    }\n\
    long moving(long n) {\n\
        volatile char pad[4096];\n\
        pad[0] = 1;\n\
        volatile long v = n; volatile int w = (int)n; volatile double d = (double)n;\n\
        use((void *)pad); use(__builtin_alloca(n));\n\
        v += 3; w += 5; d *= 2.0;\n\
        return v + w + (long)d;\n\
    }\n\
    long switched(long n, void *top) {\n\
        volatile char pad[4096];\n\
        pad[0] = 1;\n\
        volatile long v = n; volatile int w = (int)n; volatile double d = (double)n;\n\
        use((void *)pad);\n\
        __asm__ volatile(\"mov sp, %0\" : : \"r\"(top));\n\
        v += 3; w += 5; d *= 2.0;\n\
        return v + w + (long)d;\n\
    }\n";

/// An inlined helper's object and the caller's zero-initialized one escape
/// on paths that do not meet, so the frame holds one copy of 33 cells.
#[cfg(feature = "optimizer")]
#[test]
fn objects_escaping_on_disjoint_paths_share_storage() {
    const SRC: &str = "struct st { unsigned long long v[32]; unsigned sr, cr; };\n\
        int fetch(void *dst, const void *src, unsigned long n);\n\
        void load(const struct st *s);\n\
        static int helper(const void *u) {\n\
            struct st s;\n\
            int err = fetch(&s, u, sizeof s);\n\
            if (!err) load(&s);\n\
            return err;\n\
        }\n\
        int restore(const void *u, int wide) {\n\
            struct st fp = {0};\n\
            if (!wide) return helper(u);\n\
            if (fetch(&fp, u, sizeof fp)) return -14;\n\
            load(&fp);\n\
            return 0;\n\
        }\n";
    let dump = ssa_dump(SRC, "restore", true);
    let locals: i64 = dump
        .lines()
        .next()
        .and_then(|l| l.split("locals=").nth(1))
        .and_then(|s| s.trim().parse().ok())
        .expect("the function header");
    assert!(locals < 2 * 33, "{locals} cells: {dump}");
}

/// A struct an inlined helper returns through the out-pointer, its body
/// ending in a lifetime marker, is built in the caller's object.
#[cfg(feature = "optimizer")]
#[test]
fn an_out_pointer_return_ending_in_a_marker_is_built_in_place() {
    const SRC: &str = "typedef struct { double a, b, c; } d3;\n\
        void take(d3 *p);\n\
        static d3 mk(double a, double b, double c) { d3 r; r.a = a; r.b = b; r.c = c; return r; }\n\
        void make(double x) { d3 d = mk(x, x + 1, x + 2); take(&d); }\n";
    let dump = ssa_dump(SRC, "make", true);
    assert!(!dump.contains("LoadLocal"), "{dump}");
}

/// A helper stays out of line until IPSCCP evaluates the call guarding its
/// large arm; the inline run after IPSCCP splices it, and the caller's local
/// whose address the helper took is promoted, leaving no frame access.
#[cfg(feature = "optimizer")]
#[test]
fn a_local_passed_to_a_helper_inlined_after_ipsccp_is_promoted() {
    let arm: String = (0..32).map(|i| format!("heavy(k + {i});")).collect();
    let src = format!(
        "void heavy(int);\n\
         __attribute__((noinline)) static int tri(int n) {{\n\
             int s = 0;\n\
             for (int i = 1; i <= n; i++) s += i;\n\
             return s;\n\
         }}\n\
         static void bump(int *p) {{\n\
             int k = tri(10);\n\
             if (k != 55) {{ {arm} }}\n\
             heavy(0);\n\
             *p += k;\n\
         }}\n\
         int f(int a) {{ int x = a; bump(&x); return x; }}\n\
         int g(int a) {{ int y = a; bump(&y); return y * 3; }}\n"
    );
    let dump = ssa_dump(&src, "f", true);
    assert!(dump.contains("Call {"), "{dump}");
    assert!(
        !dump.contains("LoadLocal") && !dump.contains("StoreLocal"),
        "{dump}"
    );
}

/// A local far below fp is one load or store off sp where sp stays where
/// the prologue left it; with alloca or an asm sp move the base register
/// captured after the prologue (`mov x19, sp`) addresses it the same way,
/// where the fp form would build the 4 KiB multiple first.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_far_local_is_addressed_off_the_fixed_sp() {
    let mut m = Misses::default();
    let ws = a64(FAR_SLOTS, "fixed");
    let off_sp = ws
        .iter()
        .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, _, _)| rn == 31))
        .count();
    let built = [29, 31].map(|base| a64_built_accesses(&ws, base));
    m.expect(off_sp >= 12 && built == [(0, 0); 2], || {
        format!("aarch64 fixed: {off_sp} accesses off sp, built {built:?}: {ws:08x?}")
    });
    for name in ["moving", "switched"] {
        let ws = a64(FAR_SLOTS, name);
        let off_x19 = ws
            .iter()
            .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, _, _)| rn == 19))
            .count();
        let built = a64_built_accesses(&ws, 29);
        m.expect(off_x19 >= 12 && built == (0, 0), || {
            format!("aarch64 {name}: {off_x19} accesses off x19, built {built:?}: {ws:08x?}")
        });
    }
    m.finish();
}

/// `mov x19, sp`: the locals base capture.
const A64_MOV_X19_SP: u32 = 0x9100_03F3;

/// The `moving` shape of [`FAR_SLOTS`] around an inline asm statement that
/// writes x19: a clobber, a register variable bound to it, an `asm goto`
/// clobber.
const FAR_SLOTS_X19_ASM: &str = "void use(void *);\n\
    long clobbered(long n) {\n\
        volatile char pad[4096];\n\
        pad[0] = 1;\n\
        volatile long v = n; volatile int w = (int)n; volatile double d = (double)n;\n\
        use((void *)pad); use(__builtin_alloca(n));\n\
        __asm__ volatile(\"mov x19, #0\" ::: \"x19\");\n\
        v += 3; w += 5; d *= 2.0;\n\
        return v + w + (long)d;\n\
    }\n\
    long bound(long n, long k) {\n\
        volatile char pad[4096];\n\
        pad[0] = 1;\n\
        volatile long v = n; volatile int w = (int)n; volatile double d = (double)n;\n\
        use((void *)pad); use(__builtin_alloca(n));\n\
        register long r __asm__(\"x19\") = k;\n\
        __asm__ volatile(\"add %0, %0, #1\" : \"+r\"(r));\n\
        v += r; w += 5; d *= 2.0;\n\
        return v + w + (long)d;\n\
    }\n\
    long jumped(long n, int take) {\n\
        volatile char pad[4096];\n\
        pad[0] = 1;\n\
        volatile long v = n; volatile int w = (int)n; volatile double d = (double)n;\n\
        use((void *)pad); use(__builtin_alloca(n));\n\
        __asm__ goto(\"mov x19, #0\\n\\tcbnz %w0, %l[out]\" : : \"r\"(take) : \"x19\" : out);\n\
        v += 1;\n\
    out:\n\
        v += 3; w += 5; d *= 2.0;\n\
        return v + w + (long)d;\n\
    }\n";

/// The spill slots of a frame with alloca lie below a 4 KiB local array,
/// past fp's unscaled reach, while the array itself is reached through
/// one address: the slots' reloads are what selects the locals base,
/// which then addresses each of them in one instruction.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_far_spill_slots_select_the_locals_base() {
    const SRC: &str = "void use(void *p, void *q);\n\
        long f(long n) {\n\
            char pad[4096];\n\
            char *q = (char *)__builtin_alloca(n);\n\
            long a0 = n * 3, a1 = n * 5, a2 = n * 7, a3 = n * 11, a4 = n * 13, a5 = n * 17,\n\
                 a6 = n * 19, a7 = n * 23, a8 = n * 29, a9 = n * 31, a10 = n * 37,\n\
                 a11 = n * 41, a12 = n * 43, a13 = n * 47, a14 = n * 53;\n\
            use(pad, q);\n\
            long s = a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9 + a10 + a11 + a12 + a13 + a14;\n\
            use(pad, q);\n\
            s += a0 * a1 + a2 * a3 + a4 * a5 + a6 * a7 + a8 * a9 + a10 * a11 + a12 * a13 + a14;\n\
            return s + pad[0] + q[0];\n\
        }\n";
    let ws = a64(SRC, "f");
    let off_x19 = ws
        .iter()
        .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, _, _)| rn == 19))
        .count();
    let built = a64_built_accesses(&ws, 29);
    assert!(
        ws.contains(&A64_MOV_X19_SP) && off_x19 >= 12 && built == (0, 0),
        "{off_x19} accesses off x19, built off fp {built:?}: {ws:08x?}"
    );
}

/// `mov sp, x29`, `ldp x29, x30, [sp], #16` and `ret`: the teardown of a
/// frame whose sp moved, taking sp from the frame pointer.
const A64_MOV_SP_FP: u32 = 0x9100_03BF;
const A64_LDP_FP_LR_POST: u32 = 0xA8C1_7BFD;
const A64_RET: u32 = 0xD65F_03C0;

/// Functions whose sp moves at run time: a VLA, an over-aligned automatic
/// object, and a VLA with a value live across a call.
const DYNAMIC_RETURNS: &str = "void use(char *);\n\
    long vla(long n) {\n\
        char a[n];\n\
        if (n > 9) { use(a); return 1; }\n\
        use(a);\n\
        return 2;\n\
    }\n\
    long realigned(void) { _Alignas(64) char b[64]; use(b); return 3; }\n\
    long saves(long n) { char a[n]; long x = n * 3; use(a); return x + a[0]; }\n";

/// A load off sp, single or pair: a callee-saved register's restore, or
/// the frame record's.
fn a64_load_off_sp(w: u32) -> bool {
    let pair = w & 0x3840_0000 == 0x2840_0000;
    let single = a64_mem_imm(w).is_some_and(|(_, store, _)| !store);
    (pair || single) && (w >> 5) & 31 == 31
}

/// A return from a frame whose sp moves at run time takes sp from the frame
/// pointer in its teardown (`mov sp, x29` / `leave`), so sp is
/// re-established at the frame bottom first only for restores that
/// address from it: none where the frame saves no register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn dynamic_frame_resets_sp_only_for_sp_relative_restores() {
    let mut m = Misses::default();
    for name in ["vla", "realigned", "saves"] {
        let saves = name == "saves";
        let ws = a64(DYNAMIC_RETURNS, name);
        let rets: Vec<usize> = (3..ws.len()).filter(|&i| ws[i] == A64_RET).collect();
        // Back over the epilogue's loads off sp and its `mov sp, x29`: what
        // precedes them is the reset `sub sp, x29, #N` exactly when a
        // restore reads off sp.
        let ok = !rets.is_empty()
            && rets.iter().all(|&i| {
                let mut j = i - 1;
                while a64_load_off_sp(ws[j]) || ws[j] == A64_MOV_SP_FP {
                    j -= 1;
                }
                let reset = a64_add_sub_imm(ws[j]).is_some_and(|(rd, rn)| rd == 31 && rn == 29);
                reset == saves
                    && (saves || (ws[i - 1] == A64_LDP_FP_LR_POST && ws[i - 2] == A64_MOV_SP_FP))
            });
        m.expect(ok, || format!("aarch64 {name}: {ws:08x?}"));

        let insns = x64(DYNAMIC_RETURNS, name);
        let rets: Vec<usize> = (2..insns.len()).filter(|&i| insns[i].op == 0xC3).collect();
        // Back over `leave` and the pops: `lea rsp, [rbp - N]` ahead of them
        // exactly when a register is popped.
        let ok = !rets.is_empty()
            && rets.iter().all(|&i| {
                let mut j = i - 1;
                while insns[j].op == 0xC9 || (0x58..=0x5F).contains(&insns[j].op) {
                    j -= 1;
                }
                let lea = insns[j].op == 0x8D && insns[j].regs().0 == 4;
                lea == saves && (saves || insns[i - 1].op == 0xC9)
            });
        m.expect(ok, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// A frame holding the locals base restores its saved registers off x19,
/// x19 itself last, and resets nothing ahead: sp is taken from fp after.
/// The folded shape, whose last restore post-indexes sp, resets sp from
/// x19 first.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_locals_base_frame_restores_off_the_base() {
    const FOLDED: &str = "void use(volatile char *);\n\
        long folded(long n) {\n\
            volatile char pad[300];\n\
            char *q = (char *)__builtin_alloca(n);\n\
            long x = n * 3, y = n * 5;\n\
            pad[0] = 1; pad[1] = 2;\n\
            use(q); use(pad);\n\
            return x * y + pad[0] + pad[1] + q[0];\n\
        }\n";
    const A64_MOV_SP_X19: u32 = 0x9100_027F;
    let ws = a64(FOLDED, "folded");
    let resets: Vec<usize> = (0..ws.len()).filter(|&i| ws[i] == A64_MOV_SP_X19).collect();
    // `ldp x29, x30, [sp, #fold]` right after each reset.
    let folded = ws.contains(&A64_MOV_X19_SP)
        && !resets.is_empty()
        && resets.iter().all(|&i| {
            ws.get(i + 1)
                .is_some_and(|&w| w & 0xFFC0_7FFF == 0xA940_7BFD)
        });
    assert!(folded, "folded: {ws:08x?}");

    let ws = a64(FAR_SLOTS, "moving");
    let rets: Vec<usize> = (3..ws.len()).filter(|&i| ws[i] == A64_RET).collect();
    let off_x19 = |w: u32| {
        let pair = w & 0x3840_0000 == 0x2840_0000;
        let single = a64_mem_imm(w).is_some_and(|(_, store, _)| !store);
        (pair || single) && (w >> 5) & 31 == 19
    };
    let ok = ws.contains(&A64_MOV_X19_SP)
        && !rets.is_empty()
        && rets.iter().all(|&i| {
            let mut j = i - 3;
            while off_x19(ws[j]) {
                j -= 1;
            }
            // `ldr x19, [x19, #off]` last; no sp write ahead of the restores.
            ws[i - 1] == A64_LDP_FP_LR_POST
                && ws[i - 2] == A64_MOV_SP_FP
                && ws[i - 3] & 0xFFC0_03FF == 0xF940_0273
                && a64_add_sub_imm(ws[j]).is_none_or(|(rd, _)| rd != 31)
        });
    assert!(ok, "{ws:08x?}");
}

/// A statement that writes x19 runs its exits -- the store-backs and the
/// register restores, on the fall-through and on each `asm goto` label --
/// after x19 has changed, so a frame holding one takes no locals base:
/// nothing captures sp in x19 and the far locals keep the fp form.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_asm_writing_x19_leaves_the_locals_base_unselected() {
    let mut m = Misses::default();
    for name in ["clobbered", "bound", "jumped"] {
        let ws = a64(FAR_SLOTS_X19_ASM, name);
        let built = a64_built_accesses(&ws, 29);
        m.expect(!ws.contains(&A64_MOV_X19_SP) && built.0 >= 12, || {
            format!("aarch64 {name}: built off fp {built:?}: {ws:08x?}")
        });
    }
    m.finish();
}

/// The lowerings that take x19 as a third scratch -- a modulo whose
/// operands and result all spill, and a cursor `va_arg` whose list
/// pointer and result do -- borrow it where it holds the locals base:
/// `str x19, [sp, #-16]!` before the write, `ldr x19, [sp], #16` after,
/// with no access off x19 in between.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_third_scratch_lowerings_borrow_the_locals_base() {
    const SRC: &str = "#include <stdarg.h>\n\
        long rem(long a, long b, long c, long d, long n) {\n\
            volatile char pad[4096];\n\
            volatile long v = a, w = b;\n\
            pad[0] = 1;\n\
            char *q = __builtin_alloca(n);\n\
            q[0] = 2;\n\
            long r = a % b, s = c % d, t = (a + c) % (b + d);\n\
            v += r; w += s;\n\
            return v + w + t + q[0] + pad[0] - a - b - c - d;\n\
        }\n\
        long walk(long n, ...) {\n\
            volatile char pad[4096];\n\
            volatile long v = n, w = n;\n\
            pad[0] = 1;\n\
            char *q = __builtin_alloca(n);\n\
            q[0] = 2;\n\
            va_list ap;\n\
            va_start(ap, n);\n\
            long s = 0;\n\
            for (long i = 0; i < n; i++) {\n\
                s += i;\n\
                if (__builtin_expect(i == 0, 0)) s += va_arg(ap, long);\n\
            }\n\
            va_end(ap);\n\
            v += s; w += v;\n\
            return v + w + q[0] + pad[0];\n\
        }\n";
    const PUSH_X19: u32 = 0xF81F_0FF3;
    const POP_X19: u32 = 0xF841_07F3;
    let mut m = Misses::default();
    // The cursor `va_arg` is the macOS and Windows model.
    for (target, name) in [
        (Target::LinuxAarch64, "rem"),
        (Target::MacOSAarch64, "walk"),
    ] {
        let ws = function_words(&object_with_pool(SRC, target, (1, 1)), name);
        let mut spans = 0;
        let mut at = 0;
        while let Some(push) = ws[at..].iter().position(|&w| w == PUSH_X19).map(|i| at + i) {
            let Some(pop) = ws[push..]
                .iter()
                .position(|&w| w == POP_X19)
                .map(|i| push + i)
            else {
                break;
            };
            let inner = &ws[push + 1..pop];
            // The borrowed value is defined in x19 (`sdiv x19` / `add x19`).
            let writes = inner
                .iter()
                .any(|&w| w & 31 == 19 && a64_mem_imm(w).is_none());
            let reads_off = inner
                .iter()
                .any(|&w| a64_mem_imm(w).is_some_and(|(rn, _, _)| rn == 19));
            m.expect(writes && !reads_off, || {
                format!("{target:?} {name}: borrow at {push}..{pop}: {ws:08x?}")
            });
            spans += 1;
            at = pop + 1;
        }
        m.expect(ws.contains(&A64_MOV_X19_SP) && spans > 0, || {
            format!("{target:?} {name}: {spans} borrows of the base: {ws:08x?}")
        });
    }
    m.finish();
}

/// An indirect call whose target no register can hold -- the marshal
/// writes x0..x7 and x16 / x17, `-ffixed-` keeps the others -- stores the
/// target in a cell above its nine stack arguments and reloads it into x16
/// for the `blr`, at -O0 and -O. `jit::staged_indirect_call_target_
/// reaches_its_callee` runs the same program.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_indirect_call_without_a_free_register_stages_its_target() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const NAME: &str = "indirect_call_staged_target.c";
    let src = super::load_fixture(NAME);
    let fixed_regs = super::fixture_fixed_regs(NAME, Target::LinuxAarch64);
    let mut m = Misses::default();
    for optimize in [false, true] {
        let program = Compiler::with_options(
            src.clone(),
            Target::LinuxAarch64,
            CompileOptions::default().with_optimize(optimize),
        )
        .compile()
        .expect("compile");
        let level = if optimize {
            NativeOptions::new().with_optimize()
        } else {
            NativeOptions::new()
        };
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            fixed_regs,
            ..level
        };
        let obj = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
        let ws = function_words(&obj, "through");
        // `ldr x16, [sp, #c]` right before `blr x16`, after a store to the same cell.
        let blr = ws.iter().position(|&w| w == 0xD63F_0200);
        let cell = blr
            .and_then(|i| i.checked_sub(1))
            .map(|i| ws[i])
            .filter(|&w| w & 0xFFC0_03FF == 0xF940_03F0)
            .map(|w| (w >> 10) & 0xFFF);
        let staged = cell.is_some_and(|c| {
            c * 8 >= 72
                && ws[..blr.unwrap() - 1]
                    .iter()
                    .any(|&w| w & 0xFFC0_03E0 == 0xF900_03E0 && (w >> 10) & 0xFFF == c)
        });
        m.expect(staged, || {
            let level = if optimize { "-O" } else { "-O0" };
            format!("aarch64 {level}: no staged target: {ws:08x?}")
        });
    }
    m.finish();
}

/// A constant shift whose one reader adds, subtracts or combines it is that
/// reader's shifted-register operand: the pieces of a bit-field straddling
/// a packed unit combine in one `orr .., lsl #16`, and `a - (b >> 3)`,
/// `a ^ (b >> 7)` and `a + b * 8` take one instruction each. A shift read
/// twice stays a shift.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_single_use_shift_is_its_readers_operand() {
    const SRC: &str = "#pragma pack(push, 1)\n\
        struct T3 { int f:22; };\n\
        #pragma pack(pop)\n\
        int read_t3(struct T3 *p) { return p->f; }\n\
        long long sub_shr(long long a, long long b) { return a - (b >> 3); }\n\
        unsigned long long xor_lsr(unsigned long long a, unsigned long long b) {\n\
            return a ^ (b >> 7);\n\
        }\n\
        long long add_scaled(long long a, long long b) { return a + b * 8; }\n\
        unsigned long long two_uses(unsigned long long a, unsigned long long b) {\n\
            unsigned long long s = b << 4;\n\
            return (a | s) + s;\n\
        }\n";
    // The 64-bit shifted-register form of `base`: shift type (LSL 0, LSR 1,
    // ASR 2) at [23:22], amount at [15:10].
    let shifted = |w: u32, base: u32, kind: u32, amount: u32| {
        w & 0xFF20_0000 == base && (w >> 22) & 3 == kind && (w >> 10) & 0x3f == amount
    };
    let mut m = Misses::default();
    let ws = a64(SRC, "read_t3");
    m.expect(ws.iter().any(|&w| shifted(w, 0xAA00_0000, 0, 16)), || {
        format!("read_t3: no orr .., lsl #16: {ws:08x?}")
    });
    for (name, base, kind, amount) in [
        ("sub_shr", 0xCB00_0000, 2, 3),
        ("xor_lsr", 0xCA00_0000, 1, 7),
        ("add_scaled", 0x8B00_0000, 0, 3),
    ] {
        let ws = a64(SRC, name);
        m.expect(ws.len() == 2 && shifted(ws[0], base, kind, amount), || {
            format!("{name}: not one shifted-register instruction: {ws:08x?}")
        });
    }
    let ws = a64(SRC, "two_uses");
    let lsl4 = |w: u32| w & 0xFFC0_0000 == 0xD340_0000 && (w >> 16) & 0x3f == 60;
    m.expect(ws.iter().any(|&w| lsl4(w)), || {
        format!("two_uses: the shared shift is not computed once: {ws:08x?}")
    });
    m.finish();
}

/// A left shift can use a word destination when its sole reader masks to
/// 32 bits. A right shift still needs the high half of its input.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_shifted_word_results_clear_the_high_half_in_place() {
    const SRC: &str = "typedef unsigned long long T;\n\
        T ax(T x,T y) { return (unsigned)(x ^ (y << 6)); }\n\
        T aa(T x,T y) { return (unsigned)(x + (y << 31)); }\n\
        T asub(T x,T y) { return (unsigned)(x - (y << 1)); }\n\
        T ao(T x,T y) { return (unsigned)(x | (y << 20)); }\n\
        T an(T x,T y) { return (unsigned)(x & (y << 17)); }\n\
        T right(T x,T y) { return (unsigned)(x ^ (y >> 6)); }\n\
        T wide(T x,T y) { return x ^ (y << 6); }\n\
        T large(T x,T y) { return (unsigned)(x ^ (y << 33)); }\n";
    for (name, base, amount, len) in [
        ("ax", 0x4a00_0000, 6, 2),
        ("aa", 0x0b00_0000, 31, 2),
        ("asub", 0x4b00_0000, 1, 2),
        ("ao", 0x2a00_0000, 20, 2),
        ("an", 0x0a00_0000, 17, 2),
        ("right", 0xca40_0000, 6, 3),
        ("wide", 0xca00_0000, 6, 2),
        ("large", 0xca00_0000, 33, 3),
    ] {
        let ws = a64(SRC, name);
        assert_eq!(ws.len(), len, "{name}: {ws:08x?}");
        assert_eq!(
            ws[0] & 0xffe0_fc00,
            base | (amount << 10),
            "{name}: {ws:08x?}"
        );
    }
}

/// Only a disjoint low field can replace the zero bits of the shifted
/// input. The load and store keep the pointer live across the join.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_only_disjoint_word_fields_use_bfxil() {
    const SRC: &str = "unsigned join(unsigned *p) {\n\
        unsigned v = ((p[0] & 0xfffffffeu) << 18) ^ (p[1] >> 13);\n\
        p[0] = v; return v + p[2]; }\n\
        unsigned overlap(unsigned *p) {\n\
        unsigned v = ((p[0] & 0xfffffffeu) << 18) ^ (p[1] >> 12);\n\
        p[0] = v; return v + p[2]; }\n";
    let ws = a64(SRC, "join");
    // BFM Wd, Wn, #13, #31 is BFXIL Wd, Wn, #13, #19.
    assert!(
        ws.iter().any(|w| w & 0xffff_fc00 == 0x330d_7c00),
        "{ws:08x?}"
    );
    let ws = a64(SRC, "overlap");
    assert!(
        !ws.iter().any(|w| w & 0xffc0_0000 == 0x3300_0000),
        "{ws:08x?}"
    );
}

/// A shift whose one reader combines it with an immediate the emit builds
/// into a register is that reader's shifted operand over the built
/// immediate; an immediate the instruction encodes keeps the shift.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_shift_beside_a_built_immediate_is_its_readers_operand() {
    const SRC: &str = "unsigned long orimm(unsigned long x) { return (x << 32) | 0x181c; }\n\
        unsigned long addimm(unsigned long x) { return (x << 3) + 0x123456789; }\n\
        unsigned long keep(unsigned long x) { return (x << 32) | 0xff; }\n";
    // The 64-bit shifted-register form of `base`, LSL by `amount`.
    let lsl = |w: u32, base: u32, amount: u32| {
        w & 0xFFE0_0000 == base && (w >> 22) & 3 == 0 && (w >> 10) & 0x3f == amount
    };
    let mut m = Misses::default();
    for (name, base, amount) in [("orimm", 0xAA00_0000, 32), ("addimm", 0x8B00_0000, 3)] {
        let ws = a64(SRC, name);
        let at = ws.len().saturating_sub(2);
        m.expect(lsl(ws[at], base, amount) && ws[..at].iter().all(|&w| w & 0x1F80_0000 == 0x1280_0000), || {
            format!("{name}: not the built immediate and one shifted-register instruction: {ws:08x?}")
        });
    }
    let ws = a64(SRC, "keep");
    let lsl32 = |w: u32| w & 0xFFC0_0000 == 0xD340_0000 && (w >> 16) & 0x3f == 32;
    m.expect(ws.iter().any(|&w| lsl32(w)), || {
        format!("keep: the encodable immediate lost its shift: {ws:08x?}")
    });
    m.finish();
}

/// A fused shift keeps what the shift and its reader allowed apart: the
/// return ahead of the frame when the entry computes one (`g`), returns
/// one (`h`) or tests one (`k`); the compare's flags for a branch across
/// one (`f`); and the `sxtw` of a sign-narrowing shift pair around one
/// (`sx`). The test ahead of the frame shifts in place on either side of
/// a commutative op, also for a shift read twice that stays unfused (`q`).
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_fused_shift_keeps_the_early_return_the_flags_and_sxtw() {
    const SRC: &str = "extern long foo(long);\n\
        long g(long *p, long a, long b) {\n\
            long t = a + (b << 3);\n\
            if (p == 0) return 0;\n\
            long r = 0;\n\
            for (int i = 0; i < 10; i++) r += foo(p[i] + t);\n\
            return r;\n\
        }\n\
        long h(long *p, long a, long b) {\n\
            if (p == 0) return a + (b << 3);\n\
            long r = 0;\n\
            for (int i = 0; i < 10; i++) r += foo(p[i]);\n\
            return r;\n\
        }\n\
        long k(long a, long b, long *p) {\n\
            long t = a ^ (b >> 3);\n\
            if (t == 0) return 0;\n\
            return foo(t) + foo(p[0]);\n\
        }\n\
        long f(long a, long b, long x, long y, long *p) {\n\
            int c = a < b;\n\
            long t = x + (y << 3);\n\
            if (c) return t + p[1];\n\
            return p[0] - t;\n\
        }\n\
        long g1, g2;\n\
        void sx(long x, long a, long b) {\n\
            long t = (long)((unsigned long)x << 32);\n\
            long u = a + (b << 3);\n\
            long v = t >> 32;\n\
            g1 = v;\n\
            g2 = u;\n\
        }\n\
        long q(long a, long b, long *p) {\n\
            long s = b << 3;\n\
            if (s + a == 0) return s;\n\
            return foo(s) + foo(p[0]);\n\
        }\n";
    // ADD or EOR (shifted register), 64-bit, as `(base, shift type, amount)`.
    let shifted = |w: u32, base: u32, kind: u32, amount: u32| {
        w & 0xFF20_0000 == base && (w >> 22) & 3 == kind && (w >> 10) & 0x3f == amount
    };
    let mut m = Misses::default();
    for name in ["g", "h", "k", "q"] {
        let ws = a64(SRC, name);
        m.expect(a64_early_return(&ws).is_some(), || {
            format!("{name}: no bare return ahead of the frame: {ws:08x?}")
        });
    }
    let ws = a64(SRC, "h");
    let ret = a64_early_return(&ws).unwrap_or_default();
    m.expect(ret.iter().any(|&w| shifted(w, 0x8B00_0000, 0, 3)), || {
        format!("h: the early return is not one `add .., lsl #3`: {ws:08x?}")
    });
    for (name, base, kind) in [("k", 0xCA00_0000, 2), ("q", 0x8B00_0000, 0)] {
        let ws = a64(SRC, name);
        m.expect(shifted(ws[0], base, kind, 3), || {
            format!("{name}: the entry test does not shift in place: {ws:08x?}")
        });
    }
    let ws = a64(SRC, "f");
    m.expect(!ws.iter().any(|&w| a64_is_cset(w)), || {
        format!("f: the compare's flags are materialized: {ws:08x?}")
    });
    let ws = a64(SRC, "sx");
    m.expect(ws.iter().any(|&w| a64_is_sxtw(w)), || {
        format!("sx: the shift pair is no sxtw: {ws:08x?}")
    });
    m.finish();
}

/// The return ahead of the frame computes in temporaries outside the
/// `-ffixed-` set: with x9 or rax reserved the entry test takes the next
/// temporary and still precedes the frame, and with all of x9..x15
/// reserved the AArch64 function builds its frame first.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn early_return_temporaries_skip_reserved_registers() {
    const SRC: &str = "extern long foo(long);\n\
        long k(long a, long b, long *p) {\n\
            long t = a ^ (b >> 3);\n\
            if (t == 0) return 0;\n\
            return foo(t) + foo(p[0]);\n\
        }\n";
    let mut m = Misses::default();
    let a64_k =
        |names: &[&str]| function_words(&object_fixed(SRC, Target::LinuxAarch64, names), "k");
    let ws = a64_k(&[]);
    m.expect(a64_early_return(&ws).is_some() && ws[0] & 31 == 9, || {
        format!("aarch64: the test is not in x9 ahead of the frame: {ws:08x?}")
    });
    let ws = a64_k(&["x9"]);
    m.expect(a64_early_return(&ws).is_some() && ws[0] & 31 == 10, || {
        format!("aarch64 -ffixed-x9: the test is not in x10 ahead of the frame: {ws:08x?}")
    });
    let ws = a64_k(&["x9", "x10", "x11", "x12", "x13", "x14", "x15"]);
    m.expect(a64_early_return(&ws).is_none(), || {
        format!("aarch64 -ffixed-x9..x15: a test ahead of the frame: {ws:08x?}")
    });
    // The early test: the instructions ahead of the first `jcc`.
    let x64_test = |names: &[&str]| {
        let insns = x64_insns(&function_bytes(
            &object_fixed(SRC, Target::LinuxX64, names),
            "k",
        ));
        let g = insns.iter().position(X64Insn::is_jcc).unwrap_or(0);
        insns[..g].to_vec()
    };
    let names_rax = |i: &X64Insn| i.reg_form() && (i.regs().0 == 0 || i.regs().1 == 0);
    let plain = x64_test(&[]);
    m.expect(plain.iter().any(names_rax), || {
        format!("x86-64: the test does not use rax: {plain:x?}")
    });
    let fixed = x64_test(&["rax"]);
    m.expect(!fixed.is_empty() && !fixed.iter().any(names_rax), || {
        format!("x86-64 -ffixed-rax: the test uses rax: {fixed:x?}")
    });
    m.finish();
}

/// A bit-field read is one SBFX / UBFX after its load: signed at bit 0 and
/// above it, unsigned above bit 0, in the first and the second word. So
/// are the shift pairs and the masked shift that extract a field from a
/// register.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_bit_field_extract_is_one_instruction() {
    const SRC: &str = "struct S { int a : 22; unsigned b : 7; int c : 3;\n\
            long long d : 40; unsigned long long e : 20; };\n\
        long get_a(struct S *s) { return s->a; }\n\
        long get_b(struct S *s) { return s->b; }\n\
        long get_c(struct S *s) { return s->c; }\n\
        long long get_d(struct S *s) { return s->d; }\n\
        unsigned long long get_e(struct S *s) { return s->e; }\n\
        long field(long x) { return (x << 20) >> 40; }\n\
        unsigned long ufield(unsigned long x) { return (x << 20) >> 40; }\n\
        unsigned long masked(unsigned long x) { return (x >> 7) & 0x3ff; }\n";
    // 64-bit SBFM / UBFM with immr = lsb and imms = lsb + width - 1.
    let bfx = |w: u32, signed: bool, lsb: u32, width: u32| {
        let base = if signed { 0x9340_0000 } else { 0xD340_0000 };
        w & 0xFFC0_0000 == base && (w >> 16) & 63 == lsb && (w >> 10) & 63 == lsb + width - 1
    };
    let mut m = Misses::default();
    for (name, len, signed, lsb, width) in [
        ("get_a", 3, true, 0, 22),
        ("get_b", 3, false, 22, 7),
        ("get_c", 3, true, 29, 3),
        ("get_d", 3, true, 0, 40),
        ("get_e", 3, false, 40, 20),
        ("field", 2, true, 20, 24),
        ("ufield", 2, false, 20, 24),
        ("masked", 2, false, 7, 10),
    ] {
        let ws = a64(SRC, name);
        m.expect(
            ws.len() == len && bfx(ws[len - 2], signed, lsb, width),
            || format!("{name}: not one {signed} extract #{lsb}, #{width}: {ws:08x?}"),
        );
    }
    m.finish();
}

/// A multiply-add contracted into `madd` keeps what the multiply and the
/// add allowed apart: the return ahead of the frame when the entry
/// computes one (`gm`), the compare's flags for a branch across one
/// (`fm`), and the `sxtw` of a sign-narrowing shift pair around one
/// (`sxm`).
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_multiply_add_keeps_the_early_return_the_flags_and_sxtw() {
    const SRC: &str = "extern long foo(long);\n\
        long gm(long *p, long a, long b, long c) {\n\
            long t = a * b + c;\n\
            if (p == 0) return 0;\n\
            long r = 0;\n\
            for (int i = 0; i < 10; i++) r += foo(p[i] + t);\n\
            return r;\n\
        }\n\
        long fm(long a, long b, long x, long y, long *p) {\n\
            int c = a < b;\n\
            long t = x * y + a;\n\
            if (c) return t + p[1];\n\
            return p[0] - t;\n\
        }\n\
        long g1, g2;\n\
        void sxm(long x, long a, long b, long c) {\n\
            long t = (long)((unsigned long)x << 32);\n\
            long u = a * b + c;\n\
            long v = t >> 32;\n\
            g1 = v;\n\
            g2 = u;\n\
        }\n";
    // 64-bit MADD.
    let madd = |w: u32| w & 0xFFE0_8000 == 0x9B00_0000;
    let mut m = Misses::default();
    for name in ["gm", "fm", "sxm"] {
        let ws = a64(SRC, name);
        m.expect(ws.iter().any(|&w| madd(w)), || {
            format!("{name}: no madd: {ws:08x?}")
        });
    }
    let ws = a64(SRC, "gm");
    m.expect(a64_early_return(&ws).is_some(), || {
        format!("gm: no bare return ahead of the frame: {ws:08x?}")
    });
    let ws = a64(SRC, "fm");
    m.expect(!ws.iter().any(|&w| a64_is_cset(w)), || {
        format!("fm: the compare's flags are materialized: {ws:08x?}")
    });
    let ws = a64(SRC, "sxm");
    m.expect(ws.iter().any(|&w| a64_is_sxtw(w)), || {
        format!("sxm: the shift pair is no sxtw: {ws:08x?}")
    });
    m.finish();
}

/// A field of a local struct whose address escapes is one `ldr` / `str`
/// off the frame base, not an access through a built address.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_frame_object_access_at_a_displacement_is_one_instruction() {
    const SRC: &str = "struct Pair { long a, b, c, d; };\n\
        void use_(struct Pair *);\n\
        long fields(long n) {\n\
            struct Pair p = {n, n + 1, n + 2, n + 3};\n\
            use_(&p);\n\
            p.a += 1; p.b += 2; p.c += 3; p.d += 4;\n\
            use_(&p);\n\
            return p.a + p.b + p.c + p.d;\n\
        }\n";
    let mut m = Misses::default();
    let dump = ssa_dump_for(SRC, "fields", Target::LinuxAarch64, true);
    m.expect(dump.contains("disp=8") && dump.contains("disp=24"), || {
        format!("aarch64: the field accesses carry their displacement: {dump}")
    });
    let ws = a64(SRC, "fields");
    // Four loads and four stores off fp or sp; none through a built address.
    let off_frame = ws
        .iter()
        .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, _, _)| matches!(rn, 19 | 29 | 31)))
        .count();
    let built = [29, 31].map(|base| a64_built_accesses(&ws, base));
    m.expect(off_frame >= 8 && built == [(0, 0); 2], || {
        format!("aarch64: {off_frame} accesses off a frame base, built {built:?}: {ws:08x?}")
    });
    m.finish();
}

/// Four values live across a call made after an asm statement moves sp; with
/// the integer bank capped to two registers they spill. `set_sp`, whose asm
/// takes no operand to stage, is a full leaf: it has no frame and keeps sp
/// where the asm leaves it.
const SP_SWITCH: &str = "long mix(long);\n\
    #if defined(__x86_64__)\n\
    #define SET_SP(p) __asm__ volatile(\"mov %0, %%rsp\" : : \"r\"(p) : \"memory\")\n\
    #define SET_SP_ARG0 __asm__ volatile(\"mov %%rdi, %%rsp\")\n\
    #else\n\
    #define SET_SP(p) __asm__ volatile(\"mov sp, %0\" : : \"r\"(p) : \"memory\")\n\
    #define SET_SP_ARG0 __asm__ volatile(\"mov sp, x0\")\n\
    #endif\n\
    long switched(long s, void *top) {\n\
        long a = s + 1, b = s * 3, c = s ^ 5, d = s * s;\n\
        SET_SP(top);\n\
        long m = mix(s);\n\
        return a + 2 * b + 3 * c + 4 * d + m;\n\
    }\n\
    void set_sp(void *p) { (void)p; SET_SP_ARG0; }\n";

/// After an asm statement moves sp, the spill slots are reached through the
/// frame pointer and the epilogue re-establishes sp from it.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn spills_after_an_asm_sp_move_are_addressed_off_the_frame_pointer() {
    let mut m = Misses::default();
    let obj = object_with_pool(SP_SWITCH, Target::LinuxAarch64, (2, 2));
    let ws = function_words(&obj, "switched");
    let moved = ws
        .iter()
        .position(|&w| matches!(a64_add_sub_imm(w), Some((31, rn)) if rn != 31 && rn != 29));
    let restored = ws
        .iter()
        .rposition(|&w| a64_add_sub_imm(w) == Some((31, 29)));
    let off = |body: &[u32], base: u32| {
        body.iter()
            .filter(|&&w| a64_mem_imm(w).is_some_and(|(rn, _, _)| rn == base))
            .count()
    };
    // `(off sp, off x29)` between the move and the restore; none without both.
    let counts = match (moved, restored) {
        (Some(a), Some(b)) if a < b => Some((off(&ws[a + 1..b], 31), off(&ws[a + 1..b], 29))),
        _ => None,
    };
    m.expect(matches!(counts, Some((0, fp)) if fp > 0), || {
        format!("aarch64: accesses after the move {counts:?}: {ws:08x?}")
    });
    let ws = function_words(&object_at(SP_SWITCH, Target::LinuxAarch64, true), "set_sp");
    m.expect(!a64_has_frame_record(&ws), || {
        format!("aarch64 set_sp: {ws:08x?}")
    });

    let obj = object_with_pool(SP_SWITCH, Target::LinuxX64, (2, 2));
    let insns = x64_insns(&function_bytes(&obj, "switched"));
    const RSP: u8 = 4;
    let moved = insns.iter().position(|i| {
        i.reg_form() && ((i.op == 0x89 && i.regs().1 == RSP) || (i.op == 0x8B && i.regs().0 == RSP))
    });
    let restored = insns
        .iter()
        .rposition(|i| i.op == 0x8D && i.regs().0 == RSP && i.mem_base() == Some(RBP));
    let off =
        |body: &[X64Insn], base: u8| body.iter().filter(|i| i.mem_base() == Some(base)).count();
    let counts = match (moved, restored) {
        (Some(a), Some(b)) if a < b => {
            Some((off(&insns[a + 1..b], RSP), off(&insns[a + 1..b], RBP)))
        }
        _ => None,
    };
    m.expect(matches!(counts, Some((0, fp)) if fp > 0), || {
        format!("x86-64: accesses after the move {counts:?}: {insns:x?}")
    });
    let insns = x64_at(SP_SWITCH, "set_sp", true);
    m.expect(!x64_has_frame_record(&insns), || {
        format!("x86-64 set_sp: {insns:x?}")
    });
    m.finish();
}

/// `fmov <Dd>, <Xn>` / `fmov <Sd>, <Wn>`: the general-to-vector transfers.
fn a64_fmov_x_to_d(w: u32) -> bool {
    matches!(w & 0xFFFE_0000, 0x9E67_0000 | 0x1E27_0000)
}

/// `mov <Xd>, #0` in either of the forms the emit builds a zero with.
fn a64_builds_zero(w: u32) -> bool {
    // `movz Rd, #0` and `orr Rd, xzr, #0`-style `mov Rd, #imm`.
    (w & 0x7F80_0000 == 0x5280_0000 && (w >> 5) & 0xFFFF == 0)
        || (w & 0x7F80_0000 == 0x1280_0000 && (w >> 5) & 0xFFFF == 0)
}

/// Stores of a zero at every integer width and at `double`, beside a
/// non-zero constant the same shape has to keep in a register.
const ZEROS: &str = "struct s { long a; int b; short c; char d; };\n\
    void zero(struct s *p) { p->a = 0; p->b = 0; p->c = 0; p->d = 0; }\n\
    void zerod(double *p) { *p = 0.0; }\n\
    void one(long *p) { *p = 1; }\n";

/// A `double` store whose value the allocator put in the general bank: an
/// integer reader of the same constant keeps it out of the FP file.
const GPR_FP_STORE: &str = "long via_gpr(double *p, long n) { *p = 0.0; return n ? 0 : 1; }\n";

/// A store of zero writes the zero register: no constant is built, and
/// every width has a form that reads xzr / wzr.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_store_of_zero_reads_the_zero_register() {
    let mut m = Misses::default();
    for name in ["zero", "zerod"] {
        let ws = a64(ZEROS, name);
        let stores: Vec<u32> = ws
            .iter()
            .filter(|&&w| a64_mem_imm(w).is_some_and(|(_, st, _)| st))
            .map(|&w| w & 31)
            .collect();
        m.expect(
            stores.len() == if name == "zero" { 4 } else { 1 }
                && stores.iter().all(|&rt| rt == 31)
                && !ws.iter().any(|&w| a64_builds_zero(w)),
            || format!("aarch64 {name}: the zero is built in a register: {ws:08x?}"),
        );
    }
    // A constant with no register-free form still takes one.
    let ws = a64(ZEROS, "one");
    m.expect(
        ws.iter()
            .any(|&w| a64_mem_imm(w).is_some_and(|(_, st, _)| st) && w & 31 != 31),
        || format!("aarch64 one: a non-zero constant reads xzr: {ws:08x?}"),
    );
    // x86-64 writes any constant from the instruction and is unchanged.
    let insns = x64(ZEROS, "zero");
    m.expect(
        insns
            .iter()
            .filter(|i| matches!(i.op, 0xC6 | 0xC7) && i.mem_base().is_some())
            .count()
            == 4,
        || format!("x86-64 zero: not four immediate stores: {insns:x?}"),
    );
    m.finish();
}

/// An FP-typed store of a value the allocator placed in the general bank
/// issues from it: `str x` writes the bits `fmov` into a V register and
/// `str d` would.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a_floating_store_of_a_general_register_value_stays_in_the_bank() {
    let mut m = Misses::default();
    let ws = a64(GPR_FP_STORE, "via_gpr");
    m.expect(
        !ws.iter().any(|&w| a64_fmov_x_to_d(w))
            && ws
                .iter()
                .any(|&w| a64_mem_imm(w).is_some_and(|(_, st, fp)| st && !fp)),
        || format!("aarch64 via_gpr: the value crosses banks: {ws:08x?}"),
    );
    // A constant every reader takes in an FP register stays there, and a
    // `double` narrowed to `float` needs the FP file for the conversion.
    const FP: &str = "void setd(double *p) { *p = 3.5; }\n\
        void narrow(float *p, double d) { *p = (float)d; }\n";
    for name in ["setd", "narrow"] {
        let ws = a64(FP, name);
        m.expect(
            ws.iter()
                .any(|&w| a64_mem_imm(w).is_some_and(|(_, st, fp)| st && fp)),
            || format!("aarch64 {name}: no floating store: {ws:08x?}"),
        );
    }
    m.finish();
}

/// `ldp` / `stp` of two general registers off a register other than sp, in
/// the signed-offset or the post-indexed form: a copy's pair, not a frame's.
fn a64_copy_pair(w: u32) -> Option<bool> {
    let load = match w & 0xFFC0_0000 {
        0xA940_0000 | 0xA8C0_0000 => true,
        0xA900_0000 | 0xA880_0000 => false,
        _ => return None,
    };
    ((w >> 5) & 31 != 31).then_some(load)
}

/// `str <Xt>, [sp, #imm]!`: a register saved around a lowering.
fn a64_single_save(w: u32) -> bool {
    w & 0xFFE0_0C00 == 0xF800_0C00 && (w >> 5) & 31 == 31
}

const COPIES: &str = "typedef struct { long v; long tag; } Value;\n\
    void push_value(Value **psp, const Value *src) { Value *sp = *psp; *sp = *src; *psp = sp + 1; }\n\
    long arr(int k) { long a[4] = {1,2,3,4}; a[k & 1] = k; return a[k & 3]; }\n\
    struct big { char x[1000]; };\n\
    void copy_big(struct big *d, const struct big *s) { *d = *s; }\n";

/// An aggregate copy takes its temporaries among the registers free at its
/// site and moves 16 bytes per access: no save around it, one pair
/// (aarch64) or one `movups` (x86-64) per 16 bytes written in place, and
/// past the inline bound a loop of one such access.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn aggregate_copy_saves_nothing_and_moves_sixteen_bytes() {
    let mut m = Misses::default();
    for (name, accesses, looped, frame) in [
        ("push_value", 1, false, false),
        ("arr", 2, false, true),
        ("copy_big", 1, true, false),
    ] {
        let ws = a64(COPIES, name);
        m.expect(!ws.iter().any(|&w| a64_single_save(w)), || {
            format!("aarch64 {name}: a save around the copy: {ws:08x?}")
        });
        let (loads, stores) =
            ws.iter()
                .filter_map(|&w| a64_copy_pair(w))
                .fold(
                    (0, 0),
                    |(l, s), load| if load { (l + 1, s) } else { (l, s + 1) },
                );
        m.expect(loads == accesses && stores == accesses, || {
            format!("aarch64 {name}: {loads} ldp and {stores} stp, not {accesses}: {ws:08x?}")
        });
        m.expect(
            a64_in_loop(&ws, |w| a64_copy_pair(w).is_some()) == looped,
            || format!("aarch64 {name}: the pairs and the loop: {ws:08x?}"),
        );
        let insns = x64(COPIES, name);
        let pushes = insns.iter().filter(|i| x64_is_save(i)).count();
        // The pops of callee-saved registers and rbp; the pad's is r11.
        let pops = (insns.iter())
            .filter(|i| matches!(i.op, 0x58..=0x5F) && !(i.op == 0x5B && i.rex & 1 == 1))
            .count();
        let frame_pops = usize::from(frame && x64_frame_reg(&insns) == RBP);
        m.expect(pushes == 0 && pops == frame_pops, || {
            format!("x86-64 {name}: {pushes} pushes and {pops} pops: {insns:x?}")
        });
        let loads = insns.iter().filter(|i| i.op == 0x0F10).count();
        let stores = insns.iter().filter(|i| i.op == 0x0F11).count();
        m.expect(loads == accesses && stores == accesses, || {
            format!("x86-64 {name}: {loads} movups loads and {stores} stores, not {accesses}: {insns:x?}")
        });
        m.expect(x64_in_loop(&insns, |i| i.op == 0x0F10) == looped, || {
            format!("x86-64 {name}: the moves and the loop: {insns:x?}")
        });
    }
    m.finish();
}

const REGISTER_AGGREGATES: &str = "struct P { long a, b; };\n\
    struct P by_value(struct P v) { v.a += 1; return v; }\n\
    struct P make_pair(long a, long b) { struct P p; p.a = a; p.b = b; return p; }\n\
    struct P swap(struct P v) { struct P r; r.a = v.b; r.b = v.a; return r; }\n\
    struct Q { int a, b; };\n\
    struct Q swapq(struct Q v) { struct Q r; r.a = v.b; r.b = v.a; return r; }\n";

/// A register-passed aggregate whose address never escapes stays in
/// registers through the body: no frame, no memory access, the pair
/// moving straight through. `by_value` is an add and a return, `make_pair`
/// hands its arguments on, `swap` exchanges the pair through the scratch
/// register, and two `int`s in one register are shifted, not stored.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn register_aggregate_keeps_no_frame_object() {
    let mut m = Misses::default();
    let ret = 0xD65F_03C0;
    let expect_a64 = |m: &mut Misses, name: &str, want: &[u32]| {
        let ws = a64(REGISTER_AGGREGATES, name);
        m.expect(ws == want, || format!("aarch64 {name}: {ws:08x?}"));
    };
    // add x0, x0, #1; ret
    expect_a64(&mut m, "by_value", &[0x9100_0400, ret]);
    expect_a64(&mut m, "make_pair", &[ret]);
    // Three register moves break the cycle, then ret.
    let ws = a64(REGISTER_AGGREGATES, "swap");
    let is_mov = |w: u32| w & 0xFFE0_FFE0 == 0xAA00_03E0;
    m.expect(
        ws.len() == 4 && ws[..3].iter().all(|&w| is_mov(w)) && ws[3] == ret,
        || format!("aarch64 swap: {ws:08x?}"),
    );
    for name in ["by_value", "make_pair", "swap", "swapq"] {
        let ws = a64(REGISTER_AGGREGATES, name);
        m.expect(
            !a64_has_frame_record(&ws) && !ws.iter().any(|&w| a64_mem_imm(w).is_some()),
            || format!("aarch64 {name}: a frame or a memory access: {ws:08x?}"),
        );
        let insns = x64(REGISTER_AGGREGATES, name);
        // `lea` computes an address without a memory access.
        let touches_memory = |i: &X64Insn| i.op != 0x8D && i.modrm.is_some() && !i.reg_form();
        m.expect(
            !insns
                .iter()
                .any(|i| matches!(i.op, 0x50..=0x57) || touches_memory(i)),
            || format!("x86-64 {name}: a push or a memory operand: {insns:x?}"),
        );
    }
    // lea rax, [rdi + 1]; mov rdx, rsi; ret, in either order.
    let insns = x64(REGISTER_AGGREGATES, "by_value");
    m.expect(
        insns.len() == 3
            && insns
                .iter()
                .any(|i| i.op == 0x8D && i.regs() == (0, 7) && i.disp == 1)
            && insns.iter().any(|i| i.op == 0x89 && i.regs() == (6, 2)),
        || format!("x86-64 by_value: {insns:x?}"),
    );
    // mov rax, rdi; mov rdx, rsi; ret
    let insns = x64(REGISTER_AGGREGATES, "make_pair");
    m.expect(
        insns.len() == 3
            && insns.iter().any(|i| i.op == 0x89 && i.regs() == (7, 0))
            && insns.iter().any(|i| i.op == 0x89 && i.regs() == (6, 2)),
        || format!("x86-64 make_pair: {insns:x?}"),
    );
    m.finish();
}

const PARTS_ACROSS_CALL: &str = "struct P { long a, b; };\n\
    long g(long);\n\
    struct P across(long x) { struct P r = {7, 8}; g(x); return r; }\n";

/// The constant parts of a return in registers are set again after a call
/// (`ssa::remat`) straight into the return registers their hints name, so
/// no callee-saved register holds them across it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn constant_parts_are_set_again_after_a_call() {
    let mut m = Misses::default();
    let ws = a64(PARTS_ACROSS_CALL, "across");
    let after_bl = ws
        .iter()
        .position(|&w| w & 0xFC00_0000 == 0x9400_0000)
        .map_or(&[][..], |i| &ws[i + 1..]);
    // mov x0, #7; mov x1, #8
    m.expect(
        after_bl.contains(&0xD280_00E0) && after_bl.contains(&0xD280_0101),
        || format!("aarch64 across: the parts are not set after the call: {ws:08x?}"),
    );
    let pair_saves = ws
        .iter()
        .filter(|&&w| matches!(w & 0xFFC0_0000, 0xA980_0000 | 0xA900_0000) && (w >> 5) & 31 == 31)
        .count();
    m.expect(pair_saves == 1, || {
        format!("aarch64 across: {pair_saves} pair saves, not the frame record: {ws:08x?}")
    });
    let insns = x64(PARTS_ACROSS_CALL, "across");
    let after_call = insns
        .iter()
        .position(|i| i.op == 0xE8)
        .map_or(&[][..], |i| &insns[i + 1..]);
    // mov eax, 7; mov edx, 8
    m.expect(
        after_call.iter().any(|i| i.op == 0xB8 && i.imm == 7)
            && after_call.iter().any(|i| i.op == 0xBA && i.imm == 8),
        || format!("x86-64 across: the parts are not set after the call: {insns:x?}"),
    );
    let pushes = insns.iter().filter(|i| x64_is_save(i)).count();
    m.expect(pushes == 0, || {
        format!("x86-64 across: {pushes} saves: {insns:x?}")
    });
    m.finish();
}

const CALL_RESULTS: &str = "struct S { long a, b, c, d; };\n\
    struct P { long a, b; };\n\
    struct S make(int);\n\
    struct P makep(int);\n\
    long use(struct S *);\n\
    struct S *gp;\n\
    void from_call(struct S *a) { *a = make(1); }\n\
    void from_callp(struct P *a) { *a = makep(1); }\n\
    long init_fresh(void) { struct S s = make(1); return use(&s); }\n\
    long assign_local(void) { struct S s; s = make(1); return use(&s); }\n\
    long escaped(void) { struct S s = make(0); gp = &s; s = make(1); return use(&s); }\n";

/// An aggregate a call returns lands in its destination. Through a hidden
/// result pointer the callee builds a fresh object, or a local whose
/// address has not escaped, in place -- the pointer it takes (x8, rdi)
/// is the address later passed on, and nothing is copied -- while a
/// destination behind a pointer, or one whose address escaped before the
/// call, keeps the temporary and its copy. A result in registers is
/// stored through the destination pointer with no temporary.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn call_results_land_in_their_destination() {
    let mut m = Misses::default();
    // `ldp x16, x17` / `movups`: the copy out of a temporary.
    let a64_copies = |ws: &[u32]| ws.iter().any(|&w| w & 0xFFC0_7FE0 == 0xA940_4400);
    let x64_copies = |insns: &[X64Insn]| insns.iter().any(|i| i.op == 0x0F10);
    for (name, copies) in [
        ("from_call", true),
        ("init_fresh", false),
        ("assign_local", false),
        ("from_callp", false),
    ] {
        let ws = a64(CALL_RESULTS, name);
        m.expect(a64_copies(&ws) == copies, || {
            format!("aarch64 {name}: copy {copies} expected: {ws:08x?}")
        });
        let insns = x64(CALL_RESULTS, name);
        m.expect(x64_copies(&insns) == copies, || {
            format!("x86-64 {name}: copy {copies} expected: {insns:x?}")
        });
    }
    // `escaped` copies the second result only.
    let ws = a64(CALL_RESULTS, "escaped");
    let pairs = ws
        .iter()
        .filter(|&&w| w & 0xFFC0_7FE0 == 0xA940_4400)
        .count();
    m.expect(pairs == 2, || {
        format!("aarch64 escaped: {pairs} ldp: {ws:08x?}")
    });
    // In place: the frame address set into x8 is the one passed to `use`.
    for name in ["init_fresh", "assign_local"] {
        let ws = a64(CALL_RESULTS, name);
        let frame_off = |rd: u32| {
            ws.iter()
                .find(|&&w| {
                    w & 0xFF80_03FF == 0xD100_03A0 | rd || w & 0xFF80_03FF == 0x9100_03E0 | rd
                })
                .map(|&w| (w >> 22 & 1, (w >> 10) & 0xFFF))
        };
        m.expect(
            frame_off(8).is_some() && frame_off(8) == frame_off(0),
            || format!("aarch64 {name}: x8 is not the object passed on: {ws:08x?}"),
        );
        let insns = x64(CALL_RESULTS, name);
        let rdi_lea: Vec<i64> = insns
            .iter()
            .filter(|i| i.op == 0x8D && i.regs().0 == 7)
            .map(|i| i.disp)
            .collect();
        m.expect(rdi_lea.len() == 2 && rdi_lea[0] == rdi_lea[1], || {
            format!("x86-64 {name}: rdi is not the object passed on: {insns:x?}")
        });
    }
    // In registers: the result registers stored through the pointer.
    let ws = a64(CALL_RESULTS, "from_callp");
    let stores_reg = |rt: u32| {
        ws.iter().any(|&w| {
            (w & 0xFFC0_001F == 0xF900_0000 | rt) || (w & 0xFFC0_001F == 0xA900_0000 | rt)
        })
    };
    m.expect(
        stores_reg(0) && (stores_reg(1) || ws.iter().any(|&w| w & 0xFFC0_7C1F == 0xA900_0400)),
        || format!("aarch64 from_callp: x0 / x1 not stored: {ws:08x?}"),
    );
    let insns = x64(CALL_RESULTS, "from_callp");
    let stores = |r: u8| {
        insns
            .iter()
            .any(|i| i.op == 0x89 && !i.reg_form() && i.regs().0 == r)
    };
    m.expect(stores(0) && stores(2), || {
        format!("x86-64 from_callp: rax / rdx not stored: {insns:x?}")
    });
    m.finish();
}

const LEAF_ATOMICS: &str = "long add(long *p) { return __atomic_fetch_add(p, 1, __ATOMIC_SEQ_CST); }\n\
    long acq(long *p) { return __atomic_load_n(p, __ATOMIC_ACQUIRE); }\n\
    int cas(long *p, long e, long d) {\n\
        return __atomic_compare_exchange_n(p, &e, d, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);\n\
    }\n";

/// A leaf atomic is its one instruction, with no register saved and no
/// stack access: on aarch64 `mov x1, #1; ldaddal x1, x0, [x0]; ret`,
/// `ldapr x0, [x0]; ret`, and a `casal` on a copy of the comparand; on
/// x86-64 `movl $1, %eax; lock xaddq %rax, (%rdi); retq`, one `movq`, and
/// one `lock cmpxchgq` on a copy of the comparand in rax.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn leaf_atomics_are_one_instruction() {
    let mut m = Misses::default();
    let add = a64(LEAF_ATOMICS, "add");
    m.expect(
        add.len() == 3 && add[1] & 0xFFE0_FC00 == 0xF8E0_0000,
        || format!("aarch64 add: not mov / ldaddal / ret: {add:08x?}"),
    );
    let acq = a64(LEAF_ATOMICS, "acq");
    m.expect(
        acq.len() == 2 && acq[0] & 0xFFFF_FC00 == 0xF8BF_C000,
        || format!("aarch64 acq: not ldapr / ret: {acq:08x?}"),
    );
    // mov, casal, cmp, cset, ret: no save and no stack access.
    let cas = a64(LEAF_ATOMICS, "cas");
    m.expect(
        cas.len() == 5 && cas[1] & 0xFFE0_FC00 == 0xC8E0_FC00,
        || format!("aarch64 cas: not mov / casal / cmp / cset / ret: {cas:08x?}"),
    );
    let bytes = |name: &str| function_bytes(&object_at(LEAF_ATOMICS, Target::LinuxX64, true), name);
    let locked = |code: &[u8], i: &X64Insn| code[i.at] == 0xF0;
    let add = bytes("add");
    let insns = x64_insns(&add);
    m.expect(
        insns.len() == 3
            && insns[0].op == 0xB8
            && insns[0].imm == 1
            && insns[1].op == 0x0FC1
            && locked(&add, &insns[1])
            && insns[2].op == 0xC3,
        || format!("x86-64 add: not movl $1 / lock xaddq / retq: {insns:x?}"),
    );
    let acq = x64(LEAF_ATOMICS, "acq");
    m.expect(acq.len() == 2 && acq[0].op == 0x8B, || {
        format!("x86-64 acq: not movq / retq: {acq:x?}")
    });
    let cas = bytes("cas");
    let insns = x64_insns(&cas);
    let stack = insns
        .iter()
        .any(|i| matches!(i.op, 0x50..=0x5F) || i.mem_base() == Some(4));
    m.expect(
        insns.iter().any(|i| i.op == 0x0FB1 && locked(&cas, i)) && !stack && insns.len() <= 6,
        || format!("x86-64 cas: not one lock cmpxchgq off the stack: {insns:x?}"),
    );
    m.finish();
}

/// An access to a static object at a constant offset takes its address as a
/// `disp32(%rip)` operand (ModRM mod=00 r/m=101), with no `lea` ahead of it:
/// loads of each width, stores of a register and of an immediate, float
/// accesses, a zero test that branches, and, at `-O` where the member
/// offset folds into the access, struct members.
#[cfg(badc_x86_64)]
#[test]
fn static_object_access_is_rip_relative() {
    let src = "long q; int w; short h; signed char b; double d; float f;\n\
               struct { int a; long c; } s;\n\
               long lq(void) { return q + w + h + b; }\n\
               void st(long v) { q = v; w = (int)v; }\n\
               void imm(void) { q = -1; w = 0x12345678; h = -2; b = 7; }\n\
               int zt(void) { if (b) return 3; return 4; }\n\
               double fp(void) { f = (float)d; d = 2.5; return d + f; }\n\
               long mem(void) { s.a = 1; return s.c + s.a; }";
    let rip = |i: &X64Insn| i.op != 0x8D && i.modrm.is_some_and(|m| m & 0xC7 == 0x05);
    for &optimize in super::optimization_levels() {
        let members = if optimize { &["mem"][..] } else { &[] };
        for &name in ["lq", "st", "imm", "zt", "fp"].iter().chain(members) {
            let insns = x64_at(src, name, optimize);
            assert!(
                insns.iter().any(rip) && !insns.iter().any(|i| i.op == 0x8D),
                "{name} (optimize {optimize}): {insns:x?}"
            );
        }
    }
}

/// The small code model leaves room for a displacement below 2^24 beside
/// the address of a symbol (x86-64 psABI 3.5.1), relative to the program
/// counter as in 32 bits of its own. For a larger one the address is in a
/// register.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_displacement_beside_a_symbol_has_a_limit() {
    let src = |k: &str| {
        format!(
            "char g[64];\n\
long load(void) {{ return *(long *)((unsigned long)g + {k}); }}\n\
void store(long x) {{ *(long *)((unsigned long)g + {k}) = x; }}\n\
long at(long i) {{ return *(long *)((unsigned long)g + {k} + i * 8); }}\n"
        )
    };
    let has_no_base = |i: &X64Insn| i.modrm.is_some() && !i.reg_form() && i.mem_base().is_none();
    let plain = ["load", "store"].map(|name| (name, false));
    let optimized = ["load", "store", "at"].map(|name| (name, true));
    for (name, optimize) in plain.into_iter().chain(optimized) {
        let is_beside = |k: &str| {
            let insns = x64_at(&src(k), name, optimize);
            insns.iter().any(|i| i.op != 0x8D && has_no_base(i))
        };
        for near in ["56UL", "0xfffff8UL", "-0x1000000UL"] {
            assert!(is_beside(near), "{name} at {near} (optimize {optimize})");
        }
        for far in ["0x1000000UL", "-0x1000008UL", "0x7ffffff8UL"] {
            assert!(!is_beside(far), "{name} at {far} (optimize {optimize})");
        }
    }
}

/// On aarch64 a static object read or written at its own address takes
/// the `adrp` page alone, the access carrying the low 12 bits: no `add`
/// of the page offset, the `adrp` hoisted out of a loop. A member at a
/// displacement, and an address that escapes, keep the `add`.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn static_object_access_takes_the_page_offset_in_the_access() {
    let src = "long q; int w; char b; double d; float f; struct { int a; long c; } s;\n\
               long lq(void) { return q + w + b; }\n\
               void st(long v) { q = v; w = 0; b = 1; }\n\
               double fp(void) { f = (float)d; return d; }\n\
               long lp(int n) { long t = 0; for (int i = 0; i < n; i++) t += q; return t; }\n\
               long mem(void) { return s.c + s.a; }\n\
               long *esc(void) { return &q; }";
    let adrp = |w: &u32| w & 0x9F00_0000 == 0x9000_0000;
    let page_add = |w: &u32| w & 0xFFC0_0000 == 0x9100_0000 && (w >> 10) & 0xFFF == 0;
    for name in ["lq", "st", "fp", "lp"] {
        let words = a64(src, name);
        assert!(
            words.iter().any(adrp) && !words.iter().any(page_add),
            "{name}: {words:08x?}"
        );
    }
    assert_eq!(a64(src, "lp").iter().filter(|w| adrp(w)).count(), 1);
    for name in ["mem", "esc"] {
        assert!(a64(src, name).iter().any(page_add), "{name}");
    }
}

/// In a loop that writes no memory, the entries of a file-scope table it
/// reads at constant offsets are loaded once, before it: the loop body
/// reads `xs[i]` and nothing else. Each table entry was loaded every
/// iteration.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn table_loads_leave_a_loop_that_writes_nothing() {
    const SRC: &str = "static double coef[3];\n\
double f(const double *xs, int n) {\n\
    double s = 0;\n\
    for (int i = 0; i < n; i++) {\n\
        double x = xs[i];\n\
        s += coef[0] + x * (coef[1] + x * coef[2]);\n\
    }\n\
    return s;\n\
}\n\
void g(double v) { coef[1] = v; }\n";
    let mut m = Misses::default();
    let ws = a64(SRC, "f");
    // Loads and stores: op0 bits 27 and 25 are 1 and 0, bit 22 the load.
    let is_load = |w: u32| w & 0x0A00_0000 == 0x0800_0000 && w & (1 << 22) != 0;
    let spans: Vec<(usize, usize)> = (ws.iter().enumerate())
        .filter_map(|(i, &w)| match a64_branch(w, i) {
            Some((t, _)) if t >= 0 && t as usize <= i => Some((t as usize, i)),
            _ => None,
        })
        .collect();
    let loads = |(a, b): (usize, usize)| ws[a..=b].iter().filter(|&&w| is_load(w)).count();
    m.expect(
        !spans.is_empty() && spans.iter().all(|&s| loads(s) == 1),
        || format!("AArch64: {ws:08x?}"),
    );
    let insns = x64(SRC, "f");
    let reads = insns
        .iter()
        .filter(|b| (b.is_jmp() || b.is_jcc()) && b.target() <= b.at)
        .map(|b| {
            // A multi-byte NOP (`0F 1F /0`) names an address it does not access.
            (insns.iter())
                .filter(|i| i.at >= b.target() && i.at <= b.at)
                .filter(|i| i.modrm.is_some() && !i.reg_form() && i.op != 0x0F1F)
                .count()
        })
        .collect::<Vec<_>>();
    m.expect(!reads.is_empty() && reads.iter().all(|&n| n == 1), || {
        format!("x86-64: {insns:x?}")
    });
    m.finish();
}

/// x86-64: a floating load of the unit's data, addressed off rip, whose one
/// reader is the next floating add, subtract, multiply, divide or fused
/// multiply-add is that op's `disp32(%rip)` operand, as a load through a
/// pointer is. In `sum` the loop reads fifteen of the polynomial's sixteen
/// coefficients in its multiply-adds and the frame holds none of them;
/// `lin` and `sq` read every constant in the op that uses it.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_static_floating_load_is_its_readers_rip_operand() {
    const SRC: &str = "static double c[16];\n\
static float g[2];\n\
void set(int k, double v) { c[k] = v; g[k & 1] = (float)v; }\n\
static double h(double x) {\n\
    return c[0] + x * (c[1] + x * (c[2] + x * (c[3] + x * (c[4] + x * (c[5] + x * (c[6]\n\
        + x * (c[7] + x * (c[8] + x * (c[9] + x * (c[10] + x * (c[11] + x * (c[12]\n\
        + x * (c[13] + x * (c[14] + x * c[15]))))))))))))));\n\
}\n\
double sum(const double *xs, int n) {\n\
    double s = 0;\n\
    for (int i = 0; i < n; i++) s += h(xs[i]);\n\
    return s;\n\
}\n\
double lin(double x) { return ((x + c[1]) * x - c[2]) / c[3]; }\n\
float sq(float x) { return x * g[0] / g[1]; }\n";
    let mut m = Misses::default();
    let rip = |i: &X64Insn| i.modrm.is_some_and(|m| m & 0xC7 == 0x05);
    let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5));
    // The VEX scalar arithmetic (0F 58..5E) and FMA (0F 38 99..BF) rows.
    let arith = |i: &X64Insn| i.vex && matches!(i.op, 0x0F58..=0x0F5E | 0x3899..=0x38BF);
    let scalar = scalar_object(SRC, Target::LinuxX64, (usize::MAX, usize::MAX));
    let insns = x64_insns(&function_bytes(&scalar, "sum"));
    let back = insns.iter().find(|b| b.is_jcc() && b.target() <= b.at);
    let in_loop = |i: &&X64Insn| back.is_some_and(|b| i.at >= b.target() && i.at <= b.at);
    let fma_in_loop = insns.iter().filter(in_loop).filter(|i| arith(i)).count();
    let folded = insns
        .iter()
        .filter(in_loop)
        .filter(|i| rip(i) && arith(i))
        .count();
    let rip_in_loop = insns.iter().filter(in_loop).filter(|i| rip(i)).count();
    // LICM holds the coefficients the FP bank fits before the loop; every
    // remaining coefficient of the 15 multiply-adds folds into its FMA off
    // rip (leaving at most the one leading load outside FMA), with no frame.
    m.expect(
        fma_in_loop == 15 && folded >= 5 && rip_in_loop <= folded + 1 && !insns.iter().any(frame),
        || format!("x86-64 sum: {insns:x?}"),
    );
    for (name, ops) in [("lin", 3), ("sq", 2)] {
        let insns = x64(SRC, name);
        let folded = insns.iter().filter(|i| rip(i) && arith(i)).count();
        m.expect(
            folded == ops && insns.iter().filter(|i| rip(i)).count() == ops,
            || format!("x86-64 {name}: {insns:x?}"),
        );
    }
    m.finish();
}

/// `tests/perf/horner.c`, its clock read in place of `bench_clock.h`.
fn horner_perf_source() -> String {
    include_str!("../../../tests/perf/horner.c").replace(
        "#include \"bench_clock.h\"",
        "#include <time.h>\n\
static double bench_ms(void) {\n\
    struct timespec now;\n\
    clock_gettime(CLOCK_MONOTONIC, &now);\n\
    return (double)now.tv_sec * 1000.0 + (double)now.tv_nsec / 1000000.0;\n\
}",
    )
}

/// The loads LICM moves out of a loop stay as many as the bank holds: the
/// rest are read from the table where the loop uses them, with no frame
/// slot. The polynomial loops of `tests/perf/horner.c` hold sixteen
/// coefficients; on x86-64 the Horner loop keeps most in registers and
/// reads the others in its multiply-adds, and the Estrin loop, whose copies
/// would crowd out its own values, keeps its loads. Over a 24-register
/// floating bank on AArch64 neither loop stores or reloads a value. Each
/// loop reread the slots its spilled copies took, every iteration.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn moved_loads_past_the_bank_are_read_where_they_are_used() {
    let src = horner_perf_source();
    let mut m = Misses::default();
    let whole = (usize::MAX, usize::MAX);
    let insns = x64_insns(&function_bytes(
        &scalar_object(&src, Target::LinuxX64, whole),
        "main",
    ));
    let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5));
    let fma = |i: &X64Insn| i.vex && matches!(i.op, 0x3899..=0x38BF);
    let inner: Vec<&[X64Insn]> = (insns.iter().enumerate())
        .filter(|(_, b)| b.is_jcc() && b.target() <= b.at)
        .filter_map(|(k, b)| {
            let top = insns.iter().position(|i| i.at == b.target())?;
            let body = &insns[top..=k];
            (body.iter().any(fma) && !body.iter().any(|i| i.op == 0xE8)).then_some(body)
        })
        .collect();
    let held = |body: &[X64Insn]| body.iter().filter(|i| fma(i) && i.reg_form()).count();
    m.expect(
        inner.len() >= 2
            && !inner.iter().any(|body| body.iter().any(frame))
            && inner.iter().any(|body| held(body) >= 8),
        || format!("x86-64 main: {insns:x?}"),
    );
    let ws = function_words(
        &scalar_object(&src, Target::LinuxAarch64, (usize::MAX, 12)),
        "main",
    );
    // FMADD (scalar, double), BL, and a load or store (op0 bits 27 and 25
    // are 1 and 0) off sp or x29.
    let fmadd = |w: u32| w & 0xFFE0_8000 == 0x1F40_0000;
    let bl = |w: u32| w >> 26 == 0b100101;
    let frame = |w: u32| w & 0x0A00_0000 == 0x0800_0000 && matches!((w >> 5) & 31, 29 | 31);
    let loops: Vec<&[u32]> = (ws.iter().enumerate())
        .filter_map(|(i, &w)| match a64_branch(w, i) {
            Some((t, _)) if t >= 0 && t as usize <= i => Some((t as usize, i)),
            _ => None,
        })
        .filter(|&(t, i)| {
            let body = &ws[t..=i];
            let has_inner_back = (t..i)
                .any(|j| matches!(a64_branch(ws[j], j), Some((u, _)) if u >= 0 && u as usize <= j));
            !has_inner_back && body.iter().any(|&w| fmadd(w)) && !body.iter().any(|&w| bl(w))
        })
        .map(|(t, i)| &ws[t..=i])
        .collect();
    m.expect(
        loops.len() >= 2 && !loops.iter().any(|body| body.iter().any(|&w| frame(w))),
        || format!("AArch64 main: {ws:08x?}"),
    );
    m.finish();
}

/// A leaf whose constant indices and multiply-adds fold away is weighed at
/// the size it emits: a degree-15 polynomial helper, 31 instructions once
/// each `c[k]` is a displacement and each product fused, is spliced at its
/// call sites under the default cap, where its arena of index chains and
/// separate multiplies and adds measured over it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_leaf_is_weighed_at_its_folded_size() {
    const SRC: &str = "static double h(const double *c, double x) {\n\
    return c[0] + x * (c[1] + x * (c[2] + x * (c[3] + x * (c[4] + x * (c[5] + x * (c[6]\n\
        + x * (c[7] + x * (c[8] + x * (c[9] + x * (c[10] + x * (c[11] + x * (c[12]\n\
        + x * (c[13] + x * (c[14] + x * c[15]))))))))))))));\n\
}\n\
double f(const double *c, const double *xs, int n) {\n\
    double s = 0;\n\
    for (int i = 0; i < n; i++) s += h(c, xs[i]);\n\
    return s + h(c, 0.5);\n\
}\n";
    let mut m = Misses::default();
    // `bl` is 0b100101 in bits 31..26.
    let ws = a64(SRC, "f");
    m.expect(ws.iter().all(|&w| w >> 26 != 0b100101), || {
        format!("AArch64 f: {ws:08x?}")
    });
    let insns = x64(SRC, "f");
    m.expect(insns.iter().all(|i| i.op != 0xE8), || {
        format!("x86-64 f: {insns:x?}")
    });
    m.finish();
}

/// A named argument System V AMD64 passes in two registers goes as its
/// parts: a constant compound literal reaches its registers as immediates
/// and an object read through a pointer as its two loads, with no frame
/// object staging either.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_two_register_aggregate_argument_goes_as_its_parts() {
    const SRC: &str = "typedef struct { long u, tag; } V;\n\
V callee(void *c, V a, V b);\n\
V caller(void *c, V *p) { return callee(c, p[-1], (V){ 0, 3 }); }\n";
    let insns = x64(SRC, "caller");
    let frame = |i: &X64Insn| {
        i.modrm.is_some_and(|m| {
            let (md, rm) = (m >> 6, m & 7);
            md != 3
                && i.rex & 1 == 0
                && ((rm == 5 && md != 0) || (rm == 4 && i.sib.is_some_and(|s| s & 7 == 4)))
        })
    };
    assert!(
        !insns.iter().any(frame),
        "an argument is staged in the frame: {insns:x?}"
    );
    let three = |i: &&X64Insn| i.imm == 3 && matches!(i.op, 0xb8..=0xbf | 0xc7);
    assert!(
        insns.iter().any(|i| three(&i)),
        "the tag is not an immediate: {insns:x?}"
    );
}

/// A local read back through a cast of its address, `*(T *)&local`, stays
/// in registers: the address is read by that load alone, which reads the
/// slot as a load of the local does, so the slot is promoted like one no
/// address names.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_local_read_through_its_cast_address_stays_in_registers() {
    const SRC: &str = "long long f(const unsigned char *p) {\n\
unsigned long long k = p[0];\n\
if (k >= 0x80) k = (k << 7) ^ p[1];\n\
return *(long long *)&k;\n}\n";
    let insns = x64(SRC, "f");
    // A memory operand based on rbp (`disp(%rbp)`) or rsp (a SIB base of 4).
    let frame = |i: &X64Insn| {
        i.modrm.is_some_and(|m| {
            let (md, rm) = (m >> 6, m & 7);
            md != 3
                && i.rex & 1 == 0
                && ((rm == 5 && md != 0) || (rm == 4 && i.sib.is_some_and(|s| s & 7 == 4)))
        })
    };
    assert!(
        !insns.iter().any(frame),
        "the local is in the frame: {insns:x?}"
    );
}

/// A value saved around the call in a loop, defined ahead of the loop and
/// never redefined, is stored once where it is defined: the call only
/// reloads it. Here more values cross the call than the callee-saved
/// registers hold, so the row, column and box indices are saved around it.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_value_saved_around_a_call_in_a_loop_is_stored_before_the_loop() {
    const SRC: &str = "struct board { unsigned row[9], col[9], box[9]; unsigned char cell[81];\n\
int found; };\n void search(struct board *s, int filled);\n\
void step(struct board *s, int best, int r, int c, int b, unsigned mask, int filled) {\n\
for (unsigned m = mask; m != 0 && s->found < 2; m &= m - 1) {\n\
unsigned bit = m & -m;\n s->cell[best] = (unsigned char)bit;\n\
s->row[r] |= bit;\n s->col[c] |= bit;\n s->box[b] |= bit;\n\
search(s, filled + 1);\n\
s->row[r] &= ~bit;\n s->col[c] &= ~bit;\n s->box[b] &= ~bit;\n }\n}\n";
    let insns = x64(SRC, "step");
    // `mov [rsp + disp], r64`: a SIB byte naming rsp as the base.
    let frame_store = |i: &X64Insn| {
        i.op == 0x89
            && i.modrm.is_some_and(|m| m >> 6 != 3 && m & 7 == 4)
            && i.sib.is_some_and(|s| s & 7 == 4)
            && i.rex & 1 == 0
    };
    assert!(
        insns.iter().any(frame_store),
        "nothing is saved: {insns:x?}"
    );
    assert!(
        !x64_in_loop(&insns, frame_store),
        "a save is stored in the loop: {insns:x?}"
    );
}

/// A spilled indirect-call target that no free register can hold across
/// the argument moves reloads from its own slot after them: no second
/// stack slot to stage it through. Here a variadic call fills every
/// argument register and `al`, and the target spills as it holds a
/// callee-saved register for less than the save and restore would cost.
/// A ChaCha block over a local array: more live words than registers.
const CHACHA_BLOCK: &str = "#define R(a, b) (((a) << (b)) | ((a) >> (32 - (b))))\n\
#define QR(a, b, c, d) (a += b, d ^= a, d = R(d, 16), c += d, b ^= c, b = R(b, 12), \\\n\
    a += b, d ^= a, d = R(d, 8), c += d, b ^= c, b = R(b, 7))\n\
void block(unsigned out[16], const unsigned in[16]) {\n\
    unsigned x[16];\n\
    for (int i = 0; i < 16; ++i) x[i] = in[i];\n\
    for (int i = 0; i < 20; i += 2) {\n\
        QR(x[0], x[4], x[8], x[12]); QR(x[1], x[5], x[9], x[13]);\n\
        QR(x[2], x[6], x[10], x[14]); QR(x[3], x[7], x[11], x[15]);\n\
        QR(x[0], x[5], x[10], x[15]); QR(x[1], x[6], x[11], x[12]);\n\
        QR(x[2], x[7], x[8], x[13]); QR(x[3], x[4], x[9], x[14]);\n\
    }\n\
    for (int i = 0; i < 16; ++i) out[i] = x[i] + in[i];\n\
}\n";

/// An ALU operand spilled by the instruction just before is read from the
/// register the store wrote it from, not back from its slot.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_an_operand_just_spilled_is_read_from_its_register() {
    let insns = x64_at(CHACHA_BLOCK, "block", true);
    // `mov [rsp + disp], r`.
    let spill = |i: &X64Insn| i.op == 0x89 && i.mem_base() == Some(4);
    assert!(insns.iter().any(spill), "no spill: {insns:x?}");
    for w in insns.windows(2) {
        let reread = w[1].op != 0x89 && w[1].mem_base() == Some(4) && w[1].disp == w[0].disp;
        assert!(
            !(spill(&w[0]) && reread),
            "the slot stored at {:#x} is read back: {insns:x?}",
            w[0].at
        );
    }
}

/// With two general registers a result spills through the register that
/// loading the next operation's first operand then overwrites: the
/// just-spilled second operand is read from its slot, never from the
/// overwritten register.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_an_overwritten_spill_register_leaves_the_slot_read() {
    let object = object_with_pool(CHACHA_BLOCK, Target::LinuxX64, (2, 2));
    let insns = x64_insns(&function_bytes(&object, "block"));
    // `mov [rsp + disp], r`; a write of `r`; then an ALU op on `r` with
    // the slot as its memory source, or with `r` as both operands.
    let (mut kept, mut stale) = (0, 0);
    for w in insns.windows(3) {
        let (st, wr, op) = (&w[0], &w[1], &w[2]);
        let r = st.regs().0;
        let writes_r = match wr.op {
            0x8B => wr.regs().0 == r,
            0x89 => wr.reg_form() && wr.regs().1 == r,
            _ => false,
        };
        if !(st.op == 0x89 && st.mem_base() == Some(4) && writes_r) {
            continue;
        }
        let alu_mem = matches!(op.op, 0x03 | 0x2B | 0x23 | 0x0B | 0x33 | 0x3B | 0x0FAF);
        let alu_rr = matches!(op.op, 0x01 | 0x29 | 0x21 | 0x09 | 0x31 | 0x39 | 0x0FAF);
        if alu_mem && op.mem_base() == Some(4) && op.disp == st.disp && op.regs().0 == r {
            kept += 1;
        }
        if alu_rr && op.reg_form() && op.regs() == (r, r) {
            stale += 1;
        }
    }
    assert!(
        kept > 0 && stale == 0,
        "kept {kept}, stale {stale}: {insns:x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_spilled_indirect_call_target_reloads_from_its_slot() {
    const SRC: &str = "typedef int (*vfn)(char *, unsigned long, const char *, ...);\n\
extern void *table[];\n\
int check(char *);\n\
int dispatch(char *buf) {\n\
int n = ((vfn)table[0])(buf, 32, \"%d %s %d\", 4, \"mid\", 9);\n\
if (n != 7) return 1;\n\
if (check(buf)) return 2;\n\
return 0;\n}\n";
    let insns = x64(SRC, "dispatch");
    // `sub rsp, imm`.
    let sub_rsp = |i: &&X64Insn| matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC);
    assert_eq!(
        insns.iter().filter(sub_rsp).count(),
        1,
        "the target is staged through a second slot: {insns:x?}"
    );
}

/// AArch64: a read-write register operand (`+r`, `+w`) binds to its value's
/// register, as an input or output does, with no staging through the frame;
/// a 16-byte `w` input named by an lvalue reads through its address.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_read_write_asm_operands_bind_without_the_frame() {
    const SRC: &str = "typedef float f4 __attribute__((vector_size(16)));\n\
long add(long x, long y) { __asm__(\"add %0, %0, %1\" : \"+r\"(x) : \"r\"(y)); return x; }\n\
f4 fma_v(f4 acc, f4 b, f4 c) {\n\
__asm__(\"fmla %0.4s, %1.4s, %2.4s\" : \"+w\"(acc) : \"w\"(b), \"w\"(c)); return acc; }\n\
void fma_p(f4 *d, const f4 *a, const f4 *b, const f4 *c) { f4 acc = *a;\n\
__asm__(\"fmla %0.4s, %1.4s, %2.4s\" : \"+w\"(acc) : \"w\"(*b), \"w\"(*c)); *d = acc; }\n";
    // `fmla v.4s, v.4s, v.4s`.
    let fmla = |w: u32| w & 0xFFE0_FC00 == 0x4E20_CC00;
    let mut m = Misses::default();
    for (name, len) in [("add", 2), ("fma_v", 2), ("fma_p", 6)] {
        let ws = a64(SRC, name);
        m.expect(ws.len() == len, || format!("{name}: {ws:08x?}"));
        if name != "add" {
            m.expect(ws.iter().any(|&w| fmla(w)), || {
                format!("{name}: no fmla: {ws:08x?}")
            });
        }
    }
    m.finish();
}

/// Integer arithmetic over values the loop does not change is computed
/// once before it: `x * y + 3` here, where the loop keeps only its own
/// multiply-add.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_invariant_arithmetic_is_computed_before_the_loop() {
    const SRC: &str = "long scale(long *a, long n, long x, long y) {\n\
long s = 0; for (long i = 0; i < n; i++) s += a[i] * (x * y + 3); return s; }\n";
    let ws = a64(SRC, "scale");
    // `b.cond` back to the loop head.
    let head = ws.iter().enumerate().find_map(|(i, &w)| {
        let imm = (((w >> 5) & 0x7_FFFF) << 13) as i32 >> 13;
        (w & 0xFF00_0010 == 0x5400_0000 && imm < 0).then(|| (i as i32 + imm) as usize)
    });
    // `mul xd, xn, xm`.
    let mul = ws.iter().position(|&w| w & 0xFFE0_FC00 == 0x9B00_7C00);
    assert!(
        matches!((mul, head), (Some(m), Some(h)) if m < h),
        "the invariant product is in the loop: {ws:08x?}"
    );
}

/// A bit count and a floating negation of a parameter are computed once
/// before the loop that reads them, as the arithmetic they stand for is:
/// `popcnt` / `cnt` and `xorpd` / `fneg` precede the loop head.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn invariant_bit_count_and_fneg_are_computed_before_the_loop() {
    const SRC: &str = "long pop(long *a, long n, unsigned long x) {\n\
long s = 0; for (long i = 0; i < n; i++) s += a[i] * __builtin_popcountl(x); return s; }\n\
double neg(double *a, long n, double x) {\n\
double s = 0; for (long i = 0; i < n; i++) s += a[i] * -x; return s; }\n";
    // x86-64: the target of the backward `jcc`.
    for (name, op) in [("pop", 0x0FB8), ("neg", 0x0F57)] {
        let x = x64(SRC, name);
        let back = x.iter().find(|i| i.is_jcc() && i.imm < 0).expect("loop");
        let head = x.iter().position(|i| i.at == back.target());
        let at = x.iter().rposition(|i| i.op == op);
        assert!(
            matches!((at, head), (Some(a), Some(h)) if a < h),
            "{name}: the invariant operation is in the loop: {x:x?}"
        );
    }
    // AArch64: the target of the backward `b.cond`; `cnt vD.8b` and `fneg dD`.
    for (name, mask, bits) in [
        ("pop", 0xBFFF_FC00, 0x0E20_5800),
        ("neg", 0xFFFF_FC00, 0x1E61_4000),
    ] {
        let ws = a64(SRC, name);
        let head = ws.iter().enumerate().find_map(|(i, &w)| {
            let imm = (((w >> 5) & 0x7_FFFF) << 13) as i32 >> 13;
            (w & 0xFF00_0010 == 0x5400_0000 && imm < 0).then(|| (i as i32 + imm) as usize)
        });
        let at = ws.iter().rposition(|&w| w & mask == bits);
        assert!(
            matches!((at, head), (Some(a), Some(h)) if a < h),
            "{name}: the invariant operation is in the loop: {ws:08x?}"
        );
    }
}

/// The vectorized inner loop's splat constants are invariant in the outer
/// loop too, which calls `sink`. No callee-saved register keeps a 128-bit
/// value under AAPCS64 or a 256-bit one under System V, so set ahead of the
/// outer loop they are stored to the frame and reloaded after each call;
/// they are set ahead of the inner loop instead.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_vector_constant_stays_inside_a_loop_that_makes_a_call() {
    const SRC: &str = "\
void sink(unsigned char *p);
void f(unsigned char *p, int n, int m) {
    for (int i = 0; i < n; i++) {
        sink(p);
        for (int j = 0; j < m; j++)
            p[j] = (p[j] + 16) ^ 1;
    }
}
";
    let a = a64(SRC, "f");
    let q_at_sp = |w: u32| {
        let q = matches!(w & 0xFFC0_0000, 0x3D80_0000 | 0x3DC0_0000)
            || matches!(w & 0xFFE0_0000, 0x3C80_0000 | 0x3CC0_0000)
            || w & 0xFC00_0000 == 0xAC00_0000;
        q && (w >> 5) & 31 == 31
    };
    assert!(!a.iter().any(|&w| q_at_sp(w)), "a64: {a:08x?}");
    let x = x64(SRC, "f");
    let at_rsp = |i: &&X64Insn| {
        i.vex
            && matches!(i.op, 0x0F10 | 0x0F11)
            && i.modrm.is_some_and(|m| m >> 6 != 3 && m & 7 == 4)
            && i.sib.is_some_and(|s| s & 7 == 4)
    };
    assert!(!x.iter().any(|i| at_rsp(&i)), "x64: {x:x?}");
}

/// The step of a loop that counts down to zero sets the flags that its test
/// reads, though the test is at the head of the loop. The entry tests the
/// count itself, and so does a loop that computes something after the step.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_the_step_of_a_countdown_answers_the_test_of_the_loop() {
    const SRC: &str = "unsigned last(const unsigned char *p, unsigned long n) {\n\
    unsigned s = 0;\n\
    while (n != 0) { s = s * 3 + *p++; n--; }\n\
    return s;\n\
}\n\
unsigned narrow(const unsigned char *p, unsigned n) {\n\
    unsigned s = 0;\n\
    while (n != 0) { s = s * 3 + *p++; n--; }\n\
    return s;\n\
}\n\
unsigned first(const unsigned char *p, unsigned long n) {\n\
    unsigned s = 0;\n\
    while (n != 0) { n--; s = (s ^ p[n]) * 3 + 1; }\n\
    return s;\n\
}\n";
    let is_test = |i: &&X64Insn| matches!(i.op, 0x84 | 0x85);
    for (name, in_loop) in [("last", 0), ("narrow", 0), ("first", 1)] {
        let insns = x64(SRC, name);
        let back = insns.iter().find(|i| i.is_jcc() && i.target() < i.at);
        let back = back.unwrap_or_else(|| panic!("{name}: {insns:x?}"));
        let ahead = insns.iter().filter(|i| i.at < back.target());
        let body = (insns.iter()).filter(|i| (back.target()..back.at).contains(&i.at));
        assert_eq!(ahead.filter(is_test).count(), 1, "{name}: {insns:x?}");
        assert_eq!(body.filter(is_test).count(), in_loop, "{name}: {insns:x?}");
    }
}

/// One instruction steps the count and answers the test of the loop: one of
/// the count before the step, whose register the step takes, and one of the
/// sign of the count after it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_step_answers_a_test_of_the_count_before_it_and_of_its_sign() {
    let mut m = Misses::default();
    for (ty, test) in [
        ("int", "n-- > 0"),
        ("int", "n-- >= 1"),
        ("long long", "n-- > 0"),
        ("int", "--n >= 0"),
        ("long long", "--n > -1"),
        ("unsigned", "n--"),
        ("unsigned", "n-- > 0"),
        ("unsigned long long", "n-- >= 1"),
    ] {
        let src = format!(
            "unsigned f(const unsigned char *p, {ty} n) {{ unsigned a = 1, b = 0;\n\
             while ({test}) {{ a += *p++; b += a; }} return a ^ b; }}\n"
        );
        // A load that steps the pointer, two additions, the step, and the branch.
        let ws = a64(&src, "f");
        let length = (0..ws.len())
            .filter_map(|i| Some((i as i64 - a64_branch(ws[i], i).filter(|b| !b.1)?.0) + 1))
            .find(|&n| n > 0);
        m.expect(length == Some(5), || {
            format!("aarch64 {ty} {test}: {ws:08x?}")
        });
        let insns = x64(&src, "f");
        let back = insns.iter().find(|i| i.is_jcc() && i.target() < i.at);
        let length = back.map(|b| {
            let body = |i: &&X64Insn| (b.target()..=b.at).contains(&i.at);
            insns.iter().filter(body).count()
        });
        m.expect(length == Some(6), || {
            format!("x86-64 {ty} {test}: {insns:x?}")
        });
    }
    m.finish();
}

/// The fields of an object become values though there are more of them than
/// registers: the ones that a loop uses are in registers there.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_loop_over_two_of_twenty_fields_reads_no_memory() {
    let fields: Vec<String> = (0..20).map(|k| format!("f{k}")).collect();
    let values: Vec<String> = (0..20).map(|k| format!("p[{k}]")).collect();
    let src = format!(
        "unsigned long mix(const unsigned long *p, long n) {{\n\
    struct {{ unsigned long {}; }} v = {{ {} }};\n\
    while (n-- > 0) {{ v.f0 += v.f1 ^ v.f0 << 3; v.f1 += v.f0 >> 5; }}\n\
    return v.{};\n\
}}\n",
        fields.join(", "),
        values.join(", "),
        fields.join(" ^ v.")
    );
    let insns = x64(&src, "mix");
    let back = insns.iter().find(|i| i.is_jcc() && i.target() < i.at);
    let back = back.expect("a loop");
    let body = (insns.iter()).filter(|i| (back.target()..back.at).contains(&i.at));
    assert!(body.clone().count() < 16);
    for i in body {
        assert!(i.mem_base().is_none() || i.op == 0x8D, "{i:x?}");
    }
}

/// A vector operation takes a general register as its scratch only if it
/// needs one. Where all of them hold values, the loop would store one of
/// these and load it again in each iteration.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_vector_loop_saves_no_general_register() {
    const SRC: &str = "void mul(const double *x, double *y, double *z, int n) {\n\
    for (int i = 0; i < n; i++) {\n\
        double s = 0;\n\
        for (int j = 0; j < n; j++) s += x[j] / ((i + j) * (i + j + 1) / 2 + i + 1);\n\
        y[i] = s;\n\
    }\n\
    for (int i = 0; i < n; i++) {\n\
        double s = 0;\n\
        for (int j = 0; j < n; j++) s += y[j] / ((i + j) * (i + j + 1) / 2 + j + 1);\n\
        z[i] = s;\n\
    }\n\
}\n";
    let insns = x64(SRC, "mul");
    let backs = insns.iter().filter(|i| i.is_jcc() && i.target() < i.at);
    let bodies = backs.map(|b| (insns.iter()).filter(|i| (b.target()..b.at).contains(&i.at)));
    // The innermost loops with a 256-bit conversion of four integers.
    let bodies: Vec<Vec<&X64Insn>> = (bodies.map(Iterator::collect))
        .filter(|b: &Vec<_>| b.iter().any(|i| i.op == 0x0FE6 && i.l256) && b.len() < 40)
        .collect();
    assert_eq!(bodies.len(), 2);
    for i in bodies.iter().flatten() {
        assert_ne!(i.mem_base(), Some(4), "{i:x?}");
    }
}

/// Rows of a 56-byte struct indexed by two counters: row `i`'s position and
/// mass are read once before the inner loop, whose stores reach only the
/// velocity fields of rows `i` and `j`. Row `j`'s position and mass are one
/// load per field in the loop: the stores between the mass's three reads
/// leave it in a register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn fields_a_strided_loop_does_not_store_are_read_before_it() {
    const SRC: &str = "struct body { double x, y, z, vx, vy, vz, mass; };\n\
struct body rows[64];\n\
void pull(void) {\n\
    for (int i = 0; i < 64; i++) {\n\
        struct body *bi = &rows[i];\n\
        for (int j = i + 1; j < 64; j++) {\n\
            struct body *bj = &rows[j];\n\
            double dx = bi->x - bj->x, dy = bi->y - bj->y, dz = bi->z - bj->z;\n\
            bi->vx -= dx * bj->mass;\n\
            bi->vy -= dy * bj->mass;\n\
            bi->vz -= dz * bj->mass;\n\
            bj->vx += dx * bi->mass;\n\
            bj->vy += dy * bi->mass;\n\
            bj->vz += dz * bi->mass;\n\
        }\n\
    }\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        // The full register files, which the plan's measure is taken with.
        let dump = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || ssa_dump_for(SRC, "pull", target, true),
        );
        // The live loads of the block that stores, by displacement.
        let block = (dump.split("  block "))
            .find(|b| b.contains("Store {"))
            .expect("the inner loop");
        let live = |disp: &str| {
            (block.lines())
                .filter(|l| l.contains("Load {") && l.contains(disp) && !l.ends_with("-> -"))
                .count()
        };
        for disp in ["disp=0,", "disp=8,", "disp=16,"] {
            assert_eq!(live(disp), 1, "{target:?} {disp}\n{dump}");
        }
        assert_eq!(live("disp=48,"), 1, "{target:?}\n{dump}");
    }
}

/// On AArch64 a frame object's address and a floating constant a loop
/// reads are set once before it: the `sub xN, x29, #imm` of each local
/// array and the `fmov dN, #4.0` the compare takes, which the loop would
/// otherwise form every iteration.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_frame_addresses_and_float_constants_are_set_before_the_loop() {
    const SRC: &str = "extern void use(int *, int *);\n\
void copy(int n) {\n\
    int a[16], b[16];\n\
    use(a, b);\n\
    for (int i = 0; i < n; i++) a[i & 15] = b[i & 15];\n\
    use(a, b);\n}\n\
int outside(const double *x, const double *y, int n) {\n\
    int c = 0;\n\
    for (int i = 0; i < n; i++) if (x[i] * x[i] + y[i] * y[i] > 4.0) c++;\n\
    return c;\n}\n";
    // The words of the loop that closes with the first backward branch.
    let body = |ws: &[u32]| {
        (ws.iter().enumerate())
            .find_map(|(i, &w)| match a64_branch(w, i) {
                Some((t, _)) if t < i as i64 => Some(ws[t as usize..i].to_vec()),
                _ => None,
            })
            .expect("a loop")
    };
    // `add` / `sub xd, x29, #imm`.
    let frame_addr = |w: u32| matches!(w & 0xFF00_03E0, 0x9100_03A0 | 0xD100_03A0);
    // `fmov dd, #imm`, `fmov sd, #imm`.
    let fmov_imm = |w: u32| w & 0xFF20_1FE0 == 0x1E20_1000;
    let ws = a64(SRC, "copy");
    assert!(!body(&ws).iter().any(|&w| frame_addr(w)), "{ws:08x?}");
    let ws = a64(SRC, "outside");
    assert!(!body(&ws).iter().any(|&w| fmov_imm(w)), "{ws:08x?}");
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_loop_carried_unsigned_is_zero_extended_ahead_of_the_loop() {
    const SRC: &str = "unsigned table[256];\n\
unsigned crc(unsigned crc, const unsigned char *p, unsigned long len) {\n\
    unsigned c = ~crc;\n\
    while (len--) c = table[(c ^ *p++) & 0xff] ^ (c >> 8);\n\
    return ~c;\n\
}\n";
    let mut m = Misses::default();
    // x86-64: no `mov r32, r32` between the back edge's target and it.
    let insns = x64(SRC, "crc");
    let back = insns
        .iter()
        .position(|i| matches!(i.op, 0x70..=0x7F | 0x0F80..=0x0F8F) && i.target() < i.at);
    let body = back.map(|b| {
        let head = insns.iter().position(|i| i.at == insns[b].target());
        &insns[head.unwrap_or(b)..=b]
    });
    let mov32 = |i: &X64Insn| matches!(i.op, 0x89 | 0x8B) && i.reg_form() && i.rex & 8 == 0;
    m.expect(body.is_some_and(|b| !b.iter().any(mov32)), || {
        format!("x86-64: {insns:x?}")
    });
    // AArch64: no `mov wd, wn` in the loop closed by a backward branch.
    let ws = a64(SRC, "crc");
    let back = ws.iter().enumerate().find_map(|(i, &w)| {
        let imm = (((w >> 5) & 0x7_FFFF) << 13) as i32 >> 13;
        let branch = w & 0xFF00_0010 == 0x5400_0000 || w & 0x7E00_0000 == 0x3400_0000;
        (branch && imm < 0).then(|| ((i as i32 + imm) as usize, i))
    });
    let mov32 = |w: &u32| w & 0xFFE0_FFE0 == 0x2A00_03E0;
    m.expect(
        back.is_some_and(|(h, b)| !ws[h..=b].iter().any(mov32)),
        || format!("aarch64: {ws:08x?}"),
    );
    m.finish();
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_pointer_stepped_in_a_loop_is_read_through_its_step() {
    const SRC: &str = "unsigned sum(const unsigned char *p, unsigned long n) {\n\
    unsigned a = 1, b = 0;\n\
    while (n--) { a += *p++; b += a; }\n\
    return a ^ b;\n\
}\n";
    let mut m = Misses::default();
    // x86-64: the byte load reads one below the stepped pointer.
    let insns = x64(SRC, "sum");
    m.expect(insns.iter().any(|i| i.op == 0x0FB6 && i.disp == -1), || {
        format!("x86-64: {insns:x?}")
    });
    // AArch64: one post-indexed `ldrb` performs the load and the step.
    let ws = a64(SRC, "sum");
    m.expect(ws.iter().any(|&w| w & 0xFFFF_FC00 == 0x3840_1400), || {
        format!("aarch64: {ws:08x?}")
    });
    // A zero stored through a stepped pointer: `strh wzr, [xN], #2`.
    const CLEAR: &str = "void clear(unsigned short *p, long n) { while (n--) *p++ = 0; }\n";
    let whole = (usize::MAX, usize::MAX);
    let ws = function_words(&scalar_object(CLEAR, Target::LinuxAarch64, whole), "clear");
    m.expect(ws.iter().any(|&w| w & 0xFFFF_FC1F == 0x7800_241F), || {
        format!("aarch64 clear: {ws:08x?}")
    });
    m.finish();
}

/// A post-indexed access sets no flags, so the branch on a pointer that one
/// steps tests the register.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_pointer_stepped_by_an_access_is_tested_itself() {
    const SRC: &str = "long two(long *p, long k) {\n\
    if (k != 1) return -1;\n\
    long *q = p + 1;\n\
    long n = q[-1];\n\
    if (q) return n + *q;\n\
    return 0;\n\
}\n";
    let ws = a64(SRC, "two");
    // `ldr xN, [xM], #8`, and `cbz` or `cbnz` of xM behind it.
    let step = ws.iter().position(|&w| w & 0xFFFF_FC00 == 0xF840_8400);
    let step = step.unwrap_or_else(|| panic!("no post-indexed load: {ws:08x?}"));
    let base = ws[step] >> 5 & 31;
    assert!(
        matches!(ws[step + 1], w if w & 0xFE00_001F == 0xB400_0000 | base),
        "{ws:08x?}"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_counted_loop_closes_on_its_decrement() {
    const SRC: &str = "unsigned long post(const unsigned char *p, unsigned long n) {\n\
    unsigned long s = 0;\n\
    while (n--) s += *p++;\n\
    return s;\n\
}\n\
unsigned long pre(const unsigned char *p, unsigned long n) {\n\
    unsigned long s = 0;\n\
    do s += *p++; while (--n);\n\
    return s;\n\
}\n";
    let mut m = Misses::default();
    // x86-64: `sub r64, 1` then `jae` (the old count was not zero) or
    // `jne` (the new one is not), with no `cmp` or `test` between.
    for (f, jcc) in [("post", 0x73u16), ("pre", 0x75)] {
        let insns = x64(SRC, f);
        let closes = insns.windows(2).any(|w| {
            w[0].op == 0x83
                && w[0].modrm.is_some_and(|r| r >> 3 & 7 == 5)
                && w[0].imm == 1
                && (w[1].op == jcc || w[1].op == 0x0F10 + jcc)
                && w[1].target() < w[1].at
        });
        m.expect(closes, || format!("x86-64 {f}: {insns:x?}"));
    }
    // AArch64: `subs xN, xN, #1` then `b.hs` or `b.ne` back.
    for (f, cond) in [("post", 2u32), ("pre", 1)] {
        let ws = a64(SRC, f);
        let closes = ws.windows(2).any(|w| {
            w[0] & 0xFFFF_FC00 == 0xF100_0400
                && (w[0] >> 5) & 31 == w[0] & 31
                && w[1] & 0xFF00_001F == 0x5400_0000 | cond
                && (w[1] >> 23) & 1 == 1
        });
        m.expect(closes, || format!("aarch64 {f}: {ws:08x?}"));
    }
    m.finish();
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_cmn_reads_only_the_comparison_width() {
    const SRC: &str = "
        int word(unsigned x) { return x < 0xfffffff7u; }
        int wide(unsigned long long x) { return x < 0xfffffff7u; }
        int limit(unsigned x) { return x == 0xfffff001u; }
        unsigned count(const unsigned *p, unsigned n) {
            unsigned s = 0;
            for (unsigned i = 0; i < n; ++i) s += p[i] == 0xfffffff7u;
            return s;
        }";
    let obj = object_at(SRC, Target::LinuxAarch64, true);
    for (name, k) in [("word", 9), ("limit", 4095), ("count", 9)] {
        let ws = function_words(&obj, name);
        assert!(
            ws.iter()
                .any(|&w| w & 0xFFFF_FC1F == 0x3100_001F | (k << 10)),
            "{name}: missing cmn wN, #{k}: {ws:08x?}"
        );
    }
    let ws = function_words(&obj, "wide");
    assert!(
        ws.iter().any(|&w| w & 0xFFE0_FC1F == 0xEB00_001F),
        "expected cmp xN, xM: {ws:08x?}"
    );
}

/// A 32-bit rotate reads only the low word of its operand, so the
/// truncation of a 64-bit value it rotates needs no zero extension.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_word_rotate_reads_only_the_low_word() {
    const SRC: &str = "
        unsigned load_rot(const unsigned long *p) {
            unsigned x = (unsigned)(p[0] ^ p[1]);
            return (x >> 9) | (x << 23);
        }";
    let ws = a64(SRC, "load_rot");
    // `ror wD, wN, #9` is `extr wD, wN, wN, #9`.
    assert!(
        ws.iter().any(|&w| w & 0xFFE0_FC00 == 0x1380_2400),
        "no ror: {ws:08x?}"
    );
    assert!(
        !ws.iter().any(|&w| a64_is_mask(w)),
        "zero extension kept: {ws:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_compare_with_a_small_negative_is_cmn() {
    const SRC: &str = "int f(long x) { return x == -7 ? 3 : 5; }\n";
    let ws = a64(SRC, "f");
    // `cmn xN, #7` (`adds xzr, xN, #7`), and no constant built for it.
    assert!(
        ws.iter().any(|&w| w & 0xFFFF_FC1F == 0xB100_1C1F),
        "no cmn: {ws:08x?}"
    );
}

/// The immediate of a comparison is 12 bits, shifted left by 12 or not.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_compare_with_a_multiple_of_4096_takes_an_immediate() {
    const SRC: &str = "
        int wide(unsigned long x) { return x < 0x10000 ? 3 : 5; }
        int word(int x) { return x < -0x2000 ? 3 : 5; }
        int most(long x) { return x == 0xfff000 ? 3 : 5; }
        int beyond(long x) { return x == 0x1000000 ? 3 : 5; }
        int between(long x) { return x == 0x1001 ? 3 : 5; }";
    let obj = object_at(SRC, Target::LinuxAarch64, true);
    let compares = |name: &str, form: u32| {
        (function_words(&obj, name).iter()).any(|&w| w & 0xFFFF_FC1F == form)
    };
    assert!(compares("wide", 0xF140_001F | 0x10 << 10));
    assert!(compares("word", 0x3140_001F | 2 << 10));
    assert!(compares("most", 0xF140_001F | 0xFFF << 10));
    for name in ["beyond", "between"] {
        let ws = function_words(&obj, name);
        let from_registers = |&w: &u32| w & 0xFFE0_FC1F == 0xEB00_001F;
        assert!(ws.iter().any(from_registers), "{name}: {ws:08x?}");
    }
}

/// A group opened at a loop step whose jump does not follow it -- the step
/// sets flags another block's branch reads -- pads nothing: only an open
/// the first pass closed pads, so the loop's padding stays what the branch
/// relaxation counted and its backward rel8 jump stays in range under the
/// `-O` default's loop padding.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_left_branch_group_pads_nothing() {
    let src = "int a, c;\n\
               int **b;\n\
               static unsigned short add16(unsigned short x, unsigned short y) { return x + y; }\n\
               void d(void) {\n\
                   int e;\n\
                   a = 0;\n\
                   for (; a < 3; ++a) {\n\
                       int f[4][4] = {5};\n\
                       for (e = 1; e < 9; e = add16(e, 8))\n\
                           ;\n\
                       *b = &f[3][1];\n\
                       if (c)\n\
                           continue;\n\
                   }\n\
               }\n";
    object_at(src, Target::LinuxX64, true);
}

/// cmp, test, add, sub, and, inc and dec, which a `jcc` fuses with.
fn x64_fuses(i: &X64Insn) -> bool {
    let r = i.modrm.map_or(8, |m| (m >> 3) & 7);
    matches!(i.op, 0x00..=0x05 | 0x20..=0x25 | 0x28..=0x2D | 0x38..=0x3D | 0x84 | 0x85)
        || (matches!(i.op, 0x80 | 0x81 | 0x83) && matches!(r, 0 | 4 | 5 | 7))
        || (matches!(i.op, 0xF6 | 0xF7) && r == 0)
        || (matches!(i.op, 0xFE | 0xFF) && r <= 1)
}

/// The direct jumps of a function laid out from `start` that cross or end
/// on a 32-byte boundary, a conditional one with the flag-setting
/// instruction it fuses with ahead of it; each as whether it jumps back.
fn x64_jumps_off_windows(code: &[u8], start: usize) -> Vec<bool> {
    let insns = x64_insns(code);
    let fuses = x64_fuses;
    (insns.iter().enumerate())
        .filter(|(_, i)| i.is_jcc() || i.is_jmp())
        .filter(|&(k, i)| {
            let from = match k.checked_sub(1).map(|p| &insns[p]) {
                Some(p) if i.is_jcc() && fuses(p) => p.at,
                _ => i.at,
            };
            let (lo, end) = (start + from, start + i.at + i.len);
            lo / 32 != (end - 1) / 32 || end % 32 == 0
        })
        .map(|(_, i)| i.target() <= i.at)
        .collect()
}

/// Under `-mbranches-within-32B-boundaries` no local jump, nor a flag-setting
/// instruction with the conditional jump it fuses with, crosses or ends on a
/// 32-byte boundary, and the function starts on one; the same source has such
/// groups under `-mno-` at some entry shift (`-fpatchable-function-entry`),
/// and under `-O` with neither the loops' groups alone keep off the
/// boundaries at every shift. The step of `down` answers its jump, with no
/// comparison in between.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_branch_groups_stay_within_32_byte_windows() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, PatchableEntry,
        emit_native_with_options,
    };
    const SRC: &str = "int match(const unsigned char *a, const unsigned char *b, int n, int lim) {\n\
    int best = 0;\n\
    for (int s = 0; s < n; s++) {\n\
        int k = 0;\n\
        while (k < lim && a[s + k] == b[k]) k++;\n\
        if (k > best) best = k;\n\
        if (best == lim) break;\n\
        if (a[s] == 0) s += 2; else if (a[s] < 16) s++;\n\
    }\n\
    return best;\n\
}\n\
unsigned down(const unsigned char *p, unsigned long n) {\n\
    unsigned a = 1;\n\
    while (n--) a = a * 31 + *p++;\n\
    return a;\n\
}\n";
    let program = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    // Per option and entry shift: the function's start, and the crossing
    // groups and those of them that close a loop (a backward jump).
    let groups = |name: &str, on: Option<bool>, shift: u32| {
        // The frame form is fixed: the premise is a layout with a crossing.
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            branches_within_32b: on,
            omit_frame_pointer: Some(false),
            patchable_function_entry: PatchableEntry {
                nops: shift,
                before: 0,
            },
            ..NativeOptions::new().with_optimize()
        };
        // The full banks, whatever caps the environment sets.
        let obj = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || emit_native_with_options(&program, Target::LinuxX64, opts),
        )
        .expect("emit");
        let start = elf_func_value(&obj, name).expect(name) as usize;
        let crossing = x64_jumps_off_windows(&function_bytes(&obj, name), start);
        (
            start,
            crossing.len(),
            crossing.iter().filter(|&&b| b).count(),
        )
    };
    for name in ["match", "down"] {
        assert!(
            (0..32).any(|shift| groups(name, Some(false), shift).2 > 0),
            "{name}: no jump of a loop crosses a boundary without the option"
        );
        for shift in 0..32 {
            let (start, with, _) = groups(name, Some(true), shift);
            assert_eq!(start % 32, 0, "{name}, shift {shift}");
            assert_eq!(with, 0, "{name}, shift {shift}");
            // Unset under `-O`: the groups inside loops, the back edges among them.
            let (start, _, back) = groups(name, None, shift);
            assert_eq!(start % 32, 0, "{name}, shift {shift}");
            assert_eq!(back, 0, "{name}, shift {shift}");
        }
    }
}

/// The jumps a lowering forms and resolves itself -- `va_arg`'s, a block
/// clear's and copy's loops, an atomic retry, the unsigned conversions',
/// a stack allocation's probe loop -- keep off 32-byte boundaries under
/// `-mbranches-within-32B-boundaries` as a block's jumps do, at every entry
/// shift. `va_arg`'s were emitted outside the groups and crossed.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_lowering_jumps_stay_within_32_byte_windows() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, PatchableEntry,
        emit_native_with_options,
    };
    const SRC: &str = "struct big { long v[64]; };\n\
void use(void *);\n\
double sum(int n, ...) {\n\
    __builtin_va_list ap;\n\
    __builtin_va_start(ap, n);\n\
    double s = 0;\n\
    for (int i = 0; i < n; i++)\n\
        s += __builtin_va_arg(ap, double) + __builtin_va_arg(ap, long)\n\
             + (double)__builtin_va_arg(ap, unsigned long);\n\
    __builtin_va_end(ap);\n\
    return s;\n\
}\n\
unsigned long mix(struct big *d, const struct big *s, unsigned long *w, double x, int n) {\n\
    unsigned long r = 0;\n\
    for (int i = 0; i < n; i++) {\n\
        struct big z = {0};\n\
        use(&z);\n\
        d[i] = s[i];\n\
        r += __atomic_fetch_and(w, r, __ATOMIC_SEQ_CST) + (unsigned long)x;\n\
        use(__builtin_alloca(r & 0xffff));\n\
    }\n\
    return r;\n\
}\n";
    let program = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    for shift in 0..32 {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            branches_within_32b: Some(true),
            patchable_function_entry: PatchableEntry {
                nops: shift,
                before: 0,
            },
            ..NativeOptions::new().with_optimize()
        };
        let obj = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || emit_native_with_options(&program, Target::LinuxX64, opts),
        )
        .expect("emit");
        for name in ["sum", "mix"] {
            let start = elf_func_value(&obj, name).expect(name) as usize;
            let off = x64_jumps_off_windows(&function_bytes(&obj, name), start);
            assert!(off.is_empty(), "{name}, shift {shift}: {off:?}");
        }
    }
}

/// A group pads only where it would cross or end on a 32-byte boundary at
/// the length it has in the final layout: a loop's bottom test, a short
/// `cmp` and `jl`, took the padding its 8-byte rel32 form of the first pass
/// needed. At every entry shift the NOPs and `cs` prefixes since the last
/// transfer are padding the group needs, and the loop's are prefixes alone.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_branch_groups_pad_at_their_final_length() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, PatchableEntry,
        emit_native_with_options,
    };
    const SRC: &str = "double f(const double *x, int n) {\n\
        double s = 0;\n\
        for (int i = 0; i < n; i++) s += x[i] * 1.5;\n\
        return s;\n}\n";
    let program = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let mut by_prefixes = 0;
    for shift in 0..32 {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            patchable_function_entry: PatchableEntry {
                nops: shift,
                before: 0,
            },
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        let start = elf_func_value(&obj, "f").expect("f") as usize;
        let code = function_bytes(&obj, "f");
        let insns = x64_insns(&code);
        let nop = |i: &X64Insn| matches!(i.op, 0x90 | 0x0F1F);
        let first = insns.iter().position(|i| !nop(i)).unwrap_or(0);
        let mut prefixes = 0;
        for k in first..insns.len() {
            let i = &insns[k];
            if !(i.is_jcc() || i.is_jmp()) {
                if matches!(i.op, 0xE8 | 0xC3) {
                    prefixes = 0;
                } else if !nop(i) {
                    prefixes += code[i.at..].iter().take_while(|&&b| b == 0x2E).count();
                }
                continue;
            }
            let g = match k.checked_sub(1) {
                Some(p) if i.is_jcc() && x64_fuses(&insns[p]) => p,
                _ => k,
            };
            let ahead = &insns[first..g];
            let nops: usize = ahead
                .iter()
                .rev()
                .take_while(|i| nop(i))
                .map(|i| i.len)
                .sum();
            let own = code[insns[g].at..]
                .iter()
                .take_while(|&&b| b == 0x2E)
                .count();
            let pad = nops + prefixes - if g < k { own } else { 0 };
            prefixes = 0;
            if pad == 0 {
                continue;
            }
            let len = i.at + i.len - insns[g].at;
            let back = i.target() <= i.at;
            assert!(
                (start + insns[g].at - pad) % 32 + len >= 32,
                "shift {shift}: {pad} bytes of padding ahead of a {len}-byte group at {:#x}",
                insns[g].at
            );
            assert!(
                !back || nops == 0,
                "shift {shift}: the loop's group takes {nops} NOP bytes"
            );
            by_prefixes += usize::from(nops < pad);
        }
    }
    assert!(by_prefixes > 0, "no group pads with prefixes at any shift");
}

/// A loop whose latch, `n5` multiply-add steps and `n2` of them followed by
/// an `xor`, falls into the loop test and is entered by a jump over it and
/// by its `continue`; `main` exits 0 when the sum over its array is right.
fn x64_latch_loop(n5: u32, n2: u32) -> String {
    let mut steps = String::new();
    for j in 0..n5 {
        steps += &format!(", s = s * {}u + (unsigned)i", 2 * j + 3);
        if j < n2 {
            steps += ", s ^= (unsigned)i";
        }
    }
    let mut s = 0u32;
    for i in 0..40i32 {
        let v = if i % 3 == 0 { -i } else { i * 7 };
        if v >= 0 {
            s = s.wrapping_mul(31).wrapping_add(v as u32);
            s ^= s >> 7;
        }
        for j in 0..n5 {
            s = s.wrapping_mul(2 * j + 3).wrapping_add(i as u32 + 1);
            if j < n2 {
                s ^= i as u32 + 1;
            }
        }
    }
    format!(
        "__attribute__((noinline)) unsigned f(const int *p, int n) {{\n\
         unsigned s = 0;\n\
         for (int i = 0; i < n; i++{steps}) {{\n\
         int v = p[i];\n\
         if (v < 0) continue;\n\
         s = s * 31u + (unsigned)v;\n\
         s ^= s >> 7;\n\
         }}\n\
         return s;\n}}\n\
         int main(void) {{\n\
         int p[40];\n\
         for (int i = 0; i < 40; i++) p[i] = i % 3 == 0 ? -i : i * 7;\n\
         return f(p, 40) != {s}u;\n}}\n"
    )
}

/// An LLVM disassembler on `PATH`, or none.
fn llvm_objdump() -> Option<&'static str> {
    ["llvm-objdump", "objdump"].into_iter().find(|tool| {
        std::process::Command::new(tool)
            .arg("--version")
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("LLVM"))
    })
}

/// Instruction starts and `(jump, target)` pairs.
type Decoded = (BTreeSet<usize>, Vec<(usize, usize)>);

/// [`Decoded`] of `f`, the alignment fill after it included, in each of
/// `objs` as `tool` decodes them.
fn objdump_jumps(tool: &str, objs: &[std::path::PathBuf]) -> Vec<Decoded> {
    let out = std::process::Command::new(tool)
        .args(["-d", "--no-show-raw-insn", "--disassemble-symbols=f"])
        .args(objs)
        .output()
        .expect("llvm-objdump");
    let text = String::from_utf8_lossy(&out.stdout);
    let per = objdump_decoded(&text);
    assert_eq!(per.len(), objs.len(), "{text}");
    per
}

/// [`Decoded`] per object of `llvm-objdump -d` text. Only indented lines whose
/// address is hexadecimal digits are instructions: an object's path line, which
/// ends the previous object's text, can start with a drive letter.
fn objdump_decoded(text: &str) -> Vec<Decoded> {
    let hex = |s: &str| usize::from_str_radix(s.trim_start_matches("0x"), 16).ok();
    let mut per = Vec::new();
    for section in text.split("file format").skip(1) {
        let (mut starts, mut jumps) = (BTreeSet::new(), Vec::new());
        for line in section.lines() {
            if !line.starts_with(char::is_whitespace) {
                continue;
            }
            let Some((at, insn)) = line.trim().split_once(':') else {
                continue;
            };
            if at.is_empty() || !at.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            let Some(at) = hex(at) else { continue };
            let mut words = insn.split_whitespace();
            starts.insert(at);
            if let (Some(m), Some(Some(to))) = (words.next(), words.next().map(hex))
                && m.starts_with('j')
            {
                jumps.push((at, to));
            }
        }
        per.push((starts, jumps));
    }
    per
}

#[test]
fn objdump_decoding_skips_a_drive_letter_path_line() {
    let text = [
        "",
        "C:\\t\\a.o:\tfile format elf64-x86-64",
        "",
        "0000000000000000 <f>:",
        "       0: \txorl\t%eax, %eax",
        "       2: \tjmp\t0x0 <f>",
        "",
        "C:\\t\\b.o:\tfile format elf64-x86-64",
        "",
        "0000000000000000 <f>:",
        "       0: \tretq",
    ]
    .join("\n");
    let per = objdump_decoded(&text);
    assert_eq!(per.len(), 2);
    assert_eq!(per[0], (BTreeSet::from([0, 2]), vec![(2, 0)]));
    assert_eq!(per[1], (BTreeSet::from([0]), vec![]));
}

/// Padding prefixes for a group can sit in the block that falls into the
/// group's block, inside the span of jumps to and across that block. At
/// every entry shift, and latch lengths of 113 to 131 bytes around the rel8
/// limit, each jump of `f` lands on an instruction start, the same in
/// llvm-objdump's decoding, prefixes lie in the span of rel8 and rel32 jumps
/// both ways, and on Linux x86-64 the program computes its sum. The latch
/// lengths reach all four span kinds under the default register allocation.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_jumps_across_padding_prefixes_land_on_their_targets() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(jumps_across_padding_prefixes);
}

fn jumps_across_padding_prefixes() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, PatchableEntry,
        emit_native_with_options,
    };
    let tool = llvm_objdump();
    let mut spans = BTreeSet::new();
    let latches = (22..25).flat_map(|n5| (0..5).map(move |n2| (n5, n2)));
    for (n5, n2) in [(16, 0)].into_iter().chain(latches) {
        let program = Compiler::with_options(
            x64_latch_loop(n5, n2),
            Target::LinuxX64,
            CompileOptions::default().with_optimize(true),
        )
        .compile()
        .expect("compile");
        let mut objs = Vec::new();
        let mut ours = Vec::new();
        for shift in 0..32 {
            let opts = |output_kind| NativeOptions {
                output_kind,
                patchable_function_entry: PatchableEntry {
                    nops: shift,
                    before: 0,
                },
                ..NativeOptions::new().with_optimize()
            };
            let obj =
                emit_native_with_options(&program, Target::LinuxX64, opts(OutputKind::Relocatable))
                    .expect("emit");
            let start = elf_func_value(&obj, "f").expect("f") as usize;
            let code = function_bytes(&obj, "f");
            let insns = x64_insns(&code);
            let starts: BTreeSet<usize> = insns.iter().map(|i| start + i.at).collect();
            let mut jumps = Vec::new();
            for j in insns.iter().filter(|i| i.is_jmp() || i.is_jcc()) {
                let to = j.target();
                assert!(
                    starts.contains(&(start + to)),
                    "{n5}/{n2}, shift {shift}: {:#x} -> {to:#x}",
                    j.at
                );
                let span = if to > j.at {
                    j.at + j.len..to
                } else {
                    to..j.at
                };
                if insns.iter().any(|i| {
                    span.contains(&i.at) && code[i.at] == 0x2E && !matches!(i.op, 0x90 | 0x0F1F)
                }) {
                    spans.insert((j.len == 2, to > j.at));
                }
                jumps.push((start + j.at, start + to));
            }
            if tool.is_some() {
                let path = super::unique_temp_path(
                    "badc-prefix-span",
                    &format!("{n5}-{n2}-{shift}"),
                    ".o",
                );
                std::fs::write(&path, &obj).expect("write object");
                objs.push(path);
                ours.push((starts, jumps, start + code.len()));
            }
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            {
                let exe = super::single_image_or_linked(
                    &program,
                    Target::LinuxX64,
                    opts(OutputKind::Executable),
                )
                .expect("link");
                let path = super::unique_temp_path(
                    "badc-prefix-span",
                    &format!("{n5}-{n2}-{shift}"),
                    ".bin",
                );
                std::fs::write(&path, &exe).expect("write executable");
                super::native_elf_x64::set_executable(&path);
                let out = super::native_elf_x64::exec_with_retry(&path).expect("run");
                let _ = std::fs::remove_file(&path);
                assert_eq!(out.status.code(), Some(0), "{n5}/{n2}, shift {shift}");
            }
        }
        if let Some(tool) = tool {
            let theirs = objdump_jumps(tool, &objs);
            for p in &objs {
                let _ = std::fs::remove_file(p);
            }
            for (shift, ((starts, jumps, end), (all, theirs))) in
                ours.iter().zip(&theirs).enumerate()
            {
                let decoded: BTreeSet<usize> = all.range(..end).copied().collect();
                assert_eq!(
                    (starts, jumps),
                    (&decoded, theirs),
                    "{n5}/{n2}, shift {shift}"
                );
            }
        }
    }
    let all = [(true, true), (true, false), (false, true), (false, false)];
    assert!(
        all.iter().all(|s| spans.contains(s)),
        "(rel8, forward) spanning prefixes: {spans:?}"
    );
}

/// A group pads only where the first pass measured it under 32 bytes:
/// relax_branches reserves room for those alone. A `cmp` and the `jne`
/// fused with it 28 bytes on measure 34 bytes with the rel32 `jne` and 30
/// with the short one; padding the shorter group would put the loop's
/// short back edge out of range.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_group_the_first_pass_measured_past_a_window_takes_no_padding() {
    const SRC: &str = "int a, e, f, h;\nlong b;\nint c[][1];\nint *volatile d;\nchar g;\n\
        void i(void) {\n\
            for (;;) {\n\
                h ^= c[b][a] * (((e = 0) || *d) <= 5) || a;\n\
                h = g = f;\n\
            }\n}\n";
    let insns = x64_insns(&function_bytes(
        &object_at(SRC, Target::LinuxX64, true),
        "i",
    ));
    assert!(
        !insns.iter().any(|i| matches!(i.op, 0x90 | 0x0F1F)),
        "{insns:x?}"
    );
}

/// Under `-O`'s default only a loop's jumps pad, and only a group that may
/// pad keeps room for it: a function with no loop and no call to itself
/// takes the jump forms it takes with padding off.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_jumps_that_never_pad_reserve_no_room() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let mut src = String::from("int g0, g1, g2, g3;\nint f(int a, int b) {\n    if (a) {\n");
    for k in 1..=8 {
        src += &format!(
            "        if (b > {k}) g{} += {}; else g{} -= {};\n",
            (k % 2) * 2,
            2 * k + 1,
            (k % 2) * 2 + 1,
            2 * k
        );
    }
    src += "    }\n    return g0 + g3;\n}\n";
    let program = Compiler::with_options(
        src,
        Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let code = |on: Option<bool>| {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            branches_within_32b: on,
            ..NativeOptions::new().with_optimize()
        };
        let obj = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || emit_native_with_options(&program, Target::LinuxX64, opts),
        )
        .expect("emit");
        function_bytes(&obj, "f")
    };
    assert_eq!(code(None), code(Some(false)));
}

/// Under `-O` a call inside a loop, and every call, return and jump of a
/// function that calls itself, its entry's test included, keeps off 32-byte
/// boundaries as a loop's jumps do, at every entry shift, and so they do
/// under `-mbranches-within-32B-boundaries`, which leaves a call that runs
/// once where it falls; under `-mno-` some call crosses or ends on one.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_calls_and_returns_that_repeat_stay_within_32_byte_windows() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, PatchableEntry,
        emit_native_with_options,
    };
    const SRC: &str = "int leaf(int);\n\
int sum(const int *a, int n) {\n\
    int s = 0;\n\
    for (int i = 0; i < n; i++) s += leaf(a[i]) + leaf(i);\n\
    return s;\n\
}\n\
int walk(int n, int k) {\n\
    if (n < 2) return n + k;\n\
    return walk(n - 1, k ^ n) + walk(n - 2, k + 3) * 3;\n\
}\n\
int once(int x) {\n\
    return leaf(x) + leaf(x + 1) * leaf(x + 2) - leaf(x ^ 5);\n\
}\n";
    let program = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    // Per option, entry shift and function: the calls, returns and jumps
    // that cross or end on a boundary, a conditional jump with the
    // flag-setting instruction ahead of it; elsewhere only the calls.
    let crossing = |on: Option<bool>, shift: u32, name: &str| {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            branches_within_32b: on,
            patchable_function_entry: PatchableEntry {
                nops: shift,
                before: 0,
            },
            ..NativeOptions::new().with_optimize()
        };
        let obj = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || emit_native_with_options(&program, Target::LinuxX64, opts),
        )
        .expect("emit");
        let start = elf_func_value(&obj, name).expect(name) as usize;
        let insns = x64_insns(&function_bytes(&obj, name));
        let call = |i: &X64Insn| {
            i.op == 0xE8 || (i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 3) & 7 == 2))
        };
        let transfer = |i: &X64Insn| call(i) || i.op == 0xC3 || i.is_jmp() || i.is_jcc();
        (insns.iter().enumerate())
            .filter(|(_, i)| if name == "walk" { transfer(i) } else { call(i) })
            .filter(|&(k, i)| {
                let from = match k.checked_sub(1).map(|p| &insns[p]) {
                    Some(p) if i.is_jcc() && matches!(p.op, 0x38..=0x3D | 0x83 | 0x84 | 0x85) => {
                        p.at
                    }
                    _ => i.at,
                };
                let (lo, end) = (start + from, start + i.at + i.len);
                lo / 32 != (end - 1) / 32 || end % 32 == 0
            })
            .count()
    };
    assert!(
        (0..32).any(|shift| crossing(Some(false), shift, "sum") > 0),
        "no call crosses a boundary without padding"
    );
    assert!(
        (0..32).any(|shift| crossing(Some(true), shift, "once") > 0),
        "the option pads a call that runs once"
    );
    for shift in 0..32 {
        for on in [None, Some(true)] {
            assert_eq!(crossing(on, shift, "sum"), 0, "sum, {on:?}, shift {shift}");
            assert_eq!(
                crossing(on, shift, "walk"),
                0,
                "walk, {on:?}, shift {shift}"
            );
        }
    }
}

/// A load, an addition, subtraction or bitwise operation on it and the store
/// of the result to the same bytes -- through a pointer or in a frame
/// object -- is one memory-destination instruction at the store's width, an
/// immediate taken at that width.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_location_updated_in_place_is_one_instruction() {
    const SRC: &str = "struct obj { int ref_count; };\n\
void dup(struct obj *p) { p->ref_count++; }\n\
void bump(unsigned char *p) { *p += 300; }\n\
void mask(long *p, long m) { *p &= m; }\n\
void sub3(short *p) { p[2] -= 3; }\n\
struct pair { long x, y; };\n\
void use(struct pair *);\n\
void frame(long k) { struct pair r = {1, 2}; use(&r); r.x += 5; r.y -= k; use(&r); }\n";
    let mut m = Misses::default();
    // (function, opcode, ModRM reg field of the immediate forms, immediate)
    for (name, op, ext, imm) in [
        ("dup", 0x83, 0, Some(1)),
        ("bump", 0x80, 0, Some(0x2c)),
        ("mask", 0x21, 0, None),
        ("sub3", 0x83, 5, Some(3)),
    ] {
        let insns = x64(SRC, name);
        let rmw = insns.first().filter(|i| {
            let field = i.modrm.map_or(0, |m| (m >> 3) & 7);
            i.op == op
                && !i.reg_form()
                && imm.is_none_or(|k| i.imm == k && field == ext)
                && insns.len() == 2
        });
        m.expect(rmw.is_some(), || format!("{name}: {insns:x?}"));
    }
    // The members of a frame object, addressed off the frame: `add qword
    // [rbp + disp], 5` and `sub qword [rbp + disp], reg`.
    let insns = x64(SRC, "frame");
    let on_frame = |op: u16| {
        insns
            .iter()
            .any(|i| i.op == op && i.rex_w() && matches!(i.mem_base(), Some(4 | 5)))
    };
    m.expect(on_frame(0x83) && on_frame(0x29), || {
        format!("frame: {insns:x?}")
    });
    m.finish();
}

/// An update whose result the branch ending its block tests for zero reads
/// the location once, at any width and signedness: on x86-64 the
/// memory-destination instruction and a branch on its flags, on AArch64 one
/// load, the flag-setting update and the store.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_update_tested_for_zero_reads_the_location_once() {
    const SRC: &str = "void release(void *);\n\
struct obj { unsigned refcnt; long count; int n; };\n\
void drop(struct obj *p) { if (p) { if (--p->refcnt == 0) release(p); } }\n\
void drop_long(struct obj *p) { if (p) { if (--p->count == 0) release(p); } }\n\
int take(struct obj *p) { if (p) { if ((p->n -= 5) != 0) return 1; } return 2; }\n";
    let mut m = Misses::default();
    for name in ["drop", "drop_long", "take"] {
        let insns = x64(SRC, name);
        let rmw = (insns.iter()).position(|i| matches!(i.op, 0x81 | 0x83) && !i.reg_form());
        let accesses = insns.iter().filter(|i| i.mem_base().is_some()).count();
        m.expect(
            rmw.is_some_and(|k| insns.get(k + 1).is_some_and(X64Insn::is_jcc)) && accesses == 1,
            || format!("x86-64 {name}: {insns:x?}"),
        );
        // LDR and LDRSW at an unsigned offset, LDUR and LDURSW.
        let ws = a64(SRC, name);
        let loads = (ws.iter())
            .filter(|&&w| {
                w & 0xBFC0_0000 == 0xB940_0000
                    || w & 0xFFC0_0000 == 0xB980_0000
                    || w & 0xBFE0_0C00 == 0xB840_0000
                    || w & 0xFFE0_0C00 == 0xB880_0000
            })
            .count();
        m.expect(loads == 1, || format!("aarch64 {name}: {ws:08x?}"));
    }
    m.finish();
}

/// A struct assignment from a `const` object of static duration stores the
/// object's bytes as an immediate: no load of the object, through a pointer
/// or at an index.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_copy_out_of_a_const_object_stores_its_bytes() {
    const SRC: &str = "typedef struct { unsigned long long bits; } Ref;\n\
static const Ref NIL = { 1 };\n\
struct pair { int a; short b; };\n\
static const struct pair Z = { 3, -2 };\n\
void set(Ref *p) { *p = NIL; }\n\
void push(Ref *sp, long i) { sp[i] = NIL; }\n\
void setp(struct pair *p) { *p = Z; }\n";
    let mut m = Misses::default();
    for name in ["set", "push", "setp"] {
        // LDR and LDUR, any width, at an immediate offset.
        let ws = a64(SRC, name);
        let loads = (ws.iter())
            .filter(|&&w| w & 0x3B40_0000 == 0x3940_0000 || w & 0x3B60_0C00 == 0x3840_0000)
            .count();
        m.expect(loads == 0, || format!("aarch64 {name}: {ws:08x?}"));
        // The only memory operand is the store's.
        let insns = x64(SRC, name);
        let accesses = insns
            .iter()
            .filter(|i| i.modrm.is_some_and(|r| r >> 6 != 3))
            .count();
        m.expect(accesses == 1, || format!("x86-64 {name}: {insns:x?}"));
    }
    m.finish();
}

/// Copies out of const data in blocks the tape holds against their layout
/// order each store their own bytes.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn copies_out_of_const_data_in_blocks_off_tape_order_store_their_bytes() {
    const SRC: &str = "char buf[4];\nchar *b;\nint a;\n\
void c(void) {\n\
    switch (a)\n\
    case 4:\n\
        b = __builtin_memcpy(buf, \"NULL\", 1);\n\
    __builtin_memcpy(buf, \"\", 1);\n\
}\n";
    let ws = a64(SRC, "c");
    // MOVZ of 'N', either width.
    assert!(
        ws.iter().any(|&w| w & 0x7FFF_FFE0 == 0x5280_09C0),
        "{ws:08x?}"
    );
    assert!(!x64(SRC, "c").is_empty());
}

/// Stores to one member in sequence, with no read between, leave the last:
/// one store on both targets.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn stores_overwritten_before_a_read_leave_one() {
    const SRC: &str = "typedef struct { int tag; long long bits; } S;\n\
void update(S *s, long long m, long long x) { s->bits &= m; s->bits |= 0x100; s->bits ^= x; }\n\
void set3(int *p, int a) { *p = a; *p = a + 1; *p = a + 2; }\n";
    let mut m = Misses::default();
    for f in ["update", "set3"] {
        // STR (unsigned offset), 32- or 64-bit.
        let ws = a64(SRC, f);
        let stores = ws
            .iter()
            .filter(|&&w| w & 0xBFC0_0000 == 0xB900_0000)
            .count();
        m.expect(stores == 1, || format!("aarch64 {f}: {ws:08x?}"));
        // MOV r/m, r to memory, or the memory-destination form of the
        // last operation.
        let insns = x64(SRC, f);
        let stores = (insns.iter())
            .filter(|i| matches!(i.op, 0x89 | 0x09 | 0x21 | 0x31 | 0x81 | 0x83) && !i.reg_form())
            .count();
        m.expect(stores == 1, || format!("x86-64 {f}: {insns:x?}"));
    }
    m.finish();
}

/// A function whose calls lie on a path its entry does not always take
/// saves no callee-saved register for the arguments that path reads: they
/// are saved around the calls or spilled, which costs only where the calls
/// run. Before, every argument the calls kept alive took a callee-saved
/// register, which the prologue saved on every call.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn values_crossing_calls_on_a_cold_path_open_no_callee_saved_register() {
    const SRC: &str = "typedef struct { int n; } Ctx;\n\
int unpack(void *r, int n, const void *p);\n\
int slow(void *a, int n, const void *b, void *c);\n\
int cmp(Ctx *t, int *seen, const void *p1, int n1, const unsigned char *p2, int n2) {\n\
    const unsigned char *a = (const unsigned char *)p1 + 1, *b = p2 + 1;\n\
    int res = 0;\n\
    if (a[0] == b[0]) {\n\
        for (int i = 0; i < a[1]; i++) {\n\
            res = a[i] - b[i];\n\
            if (res) break;\n\
        }\n\
        if (res == 0 && t->n > 1) {\n\
            if (*seen == 0) { unpack(t, n2, p2); *seen = 1; }\n\
            res = slow(t, n1, p1, (void *)p2);\n\
        }\n\
    } else res = a[0] - b[0];\n\
    return res;\n\
}\n";
    let mut m = Misses::default();
    // x86-64: `push rbp` and at most two callee-saved registers.
    let insns = x64(SRC, "cmp");
    let pushes = insns.iter().filter(|i| matches!(i.op, 0x50..=0x57)).count();
    m.expect(pushes <= 3, || {
        format!("x86-64: {pushes} pushes: {insns:x?}")
    });
    // AArch64: no store of x19..x28.
    let ws = a64(SRC, "cmp");
    let saves_callee = ws.iter().any(|&w| {
        let store_pair = w & 0x7FC0_0000 == 0x2980_0000 || w & 0x7FC0_0000 == 0x2900_0000;
        let rt = w & 31;
        let rt2 = (w >> 10) & 31;
        store_pair && ((19..=28).contains(&rt) || (19..=28).contains(&rt2))
    });
    m.expect(!saves_callee, || format!("aarch64: {ws:08x?}"));
    m.finish();
}

/// Values that live through a loop and across the calls in it, kept in
/// caller-saved registers saved around those calls, lend no register to
/// the loop's own values: a save at a call inside the loop would store and
/// reload what the loop's value left there, over the call's result. The
/// locals start undefined, which keeps them live through the loop with no
/// definition ahead of it; the function is compiled under the allocation
/// check, not run.
#[cfg(feature = "codegen_test")]
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn values_saved_around_calls_lend_no_register_to_a_loop() {
    const SRC: &str = "int pending, option;\n\
void report(int);\n\
int step(void);\n\
int parse(void) {\n\
    int count, failed, sorted, kind, all, inl, neg, sub, nocase, start;\n\
    enum { ALL, ASCII, BISECT, DICTIONARY, EXACT, INLINE, START, WORDS } mode;\n\
    for (; pending;)\n\
        if (option)\n\
            switch (option) {\n\
            case ALL:\n\
                all = 1;\n\
                break;\n\
            case ASCII:\n\
                sorted = 1;\n\
            case DICTIONARY:\n\
                kind = WORDS;\n\
                mode = pending;\n\
                break;\n\
            case INLINE:\n\
                inl = nocase = neg = sub = 1;\n\
            case START:\n\
                if (start)\n\
                    start = 0;\n\
                int j;\n\
                count++;\n\
                for (; pending; j++)\n\
                    if (step())\n\
                        failed = 1;\n\
            }\n\
    if (neg)\n\
        if (sorted && sub)\n\
            report(nocase);\n\
    if (all || inl)\n\
        if (mode)\n\
            switch (kind)\n\
            case WORDS:\n\
                return failed;\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        crate::badc_codegen::ssa::reg_alloc::with_allocation_check(|| object_at(SRC, target, true));
    }
}

/// An element of a frame object read or written through an index -- a
/// load, a store, a store of a constant, a load only a zero test reads --
/// addresses off the frame register with the object's offset as the
/// displacement, `mov r, [rbp + index * 8 - disp]`, with no `lea` of the
/// object's address ahead of it; the one `lea` passes the array to the call.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_frame_array_element_addresses_off_the_frame() {
    const SRC: &str = "void fill(long *p);\n\
long mix(int n) {\n\
    long w[16];\n\
    fill(w);\n\
    long s = 0;\n\
    for (int i = 0; i < n; i++) {\n\
        w[i & 15] += w[(i + 9) & 15];\n\
        s ^= w[(i + 1) & 15];\n\
        if (w[(i + 3) & 15] == 0)\n\
            w[(i + 5) & 15] = 16;\n\
    }\n\
    return s;\n\
}\n";
    let insns = x64(SRC, "mix");
    let fr = x64_frame_reg(&insns);
    // Every indexed access (excluding multi-byte NOPs `0f 1f`) names the frame
    // register as its SIB base.
    let indexed = |i: &X64Insn| {
        i.op != 0x0f1f
            && i.modrm.is_some_and(|m| m >> 6 != 3 && m & 7 == 4)
            && i.sib.is_some_and(|b| (b >> 3) & 7 != 4)
    };
    let stray = (insns.iter())
        .filter(|i| indexed(i) && i.sib.is_some_and(|b| b & 7 != fr || i.rex & 1 != 0))
        .count();
    assert_eq!(stray, 0, "{insns:x?}");
    // ModRM rm = 100 (SIB) with SIB base the frame register and the object's
    // offset: below rbp, or above rsp.
    let off_frame = |i: &X64Insn| {
        i.modrm.is_some_and(|m| m >> 6 != 3 && m & 7 == 4)
            && i.sib.is_some_and(|b| b & 7 == fr)
            && (i.disp < 0) == (fr == RBP)
    };
    let loads = insns
        .iter()
        .filter(|i| matches!(i.op, 0x8B | 0x03 | 0x2B | 0x23 | 0x0B | 0x33) && off_frame(i))
        .count();
    let stores = insns
        .iter()
        .filter(|i| i.op == 0x89 && off_frame(i))
        .count();
    let frame_leas = (insns.iter())
        .filter(|i| i.op == 0x8D && i.mem_base() == Some(fr))
        .count();
    assert!(loads >= 2 && stores >= 1 && frame_leas == 1, "{insns:x?}");
}

/// A rotate by an immediate whose source stays live is one `rorx` into the
/// result's register (BMI2, part of the x86-64-v3 baseline), not a copy and
/// a `ror`; the 32-bit rotate takes the W0 form.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_rotate_into_another_register_is_rorx() {
    const SRC: &str = "unsigned long sigma(unsigned long x) {\n\
    return (x >> 14 | x << 50) ^ (x >> 18 | x << 46) ^ x;\n\
}\n\
unsigned sigma32(unsigned x) { return (x >> 7 | x << 25) ^ (x >> 18 | x << 14) ^ x; }\n";
    use super::codegen::function_bytes;
    let obj = object_at(SRC, Target::LinuxX64, true);
    // C4, RXB / map 0F3A, W / vvvv=1111 / L0 / pp=F2, F0: `rorx`.
    let rorx = |name: &str, w: u8| {
        let code = function_bytes(&obj, name);
        code.windows(4)
            .filter(|b| b[0] == 0xC4 && b[1] & 0x1F == 3 && b[2] == (w << 7) | 0x7B && b[3] == 0xF0)
            .count()
    };
    assert_eq!(rorx("sigma", 1), 2);
    assert!(rorx("sigma32", 0) >= 1);
}

/// An operand read of the spill slot the previous instruction just stored
/// takes the register it was stored from: no load of the slot follows the
/// store, for an integer and for a scalar.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_spill_slot_read_right_after_its_store_is_no_load() {
    const SRC: &str = "long f(const unsigned char *p, const long *t, long a, long b, long c, long d) {\n\
    long i = p[a] ^ b;\n\
    long v = t[i & 7];\n\
    long w = t[(i >> 3) & 7];\n\
    return v * w + a + b + c + d + i;\n\
}\n\
double g(const double *p, double a, double b, double c) {\n\
    double x = p[0] * a;\n\
    double y = x * b;\n\
    return y + a + b + c + x;\n\
}\n";
    use super::codegen::function_bytes;
    let obj = object_with_pool(SRC, Target::LinuxX64, (2, 2));
    for name in ["f", "g"] {
        let insns = x64_insns(&function_bytes(&obj, name));
        let slot = |i: &X64Insn| (i.mem_base(), i.disp, i.regs().0, i.rex_w());
        let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5)) && !i.reg_form();
        let stores = insns
            .iter()
            .filter(|i| matches!(i.op, 0x89 | 0x0F11) && frame(i))
            .count();
        let reloads = insns
            .windows(2)
            .filter(|w| {
                matches!((w[0].op, w[1].op), (0x89, 0x8B) | (0x0F11, 0x0F10))
                    && frame(&w[0])
                    && slot(&w[0]) == slot(&w[1])
            })
            .count();
        assert!(stores > 0, "{name}: nothing spilled under two registers");
        assert_eq!(
            reloads, 0,
            "{name}: a slot is reloaded right after its store"
        );
    }
}

/// AArch64 reads a spill slot right after the store that filled it from the
/// stored register: under two registers per bank, no `ldr`/`ldur` from the
/// frame follows a `str`/`stur` to the same slot.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_spill_slot_read_right_after_its_store_is_no_load() {
    const SRC: &str = "long f(const unsigned char *p, const long *t, long a, long b, long c, long d) {\n\
    long i = p[a] ^ b;\n\
    long v = t[i & 7];\n\
    long w = t[(i >> 3) & 7];\n\
    return v * w + a + b + c + d + i;\n\
}\n\
double g(const double *p, double a, double b, double c) {\n\
    double x = p[0] * a;\n\
    double y = x * b;\n\
    return y + a + b + c + x;\n\
}\n";
    use super::codegen::function_words;
    let obj = object_with_pool(SRC, Target::LinuxAarch64, (2, 2));
    // A 64-bit `str`/`stur` of x or d off sp or x29; the load of the same
    // slot sets bit 22.
    let slot_store = |w: u32| {
        matches!(w & 0xFFC0_0000, 0xF900_0000 | 0xFD00_0000)
            || (matches!(w & 0xFFE0_0C00, 0xF800_0000 | 0xFC00_0000))
    };
    let frame_base = |w: u32| matches!((w >> 5) & 31, 29 | 31);
    for name in ["f", "g"] {
        let ws = function_words(&obj, name);
        let stores = ws
            .iter()
            .filter(|&&w| slot_store(w) && frame_base(w))
            .count();
        let reloads = ws
            .windows(2)
            .filter(|p| {
                slot_store(p[0]) && frame_base(p[0]) && p[1] & !31 == (p[0] | 1 << 22) & !31
            })
            .count();
        assert!(stores > 0, "{name}: nothing spilled under two registers");
        assert_eq!(
            reloads, 0,
            "{name}: a slot is reloaded right after its store: {ws:08x?}"
        );
    }
}

/// A prototyped library call returning a value that needs no extension is
/// a tail call, a non-variadic one leaves `al` alone, and a variadic one
/// still passes its vector-register count (System V AMD64 3.2.3).
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_library_call_in_tail_position_is_a_jump() {
    const SRC: &str = "#include <stdio.h>\n\
#include <string.h>\n\
size_t length(const char *s) { return strlen(s); }\n\
int order(const char *a, const char *b) { return strcmp(a, b); }\n\
int show(double d) { return printf(\"%f\\n\", d); }\n";
    use super::codegen::function_bytes;
    let obj = object_at(SRC, Target::LinuxX64, true);
    let insns = |name: &str| x64_insns(&function_bytes(&obj, name));
    // Its only call a tail call, the function keeps no frame.
    let length = insns("length");
    assert!(
        length.len() == 1 && length[0].is_jmp(),
        "length is more than its jump"
    );
    // `xor eax, eax` or `mov al, imm8`.
    let sets_al = |i: &X64Insn| (i.op == 0x31 && i.modrm == Some(0xC0)) || i.op == 0xB0;
    assert!(
        !insns("order").iter().any(sets_al),
        "order sets al for strcmp"
    );
    assert!(
        insns("show").iter().any(|i| i.op == 0xB0 && i.imm == 1),
        "printf gets no al"
    );
}

/// A call that gives the value of a conditional expression, or of a variable that
/// each arm sets, is the last thing its arm does, and becomes a jump. It stays a
/// call where its result is converted or used, and in a function that has given
/// away the address of a local.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_call_that_ends_an_arm_is_a_jump() {
    const SRC: &str = "long f(long); long g(long); int h(int); signed char c(int);\n\
double d(double); void use(long *);\n\
long either(long a, long b) { return a ? f(b) : g(b); }\n\
long one(long a, long b) { return a ? f(b) : b; }\n\
long common(long a, long b) {\n\
    long r = 7;\n\
    switch (a) { case 1: r = f(b); break; case 2: r = g(b + 1); break; }\n\
    return r;\n\
}\n\
int narrow(int a, int b) { return a ? h(b) : b + 1; }\n\
double real(int a, double b) { return a ? d(b) : b; }\n\
int widens(int a, int b) { return a ? c(b) : b; }\n\
long goes_on(long a, long b) { return (a ? f(b) : g(b)) + 1; }\n\
long frame(long a, long b) { long t = b; use(&t); return a ? f(b) : t; }\n";
    let mut m = Misses::default();
    for (name, calls) in [
        ("either", 0),
        ("one", 0),
        ("common", 0),
        ("narrow", 0),
        ("real", 0),
        ("widens", 1),
        ("goes_on", 2),
        ("frame", 2),
    ] {
        let ws = a64(SRC, name);
        let bl = |w: &&u32| **w & 0xFC00_0000 == 0x9400_0000;
        m.expect(ws.iter().filter(bl).count() == calls, || {
            format!("aarch64 {name}, {calls} calls: {ws:08x?}")
        });
        let insns = x64(SRC, name);
        m.expect(
            insns.iter().filter(|i| i.op == 0xE8).count() == calls,
            || format!("x86-64 {name}, {calls} calls: {insns:x?}"),
        );
    }
    m.finish();
}

/// A call is not made again where an equal one has returned on every way to it, if the
/// arguments determine what the function gives: from its own frame, from data that
/// nothing writes, and from other such functions. A way that does not return speaks
/// for nothing. The call is made again if the function has written, printed, or read what
/// can change, if a word of an argument differs, or if a way leads around the first one.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_call_is_not_made_again_for_the_value_that_it_gave() {
    const HEAD: &str = "\
#define OUT static __attribute__((noinline))
int state, cells[4]; static const int fixed[4] = { 3, 1, 4, 1 };
int ask(int); void end(int) __attribute__((noreturn));
OUT int loops(int n) { int r = 0; while (n-- > 0) r = r * 3 + n; return r; }
OUT int listed(int n) { int r = 1; for (int i = 0; i < n; i++) r = r * 5 + fixed[i & 3]; return r; }
OUT int own(int n) { int t[8]; for (int i = 0; i < 8; i++) t[i] = i * n; for (int i = 0; i < n; i++) t[i & 7] += t[(i + 3) & 7]; return t[n & 7]; }
OUT int calls(int n) { int r = 0; for (int i = 0; i < n; i++) r += loops(i) ^ listed(i); return r; }
OUT int ends(int n) { if (n > 99) { state++; end(n); } return calls(n); }
OUT int odd(int n);
OUT int even(int n) { return n > 0 ? odd(n - 1) * 3 + 1 : loops(-n); }
OUT int odd(int n) { return n > 0 ? even(n - 1) * 5 + 2 : 7; }
OUT double real(double x, int n) { while (n-- > 0) x = x * x - 1; return x; }
OUT long wide(long n) { long r = 1; while (n > 1) r += n, n >>= 1; return r; }
OUT int writes(int n) { int r = loops(n); if (r == 5) state = n; return r; }
OUT int prints(int n) { int r = loops(n); if (r == 5) ask(n); return r; }
OUT int reads(int n) { int r = loops(n); return r == 5 ? state : r; }
OUT int looks(int n) { int r = 0; for (int i = 0; i < n; i++) r += cells[i & 3]; return r; }
OUT int fresh(int n) { volatile int v = n; int r = loops(n); return r + v; }
OUT int through(int n) { int r = loops(n); return r + writes(r); }
__attribute__((weak, noinline)) int weak(int n) { int r = 0; while (n-- > 0) r = r * 7 + n; return r; }
";
    let twice = |name: &str| {
        alloc::format!(
            "{HEAD}int f(int n) {{ int r = {name}(n); state = r; return r + {name}(n) * 3; }}\n"
        )
    };
    let mut cases: Vec<(String, usize)> = Vec::new();
    for name in ["loops", "listed", "own", "calls", "ends", "even"] {
        cases.push((twice(name), 1));
    }
    for name in [
        "writes", "prints", "reads", "looks", "fresh", "through", "weak", "ask",
    ] {
        cases.push((twice(name), 2));
    }
    for (body, calls) in [
        (
            "double f(double x, int n) { return real(x, n) + real(x, n) * 0.5; }",
            1,
        ),
        (
            "long f(long n, int k) { long r = wide(n + 1); if (k) r += wide(n + 1) * k; return r; }",
            1,
        ),
        (
            "long f(long n, int k) { long r = wide(n); for (int i = 0; i < k; i++) r = r * 3 + wide(n); return r; }",
            1,
        ),
        (
            "int f(long n) { return loops((int)n) + loops((unsigned)n) * 3; }",
            1,
        ),
        (
            "long f(long n) { return wide(n) + wide(n + (1L << 32)) * 3; }",
            2,
        ),
        ("int f(int n) { return loops(n) + loops(n + 1) * 3; }", 2),
        (
            "int f(int n, int k) { int r = 1; if (k) r = loops(n); return r + loops(n) * 3; }",
            2,
        ),
        (
            "int f(int n, int k) { return k ? loops(n) * 3 : loops(n) + 1; }",
            2,
        ),
    ] {
        cases.push((alloc::format!("{HEAD}{body}\n"), calls));
    }
    let mut m = Misses::default();
    for (src, calls) in &cases {
        let body = src.lines().last().unwrap_or_default();
        let ws = a64(src, "f");
        let is_call = |w: &&u32| **w & 0xFC00_0000 == 0x9400_0000;
        let made = ws.iter().filter(is_call).count();
        m.expect(made == *calls, || {
            format!("aarch64, {made} calls for {calls}: {body}")
        });
        let made = x64(src, "f").iter().filter(|i| i.op == 0xE8).count();
        m.expect(made == *calls, || {
            format!("x86-64, {made} calls for {calls}: {body}")
        });
    }
    m.finish();
}

/// A function returning nothing ends in its last call: a library call and a
/// call to another function both become the jump that returns to its caller.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_void_functions_last_call_is_a_jump() {
    const SRC: &str = "#include <stdlib.h>\n\
void note(int);\n\
void release(void *p) { free(p); }\n\
void forward(int x) { note(x + 1); note(x); }\n";
    use super::codegen::function_bytes;
    let obj = object_at(SRC, Target::LinuxX64, true);
    for (name, calls) in [("release", 0), ("forward", 1)] {
        let insns = x64_insns(&function_bytes(&obj, name));
        // A function whose only call is the tail call keeps no frame.
        assert_eq!(insns.len() == 1, calls == 0, "{name}");
        assert!(
            insns.last().is_some_and(X64Insn::is_jmp),
            "{name} ends in a call"
        );
        assert_eq!(
            insns.iter().filter(|i| i.op == 0xE8).count(),
            calls,
            "{name}"
        );
    }
}

/// AArch64 makes the tail calls x86-64 makes: a returned call, a library
/// call whose result needs no extension and a void function's last call end
/// the function as `b`, with no `bl` and no `ret`.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_call_in_tail_position_is_a_branch() {
    const SRC: &str = "#include <stdlib.h>\n\
#include <string.h>\n\
long ext(char *);\n\
void note(int);\n\
long pass(char *s) { return ext(s); }\n\
size_t length(const char *s) { return strlen(s); }\n\
void release(void *p) { free(p); }\n\
void forward(int x) { note(x + 1); note(x); }\n";
    use super::codegen::function_words;
    let obj = object_at(SRC, Target::LinuxAarch64, true);
    let b = |w: &u32| w & 0xFC00_0000 == 0x1400_0000;
    let bl = |w: &u32| w & 0xFC00_0000 == 0x9400_0000;
    for (name, calls) in [("pass", 0), ("length", 0), ("release", 0), ("forward", 1)] {
        let words = function_words(&obj, name);
        // A function whose only call is the tail call keeps no frame.
        assert_eq!(words.len() == 1, calls == 0, "{name}: {words:08x?}");
        assert!(words.last().is_some_and(b), "{name} ends in a return");
        assert_eq!(words.iter().filter(|w| bl(w)).count(), calls, "{name}");
    }
}

/// A floating constant a reader takes in an xmm register is built there:
/// +0.0 by a zeroing xor, the rest by a load of a read-only literal of its
/// precision, with no general register between.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_floating_constant_is_built_in_an_xmm_register() {
    const SRC: &str = "double mix(double a, double b, double t) { return a * (1.0 - t) + b * t; }\n\
float half(float x) { return 0.5f - x; }\n\
double clamp0(double x) { return x > 0.0 ? x : 0.0; }\n";
    use super::codegen::function_bytes;
    let obj = object_at(SRC, Target::LinuxX64, true);
    // `movss` / `movsd disp32(%rip), %xmm`.
    let literal =
        |i: &X64Insn| i.op == 0x0F10 && i.modrm.is_some_and(|m| m >> 6 == 0 && m & 7 == 5);
    let zeroes = |i: &X64Insn| i.op == 0x0F57 && i.reg_form() && i.regs().0 == i.regs().1;
    for (name, built) in [
        ("mix", literal as fn(&X64Insn) -> bool),
        ("half", literal),
        ("clamp0", zeroes),
    ] {
        let insns = x64_insns(&function_bytes(&obj, name));
        // `movq %r64, %xmm` or `movd %r32, %xmm`.
        assert!(!insns.iter().any(|i| i.op == 0x0F6E), "{name}: {insns:x?}");
        assert!(insns.iter().any(built), "{name}: {insns:x?}");
    }
}

/// A constant vector is a read-only literal: on x86-64 the memory operand of
/// the operation that reads it, on AArch64 one load, without a general
/// register for its value.
#[cfg(all(badc_x86_64, badc_aarch64, feature = "optimizer"))]
#[test]
fn a_constant_vector_is_a_literal() {
    const SRC: &str = "typedef unsigned v4u __attribute__((vector_size(16)));\n\
typedef unsigned v8u __attribute__((vector_size(32)));\n\
v4u add(v4u x) { return x + (v4u){1, 2, 3, 0x89ABCDEF}; }\n\
v4u equal(v4u x) { return (v4u){0x12345, 0x12345, 0x12345, 0x12345} ^ x; }\n\
v4u lanes(v4u x) { unsigned k = 0x12345; return (v4u){k, k, k, k} ^ x; }\n\
v8u wide(v8u x) { return x + (v8u){1, 2, 3, 4, 1, 2, 3, 4}; }\n";
    let mut m = Misses::default();
    for name in ["add", "equal", "lanes", "wide"] {
        let x = x64(SRC, name);
        let rip = |i: &X64Insn| i.modrm.is_some_and(|m| m >> 6 == 0 && m & 7 == 5);
        // The operation and `ret`.
        m.expect(x.len() == 2 && rip(&x[0]), || {
            format!("x86-64 {name}: {x:x?}")
        });
    }
    // `adrp`, `ldr q`, the operation, and `ret`. Lanes that differ are a load
    // from the data that the compound literal initializes.
    let a = a64(SRC, "lanes");
    let loads = a.iter().filter(|&&w| w & 0xFFC0_0000 == 0x3DC0_0000);
    m.expect((a.len(), loads.count()) == (4, 1), || {
        format!("AArch64 lanes: {a:08x?}")
    });
    m.finish();
}

/// A linker reads a section-symbol reference into a mergeable section as the
/// element at the symbol plus the addend, so no reference enters one ahead of
/// its start: an x86-64 literal load, whose addend carries -4, reaches plain
/// read-only data, and an AArch64 page reference its mergeable constants.
#[cfg(feature = "optimizer")]
#[test]
fn no_section_reference_lands_ahead_of_a_mergeable_element() {
    // Patterns no immediate form builds, so each is a literal on both targets.
    const SRC: &str = "double scale(double x) { return x * 3.14159 + 0.1; }\n\
float shrink(float x) { return x * 0.3f; }\n";
    use crate::badc_backend::linker::relocatable::{EtSymRef, parse_et_rel};
    use crate::badc_backend::object::elf_abi::{SHF_MERGE, STT_SECTION};
    for &target in super::ELF_TARGETS {
        let obj = parse_et_rel(&object_at(SRC, target, true), "a.o").expect("parse");
        let mut literal_refs = 0;
        for r in obj.sections.iter().flat_map(|s| &s.relocs) {
            let sym = &obj.symbols[r.sym as usize];
            let EtSymRef::Section(i) = sym.sec else {
                continue;
            };
            let into = &obj.sections[i];
            if into.name.starts_with(".rodata.cst") {
                literal_refs += 1;
            }
            if sym.kind == STT_SECTION && into.flags & SHF_MERGE != 0 {
                assert!(
                    sym.value as i64 + r.addend >= 0,
                    "{target:?}: {} + {} ahead of {}",
                    sym.value,
                    r.addend,
                    into.name
                );
            }
        }
        assert!(literal_refs > 0, "{target:?}: no literal reference");
    }
}

/// An early return `__builtin_expect` predicts follows its test, ahead of
/// the frame, and the test branches to the frame path; an unpredicted one
/// is placed after the body.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_predicted_early_return_follows_its_test() {
    const SRC: &str = "void slow(int);\n\
int hinted(int x) { if (__builtin_expect(x > 0, 1)) return x; slow(x); return 0; }\n\
int plain(int x) { if (x > 0) return x; slow(x); return 0; }\n";
    use super::codegen::{function_bytes, function_words};
    let obj = object_at(SRC, Target::LinuxX64, true);
    for (name, predicted) in [("hinted", true), ("plain", false)] {
        let insns = x64_insns(&function_bytes(&obj, name));
        let ret = insns.iter().position(|i| i.op == 0xC3);
        // `push rbp`, or `sub rsp` or the pad `push rax` in a frame with no
        // pointer.
        let push = (insns.iter()).position(|i| {
            matches!(i.op, 0x50 | 0x55) && i.rex == 0 || i.op == 0x83 && i.modrm == Some(0xEC)
        });
        assert!(insns.first().is_some_and(|i| !i.is_jcc()), "{name}");
        assert!(
            insns.get(1).is_some_and(X64Insn::is_jcc),
            "{name}: a test, then its branch"
        );
        assert_eq!(ret < push, predicted, "{name}");
    }
    let obj = object_at(SRC, Target::LinuxAarch64, true);
    for (name, predicted) in [("hinted", true), ("plain", false)] {
        let words = function_words(&obj, name);
        let ret = words.iter().position(|&w| w == 0xD65F_03C0);
        let stp = words.iter().position(|&w| a64_is_frame_record(w));
        assert!(stp.is_some(), "{name}: {words:08x?}");
        assert_eq!(ret < stp, predicted, "{name}: {words:08x?}");
    }
}

/// A scalar square root, rounding or precision conversion into a register
/// apart from its source takes the VEX form, whose other lanes come from
/// the source: the SSE form merges into the destination and so waits on
/// that register's last writer.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_scalar_unary_op_apart_from_its_source_reads_no_destination() {
    const SRC: &str = "double s(double x) { return __builtin_sqrt(x) + x; }\n\
float t(float x) { return __builtin_truncf(x) * x; }\n\
double w(float x) { return (double)x * x; }\n\
float n(double x) { return (float)x * (float)(x * 3.0); }\n";
    let unary = |i: &X64Insn| matches!(i.op, 0x0F51 | 0x0F5A | 0x3A0A | 0x3A0B);
    for name in ["s", "t", "w", "n"] {
        let insns = x64(SRC, name);
        assert!(insns.iter().any(unary), "{name}: {insns:x?}");
        let merging = |i: &X64Insn| unary(i) && !i.vex && i.regs().0 != i.regs().1;
        assert!(!insns.iter().any(merging), "{name}: {insns:x?}");
    }
}

/// A big-endian 64-bit value assembled from its bytes, with the `int`
/// shifts of the usual idiom and the two halves summed, is one load and a
/// byte reversal.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_big_endian_word_built_from_bytes_is_one_load() {
    const SRC: &str = "unsigned long long be64(const unsigned char *p) {\n\
    unsigned long long x = ((unsigned)p[0] << 24) | (p[1] << 16) | (p[2] << 8) | p[3];\n\
    unsigned y = ((unsigned)p[4] << 24) | (p[5] << 16) | (p[6] << 8) | p[7];\n\
    return (x << 32) + y;\n\
}\n";
    let insns = x64(SRC, "be64");
    // `movq (%rdi), %rax; bswapq %rax; retq`.
    assert_eq!(insns.len(), 3, "{insns:x?}");
    assert!(
        insns.iter().any(|i| (0x0FC8..=0x0FCF).contains(&i.op)),
        "{insns:x?}"
    );
    let ws = a64(SRC, "be64");
    // `ldr x0, [x0]; rev x0, x0; ret`.
    assert_eq!(ws.len(), 3, "{ws:08x?}");
    assert!(
        ws.iter().any(|&w| w & 0xFFFF_FC00 == 0xDAC0_0C00),
        "{ws:08x?}"
    );
}

/// An index scaled once for two arrays, of integers or of doubles, folds
/// into both accesses: no shift or address add stays in the loop.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_shared_scaled_index_folds_into_every_access() {
    const SRC: &str = "void icopy(int *a, const int *b, int n) {\n\
    for (int i = 0; i < n; i++) a[i] = b[i] + 1;\n\
}\n\
void fscale(double *a, const double *b, double x, int n) {\n\
    for (int i = 0; i < n; i++) a[i] = b[i] * x;\n\
}\n";
    let whole = (usize::MAX, usize::MAX);
    let x_obj = scalar_object(SRC, Target::LinuxX64, whole);
    let a_obj = scalar_object(SRC, Target::LinuxAarch64, whole);
    for name in ["icopy", "fscale"] {
        let insns = x64_insns(&function_bytes(&x_obj, name));
        // `shl` by an immediate, or an `add` / `lea` forming an address.
        let shl =
            |i: &X64Insn| matches!(i.op, 0xC1 | 0xD1) && i.modrm.is_some_and(|m| (m >> 3) & 7 == 4);
        assert!(!insns.iter().any(shl), "{name}: {insns:x?}");
        assert!(!insns.iter().any(|i| i.op == 0x8D), "{name}: {insns:x?}");
        let ws = function_words(&a_obj, name);
        // `lsl Xd, Xn, #k` is `ubfm`; a register-offset access carries the scale.
        let lsl = |w: &u32| w & 0xFFC0_0000 == 0xD340_0000;
        assert!(!ws.iter().any(lsl), "{name}: {ws:08x?}");
    }
}

/// A 16-byte FMA row takes the VEX lowering the wide rows take, and a result
/// it spills is stored as 16 bytes: a 32-byte store overwrote the slot
/// beside it, with another value live there.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn x64_a_spilled_16_byte_fma_result_takes_16_bytes() {
    const SRC: &str = "#include <immintrin.h>\n\
__m128 k(__m128 a, __m128 b, __m128 c, __m128 d) {\n\
    __m128 x = _mm_fmadd_ps(a, b, c), y = _mm_fmsub_ps(b, c, d), z = _mm_fnmadd_ps(c, d, a);\n\
    return _mm_add_ps(_mm_add_ps(x, y), _mm_add_ps(z, a));\n\
}\n";
    use super::codegen::function_bytes;
    let obj = object_with_pool(SRC, Target::LinuxX64, (2, 2));
    let bytes = function_bytes(&obj, "k");
    let insns = x64_insns(&bytes);
    // VEX.L, the 256-bit form: bit 2 of the last VEX prefix byte.
    let ymm = |i: &X64Insn| {
        i.vex
            && match bytes[i.at] {
                0xC5 => bytes[i.at + 1] & 4 != 0,
                _ => bytes[i.at + 2] & 4 != 0,
            }
    };
    let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5)) && !i.reg_form();
    assert!(insns.iter().any(frame), "nothing spilled: {insns:x?}");
    assert!(!insns.iter().any(ymm), "{insns:x?}");
}

/// A floating load whose one reader is the next instruction, an add,
/// subtract, multiply, divide or fused multiply-add, is that reader's
/// memory operand, through a pointer and through a scaled index.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_floating_load_read_once_is_its_readers_memory_operand() {
    const SRC: &str = "double scale(double a, const double *p) { return a * p[2]; }\n\
float less(float a, const float *p, long i) { return a - p[i]; }\n\
double fuse(double a, const double *p, double c, long i) { return a * p[i] + c; }\n\
double dot(const double *x, const double *y, int n) {\n\
    double s = 0;\n\
    for (int i = 0; i < n; i++) s += x[i] * y[i];\n\
    return s;\n\
}\n";
    use super::codegen::function_bytes;
    let obj = object_at(SRC, Target::LinuxX64, true);
    // movsd / movss / vmovq into a register: a load of its own.
    let fp_load = |i: &X64Insn| matches!(i.op, 0x0F10 | 0x0F7E) && !i.reg_form();
    let mem_op = |i: &X64Insn, ops: &[u16], indexed: bool| {
        i.vex
            && ops.contains(&i.op)
            && !i.reg_form()
            && i.sib.is_some_and(|s| s >> 3 & 7 != 4) == indexed
    };
    for (name, ops, indexed, loads) in [
        ("scale", &[0x0F59u16][..], false, 0),
        ("less", &[0x0F5C][..], true, 0),
        ("fuse", &[0x3899, 0x38A9, 0x38B9][..], true, 0),
        ("dot", &[0x0F59][..], true, 1),
    ] {
        let insns = x64_insns(&function_bytes(&obj, name));
        assert!(
            insns.iter().any(|i| mem_op(i, ops, indexed)),
            "{name}: no memory operand: {insns:x?}"
        );
        assert_eq!(
            insns.iter().filter(|i| fp_load(i)).count(),
            loads,
            "{name}: {insns:x?}"
        );
    }
}

/// A floating constant every reader of which takes a memory operand is read
/// off its read-only literal by each and holds no register, a comparison
/// reading it on the side `[u]comis` takes from memory included.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_floating_constant_read_by_arithmetic_is_a_literal_operand() {
    const SRC: &str = "double lit(double a, double b) { return (a + 2.0) * (b - 2.0) + a * 0.5; }\n\
float flit(float a, float b) { return (a + 2.0f) / (b * 3.0f); }\n\
int cmp(double a, double b) { return a + 2.0 < b * 2.0 && a > 2.0; }\n";
    use super::codegen::function_bytes;
    let obj = object_at(SRC, Target::LinuxX64, true);
    let rip = |i: &X64Insn| i.modrm.is_some_and(|m| m & 0xC7 == 0x05);
    // movsd / movss off rip: a constant loaded into a register.
    let literal_load = |i: &X64Insn| i.op == 0x0F10 && rip(i);
    let arith = |i: &X64Insn| i.vex && matches!(i.op, 0x0F58 | 0x0F59 | 0x0F5C | 0x0F5E);
    // `comisd` / `ucomisd` / `comiss` / `ucomiss`.
    let compare = |i: &X64Insn| matches!(i.op, 0x0F2E | 0x0F2F);
    for (name, loads) in [("lit", 0), ("flit", 0), ("cmp", 0)] {
        let insns = x64_insns(&function_bytes(&obj, name));
        assert_eq!(
            insns.iter().filter(|i| literal_load(i)).count(),
            loads,
            "{name}: {insns:x?}"
        );
        if loads == 0 {
            assert!(
                insns
                    .iter()
                    .any(|i| (arith(i) || matches!(i.op, 0x3899..=0x38BF)) && rip(i)),
                "{name}: no literal operand: {insns:x?}"
            );
        }
    }
    let insns = x64_insns(&function_bytes(&obj, "cmp"));
    assert!(
        insns.iter().any(|i| compare(i) && rip(i)),
        "cmp: no literal compare: {insns:x?}"
    );
}

/// A product that is added to a sum from the iteration ahead stays apart, so
/// that only the addition is in the chain. It is fused where the sum is not
/// carried, and where it is one of the values the product is formed from, as
/// the product is in the chain then.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_sum_that_a_loop_carries_is_not_fused_with_its_product() {
    const SRC: &str = "double dot(const double *a, const double *b, int n) {\n\
    double s = 0; for (int i = 0; i < n; i++) s += a[i] * b[i]; return s; }\n\
float less(const float *a, const float *b, float s, int n) {\n\
    for (int i = 0; i < n; i++) s -= a[i] * b[i]; return s; }\n\
double twice(const double *a, const double *b, int n) {\n\
    double s = 0;\n\
    for (int i = 0; i < n; i++) { s += a[i] * 3; s = b[i] * 5 + s; }\n\
    return s; }\n\
double addend(const double *a, const double *b, int n) {\n\
    double s = 0; for (int i = 0; i < n; i++) s += a[i] * b[i] + b[i + 1]; return s; }\n\
double horner(const double *a, double x, int n) {\n\
    double r = 0; for (int i = 0; i < n; i++) r = r * x + a[i]; return r; }\n\
double spring(double x, double v, double dt, int n) {\n\
    for (int i = 0; i < n; i++) { v -= dt * x; x += dt * v; } return x; }\n\
void axpy(double *y, const double *x, double k, int n) {\n\
    for (int i = 0; i < n; i++) y[i] += k * x[i]; }\n\
double last(const double *a, double x, double y, int n) {\n\
    double s = 0; for (int i = 0; i < n; i++) s += a[i]; return x * y + s; }\n";
    for &target in super::ELF_TARGETS {
        for (name, is_fused) in [
            ("dot", false),
            ("less", false),
            ("twice", false),
            ("addend", true),
            ("horner", true),
            ("spring", true),
            ("axpy", true),
            ("last", true),
        ] {
            let dump = ssa_dump_for(SRC, name, target, true);
            assert_eq!(
                dump.contains("Fma {"),
                is_fused,
                "{target:?} {name}: {dump}"
            );
        }
    }
}

/// A fused multiply-add writes its result over an operand dying at it, the
/// VEX forms taking any of the three: no register copy precedes one.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_fused_multiply_add_result_takes_a_dying_operands_register() {
    const SRC: &str = "double k(double a, double b, double c, double d) {\n\
    double t = a * b + c;\n\
    double u = t * d - 2.5;\n\
    return u * u + t;\n\
}\n";
    use super::codegen::function_bytes;
    let obj = object_at(SRC, Target::LinuxX64, true);
    let insns = x64_insns(&function_bytes(&obj, "k"));
    // movaps / movapd / movsd between xmm registers.
    let copy = |i: &X64Insn| matches!(i.op, 0x0F28 | 0x0F10) && i.reg_form();
    assert!(!insns.iter().any(copy), "{insns:x?}");
    assert_eq!(
        insns
            .iter()
            .filter(|i| matches!(i.op, 0x3899..=0x38BF))
            .count(),
        3,
        "{insns:x?}"
    );
}

/// An integer converted to `double` in a loop is converted once ahead of
/// it; under `FENV_ACCESS` on, where a conversion is an operation on the
/// environment, it stays.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_narrow_integer_converted_in_a_loop_is_converted_before_it() {
    const BODIES: &str = "void addk(double *a, const double *b, int k, int n) {\n\
    for (int i = 0; i < n; i++) a[i] = b[i] + (double)k;\n\
}\n\
void addu(double *a, const double *b, unsigned k, int n) {\n\
    for (int i = 0; i < n; i++) a[i] = b[i] * (double)k;\n\
}\n\
void addl(double *a, const double *b, long k, int n) {\n\
    for (int i = 0; i < n; i++) a[i] = b[i] + (double)k;\n\
}\n";
    let on = format!("#pragma STDC FENV_ACCESS ON\n{BODIES}");
    let mut m = Misses::default();
    let cases = [("addk", false), ("addu", false), ("addl", false)]
        .map(|c| (BODIES, c))
        .into_iter()
        .chain([("addk", true), ("addu", true), ("addl", true)].map(|c| (on.as_str(), c)));
    for (src, (name, inside)) in cases {
        let insns = x64(src, name);
        // The loop: from a backward branch's target to the branch.
        let body = insns
            .iter()
            .find(|i| i.is_jcc() && i.target() < i.at)
            .map(|b| (b.target(), b.at));
        // `cvtsi2sd`.
        let in_loop = insns
            .iter()
            .any(|i| i.op == 0x0F2A && body.is_some_and(|(lo, hi)| (lo..hi).contains(&i.at)));
        m.expect(body.is_some() && in_loop == inside, || {
            format!(
                "x86-64 {name} on={}: converts in the loop: {in_loop}: {insns:x?}",
                src != BODIES
            )
        });
        let ws = a64(src, name);
        let body = ws.iter().enumerate().find_map(|(k, &w)| {
            a64_branch(w, k).and_then(|(t, _)| (t < k as i64).then_some((t as usize, k)))
        });
        // `scvtf` / `ucvtf` from a general register to a double.
        let cvt = |w: u32| w & 0x7FFE_FC00 == 0x1E62_0000;
        let in_loop = ws
            .iter()
            .enumerate()
            .any(|(k, &w)| cvt(w) && body.is_some_and(|(lo, hi)| (lo..hi).contains(&k)));
        m.expect(body.is_some() && in_loop == inside, || {
            format!(
                "aarch64 {name} on={}: converts in the loop: {in_loop}: {ws:08x?}",
                src != BODIES
            )
        });
    }
    m.finish();
}

/// A parameter live across a call and across a division, which writes
/// rdx:rax, is saved around the call in a register the division leaves
/// alone: no push and pop of rdx surround the `idiv`.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_value_saved_around_a_call_avoids_the_registers_a_division_writes() {
    const SRC: &str = "int add64(long *a, long b);\n\
long f(long a, long b, long *out, int op) {\n\
    long iA = a, iB = b;\n\
    if (op == 1) {\n\
        if (add64(&iB, iA)) return 0;\n\
    } else {\n\
        if (iB == -1) iB = 1;\n\
        iA %= iB;\n\
        iB = iA;\n\
    }\n\
    *out = iB;\n\
    return 1;\n\
}\n";
    let insns = x64(SRC, "f");
    // `push %rdx` / `pop %rdx`.
    let rdx = |i: &X64Insn| matches!(i.op, 0x52 | 0x5A) && i.rex & 1 == 0;
    assert!(insns.iter().any(|i| i.op == 0xF7), "a division: {insns:x?}");
    assert!(!insns.iter().any(rdx), "{insns:x?}");
}

/// A recursion accumulating its result with `|` becomes a loop as one
/// accumulating with `+` does: no call to itself is left.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_bitwise_accumulating_recursion_is_a_loop() {
    const SRC: &str = "int load_le32(const unsigned char *p, int i) {\n\
    if (i >= 4) return 0;\n\
    return ((int)p[i] << (8 * i)) | load_le32(p, i + 1);\n\
}\n";
    let insns = x64(SRC, "load_le32");
    assert!(!insns.iter().any(|i| i.op == 0xE8), "{insns:x?}");
}

/// A constant call fits the memoized evaluator's budget independently of
/// the number of self-inline rounds the target register bank permits.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn ipsccp_memoizes_self_calls_before_target_dependent_expansion() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_reporting};
    let src = "static long fib(int n) { if (n < 2) return (long)n;
                   return fib(n - 1) + fib(n - 2); }
               int main(void) { return fib(20) != 6765; }";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        #[cfg(feature = "target-wasm")]
        Target::Wasm32,
    ] {
        let opts = CompileOptions::default().with_optimize(true);
        let program = Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap();
        let native = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
                .with_optimize()
                .with_dump_ssa()
                .with_verify_ssa()
        };
        let dump = emit_native_reporting(program, target, native, None)
            .unwrap()
            .ssa_dump;
        let body = dump.split_once("; name=main\n").expect("main").1;
        let main = body.split("\n; ").next().unwrap();
        assert!(
            !main.contains("Call {") && main.contains("Imm(0)"),
            "{target:?}: {main}"
        );
    }
}

/// A small self-recursive function goes into its own recursive call a few
/// levels deep, its tail calls loops by then: `walk`'s spliced levels are
/// nested loops around the one call left. One with more values live across
/// its recursive call than the callee-saved registers hold, levels deep,
/// keeps its call: `place` still has its one loop.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_small_recursion_goes_into_itself_while_its_values_fit_the_saved_registers() {
    const SRC: &str = "long walk(int n) { if (n < 2) return n; return walk(n - 1) + walk(n / 2); }\n\
long place(unsigned cols, unsigned left, unsigned right, unsigned full) {\n\
    if (cols == full) return 1;\n\
    long count = 0;\n\
    unsigned free_squares = full & ~(cols | left | right);\n\
    while (free_squares != 0) {\n\
        unsigned bit = free_squares & -free_squares;\n\
        free_squares ^= bit;\n\
        count += place(cols | bit, (left | bit) << 1, (right | bit) >> 1, full);\n\
    }\n\
    return count;\n\
}\n";
    let back = |name: &str| {
        let insns = x64(SRC, name);
        insns
            .iter()
            .filter(|i| (i.is_jcc() || i.is_jmp()) && i.target() < i.at)
            .count()
    };
    assert!(
        back("walk") >= 2,
        "walk keeps one loop: {:x?}",
        x64(SRC, "walk")
    );
    assert_eq!(back("place"), 1, "{:x?}", x64(SRC, "place"));
}

/// An `always_inline` function calling itself is not spliced into itself:
/// the mandatory splice has no level bound, so the compile would not end.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn an_always_inline_recursion_is_not_spliced_into_itself() {
    const SRC: &str = "__attribute__((always_inline)) static int rec(int n) {\n\
    return n <= 1 ? 1 : n * rec(n - 1);\n\
}\n\
int main(void) { return rec(5) & 1; }\n";
    let insns = x64(SRC, "main");
    assert!(!insns.is_empty());
}

/// A constant-size copy into a local read back whole right after is one
/// load from the source: no frame slot, no store, no reload.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_value_copied_out_by_memcpy_is_loaded_from_its_source() {
    const SRC: &str = "#include <string.h>\n\
#include <stdint.h>\n\
static inline uint32_t read_u32(const uint16_t *p) { uint32_t v; memcpy(&v, p, sizeof v); return v; }\n\
static inline uint64_t read_u64(const uint16_t *p) { uint64_t v; memcpy(&v, p, sizeof v); return v; }\n\
uint64_t f(const uint16_t *p) { return read_u32(p + 1) + read_u64(p + 3); }\n";
    let insns = x64(SRC, "f");
    let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5)) && !i.reg_form();
    assert!(!insns.iter().any(frame), "{insns:x?}");
    let loads = insns
        .iter()
        .filter(|i| i.op == 0x8B && !i.reg_form())
        .count();
    assert_eq!(loads, 2, "{insns:x?}");
}

/// A conditional of struct type reads the value its arm stored: no object
/// in the frame, no store and reload through the chosen address.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_struct_conditional_reads_its_arm_without_the_frame() {
    const SRC: &str = "typedef struct { unsigned long bits; } Ref;\n\
static inline Ref borrow(void *p) { Ref r = { (unsigned long)p | 1 }; return r; }\n\
static inline Ref steal(void *p) { Ref r = { (unsigned long)p }; return r; }\n\
unsigned long pick(void *p, int c) { Ref r = c ? borrow(p) : steal(p); return r.bits; }\n";
    let insns = x64(SRC, "pick");
    let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5)) && !i.reg_form();
    assert!(!insns.iter().any(frame), "{insns:x?}");
}

/// An inlined function's two `return` statements each hand back the
/// address of their own object; the caller's copy reads it a jump past the
/// merge, which takes each object's value, so neither stays in the frame.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_an_inlined_struct_return_reads_its_object_without_the_frame() {
    const SRC: &str = "typedef struct { unsigned long bits; } Ref;\n\
static inline Ref take(unsigned long *p) {\n\
  if (*p & 1) { Ref r = { (unsigned long)p | 1 }; return r; }\n\
  ++*p; Ref r = { (unsigned long)p }; return r; }\n\
unsigned long pair(unsigned long *p, unsigned long *q) {\n\
  Ref a = take(p); Ref b = take(q); return a.bits ^ b.bits; }\n";
    let insns = x64(SRC, "pair");
    let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5)) && !i.reg_form();
    assert!(!insns.iter().any(frame), "{insns:x?}");
}

/// A one-word aggregate passed by value takes the register a scalar of its
/// bank takes, so the call reads its value and the object is no frame slot.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_one_word_aggregate_argument_is_passed_without_the_frame() {
    const SRC: &str = "typedef struct { unsigned long bits; } Ref;\n\
void close_ref(Ref r);\n\
void drop(unsigned long *p) { Ref r = { *p | 1 }; close_ref(r); }\n";
    let insns = x64(SRC, "drop");
    let frame = |i: &X64Insn| matches!(i.mem_base(), Some(4 | 5)) && !i.reg_form();
    assert!(!insns.iter().any(frame), "{insns:x?}");
}

/// An inlined function's objects end when it returns (C99 6.2.4p2), so the
/// arrays four splices pass to an external function share one storage
/// although each splice has slots of its own.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_escaped_objects_of_inlined_calls_share_storage() {
    const SRC: &str = "void sink(unsigned *p);\n\
static inline void fill(unsigned k) { unsigned a[4] = { k }; sink(a); }\n\
void many(void) { fill(1); fill(2); fill(3); fill(4); }\n";
    let insns = x64(SRC, "many");
    let frame: Vec<i64> = insns
        .iter()
        .filter(|i| matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC))
        .map(|i| i.imm)
        .collect();
    // With no frame pointer the `sub` takes the 8 bytes `push rbp` would.
    let record = if x64_frame_reg(&insns) == RBP { 0 } else { 8 };
    assert_eq!(frame, [16 + record], "{insns:x?}");
}

/// A word copied out of memory into a local, as a read of an unaligned
/// field is written, is a load of that width, so the local keeps no
/// address: with another local's address escaping, which leaves every
/// store to the frame in place, the loop stores nothing into the frame.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_word_copied_into_a_local_is_a_load_of_that_width() {
    const SRC: &str = "typedef unsigned short u16; typedef unsigned int u32;\n\
void *memcpy(void *d, const void *s, unsigned long n);\n\
static inline u32 read_u32(const u16 *p) { u32 v; memcpy(&v, p, sizeof v); return v; }\n\
void sink(u32 v); void keep(int *p);\n\
unsigned long words(const u16 *p, int n) {\n\
  int tag = n; keep(&tag); unsigned long s = 0;\n\
  for (int i = 0; i < n; i++) { u32 a = read_u32(p + i); sink(a); s += a; }\n\
  return s + tag; }\n";
    let insns = x64(SRC, "words");
    let fr = x64_frame_reg(&insns);
    let frame_address = |i: &&X64Insn| i.op == 0x8D && i.mem_base() == Some(fr);
    assert_eq!(insns.iter().filter(frame_address).count(), 1, "{insns:x?}");
}

/// A floating-point argument takes its register as a hint, as an integer
/// one does, so a value computed ahead of the arguments and passed on the
/// stack keeps out of the argument registers, and no argument is built in
/// one register to be moved to another.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_floating_arguments_are_built_in_their_registers() {
    const SRC: &str = "double reals(double a, double b, double c, double d, double e, \
double f, double g, double h, double t);\n\
double one(const double *x) { double t = x[0]; return reals(1, 2, 3, 4, 5, 6, 7, 8, t); }\n";
    let insns = x64(SRC, "one");
    let moves = |i: &&X64Insn| i.op == 0x0F28 && i.reg_form();
    assert_eq!(insns.iter().filter(moves).count(), 0, "{insns:x?}");
}

/// Straight-line (SLP) vectorization pairs aligned 64-byte `body` structs'
/// adjacent `x`/`y` and `vx`/`vy` double lanes into `V128` loads, FMAs, and
/// stores on both targets without extra `mov.16b` copies on AArch64, while
/// skipping 2-lane SLP on odd-stride 56-byte array elements that would split
/// cache lines across consecutive elements.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn slp_pairs_nbody_velocity_and_position_updates_on_both_targets() {
    const SRC: &str = "struct body { double x, y, z, pad, vx, vy, vz, mass; };\n\
double sqrt(double);\n\
void advance(struct body *b, int n, double dt) {\n\
    for (int i = 0; i < n; i++) {\n\
        struct body *bi = &b[i];\n\
        for (int j = i + 1; j < n; j++) {\n\
            struct body *bj = &b[j];\n\
            double dx = bi->x - bj->x, dy = bi->y - bj->y, dz = bi->z - bj->z;\n\
            double d2 = dx * dx + dy * dy + dz * dz;\n\
            double mag = dt / (d2 * sqrt(d2));\n\
            double mi = bi->mass * mag, mj = bj->mass * mag;\n\
            bi->vx -= dx * mj; bi->vy -= dy * mj; bi->vz -= dz * mj;\n\
            bj->vx += dx * mi; bj->vy += dy * mi; bj->vz += dz * mi;\n\
        }\n\
    }\n\
    for (int i = 0; i < n; i++) {\n\
        b[i].x += dt * b[i].vx;\n\
        b[i].y += dt * b[i].vy;\n\
        b[i].z += dt * b[i].vz;\n\
    }\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let dump = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || ssa_dump_for(SRC, "advance", target, true),
        );
        let v128_stores = dump
            .lines()
            .filter(|l| l.contains("Store {") && l.contains("kind=V128"))
            .count();
        // `bi->vxy`, `bj->vxy`, and `b[i].xy` each become one `V128` store.
        assert_eq!(v128_stores, 3, "{target:?}\n{dump}");
        // Shared `[dx, dy]` is computed once as a 16-byte `Fsub` `VecBinop`.
        let fsub_vec = dump
            .lines()
            .filter(|l| l.contains("VecBinop { op=Fsub, lane=F64, bytes=16"))
            .count();
        assert_eq!(fsub_vec, 1, "{target:?}\n{dump}");
    }
    // Odd 56-byte element stride (`56 % 16 != 0`) keeps 2-lane stores scalar.
    const ODD_STRIDE_SRC: &str = "struct body_odd { double x, y, z, vx, vy, vz, mass; };\n\
void step_odd(struct body_odd *b, int n, double dt) {\n\
    for (int i = 0; i < n; i++) {\n\
        b[i].x += dt * b[i].vx;\n\
        b[i].y += dt * b[i].vy;\n\
        b[i].z += dt * b[i].vz;\n\
    }\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let odd_dump = ssa_dump_for(ODD_STRIDE_SRC, "step_odd", target, true);
        assert!(
            !odd_dump.contains("kind=V128"),
            "odd 56-byte stride must stay scalar on {target:?}:\n{odd_dump}"
        );
    }
    // On AArch64, the accumulating `fmla` / `fmls` rows coalesce their
    // destination with the loaded `V128` accumulator, emitting zero `orr`
    // (`mov.16b`) register copies.
    let words = a64(SRC, "advance");
    let mov_v16b = words
        .iter()
        .filter(|&&w| (w & 0xFFE0_FC00) == 0x4EA0_1C00)
        .count();
    assert_eq!(mov_v16b, 0, "unexpected mov.16b in advance: {words:08x?}");

    // On x86-64 (AVX2 baseline), four adjacent `double` lanes pair into one
    // 32-byte `V256` load, add, and store.
    const QUAD_F64: &str = "struct d4 { double a, b, c, d; };\n\
void add4(struct d4 *restrict r, const struct d4 *restrict x, const struct d4 *restrict y) {\n\
    r->a = x->a + y->a; r->b = x->b + y->b;\n\
    r->c = x->c + y->c; r->d = x->d + y->d;\n\
}\n";
    let x64_dump = ssa_dump_for(QUAD_F64, "add4", Target::LinuxX64, true);
    assert!(
        x64_dump.contains("Store {") && x64_dump.contains("kind=V256"),
        "expected V256 store on x86-64:\n{x64_dump}"
    );
}

/// Eight words from registers take 22 instructions to become a vector of 32 bytes on
/// x86-64, which is more than the eight updates of memory that it would save.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn slp_weighs_what_a_wide_vector_of_values_costs() {
    const SRC: &str = "void eight(unsigned *p, unsigned a, unsigned b, unsigned c, unsigned d) {\n\
    p[0] ^= a; p[1] ^= b; p[2] ^= c; p[3] ^= d;\n\
    p[4] ^= a + b; p[5] ^= b + c; p[6] ^= c + d; p[7] ^= d + a;\n\
}\n";
    let dump = ssa_dump_for(SRC, "eight", Target::LinuxX64, true);
    assert!(!dump.contains("V256"), "{dump}");
    assert!(!dump.contains("bytes=32"), "{dump}");
}

/// Of two writes to one place in a block, each pairs with the write beside it that
/// is nearest. The read through `q` keeps both, as it may be of `a`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn slp_pairs_each_of_two_writes_to_a_place() {
    const SRC: &str = "double twice(double *a, const double *restrict d, const double *q, double m) {\n\
    a[0] += d[0] * m; a[1] += d[1] * m;\n\
    double s = *q;\n\
    a[0] += d[2] * m; a[1] += d[3] * m;\n\
    return s;\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let dump = ssa_dump_for(SRC, "twice", target, true);
        let stores = |kind: &str| {
            let is_store = |l: &&str| l.contains("Store {") && l.contains(kind);
            dump.lines().filter(is_store).count()
        };
        assert_eq!(stores("kind=V128"), 2, "{target:?}\n{dump}");
        assert_eq!(stores("kind=F64"), 0, "{target:?}\n{dump}");
    }
}

/// End-to-end execution check for SLP across `double`, `float`, `int`,
/// narrow `short` C integer promotion (`(a + b) >> 3`), and intervening
/// aliasing stores.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn slp_preserves_semantics_across_lanes_promotions_and_aliasing() {
    const SRC: &str = "struct pair { double x, y; };\n\
struct quadf { float a, b, c, d; };\n\
struct quadi { int a, b, c, d; };\n\
__attribute__((noinline)) void step_pair(struct pair *restrict p, const struct pair *restrict q, double k) {\n\
    p->x -= (p->x - q->x) * k;\n\
    p->y -= (p->y - q->y) * k;\n\
}\n\
__attribute__((noinline)) void quad_f32(struct quadf *restrict out, const struct quadf *restrict x, const struct quadf *restrict y) {\n\
    out->a = -(x->a * y->a);\n\
    out->b = -(x->b * y->b);\n\
    out->c = -(x->c * y->c);\n\
    out->d = -(x->d * y->d);\n\
}\n\
__attribute__((noinline)) void quad_i32(struct quadi *restrict out, const struct quadi *restrict x, const struct quadi *restrict y) {\n\
    out->a = (x->a + y->a) << 2;\n\
    out->b = (x->b + y->b) << 2;\n\
    out->c = (x->c + y->c) << 2;\n\
    out->d = (x->d + y->d) << 2;\n\
}\n\
__attribute__((noinline)) void narrow_promo(short *restrict out, const short *restrict x, const short *restrict y) {\n\
    out[0] = (short)((x[0] + y[0]) >> 3);\n\
    out[1] = (short)((x[1] + y[1]) >> 3);\n\
    out[2] = (short)((x[2] + y[2]) >> 3);\n\
    out[3] = (short)((x[3] + y[3]) >> 3);\n\
    out[4] = (short)((x[4] + y[4]) >> 3);\n\
    out[5] = (short)((x[5] + y[5]) >> 3);\n\
    out[6] = (short)((x[6] + y[6]) >> 3);\n\
    out[7] = (short)((x[7] + y[7]) >> 3);\n\
}\n\
__attribute__((noinline)) void may_alias(struct pair *p, struct pair *q) {\n\
    p->x = p->x + 1.0;\n\
    q->y = 99.0;\n\
    p->y = p->y + 2.0;\n\
}\n\
int main(void) {\n\
    struct pair p = { 10.0, 20.0 }, q = { 2.0, 4.0 };\n\
    step_pair(&p, &q, 0.5);\n\
    if (p.x != 6.0 || p.y != 12.0) return 1;\n\
    struct quadf xf = { 1.5f, -2.0f, 3.0f, 4.5f }, yf = { 2.0f, 3.0f, -4.0f, 2.0f }, of;\n\
    quad_f32(&of, &xf, &yf);\n\
    if (of.a != -3.0f || of.b != 6.0f || of.c != 12.0f || of.d != -9.0f) return 2;\n\
    struct quadi xi = { 1, -5, 10, 100 }, yi = { 2, 3, -4, 25 }, oi;\n\
    quad_i32(&oi, &xi, &yi);\n\
    if (oi.a != 12 || oi.b != -8 || oi.c != 24 || oi.d != 500) return 3;\n\
    short xs[8] = { 20000, -20000, 100, 7, 30000, -30000, 0, 15 };\n\
    short ys[8] = { 20000, -20000, 28, 9, 30000, -30000, 8, 1 };\n\
    short os[8];\n\
    narrow_promo(os, xs, ys);\n\
    if (os[0] != 5000 || os[1] != -5000 || os[4] != 7500 || os[5] != -7500) return 4;\n\
    struct pair same = { 1.0, 2.0 };\n\
    may_alias(&same, &same);\n\
    if (same.x != 2.0 || same.y != 101.0) return 5;\n\
    return 0;\n\
}\n";
    let program = crate::Compiler::with_options(
        SRC.to_string(),
        Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .expect("compile");
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .expect("jit_run_with_options");
    assert_eq!(status, 0);
}

#[cfg(feature = "optimizer")]
#[test]
fn loop_vec_uses_the_low_word_for_an_unsigned_trip_bound() {
    const SRC: &str = "
        __attribute__((noinline)) unsigned sum(const unsigned *p, unsigned n) {
            unsigned s = 0;
            for (unsigned i = 0; i < n; ++i) s += p[i];
            return s;
        }
        __attribute__((noinline)) unsigned low(const unsigned *p, unsigned long long n) {
            unsigned s = 0;
            for (unsigned i = 0; i < (unsigned)n; ++i) s += p[i];
            return s;
        }
        int main(void) {
            unsigned p[65], s = 0;
            for (unsigned i = 0; i < 65; ++i) p[i] = i + 1;
            for (unsigned i = 0; i <= 65; ++i) {
                if (sum(p, i) != s || low(p, 0x100000000ULL + i) != s) return 1;
                s += i + 1;
            }
            return 0;
        }";
    for &target in super::ELF_TARGETS {
        for name in ["sum", "low"] {
            let dump = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
                usize::MAX,
                usize::MAX,
                || ssa_dump_for(SRC, name, target, true),
            );
            assert!(dump.contains("VecBinop"), "{target:?} {name}: {dump}");
        }
    }
    let program = crate::Compiler::with_options(
        SRC.into(),
        Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .unwrap();
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(status, 0);
}

/// The checks of a constant number of iterations are decided: the first jump
/// is the one back to the head of the vector loop.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_constant_count_is_not_checked_before_the_vector_loop() {
    const SRC: &str = "void add(int *p, int n) { for (int k = 0; k < 43; k++) p[k] += n; }\n";
    let insns = x64(SRC, "add");
    let first = insns.iter().find(|i| i.is_jmp() || i.is_jcc());
    let is_back = first.is_some_and(|i| i.is_jcc() && i.target() <= i.at);
    assert!(is_back, "{insns:x?}");
}

/// A scalar that a loop reads through a pointer keeps it from the vectorizer
/// only where a store of the loop is known to write it: elsewhere a check
/// ahead of the vector loop finds the two apart. An array's address read from
/// memory in each iteration is such a scalar.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_scalar_read_through_a_pointer_is_checked_against_the_stores() {
    const SRC: &str = "typedef unsigned long word;\n\
struct view { double *data; };\n\
void scaled(double *x, const double *y, const double *by, word n) {\n\
    for (word i = 0; i < n; i++) x[i] += y[i] * *by;\n\
}\n\
void through(struct view *v, double by, word n) {\n\
    for (word i = 0; i < n; i++) v->data[i] *= by;\n\
}\n\
void own_element(double *x, word n) {\n\
    for (word i = 0; i < n; i++) x[i] += x[3];\n\
}\n\
void fill(double *table);\n\
void own_table(double *to, const double *x, word n) {\n\
    double table[3];\n\
    fill(table);\n\
    for (word i = 0; i < n; i++) to[i] = table[0] + x[i] * (table[1] + x[i] * table[2]);\n\
}\n\
void within_table(const double *x) {\n\
    double table[64];\n\
    fill(table);\n\
    for (word i = 0; i < 64; i++) table[i] = table[3] * x[i];\n\
    fill(table);\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        for (name, vector) in [
            ("scaled", true),
            ("through", true),
            ("own_table", true),
            ("own_element", false),
            ("within_table", false),
        ] {
            // The vectors take more registers than a capped bank has.
            let dump = with_default_registers(|| ssa_dump_for(SRC, name, target, true));
            assert_eq!(dump.contains("kind=V"), vector, "{target:?}\n{dump}");
        }
    }
}

/// A 64-bit counter below a bound that a 32-bit value and a constant make fits
/// in 32 bits, so that a subscript of its low word is the counter. Below any
/// 64-bit bound the low word can wrap, and the vectors have to end ahead of it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_counter_below_a_32_bit_bound_is_its_low_word() {
    const SRC: &str = "typedef long long big;\n\
void narrow(double *restrict x, const double *restrict y, int n) {\n\
    big end = (big)(n - 1) + 1;\n\
    for (big i = 0; i < end; i++) x[(int)i] += y[(int)i];\n\
}\n\
void any(double *restrict x, const double *restrict y, big end) {\n\
    for (big i = 0; i < end; i++) x[(int)i] += y[(int)i];\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        for (name, wraps) in [("narrow", false), ("any", true)] {
            let dump = ssa_dump_for(SRC, name, target, true);
            assert!(dump.contains("kind=V"), "{target:?}\n{dump}");
            // The iterations up to the wrap, and the fewer of those and all.
            assert_eq!(dump.contains("Select {"), wraps, "{target:?}\n{dump}");
        }
    }
}

/// The vector loop addresses the elements a constant apart from the lowest one,
/// in one register, where the displacement reaches them: on AArch64 a multiple
/// of 16 bytes, or less than 256. As a transfer adds the index itself there,
/// a few accesses keep a base each.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn elements_a_constant_apart_are_addressed_from_one_register() {
    const SRC: &str = "void relax(double *restrict to, const double *u, long n) {\n\
    for (long x = 1; x < n; x++) to[x] = u[x] + (u[x - 1] + u[x + 1] + u[x - 640] + u[x + 640]);\n\
}\n\
void wide(double *restrict to, const double *u, long n) {\n\
    for (long x = 4; x < n; x++)\n\
        to[x] = u[x - 4] + u[x - 3] + u[x - 2] + u[x - 1] + u[x] + u[x + 1] + u[x + 2]\n\
            + u[x - 640] + u[x + 640];\n\
}\n";
    for (target, relax, wide) in [(Target::LinuxX64, 1, 1), (Target::LinuxAarch64, 5, 2)] {
        for (name, loads, registers) in [("relax", 5, relax), ("wide", 9, wide)] {
            let dump = ssa_dump_for(SRC, name, target, true);
            let is_load = |l: &&str| l.contains("Load ") && l.contains("kind=V");
            let address = |l: &str| {
                l.split_once("addr=")
                    .map(|(_, r)| r.split([' ', ',']).next().map(String::from))
            };
            let mut from: Vec<_> = dump.lines().filter(is_load).map(address).collect();
            let count = from.len();
            from.sort();
            from.dedup();
            assert_eq!(
                (count, from.len()),
                (loads, registers),
                "{target:?}\n{dump}"
            );
        }
    }
}

/// The functions of `<math.h>` of constant arguments, also where the copies of
/// a loop make them constants, are values that no code computes. Under
/// `FENV_ACCESS` the operations stay (C17 F.8.4).
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn math_functions_of_constants_take_no_call() {
    const SRC: &str = "double pow(double, double);\n\
double k(void) {\n\
    return __builtin_sqrt(4.0) + __builtin_fabs(-2.0) + __builtin_floor(2.5) + pow(3.0, 3.0);\n\
}\n\
double powers[4];\n\
void fill(void) { for (int i = 0; i < 4; i++) powers[i] = pow(i + 1, 2.5); }\n\
double kept(void) {\n\
#pragma STDC FENV_ACCESS ON\n\
    return __builtin_sqrt(2.0) + pow(3.0, 0.5);\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let dump = |name| ssa_dump_for(SRC, name, target, true);
        for name in ["k", "fill"] {
            let dump = dump(name);
            let computes = dump.contains("Call") || dump.contains("Intrinsic");
            assert!(!computes, "{target:?}\n{dump}");
        }
        let kept = dump("kept");
        let computes = kept.contains("Call") && kept.contains("Intrinsic");
        assert!(computes, "{target:?}\n{kept}");
    }
}

/// An unsigned 64-bit value known to be below 2^63 converts to floating point
/// with the signed instruction, as x86-64 has no other; any other value takes
/// the sequence that halves it first.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_conversion_of_a_small_unsigned_value_has_no_branch() {
    const SRC: &str = "typedef unsigned long long word;\n\
double shifted(word x) { return (double)(x >> 3); }\n\
float product(unsigned x, unsigned y) { return (float)((word)x * (y & 0xffff)); }\n\
double tested(word x) { return x < 100 ? (double)x : 0.5; }\n\
double any(word x) { return (double)x; }\n";
    let conversions = |name| {
        let insns = x64(SRC, name);
        let is_conversion = |i: &&X64Insn| i.op == 0x0F2A;
        insns.iter().filter(is_conversion).count()
    };
    assert_eq!(
        ["shifted", "product", "tested", "any"].map(conversions),
        [1, 1, 1, 2]
    );
}

/// The smaller of two values is not above either of them, so a test for that
/// goes, and with it the call it guards. One against another value stays.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_minimum_is_not_tested_against_its_operands() {
    const SRC: &str = "void trap(void);\n\
int at_most(const int *p, unsigned long n, unsigned long at) {\n\
    unsigned long from = at < n ? at : n;\n\
    if (from > n) trap();\n\
    if (from > at) trap();\n\
    return p[from];\n\
}\n\
int half(const int *p, unsigned long n, unsigned long at) {\n\
    unsigned long from = at < n ? at : n;\n\
    if (from > n / 2) trap();\n\
    return p[from];\n\
}\n";
    let calls = |name| {
        let on_x64 = x64(SRC, name).iter().filter(|i| i.op == 0xE8).count();
        let is_call = |w: &&u32| **w & 0xFC00_0000 == 0x9400_0000;
        (on_x64, a64(SRC, name).iter().filter(is_call).count())
    };
    assert_eq!(calls("at_most"), (0, 0));
    assert_eq!(calls("half"), (1, 1));
}

/// A record of doubles that a loop hands from step to step stays in floating
/// point registers, although it is copied a word at a time. A generator's
/// state, read as a double once, stays in an integer register.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn doubles_of_a_record_cross_a_loop_without_moves() {
    const SRC: &str = "struct state { double x, y, vx, vy; };\n\
static struct state step(struct state s, double h) {\n\
    double k = 1.0 / (s.x * s.x + s.y * s.y);\n\
    struct state r = { s.x + h * s.vx, s.y + h * s.vy, s.vx - h * s.x * k, s.vy - h * s.y * k };\n\
    return r;\n\
}\n\
double orbit(int n, const struct state *from, double h) {\n\
    struct state s = *from;\n\
    for (int i = 0; i < n; i++) s = step(s, h);\n\
    return s.x + s.y + s.vx * s.vy;\n\
}\n\
double generated(unsigned long long word, int n) {\n\
    union { unsigned long long w; double d; } b = { word };\n\
    for (int i = 0; i < n; i++) b.w = b.w * 5 + 7;\n\
    return b.d;\n\
}\n";
    let moves = |name| {
        let on_x64 = |i: &&X64Insn| matches!(i.op, 0x0F6E | 0x0F7E);
        let on_a64 = |w: &&u32| matches!(**w & 0xFFFF_FC00, 0x9E66_0000 | 0x9E67_0000);
        (
            x64(SRC, name).iter().filter(on_x64).count(),
            a64(SRC, name).iter().filter(on_a64).count(),
        )
    };
    assert_eq!(moves("orbit"), (0, 0));
    assert_eq!(moves("generated"), (1, 1));
}

/// Tests of the index against values from ahead of the loop, as the checks of
/// subscripts are, and a pointer that steps to an end leave a loop to the
/// vectorizer, also where the loop computes the end and where the end may be
/// no whole number of steps away. A test of what the loop computes does not,
/// nor does an end that moves.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn loops_with_several_ends_vectorize() {
    const SRC: &str = "typedef unsigned long word;\n\
void checked(double *x, const double *y, word n, word nx, word ny) {\n\
    for (word i = 0; i < n; i++) {\n\
        if (i >= nx || i >= ny) __builtin_trap();\n\
        x[i] += y[i];\n\
    }\n\
}\n\
void zipped(double *x, const double *y, word nx, word ny) {\n\
    double *end = x + nx;\n\
    const double *last = y + ny;\n\
    while (x != end && y != last) *x++ += *y++;\n\
}\n\
void until_zero(double *x, const double *y, word n) {\n\
    for (word i = 0; i < n; i++) {\n\
        if (y[i] == 0) break;\n\
        x[i] += y[i];\n\
    }\n\
}\n\
void to_an_end(double *x, double *end) {\n\
    for (; x != end; x++) *x += 1;\n\
}\n\
void below_an_end(double *a, word n) {\n\
    for (double *x = a; x < a + n; x++) *x += 1;\n\
}\n\
word zeros(const char *x, const char *end) {\n\
    word n = 0;\n\
    while (x < end) n += *x++ == 0;\n\
    return n;\n\
}\n\
void to_each_other(double *x, double *end) {\n\
    for (; x < end; x++, end--) *x += 1;\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        for (name, vector) in [
            ("checked", true),
            ("zipped", true),
            ("until_zero", false),
            ("to_an_end", true),
            ("below_an_end", true),
            ("zeros", true),
            ("to_each_other", false),
        ] {
            let dump = ssa_dump_for(SRC, name, target, true);
            assert_eq!(dump.contains("kind=V"), vector, "{target:?}\n{dump}");
        }
    }
}

/// A 32-bit sum is computed in 32-bit lanes if the code behind the loop reads
/// no more of it, also through the sum of a loop around it or of one after it,
/// and in a comparison of words. A sum of double words reads all of it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_sum_that_goes_on_behind_its_loop_vectorizes() {
    const SRC: &str = "unsigned nest(const unsigned *p, int n, int m) {\n\
    unsigned s = 0;\n\
    for (int j = 0; j < m; j++) {\n\
        const unsigned *q = p + (long)j * n;\n\
        for (int i = 0; i < n; i++) s ^= q[i];\n\
    }\n\
    return s;\n\
}\n\
int compared(const int *p, int n, int *most) {\n\
    int s = 0;\n\
    for (int i = 0; i < n; i++) s += p[i];\n\
    if (s > *most) *most = s;\n\
    return s & 0xff;\n\
}\n\
unsigned long widened(const unsigned *p, int n, int m) {\n\
    unsigned s = 0;\n\
    unsigned long all = 0;\n\
    for (int j = 0; j < m; j++) {\n\
        for (int i = 0; i < n; i++) s ^= p[i];\n\
        all += s;\n\
    }\n\
    return all;\n\
}\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        for (name, vector) in [("nest", true), ("compared", true), ("widened", false)] {
            let dump = ssa_dump_for(SRC, name, target, true);
            assert_eq!(dump.contains("kind=V"), vector, "{target:?}\n{dump}");
        }
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn loop_vec_vectorizes_counted_array_loops_on_both_targets() {
    const SRC: &str = "\
void add_restrict(float *restrict a, const float *restrict b, const float *restrict c, int n) {
    for (int i = 0; i < n; i++) a[i] = b[i] + c[i];
}
void add_may_alias(float *a, const float *b, const float *c, int n) {
    for (int i = 0; i < n; i++) a[i] = b[i] + c[i];
}
";
    // x86-64: `add_restrict` emits 256-bit `vaddps %ymm` (`VEX.L == 1`, `op == 0x0F58`)
    // with no `setbe` (`0x0F96`) runtime overlap checks; `add_may_alias` emits both.
    let x_obj = object_at(SRC, Target::LinuxX64, true);
    let r_bytes = function_bytes(&x_obj, "add_restrict");
    let r_insns = x64_insns(&r_bytes);
    let is_ymm_addps = |bytes: &[u8], i: &X64Insn| {
        i.vex
            && i.op == 0x0F58
            && match bytes[i.at] {
                0xC5 => bytes[i.at + 1] & 4 != 0,
                _ => bytes[i.at + 2] & 4 != 0,
            }
    };
    assert!(
        r_insns.iter().any(|i| is_ymm_addps(&r_bytes, i)),
        "expected ymm vaddps in add_restrict: {r_insns:x?}"
    );
    assert!(
        !r_insns.iter().any(|i| i.op == 0x0F96),
        "restrict parameters must need no runtime overlap check: {r_insns:x?}"
    );
    let m_bytes = function_bytes(&x_obj, "add_may_alias");
    let m_insns = x64_insns(&m_bytes);
    assert!(
        m_insns.iter().any(|i| is_ymm_addps(&m_bytes, i)),
        "expected ymm vaddps in add_may_alias: {m_insns:x?}"
    );
    assert!(
        m_insns.iter().any(|i| i.op == 0x0F96),
        "expected runtime overlap check in add_may_alias: {m_insns:x?}"
    );

    // AArch64: `fadd v.4s` (`0x4E20_D400`) + 128-bit `ldr q` / `str q` (`size == 0, opc >= 2`),
    // and no `cset ls` (`0x9A9F_87E0`) in `add_restrict`.
    let a_obj = object_at(SRC, Target::LinuxAarch64, true);
    let r_ws = function_words(&a_obj, "add_restrict");
    assert!(
        r_ws.iter().any(|&w| (w & 0xFFE0_FC00) == 0x4E20_D400),
        "expected fadd.4s in AArch64 add_restrict: {r_ws:08x?}"
    );
    assert!(
        !r_ws.iter().any(|&w| (w & 0xFFFF_FFE0) == 0x9A9F_87E0),
        "restrict parameters must need no cset ls overlap check on AArch64: {r_ws:08x?}"
    );
    let m_ws = function_words(&a_obj, "add_may_alias");
    assert!(
        m_ws.iter().any(|&w| (w & 0xFFE0_FC00) == 0x4E20_D400),
        "expected fadd.4s in AArch64 add_may_alias: {m_ws:08x?}"
    );
    assert!(
        m_ws.iter().any(|&w| (w & 0xFFFF_FFE0) == 0x9A9F_87E0),
        "expected runtime overlap check in AArch64 add_may_alias: {m_ws:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn loop_vec_preserves_semantics_across_trip_counts_and_overlap() {
    const SRC: &str = "\
__attribute__((noinline)) void saxpy(float *a, const float *b, float s, int n) {
    for (int i = 0; i < n; i++) a[i] = a[i] + s * b[i];
}
__attribute__((noinline)) void copy_add1(int *dst, const int *src, int n) {
    for (int i = 0; i < n; i++) dst[i] = src[i] + 1;
}
__attribute__((noinline)) void subrange_u16(unsigned short *dst, const unsigned short *src, int lo, int hi) {
    for (int i = lo; i < hi; i++) dst[i] = (unsigned short)(src[i] * 3u + 5u);
}
__attribute__((noinline)) void narrow_shr(short *dst, const short *a, const short *b, int n) {
    for (int i = 0; i < n; i++) dst[i] = (short)((a[i] + b[i]) >> 2);
}
__attribute__((noinline)) int loop_ret_iv(int *a, int n) {
    int i;
    for (i = 0; i < n; i++) a[i] = 42;
    return i;
}
int main(void) {
    int trips[] = { -5, 0, 1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 65 };
    for (int ti = 0; ti < 16; ti++) {
        int n = trips[ti];
        float a[70], b[70], ref[70];
        for (int k = 0; k < 70; k++) {
            a[k] = (float)(k * 2 - 10);
            ref[k] = a[k];
            b[k] = (float)(k + 3) * 0.25f;
        }
        saxpy(a, b, 2.0f, n);
        for (int i = 0; i < n; i++) ref[i] = ref[i] + 2.0f * b[i];
        for (int k = 0; k < 70; k++) {
            if (a[k] != ref[k]) return 10 + ti;
        }
    }
    /* Forward overlap `dst = buf + 1, src = buf` MUST execute sequentially (recurrence!). */
    int buf[40], ref_buf[40];
    for (int k = 0; k < 40; k++) buf[k] = ref_buf[k] = k + 1;
    copy_add1(buf + 1, buf, 35);
    for (int i = 0; i < 35; i++) ref_buf[i + 1] = ref_buf[i] + 1;
    for (int k = 0; k < 40; k++) {
        if (buf[k] != ref_buf[k]) return 40;
    }
    /* Non-zero start index on narrow unsigned lanes. */
    unsigned short us_s[40], us_d[40];
    for (int k = 0; k < 40; k++) { us_s[k] = (unsigned short)(k * 1000u); us_d[k] = 77; }
    subrange_u16(us_d, us_s, 3, 36);
    for (int k = 0; k < 40; k++) {
        unsigned short exp = (k >= 3 && k < 36) ? (unsigned short)(us_s[k] * 3u + 5u) : 77;
        if (us_d[k] != exp) return 50;
    }
    /* Narrow signed promotion overflow before right-shift must NOT wrap in 16 bits. */
    short sa[20], sb[20], sd[20];
    for (int k = 0; k < 20; k++) { sa[k] = 20000; sb[k] = 20000; sd[k] = 0; }
    narrow_shr(sd, sa, sb, 20);
    for (int k = 0; k < 20; k++) {
        if (sd[k] != 10000) return 60;
    }
    /* Live-out IV value across negative, exact-multiple, and remainder trip counts. */
    int tmp[20];
    if (loop_ret_iv(tmp, -3) != 0) return 70;
    if (loop_ret_iv(tmp, 16) != 16) return 71;
    if (loop_ret_iv(tmp, 19) != 19) return 72;
    return 0;
}
";
    let program = crate::Compiler::with_options(
        SRC.to_string(),
        Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .expect("compile");
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .expect("jit_run_with_options");
    assert_eq!(status, 0);
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn loop_vec_reduces_integers_and_spectral_norm_and_blends_selects_on_both_targets() {
    const SRC: &str = "\
double mul_a_row(const double *u, int i, int n) {
    double sum = 0.0;
    for (int j = 0; j < n; j++) {
        sum += u[j] / (double)(((i + j) * (i + j + 1)) / 2 + i + 1);
    }
    return sum;
}
static __attribute__((noinline)) void mul_a_rows(const double *x, double *y, int n) {
    for (int i = 0; i < n; i++) {
        double s = 0.0;
        for (int j = 0; j < n; j++) {
            s += (1.0 / ((i + j) * (i + j + 1) / 2 + i + 1)) * x[j];
        }
        y[i] = s;
    }
}
void run_rows(double *x, double *y) {
    mul_a_rows(x, y, 100);
    mul_a_rows(y, x, 2000);
}
int sum_i32(const int *a, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s += a[i];
    return s;
}
void blend_gt(
    int *restrict out,
    const int *restrict a,
    const int *restrict b,
    const int *restrict x,
    const int *restrict y,
    int n
) {
    for (int i = 0; i < n; i++) {
        int xv = x[i], yv = y[i];
        out[i] = a[i] > b[i] ? xv : yv;
    }
}
";
    let is_vex_ymm = |bytes: &[u8], i: &X64Insn| {
        i.vex
            && match bytes[i.at] {
                0xC5 => bytes[i.at + 1] & 4 != 0,
                _ => bytes[i.at + 2] & 4 != 0,
            }
    };

    let x_obj = object_at(SRC, Target::LinuxX64, true);

    // `spectral_norm` inner row: 4-wide `vdivpd %ymm` (`op == 0x0F5E`).
    let mul_bytes = function_bytes(&x_obj, "mul_a_row");
    let mul_insns = x64_insns(&mul_bytes);
    assert!(
        mul_insns
            .iter()
            .any(|i| is_vex_ymm(&mul_bytes, i) && i.op == 0x0F5E),
        "expected ymm vdivpd in mul_a_row: {mul_insns:x?}"
    );
    assert!(
        mul_insns
            .iter()
            .any(|i| is_vex_ymm(&mul_bytes, i) && i.op == 0x0FE6),
        "expected vcvtdq2pd ymm, xmm in mul_a_row: {mul_insns:x?}"
    );
    let mul_a64 = a64(SRC, "mul_a_row");
    // AArch64: `fdiv v.2d` (`0x6E60_FC00`) + `scvtf v.2d` (`0x4E61_D800`).
    assert!(
        mul_a64.iter().any(|&w| (w & 0xFFE0_FC00) == 0x6E60_FC00),
        "expected fdiv.2d in mul_a_row: {mul_a64:08x?}"
    );
    assert!(
        mul_a64.iter().any(|&w| (w & 0xFFFF_FC00) == 0x4E61_D800),
        "expected scvtf.2d in mul_a_row: {mul_a64:08x?}"
    );

    // With the caller's bounds, divmod_const turns / 2 into a logical shift
    // of a sign-extended product. The inner loop should still vectorize.
    let rows = function_bytes(&x_obj, "mul_a_rows");
    assert!(
        x64_insns(&rows)
            .iter()
            .any(|i| is_vex_ymm(&rows, i) && i.op == 0x0F5E),
        "expected ymm vdivpd in mul_a_rows"
    );
    let rows_a64 = a64(SRC, "mul_a_rows");
    assert!(
        rows_a64.iter().any(|&w| (w & 0xFFE0_FC00) == 0x6E60_FC00),
        "expected fdiv.2d in mul_a_rows: {rows_a64:08x?}"
    );

    // Associative integer reduction: `vpaddd %ymm` (`op == 0x0FFE`) on x86-64;
    // `add v.4s` (`0x4EA0_8400`) + `addv s, v.4s` (`0x4EB1_B800`) on AArch64.
    let sum_bytes = function_bytes(&x_obj, "sum_i32");
    let sum_insns = x64_insns(&sum_bytes);
    assert!(
        sum_insns
            .iter()
            .any(|i| is_vex_ymm(&sum_bytes, i) && i.op == 0x0FFE),
        "expected ymm vpaddd in sum_i32: {sum_insns:x?}"
    );
    let sum_a64 = a64(SRC, "sum_i32");
    assert!(
        sum_a64.iter().any(|&w| (w & 0xFFE0_FC00) == 0x4EA0_8400),
        "expected add.4s in sum_i32: {sum_a64:08x?}"
    );
    assert!(
        sum_a64.iter().any(|&w| (w & 0xFFFF_FC00) == 0x4EB1_B800),
        "expected addv.4s in sum_i32: {sum_a64:08x?}"
    );

    // `Select` blend: `vpcmpgtd %ymm` (`0x0F66`) + `vpblendvb %ymm` (`0x3A4C`) on x86-64;
    // `cmgt v.4s` (`0x4EA0_3400`) + `bsl v.16b` (`0x6E60_1C00`) on AArch64.
    let blend_bytes = function_bytes(&x_obj, "blend_gt");
    let blend_insns = x64_insns(&blend_bytes);
    assert!(
        blend_insns
            .iter()
            .any(|i| is_vex_ymm(&blend_bytes, i) && i.op == 0x0F66),
        "expected ymm vpcmpgtd in blend_gt: {blend_insns:x?}"
    );
    assert!(
        blend_insns
            .iter()
            .any(|i| is_vex_ymm(&blend_bytes, i) && i.op == 0x3A4C),
        "expected ymm vpblendvb in blend_gt: {blend_insns:x?}"
    );
    let blend_a64 = a64(SRC, "blend_gt");
    assert!(
        blend_a64.iter().any(|&w| (w & 0xFFE0_FC00) == 0x4EA0_3400),
        "expected cmgt.4s in blend_gt: {blend_a64:08x?}"
    );
    assert!(
        blend_a64.iter().any(|&w| (w & 0xFFE0_FC00) == 0x6E60_1C00),
        "expected bsl.16b in blend_gt: {blend_a64:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn loop_vec_preserves_reduction_select_and_iv_step_semantics() {
    const SRC: &str = "\
__attribute__((noinline)) void mul_a(const double *u, double *v, int n) {
    for (int i = 0; i < n; i++) {
        double sum = 0.0;
        for (int j = 0; j < n; j++) {
            sum += u[j] / (double)(((i + j) * (i + j + 1)) / 2 + i + 1);
        }
        v[i] = sum;
    }
}
__attribute__((noinline)) void mul_at(const double *u, double *v, int n) {
    for (int i = 0; i < n; i++) {
        double sum = 0.0;
        for (int j = 0; j < n; j++) {
            sum += u[j] / (double)(((i + j) * (i + j + 1)) / 2 + j + 1);
        }
        v[i] = sum;
    }
}
static void mul_ata(const double *u, double *v, double *tmp, int n) {
    mul_a(u, tmp, n);
    mul_at(tmp, v, n);
}

__attribute__((noinline)) int red_add_i32(const int *a, int n, int init) {
    int s = init;
    for (int i = 0; i < n; i++) s += a[i];
    return s;
}
__attribute__((noinline)) short red_add_i16(const short *a, int n, short init) {
    short s = init;
    for (int i = 0; i < n; i++) s = (short)(s + a[i]);
    return s;
}
__attribute__((noinline)) unsigned int red_xor_u32(const unsigned int *a, int n, unsigned int init) {
    unsigned int s = init;
    for (int i = 0; i < n; i++) s ^= a[i];
    return s;
}
__attribute__((noinline)) unsigned int red_and_u32(const unsigned int *a, int n, unsigned int init) {
    unsigned int s = init;
    for (int i = 0; i < n; i++) s &= a[i];
    return s;
}
__attribute__((noinline)) long long red_or_i64(const long long *a, int n, long long init) {
    long long s = init;
    for (int i = 0; i < n; i++) s |= a[i];
    return s;
}
__attribute__((noinline)) double red_dot_f64(const double *a, const double *b, int n, double init) {
    double s = init;
    for (int i = 0; i < n; i++) s += a[i] * b[i];
    return s;
}

__attribute__((noinline)) void shift_low(unsigned *restrict out, const int *a, int n) {
    for (int i = 0; i < n; i++) out[i] = (unsigned long long)a[i] >> 1;
}

__attribute__((noinline)) void sel_s32(int *restrict out, const int *restrict a, const int *restrict b, const int *restrict x, const int *restrict y, int n) {
    for (int i = 0; i < n; i++) {
        int xv = x[i], yv = y[i];
        out[i] = a[i] < b[i] ? xv : yv;
    }
}
__attribute__((noinline)) void sel_u32(unsigned int *restrict out, const unsigned int *restrict a, const unsigned int *restrict b, const unsigned int *restrict x, const unsigned int *restrict y, int n) {
    for (int i = 0; i < n; i++) {
        unsigned int xv = x[i], yv = y[i];
        out[i] = a[i] > b[i] ? xv : yv;
    }
}
__attribute__((noinline)) void sel_f32(float *restrict out, const float *restrict a, const float *restrict b, const float *restrict x, const float *restrict y, int n) {
    for (int i = 0; i < n; i++) {
        float xv = x[i], yv = y[i];
        out[i] = a[i] <= b[i] ? xv : yv;
    }
}
__attribute__((noinline)) void sel_mask(int *restrict out, const int *restrict m, const int *restrict x, const int *restrict y, int n) {
    for (int i = 0; i < n; i++) {
        int xv = x[i], yv = y[i];
        out[i] = m[i] ? xv : yv;
    }
}
__attribute__((noinline)) void iv_step_zero(int *restrict out, int n) {
    for (int i = 0; i < n; i++) out[i] = i * 3 - 5;
}
__attribute__((noinline)) void iv_step_nonzero(int *restrict out, int lo, int hi) {
    for (int i = lo; i < hi; i++) out[i - lo] = i * 5 + 11;
}

int main(void) {
    /* 1. Spectral norm(100) check against its nine-decimal value 1.274219991. */
    double u[100], v[100], tmp[100];
    for (int i = 0; i < 100; i++) u[i] = 1.0;
    for (int step = 0; step < 10; step++) {
        mul_ata(u, v, tmp, 100);
        mul_ata(v, u, tmp, 100);
    }
    double vbv = red_dot_f64(u, v, 100, 0.0);
    double vv = red_dot_f64(v, v, 100, 0.0);
    /* |sqrt(x) - 1.274219991| <= 1e-9, squared: no libm on Linux. */
    double x = vbv / vv;
    if (x < 1.274219990 * 1.274219990 || x > 1.274219992 * 1.274219992) return 10;

    /* 2. Associative integer reductions across negative, exact, and remainder counts. */
    int ia[70];
    short sa[70];
    unsigned int ua[70], uand[70];
    long long la[70];
    for (int k = 0; k < 70; k++) {
        ia[k] = (k * 17) - 300;
        sa[k] = (short)((k * 131) - 2000);
        ua[k] = (unsigned int)(0x9E3779B9u * (unsigned int)(k + 1));
        uand[k] = 0xFFFFFF00u | (unsigned int)((k % 3 == 0) ? 0xFFu : 0x5Au);
        la[k] = 1LL << (k % 61);
    }
    int lens[10] = { -3, 0, 1, 3, 4, 7, 8, 16, 33, 65 };
    for (int t = 0; t < 10; t++) {
        int n = lens[t];
        int exp_i = 42;
        short exp_s = -19;
        unsigned int exp_x = 0xCAFEBABEu;
        unsigned int exp_a = 0xDEADBEEFu;
        long long exp_o = 0x102030405LL;
        for (int i = 0; i < n; i++) {
            exp_i += ia[i];
            exp_s = (short)(exp_s + sa[i]);
            exp_x ^= ua[i];
            exp_a &= uand[i];
            exp_o |= la[i];
        }
        if (red_add_i32(ia, n, 42) != exp_i) return 20;
        if (red_add_i16(sa, n, -19) != exp_s) return 21;
        if (red_xor_u32(ua, n, 0xCAFEBABEu) != exp_x) return 22;
        if (red_and_u32(uand, n, 0xDEADBEEFu) != exp_a) return 23;
        if (red_or_i64(la, n, 0x102030405LL) != exp_o) return 24;
    }

    /* A negative input supplies ones above bit 31 even for a logical shift. */
    unsigned shifted[70];
    shift_low(shifted, ia, 70);
    for (int k = 0; k < 70; k++) {
        unsigned x = (unsigned)ia[k];
        if (shifted[k] != ((x >> 1) | (x & 0x80000000u))) return 25;
    }

    /* 3. Signed, unsigned (high-bit), float, and bare-mask Select blends. */
    int s_out[37], s_x[37], s_y[37], s_m[37];
    unsigned int u_out[37], u_a[37], u_b[37], u_x[37], u_y[37];
    float f_out[37], f_a[37], f_b[37], f_x[37], f_y[37];
    for (int k = 0; k < 37; k++) {
        s_x[k] = 1000 + k;
        s_y[k] = -1000 - k;
        s_m[k] = (k % 3) == 1 ? 0 : (k - 18);
        u_a[k] = (k & 1) ? (0x80000000u + (unsigned int)k) : (unsigned int)k;
        u_b[k] = 50u;
        u_x[k] = 0x11110000u + (unsigned int)k;
        u_y[k] = 0x22220000u + (unsigned int)k;
        f_a[k] = (float)(k - 18) * 0.5f;
        f_b[k] = -1.25f;
        f_x[k] = (float)k + 0.25f;
        f_y[k] = -(float)k - 0.5f;
    }
    sel_s32(s_out, ia, ia + 5, s_x, s_y, 37);
    sel_u32(u_out, u_a, u_b, u_x, u_y, 37);
    sel_f32(f_out, f_a, f_b, f_x, f_y, 37);
    for (int k = 0; k < 37; k++) {
        if (s_out[k] != (ia[k] < ia[k + 5] ? s_x[k] : s_y[k])) return 30;
        if (u_out[k] != (u_a[k] > u_b[k] ? u_x[k] : u_y[k])) return 31;
        if (f_out[k] != (f_a[k] <= f_b[k] ? f_x[k] : f_y[k])) return 32;
    }
    sel_mask(s_out, s_m, s_x, s_y, 37);
    for (int k = 0; k < 37; k++) {
        if (s_out[k] != (s_m[k] ? s_x[k] : s_y[k])) return 33;
    }

    /* 4. Vector IV step phis from zero and non-zero signed initial bounds. */
    int iv0[35], ivn[35];
    iv_step_zero(iv0, 35);
    iv_step_nonzero(ivn, -7, 28);
    for (int k = 0; k < 35; k++) {
        if (iv0[k] != k * 3 - 5) return 40;
        if (ivn[k] != (k - 7) * 5 + 11) return 41;
    }
    return 0;
}
";
    let program = crate::Compiler::with_options(
        SRC.to_string(),
        Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .expect("compile");
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .expect("jit_run_with_options");
    assert_eq!(status, 0);
}

/// C17 6.7.3.1p3: `q + d`, with `d` chosen by `q + 2 == p`, is based on the
/// restrict parameter `p`, so the store through `*p` may change `q[d]`. gcc
/// and clang at -O2 forward the earlier store to `q[d]` instead.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn an_index_chosen_by_comparing_with_a_restrict_parameter_is_based_on_it() {
    const SRC: &str = "\
__attribute__((noinline)) int based_on(int *restrict p, int *q, int *side) {
    int d = 0;
    if (q + 2 == p) {
        *side = 1;
        d = 2;
    }
    q[d] = 1;
    *p = 2;
    return q[d];
}
int main(void) {
    int buf[4] = { 0, 0, 0, 0 };
    int side = 0;
    return based_on(&buf[2], &buf[0], &side) != 2 || side != 1;
}
";
    let program = crate::Compiler::with_options(
        SRC.to_string(),
        Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .expect("compile");
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .expect("jit_run_with_options");
    assert_eq!(status, 0);
}

#[cfg(feature = "optimizer")]
#[test]
fn vectorize_fixtures_stay_scalar_without_vectorizer_and_vectorize_at_o() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};

    const FIX_SLP: &str = include_str!("../../../tests/fixtures/c/vectorize_slp_lanes.c");
    const FIX_ARR: &str = include_str!("../../../tests/fixtures/c/vectorize_loop_arrays.c");
    const FIX_RED: &str = include_str!("../../../tests/fixtures/c/vectorize_loop_reduce_select.c");

    let dump_unit = |src: &str, target: Target, vec_on: bool| -> String {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_optimize(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            vectorize_loops: vec_on,
            vectorize_slp: vec_on,
            ..NativeOptions::new().with_optimize().with_dump_ssa()
        };
        crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
            crate::badc_codegen::lower_for(&program, target, opts)
        })
        .unwrap_or_else(|e| panic!("lower ({target:?}, vec={vec_on}): {e:?}"))
        .ssa_dump
    };

    let fn_body = |dump: &str, name: &str| -> String {
        let head = format!("; name={name}\n");
        let start = dump
            .find(&head)
            .unwrap_or_else(|| panic!("missing function {name} in SSA dump"))
            + head.len();
        let rest = &dump[start..];
        rest.split("\n; ").next().unwrap_or(rest).to_string()
    };

    let has_vector_ops = |body: &str| -> bool {
        body.contains("kind=V128")
            || body.contains("kind=V256")
            || body.contains("kind=V512")
            || body.contains("VecBinop {")
            || body.contains("SimdVal {")
    };

    let fixtures: &[(&str, &str, &[&str], &[&str])] = &[
        (
            "vectorize_slp_lanes.c",
            FIX_SLP,
            &[
                "pair_fma_f64",
                "quad_add_f64",
                "quad_shift_i32",
                "oct_shl_promo_i16",
                "copy_ptrs_and_store",
            ],
            &["oct_shr_promo_i16"],
        ),
        (
            "vectorize_loop_arrays.c",
            FIX_ARR,
            &[
                "add_f32_restrict",
                "scale_bias_f64_may_alias",
                "sdiv_pow2_i32",
                "header_iv_extend",
                "global_step4_i32",
            ],
            &[
                "zext_iv_high_bits",
                "i32_cast_cond_wrap",
                "cmp32_long_bound",
                "global_overlap_i32",
                "scratch_flip_i32",
            ],
        ),
        (
            "vectorize_loop_reuse.c",
            LOOP_REUSE,
            &["columns", "neighbors", "pair"],
            &[],
        ),
        (
            "vectorize_loop_reduce_select.c",
            FIX_RED,
            &[
                "sum_i32",
                "xor_u32",
                "ordered_row_f64",
                "blend_gt_s32",
                "blend_hi_u32",
                "iv_affine_i32",
                "count_zero_u8",
                "sum_u8_to_i64",
                "horner_deg4_f64",
            ],
            &[],
        ),
    ];

    for &target in super::ELF_TARGETS {
        for &(label, src, must_vec, must_stay_scalar) in fixtures {
            let scalar_dump = dump_unit(src, target, false);
            assert!(
                !has_vector_ops(&scalar_dump),
                "{label} ({target:?}) must emit zero vector ops when vectorization is off:\n{scalar_dump}"
            );

            let vec_dump = dump_unit(src, target, true);
            for &fn_name in must_vec {
                let body = fn_body(&vec_dump, fn_name);
                assert!(
                    has_vector_ops(&body),
                    "{label}::{fn_name} ({target:?}) expected vectorization at -O:\n{body}"
                );
            }
            for &fn_name in must_stay_scalar {
                let body = fn_body(&vec_dump, fn_name);
                assert!(
                    !has_vector_ops(&body),
                    "{label}::{fn_name} ({target:?}) must stay scalar at -O:\n{body}"
                );
            }
        }
    }

    for &(label, src, _, _) in fixtures {
        let program = Compiler::with_options(
            src.to_string(),
            Target::host(),
            CompileOptions::default().with_optimize(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile {label}: {e}"));
        let status = crate::jit_run_with_options(
            &program,
            &[],
            NativeOptions::new().with_optimize(),
            &mut |_| {},
        )
        .unwrap_or_else(|e| panic!("jit {label}: {e}"));
        assert_eq!(status, 0, "{label} returned non-zero status {status}");
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn vectorize_adversarial_edge_cases_preserve_relocations_avx512_and_semantics() {
    use crate::badc_backend::linker::relocatable::parse_et_rel;
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, X86Features};

    // 1. Nested `restrict` inside a `sizeof(function-pointer)` array bound does not leak
    //    `declarator_outer_restrict` onto an enclosing non-pointer parameter/local.
    const RESTRICT_SCOPE_SRC: &str = "\
int nested_restrict_bound(int a[sizeof(void (*)(int *restrict p))], int *b, int n) {
    for (int i = 0; i < n; i++) a[i] = b[i] + 1;
    return a[0];
}
int main(void) {
    int buf[20];
    for (int i = 0; i < 20; i++) buf[i] = i * 2;
    nested_restrict_bound(buf + 1, buf, 16);
    int ref[20];
    for (int i = 0; i < 20; i++) ref[i] = i * 2;
    for (int i = 0; i < 16; i++) ref[i + 1] = ref[i] + 1;
    for (int i = 0; i < 20; i++) if (buf[i] != ref[i]) return i + 1;
    return 0;
}
";
    let scope_prog = Compiler::with_options(
        RESTRICT_SCOPE_SRC.to_string(),
        Target::host(),
        CompileOptions::default().with_optimize(true),
    )
    .compile()
    .expect("compile restrict scope");
    let scope_rc = crate::jit_run_with_options(
        &scope_prog,
        &[],
        NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .expect("jit restrict scope");
    assert_eq!(scope_rc, 0);

    // 2. Cloned `ImmData(0)` for an external array in `vec_pre` preserves its
    //    external symbol relocation rather than resolving to local `.data + 0`.
    const EXT_SRC: &str = "\
int unrelated_local_global = 99;
extern int ext_arr[64];
void write_ext(const int *restrict src, int n) {
    for (int i = 0; i < n; i++) ext_arr[i] = src[i] + 1;
}
";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let obj = parse_et_rel(&object_at(EXT_SRC, target, true), "ext.o").expect("parse ext.o");
        let ext_relocs = obj
            .sections
            .iter()
            .filter(|s| s.name == ".text")
            .flat_map(|s| &s.relocs)
            .filter(|r| obj.symbols[r.sym as usize].name == "ext_arr")
            .count();
        // Both the vectorized loop preheader and the scalar remainder reference `ext_arr`.
        assert!(
            ext_relocs >= 2,
            "{target:?}: expected >=2 relocations against ext_arr, got {ext_relocs}"
        );
        let bad_data_relocs = obj
            .sections
            .iter()
            .filter(|s| s.name == ".text")
            .flat_map(|s| &s.relocs)
            .filter(|r| {
                let name = &obj.symbols[r.sym as usize].name;
                name == ".data" || name == "unrelated_local_global"
            })
            .count();
        assert_eq!(
            bad_data_relocs, 0,
            "{target:?}: unexpected local .data relocation"
        );
    }

    // 3. `-march=x86-64-v4` 64-byte all-ones `VecConst` (`-1` / inverted `Select` mask)
    //    emits EVEX `vpternlogd` cleanly without failing emission, and extreme opposing
    //    `i64` displacements do not overflow `check_memory_deps`.
    const AVX512_AND_DISP_SRC: &str = "\
void sub_one_avx512(int *restrict a, const int *restrict b, int n) {
    for (int i = 0; i < n; i++) a[i] = b[i] - 1;
}
void sel_ne_avx512(
    int *restrict out,
    const int *restrict a,
    const int *restrict b,
    const int *restrict x,
    const int *restrict y,
    int n
) {
    for (int i = 0; i < n; i++) {
        int xv = x[i], yv = y[i];
        out[i] = a[i] != b[i] ? xv : yv;
    }
}
void huge_disp_diff(char *p, int n) {
    for (int i = 0; i < n; i++) {
        *(p + 0x5000000000000000LL + i) = *(p - 0x5000000000000000LL + i) + 1;
    }
}
";
    let program = Compiler::with_options(
        AVX512_AND_DISP_SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile avx512");
    let mut v4_features = X86Features::NONE;
    v4_features.enable("avx512bw");
    v4_features.enable("avx512vl");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        x86_features: v4_features,
        ..NativeOptions::new().with_optimize()
    };
    let bytes = crate::emit_native_with_options(&program, Target::LinuxX64, opts)
        .expect("emit x86-64-v4 object");
    assert!(!bytes.is_empty());

    // 4. A vectorized `V256` loop mixing 128-bit `i32` index shifts/converts/shuffles
    //    with 256-bit `f64` vectors emits VEX forms throughout the vectorized loop
    //    and outer-loop preheader/store (`!i.vex` legacy SSE would stall on upper-YMM
    //    state transitions).
    const MIXED_V256_SRC: &str = "\
void eval_a(const double *restrict u, double *restrict au, int n) {
    for (int i = 0; i < n; i++) {
        double s = 0.0;
        for (int j = 0; j < n; j++) {
            s += u[j] / (double)(((i + j) * (i + j + 1)) / 2 + i + 1);
        }
        au[i] = s;
    }
}
";
    let insns = x64(MIXED_V256_SRC, "eval_a");
    let vec_loop = (insns.iter().enumerate())
        .find_map(|(k, b)| {
            if b.is_jcc() && b.target() <= b.at {
                let top = insns.iter().position(|i| i.at == b.target())?;
                let slice = &insns[top..=k];
                slice
                    .iter()
                    .any(|i| i.vex && i.op == 0x0F5E)
                    .then_some(slice)
            } else {
                None
            }
        })
        .expect("vectorized vdivpd loop");
    let legacy_sse_in_vec = vec_loop.iter().any(|i| {
        !i.vex
            && matches!(
                i.op,
                0x0F10 | 0x0F11 | 0x0F28 | 0x0F29 | 0x0F57 | 0x0F70 | 0x0F72 | 0x0F73 | 0x0FE6
            )
    });
    assert!(
        !legacy_sse_in_vec,
        "legacy non-VEX SSE inside V256 loop: {vec_loop:x?}"
    );
}

/// A loop accumulator read again after a call keeps a callee-saved
/// register; the `xor` feeding its next value writes that register in
/// place instead of a fresh one copied back before the `imul`.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_an_accumulator_intermediate_shares_its_register() {
    const SRC: &str = "
        extern void report(unsigned long long);
        unsigned long long fnv(const unsigned *w, unsigned long n) {
            unsigned long long hash = 0xcbf29ce484222325ull;
            for (unsigned long i = 0; i < n; i++) hash = (hash ^ w[i]) * 0x100000001b3ull;
            report(hash);
            return hash;
        }";
    let insns = x64(SRC, "fnv");
    let back = insns
        .iter()
        .rposition(|i| i.is_jcc() && i.target() < i.at)
        .expect("loop");
    let head = insns
        .iter()
        .position(|i| i.at == insns[back].target())
        .expect("loop head");
    let copies = insns[head..back]
        .iter()
        .filter(|i| matches!(i.op, 0x89 | 0x8B) && i.rex_w() && i.reg_form())
        .count();
    assert_eq!(copies, 0, "{insns:x?}");
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_aggregate_tags_use_the_return_register_after_a_call() {
    const SRC: &str = "
        typedef struct { long val, tag; } Pair;
        extern int test(long);
        Pair f(long x) {
            int r = test(x);
            if (r < 0) return (Pair){0, 6};
            return (Pair){r != 0, 1};
        }
    ";
    let insns = x64(SRC, "f");
    // Both returns should set the tag in edx (mov imm32, edx).
    assert_eq!(
        insns.iter().filter(|i| i.op == 0xBA).count(),
        2,
        "{insns:x?}"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_unused_recurrence_does_not_block_a_vector_sum() {
    const SRC: &str = "
        unsigned sum(const unsigned *p, unsigned n) {
            unsigned dead = 0, total = 0;
            for (unsigned i = 0; i < n; ++i) {
                dead = dead * 33 + p[i];
                total += p[i];
            }
            return total;
        }
    ";
    // Exercise both the guarded scalar tail and a fixed whole-vector trip.
    for src in [SRC.to_string(), SRC.replace("i < n", "i < 1024")] {
        let x = x64(&src, "sum");
        assert!(x.iter().any(|i| i.vex && i.op == 0x0FFE), "{x:x?}");
        let a = a64(&src, "sum");
        assert!(a.iter().any(|w| w & 0xFFE0_FC00 == 0x4EA0_8400), "{a:08x?}");
    }
}

/// The selects of a recurrence nothing reads set no arm: a zero they read
/// is still materialized for the store, the return and the phi reading it.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a_zero_a_dead_recurrence_reads_keeps_its_other_readers() {
    const STORE: &str = "
        int park(int *p, int n) {
            int d = 0;
            int e = n;
            if (n > 3)
                for (;;)
                    e = ((short)e < 0 ? (short)e : 0) && 3;
            *p = d;
            return 0;
        }";
    let ws = a64(STORE, "park");
    // `str wT, [xN]`.
    assert!(
        ws.iter().any(|&w| w & 0xFFC0_0000 == 0xB900_0000),
        "no str: {ws:08x?}"
    );
    // Each bit of the status is one wrong result: a phi or the return
    // reading the zero.
    const SUM: &str = "
        __attribute__((noinline)) int total(int n, int k) {
            int d = 0;
            int e = n;
            if (n > 3)
                for (;;)
                    e = ((short)e < 0 ? (short)e : 0) && 3;
            int r = d;
            for (int i = 0; i < k; i++)
                r += i;
            return r;
        }
        __attribute__((noinline)) int early(int n, int k) {
            int d = 0;
            int e = n;
            if (n > 3)
                for (;;)
                    e = ((short)e < 0 ? (short)e : 0) && 3;
            if (k == 7)
                return d;
            int r = d;
            for (int i = 1; i < k; i++)
                r += i;
            return r;
        }
        volatile int one = 1, five = 5, seven = 7;
        int main(void) {
            return (total(one, five) != 10) | (total(one + 1, one) != 0) << 1
                | (early(one, seven) != 0) << 2 | (early(one, five) != 10) << 3;
        }";
    let program = crate::Compiler::with_options(
        SUM.into(),
        Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .unwrap();
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(status, 0);
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn x64_split_memory_access_ends_a_flag_window() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = r#"
typedef unsigned long long U;

struct __attribute__((packed)) P {
    unsigned char pad;
    unsigned x;
};
struct __attribute__((packed)) Wide {
    unsigned char pad;
    U n;
};

unsigned store(struct P *p, unsigned a, unsigned b, unsigned v) {
    int flag = a == b;
    p->x = v;
    if (flag) p->pad++;
    return p->pad;
}

unsigned load(volatile struct P *p, unsigned a, unsigned b) {
    int flag = a == b;
    unsigned v = p->x;
    if (flag) p->pad++;
    return p->pad + v;
}

U pick(U x, U y, struct Wide *p) {
    int ok;
    __asm__ volatile("testq %1, %1" : "=@ccs"(ok) : "r"(x) : "cc");
    p->n = ok ? y : x;
    if (ok) return y + 1;
    return x ^ y;
}

unsigned aligned(unsigned *p, unsigned a, unsigned b, unsigned v) {
    int flag = a == b;
    *p = v;
    if (flag) (*p)++;
    return *p;
}
"#;
    let target = Target::LinuxX64;
    let program = Compiler::with_options(
        SRC.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        strict_align: true,
        ..NativeOptions::new().with_optimize()
    };
    let obj = emit_native_with_options(&program, target, opts.clone()).expect("emit");
    let setcc = |i: &X64Insn| matches!(i.op, 0x0F90..=0x0F9F);
    for name in ["store", "load", "pick"] {
        let insns = x64_insns(&function_bytes(&obj, name));
        // The shifts in a split access write flags. Capture the condition
        // before the first shift and retest it before the branch.
        let save = insns
            .iter()
            .position(setcc)
            .expect("materialized condition");
        let shift = insns
            .iter()
            .position(|i| i.op == 0xC1)
            .expect("split access");
        assert!(save < shift, "{name}: {insns:x?}");
        assert!(
            insns[shift..].iter().any(|i| i.op == 0x85),
            "{name}: {insns:x?}"
        );
    }
    let aligned = x64_insns(&function_bytes(&obj, "aligned"));
    assert!(!aligned.iter().any(setcc), "{aligned:x?}");
    let relaxed = NativeOptions {
        strict_align: false,
        ..opts
    };
    let obj = emit_native_with_options(&program, target, relaxed).expect("relaxed emit");
    for name in ["store", "load", "pick"] {
        let insns = x64_insns(&function_bytes(&obj, name));
        assert!(!insns.iter().any(setcc), "{name}: {insns:x?}");
        // Check the actual instructions between the setting and reading
        // of flags, including scratch moves and the shared cmov.
        let start = insns
            .iter()
            .position(|i| matches!(i.op, 0x39 | 0x3b | 0x85))
            .expect("condition");
        let window = &insns[start + 1..];
        let end = window
            .iter()
            .position(|i| matches!(i.op,0x70..=0x7f | 0x0f80..=0x0f8f))
            .expect("conditional jump");
        for i in &window[..end] {
            assert!(
                matches!(i.op,0x88..=0x8b|0x8d|0x90|0xb8..=0xbf|0xc7|0x0f40..=0x0f4f|0x0fb6|0x0fb7|0x0f1f|0xeb|0xe9),
                "{name}: {insns:x?}"
            );
        }
    }
}

/// Packed members whose accesses split under strict alignment, between a
/// condition and each kind of reader: a branch, a select, a materialized
/// condition, an inline assembly flag output, two selects and a decrement.
const SPLIT_ACCESS_FLAG_READERS: &str = r#"
typedef unsigned long long U;
struct __attribute__((packed)) P { unsigned char pad; unsigned x; };
struct __attribute__((packed)) Wide { unsigned char pad; U n; };

__attribute__((noinline)) unsigned store(struct P *p, unsigned a, unsigned b, unsigned v) {
    int flag = a == b;
    p->x = v;
    if (flag) p->pad++;
    return p->pad;
}
__attribute__((noinline)) unsigned load(volatile struct P *p, unsigned a, unsigned b) {
    int flag = a == b;
    unsigned v = p->x;
    if (flag) p->pad++;
    return p->pad + v;
}
__attribute__((noinline)) unsigned sel(volatile struct P *p, unsigned a, unsigned b, unsigned x, unsigned y) {
    int flag = a < b;
    unsigned v = p->x;
    return (flag ? x : y) + v;
}
__attribute__((noinline)) unsigned setv(volatile struct P *p, unsigned a, unsigned b) {
    int flag = a < b;
    unsigned v = p->x;
    return v * 2 + flag;
}
__attribute__((noinline)) U pick(U x, U y, struct Wide *p) {
    int ok;
    __asm__ volatile("testq %1, %1" : "=@ccs"(ok) : "r"(x) : "cc");
    p->n = ok ? y : x;
    if (ok) return y + 1;
    return x ^ y;
}
__attribute__((noinline)) unsigned sel2(struct P *p, unsigned a, unsigned b, unsigned x, unsigned y) {
    int flag = a < b;
    unsigned r1 = flag ? x : y;
    p->x = r1;
    unsigned r2 = flag ? y : x;
    return r1 * 3 + r2;
}
__attribute__((noinline)) unsigned step(struct P *p, U a, unsigned v) {
    U y = a - 1;
    p->x = v;
    if (y == 0) return 7;
    return (unsigned)y;
}
"#;

/// The class of the flags an x86-64 instruction writes, if it writes them.
fn x64_flag_write(i: &X64Insn) -> Option<&'static str> {
    let reg = i.modrm.map_or(0, |m| (m >> 3) & 7);
    match i.op {
        0x38..=0x3D | 0x84 | 0x85 | 0xA8 | 0xA9 => Some("compare"),
        0x80 | 0x81 | 0x83 if reg == 7 => Some("compare"),
        0xF6 | 0xF7 if reg == 0 => Some("compare"),
        0x80 | 0x81 | 0x83 if matches!(reg, 1 | 4 | 6) => Some("logic"),
        0x08..=0x0D | 0x20..=0x25 | 0x30..=0x35 => Some("logic"),
        0xC0 | 0xC1 | 0xD0..=0xD3 | 0x0FA4 | 0x0FA5 | 0x0FAC | 0x0FAD => Some("shift"),
        0x00..=0x05 | 0x10..=0x15 | 0x18..=0x1D | 0x28..=0x2D | 0x69 | 0x6B | 0x0FAF => {
            Some("arith")
        }
        0x80 | 0x81 | 0x83 => Some("arith"),
        0xF6 | 0xF7 if reg >= 3 => Some("arith"),
        0xFE | 0xFF if reg <= 1 => Some("arith"),
        0x0FA3 | 0x0FAB | 0x0FB3 | 0x0FBB | 0x0FBA | 0x0FBC | 0x0FBD | 0x0FB8 | 0x0FB0 | 0x0FB1
        | 0x0FC0 | 0x0FC1 => Some("other"),
        _ => None,
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn x64_a_split_access_writes_no_flags_between_a_condition_and_its_reader() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let target = Target::LinuxX64;
    let program = Compiler::with_options(
        SPLIT_ACCESS_FLAG_READERS.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        strict_align: true,
        ..NativeOptions::new().with_optimize()
    };
    let obj = emit_native_with_options(&program, target, opts).expect("emit");
    let reads_flags = |i: &X64Insn| matches!(i.op, 0x70..=0x7F | 0x0F40..=0x0F4F | 0x0F80..=0x0F9F);
    for name in ["store", "load", "sel", "setv", "pick", "sel2", "step"] {
        let insns = x64_insns(&function_bytes(&obj, name));
        let mut readers = 0;
        for (k, i) in insns.iter().enumerate().filter(|(_, i)| reads_flags(i)) {
            readers += 1;
            let writer = insns[..k].iter().rev().find_map(x64_flag_write);
            let produces =
                matches!(writer, Some("compare")) || (name == "step" && writer == Some("arith"));
            assert!(produces, "{name}: {writer:?} before {i:x?} in {insns:x?}");
        }
        assert!(readers > 0, "{name}: {insns:x?}");
    }
}

/// The readers of `SPLIT_ACCESS_FLAG_READERS` compute their conditions when
/// run, over operands on both sides of each comparison and stored values
/// whose bytes are zero and nonzero.
#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
))]
#[cfg(feature = "optimizer")]
#[test]
fn x64_flag_readers_across_split_accesses_run() {
    use crate::{Compiler, NativeOptions, jit_run_with_options};
    let main = r#"
int main(void) {
    static const unsigned vals[] = {0, 1, 0x80, 0xff, 0x100, 0x12345678, 0x80000000u, 0xffffffffu};
    int bad = 0;
    for (unsigned a = 0; a < 3; a++)
        for (unsigned b = 0; b < 3; b++)
            for (unsigned k = 0; k < 8; k++) {
                unsigned v = vals[k];
                struct P p = {5, 0}, q = {5, v};
                if (store(&p, a, b, v) != (a == b ? 6u : 5u) || p.x != v) bad |= 1;
                if (load(&q, a, b) != (a == b ? 6u : 5u) + v) bad |= 2;
                if (sel(&q, a, b, 11, 22) != (a < b ? 11u : 22u) + v) bad |= 4;
                if (setv(&q, a, b) != v * 2 + (a < b)) bad |= 8;
                U x = (U)v << (k & 1 ? 32 : 0) | (a ? 0x8000000000000000ull : 0), y = b * 3 + 1;
                struct Wide w = {5, 0};
                int s = (long long)x < 0;
                if (pick(x, y, &w) != (s ? y + 1 : (x ^ y)) || w.n != (s ? y : x)) bad |= 16;
                unsigned r1 = a < b ? v : 9, r2 = a < b ? 9 : v;
                if (sel2(&p, a, b, v, 9) != r1 * 3 + r2 || p.x != r1) bad |= 32;
                U d = (U)a - 1;
                if (step(&p, a, v) != (d == 0 ? 7u : (unsigned)d) || p.x != v) bad |= 64;
            }
    return bad;
}
"#;
    let program = Compiler::new(format!("{SPLIT_ACCESS_FLAG_READERS}{main}"))
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        strict_align: true,
        ..NativeOptions::new().with_optimize()
    };
    let rc = jit_run_with_options(&program, &[], opts, &mut |_| {}).expect("jit");
    assert_eq!(rc, 0, "readers with a wrong condition, as a mask");
}

/// A select reading the low word of `x & m` fuses the mask into its test
/// only when `m` lies in the low word: `tst` / `test` read the whole
/// immediate. A wider `m` keeps its `and` and tests the 32-bit result, unless
/// its low word alone is the shorter constant, as in `two_bits`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_select_on_the_low_word_fuses_only_a_low_word_mask() {
    const SRC: &str =
        include_str!("../../../tests/fixtures/c/a_select_on_the_low_word_of_a_wide_mask.c");
    // `ands` with the zero register as destination, and `and`, immediate forms.
    let a64_tst = |w: u32| w & 0x7F80_001F == 0x7200_001F;
    let a64_and = |w: u32| w & 0x7F80_0000 == 0x1200_0000;
    let csel = |w: u32| w & 0x7FE0_0C00 == 0x1A80_0000;
    let x64_test = |i: &X64Insn| {
        matches!(i.op, 0xA8 | 0xA9)
            || (matches!(i.op, 0xF6 | 0xF7) && i.modrm.is_some_and(|m| (m >> 3) & 7 == 0))
    };
    let x64_and = |i: &X64Insn| {
        matches!(i.op, 0x20..=0x25)
            || (matches!(i.op, 0x80 | 0x81 | 0x83) && i.modrm.is_some_and(|m| (m >> 3) & 7 == 4))
    };
    let cmov = |i: &X64Insn| (0x0F40..=0x0F4F).contains(&i.op);
    let mut m = Misses::default();
    // The `unsigned` cast narrows `low_bit`'s mask to bit 0 before selection.
    for (name, fused) in [
        ("sign_word", false),
        ("two_bits", true),
        ("low_bit", true),
        ("low_mask", true),
    ] {
        let ws = a64(SRC, name);
        let tst = ws.iter().any(|&w| a64_tst(w));
        let and = ws.iter().any(|&w| a64_and(w));
        m.expect(
            ws.iter().any(|&w| csel(w)) && tst == fused && and != fused,
            || format!("aarch64 {name}: fused {fused}, tst {tst}, and {and}"),
        );
        let xs = x64(SRC, name);
        let and = xs.iter().any(x64_and);
        let test = xs.iter().any(x64_test);
        m.expect(xs.iter().any(cmov) && test == fused && and != fused, || {
            format!("x86-64 {name}: fused {fused}, test {test}, and {and}")
        });
    }
    m.finish();
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn x64_asm_flags_feed_select_and_branch_across_the_select_join() {
    const SRC: &str = r#"
typedef unsigned long long U;
U pick(U x, U y, U *p) {
    int ok;
    __asm__ volatile("testq %1, %1" : "=@ccs"(ok) : "r"(x) : "cc");
    *p = ok ? y : x;
    if (ok) return y + 1;
    return x ^ y;
}
U use(U x, U y, U *p) {
    int ok;
    __asm__ volatile("testq %1, %1" : "=@ccs"(ok) : "r"(x) : "cc");
    *p = ok ? y : x;
    if (ok) return y + ok;
    return x ^ y;
}
U overwrite(U x, U y, U *p) {
    int ok;
    __asm__ volatile("testq %1, %1" : "=@ccs"(ok) : "r"(x) : "cc");
    *p = (ok ? y : x) ^ y;
    if (ok) return y + 1;
    return x ^ y;
}
"#;
    let setcc = |i: &X64Insn| matches!(i.op, 0x0F90..=0x0F9F);
    let pick = x64(SRC, "pick");
    assert!(pick.iter().any(|i| i.op == 0x0F48)); // cmovs
    assert!(pick.iter().any(|i| matches!(i.op, 0x79 | 0x0F89))); // jns
    assert!(!pick.iter().any(setcc), "{pick:x?}");
    // A non-condition use or a flag-writing XOR requires the boolean.
    for name in ["use", "overwrite"] {
        let insns = x64(SRC, name);
        assert!(insns.iter().any(setcc), "{name}: {insns:x?}");
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn x64_flag_output_branch_fuses_sign_and_overflow_inversions() {
    const SRC: &str = "\
void slow(void);
void check_sign(long x) {
    unsigned char s;
    __asm__(\"testq %1, %1\" : \"=@ccs\"(s) : \"r\"(x) : \"cc\");
    if (s) slow();
}
void check_overflow(long x, long y) {
    unsigned char o;
    __asm__(\"addq %3, %0\" : \"=r\"(x), \"=@cco\"(o) : \"0\"(x), \"r\"(y) : \"cc\");
    if (o) slow();
}
";
    for (name, jcc_short, jcc_near) in [
        ("check_sign", 0x79u16, 0x0F89u16),
        ("check_overflow", 0x71u16, 0x0F81u16),
    ] {
        let x = x64(SRC, name);
        let has_setcc = x.iter().any(|i| (0x0F90..=0x0F9F).contains(&i.op));
        let has_inverted = x.iter().any(|i| i.op == jcc_short || i.op == jcc_near);
        assert!(
            !has_setcc && has_inverted,
            "{name} should fuse negated flag output into inverted jcc without setcc: {x:x?}"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_u32_high_dead_alu_folds_inline_immediate() {
    const SRC: &str = "\
unsigned int mix(unsigned int x) {
    return (x * 0xcc9e2d51u) + 0xe6546b64u;
}
";
    let insns = x64(SRC, "mix");
    // 32-bit `imull $imm32, %edi, %eax` (`69 /r id`, !rex_w) and 32-bit add/lea.
    assert!(
        insns.iter().any(|i| i.op == 0x69 && !i.rex_w()),
        "expected 32-bit imull with inline immediate: {insns:x?}"
    );
    assert!(
        insns.len() <= 4,
        "expected no immediate-materializing movs: {insns:x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn ptrdiff_power_of_two_and_odd_struct_avoid_div() {
    const SRC: &str = "\
struct s64 { long a[8]; };
struct s24 { long a[3]; };
long diff64(const struct s64 *p, const struct s64 *q) { return p - q; }
long diff24(const struct s24 *p, const struct s24 *q) { return p - q; }
";
    let x64_64 = x64(SRC, "diff64");
    assert!(
        x64_64.len() <= 4,
        "power-of-two ptrdiff should lower to sub + sar without rounding: {x64_64:x?}"
    );
    let x64_24 = x64(SRC, "diff24");
    assert!(
        !x64_24.iter().any(|i| i.op == 0xf7),
        "exact ptrdiff should not emit idiv/mulh: {x64_24:x?}"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn void_conditional_call_tail_calls_through_empty_return() {
    const SRC: &str = "\
extern void slow(long x);
void fast_or_slow(long x) {
    if (x) slow(x);
}
";
    let x = x64(SRC, "fast_or_slow");
    assert!(
        !x.iter().any(|i| i.op == 0xe8),
        "x64 void conditional call should tail-call (jmp, not call): {x:x?}"
    );
    let a = a64(SRC, "fast_or_slow");
    // `bl` has top 6 bits 100101 (0x9400_0000); tail-call `b` is 0x1400_0000.
    assert!(
        !a.iter().any(|&w| w & 0xFC00_0000 == 0x9400_0000),
        "a64 void conditional call should tail-call (b, not bl): {a:08x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_wide_constant_offset_folds_into_disp32() {
    const SRC: &str = "\
struct big { char pad[32768]; int x; };
int read_far(const struct big *p) { return p->x; }
int read_neg(const int *p) { return p[-128]; }
";
    let far = x64(SRC, "read_far");
    assert_eq!(
        far.len(),
        2,
        "wide disp32 load should be mov + ret: {far:x?}"
    );
    let neg = x64(SRC, "read_neg");
    assert_eq!(
        neg.len(),
        2,
        "negative disp32 load should be mov + ret: {neg:x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_indexed_and_pc_relative_rmw_is_one_instruction() {
    const SRC: &str = "\
void xor_elem(int *a, long i, int mask) { a[i] ^= mask; }
static int g_cnt;
void inc_global(void) { g_cnt += 1; }
";
    let xrmw = x64(SRC, "xor_elem");
    assert_eq!(
        xrmw.len(),
        2,
        "indexed RMW should fold into single xorl mem, reg + ret: {xrmw:x?}"
    );
    let inc = x64(SRC, "inc_global");
    assert_eq!(
        inc.len(),
        2,
        "PC-relative RMW should fold into single addl imm, rip-mem + ret: {inc:x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_indexed_base_offset_folds_into_the_displacement() {
    const SRC: &str = "\
struct tab { long tag; int arr[64]; };
int read_elem(const struct tab *t, long i) { return t->arr[i]; }
void xor_elem(struct tab *t, long i, int mask) { t->arr[i] ^= mask; }
";
    let elem = x64(SRC, "read_elem");
    assert_eq!(
        elem.len(),
        2,
        "struct-array base offset should fold into SIB disp: {elem:x?}"
    );
    let xrmw = x64(SRC, "xor_elem");
    assert_eq!(
        xrmw.len(),
        2,
        "struct-array RMW should fold into single xorl mem, reg + ret: {xrmw:x?}"
    );
}

/// A function in which one loop's memory cells are promoted plans its
/// next loop over the blocks that promotion added: the block weights it
/// costs that plan by are taken again, not reused from the function
/// before the promotion.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_loop_planned_after_a_promotion_reads_weights_of_the_blocks_it_added() {
    const SRC: &str = "\
typedef unsigned long long u64;
u64 rounds(u64 *in, int n) {
    u64 a[8];
    for (int i = 0; i < 8; i++) a[i] = in[i];
    while (n-- > 0) {
        u64 last = a[7];
        for (int j = 7; j > 0; j--) a[j] = a[j - 1] + (a[j] << 1);
        a[0] = last ^ (a[0] << 1);
    }
    u64 s = 0;
    for (int i = 0; i < 8; i++) s += a[i];
    return s;
}
";
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        assert!(!object_with_pool(SRC, target, (6, 2)).is_empty());
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn triangular_pair_loop_promotes_outer_struct_rmw() {
    const SRC: &str = "\
struct body { double x, y, vx, vy, mass; };
void step(struct body *b, int n, double dt) {
    for (int i = 0; i < n; i++) {
        struct body *bi = &b[i];
        for (int j = i + 1; j < n; j++) {
            struct body *bj = &b[j];
            double dx = bi->x - bj->x;
            double dy = bi->y - bj->y;
            double f = dt * (dx * dx + dy * dy);
            bi->vx -= dx * f;
            bi->vy -= dy * f;
            bj->vx += dx * f;
            bj->vy += dy * f;
        }
    }
}
";
    // On AArch64, the inner j loop should only store bj->vx and bj->vy
    // (2 FP stores inside the function's hot loop, plus 2 exit writebacks = 4 total
    // instead of 4 inside the loop; and check it compiles cleanly on both targets).
    let a = a64(SRC, "step");
    let x = x64(SRC, "step");
    assert!(!a.is_empty() && !x.is_empty());
    // Count 64-bit FP stores (`str dN, [xM, #imm]` = 0xFD00_0000 mask 0xFFC0_0000).
    // With bi->vx/vy promoted, the inner loop writes only bj->vx/vy (2 stores),
    // and the exit pad writes bi->vx/vy once (2 stores) = 4 stores total.
    // Verify the backedge loop body contains at most 2 FP stores.
    let mut back_idx = None;
    for (idx, &w) in a.iter().enumerate() {
        // B.cond (0x5400_0000 mask 0xFF00_0010) with negative imm19 (bit 23 set).
        if (w & 0xFF00_0010) == 0x5400_0000 && (w & (1 << 23)) != 0 {
            let imm19 = (((w >> 5) & 0x7FFFF) as i32) | !0x7FFFF;
            let tgt = (idx as i32 + imm19) as usize;
            if back_idx.is_none()
                || (idx - tgt) < back_idx.map(|(s, e): (usize, usize)| e - s).unwrap()
            {
                back_idx = Some((tgt, idx));
            }
        }
    }
    let (start, end) = back_idx.expect("expected inner loop backedge");
    let inner_fp_stores = a[start..=end]
        .iter()
        .filter(|&&w| (w & 0xFFC0_0000) == 0xFD00_0000)
        .count();
    assert_eq!(
        inner_fp_stores, 2,
        "inner loop should only store bj->vx/vy (bi->vx/vy promoted): {inner_fp_stores} stores in {start}..={end}"
    );

    // Negative check: two unaliased-unproven pointers must NOT promote `*acc`
    // across writes to `*other`.
    const ALIAS_SRC: &str = "\
void accum(double *acc, double *other, int n) {
    for (int i = 0; i < n; i++) {
        *acc += other[i];
        other[i] = 1.0;
    }
}
";
    let aa = a64(ALIAS_SRC, "accum");
    let total_fp_stores = aa
        .iter()
        .filter(|&&w| (w & 0xFFC0_0000) == 0xFD00_0000 || (w & 0xFFE0_0C00) == 0xFC20_0800)
        .count();
    assert!(
        total_fp_stores >= 2,
        "may-alias pointer store must keep both stores inside loop"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_early_clobber_inline_asm_binds_directly() {
    const SRC: &str = "\
long try_clear(long *ptr, long expected) {
    __asm__ volatile(\"casal %0, xzr, [%1]\" : \"+&r\"(expected) : \"r\"(ptr) : \"memory\");
    return expected;
}
long read_pair(long *ptr) {
    long out;
    __asm__ volatile(\"ldaxr %0, [%1]\" : \"=&r\"(out) : \"r\"(ptr) : \"memory\");
    return out;
}
";
    for name in ["try_clear", "read_pair"] {
        let a = a64(SRC, name);
        assert!(
            a.len() <= 4,
            "{name} should bind directly without stack staging ({} insns): {a:08x?}",
            a.len()
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn early_exit_test_reads_a_sum_of_int_parameters() {
    const SRC: &str = "\
extern long work(int i, int j, int t);
long guard(int i, int j, int t) {
    if (t > i + j) return 0;
    return work(i - 1, j, t) + work(i, j - 1, t);
}
";
    // Ahead of the prologue, `i + j` is one 32-bit `lea` (8D) of the
    // parameters, with no `movslq` (REX.W 63) of either.
    let x = x64(SRC, "guard");
    let first_prologue = x
        .iter()
        .position(|i| (0x50..=0x57).contains(&i.op) || (matches!(i.op, 0x81 | 0x83) && i.rex_w()))
        .expect("guard should allocate a frame");
    let first_jcc = x
        .iter()
        .position(|i| (0x70..=0x7F).contains(&i.op) || (0x0F80..=0x0F8F).contains(&i.op))
        .expect("guard should branch");
    assert!(
        first_jcc < first_prologue,
        "guard: the test of t > i + j must precede the prologue: {x:x?}"
    );
    let test = &x[..first_jcc];
    assert!(
        test.iter().any(|i| i.op == 0x8D) && !test.iter().any(|i| i.op == 0x63),
        "guard: the early test should sum the low words with one lea: {x:x?}"
    );
    // AArch64: no `sxtw` (sbfm xD, xN, #0, #31) ahead of the first b.cond.
    let a = a64(SRC, "guard");
    let first_br = a
        .iter()
        .position(|&w| (w & 0xFF00_0010) == 0x5400_0000)
        .expect("guard should branch");
    assert!(
        !a[..first_br]
            .iter()
            .any(|&w| (w & 0xFFFF_FC00) == 0x9340_7C00),
        "guard a64: the early test should read the low words without sxtw: {a:08x?}"
    );
}

/// A byte swap, a bit count, a negation and a data address neither trap nor
/// touch memory or a saved register, so an entry block computing one for
/// the frame path still tests and returns ahead of the prologue.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn early_exit_test_precedes_the_frame_past_unary_ops_and_data_addresses() {
    const SRC: &str = "\
extern long work(long);
extern long glob;
long swap(long n, unsigned long m) {
    unsigned long b = __builtin_bswap64(m);
    if (n < 0) return 0;
    return work(b) + work(n);
}
long count(long n, unsigned long m) {
    long b = __builtin_popcountl(m);
    if (n < 0) return 0;
    return work(b) + work(n);
}
long negate(long n, long m) {
    long b = -m;
    if (n < 0) return 0;
    return work(b) + work(n);
}
long address(long n) {
    long *p = &glob;
    if (n < 0) return 0;
    return work(*p) + work(n);
}
";
    for name in ["swap", "count", "negate", "address"] {
        // x86-64: a `push` or `sub $imm, %rsp`.
        let x = x64(SRC, name);
        let frame = x.iter().position(|i| {
            (0x50..=0x57).contains(&i.op) || (matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC))
        });
        let test = x.iter().position(|i| i.is_jcc());
        assert!(
            matches!((test, frame), (Some(t), Some(f)) if t < f),
            "x64 {name}: the test should precede the frame: {x:x?}"
        );
        // AArch64: a `b.cond`, `cbz` / `cbnz` or `tbz` / `tbnz`, and a
        // `sub sp, sp, #imm` or a pre-indexed `stp` off sp.
        let ws = a64(SRC, name);
        let frame = ws
            .iter()
            .position(|&w| (w & 0xFF00_03FF) == 0xD100_03FF || (w & 0x7FC0_03E0) == 0x2980_03E0);
        let test = ws.iter().position(|&w| {
            (w & 0xFF00_0010) == 0x5400_0000 || matches!(w & 0x7E00_0000, 0x3400_0000 | 0x3600_0000)
        });
        assert!(
            matches!((test, frame), (Some(t), Some(f)) if t < f),
            "a64 {name}: the test should precede the frame: {ws:08x?}"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn multi_test_fp_early_exit_skips_frame() {
    const SRC: &str = "\
extern double work(int i, int j, int t, double x);
double rec(int i, int j, int t, double x) {
    if (t < 0 || t > i + j) return 0.0;
    return work(i - 1, j, t, x) + work(i, j - 1, t, x);
}
double and_guard(int a, int b, double x) {
    if (a == 0 && b == 0) return 1.0;
    return work(a, b, 0, x) + x;
}
";
    // On x86-64, `rec` and `and_guard` should test parameters BEFORE any `push` (0x50..0x57)
    // or frame `sub $imm, %rsp` (`81/83` with REX.W).
    for name in ["rec", "and_guard"] {
        let x = x64(SRC, name);
        let first_prologue = x
            .iter()
            .position(|i| {
                (0x50..=0x57).contains(&i.op) || (matches!(i.op, 0x81 | 0x83) && i.rex_w())
            })
            .expect("frame function should allocate a frame");
        let first_jcc = x
            .iter()
            .position(|i| (0x70..=0x7F).contains(&i.op) || (0x0F80..=0x0F8F).contains(&i.op))
            .expect("early exit should emit conditional branch");
        assert!(
            first_jcc < first_prologue,
            "{name} x64: early-exit branch ({first_jcc}) must precede prologue ({first_prologue}): {x:x?}"
        );

        let a = a64(SRC, name);
        // AArch64 prologue opens with pre-index `stp`/`str` off `sp` or `sub sp, sp, #N`.
        let first_prologue_a64 = a
            .iter()
            .position(|&w| {
                let rn = (w >> 5) & 0x1F;
                (rn == 31
                    && ((w & 0xFFC0_0000) == 0xA980_0000
                        || (w & 0xFFC0_0000) == 0x6D80_0000
                        || (w & 0xFFE0_0C00) == 0xF800_0C00
                        || (w & 0xFFE0_0C00) == 0xFC00_0C00))
                    || (w & 0xFF00_03FF) == 0xD100_03FF
            })
            .unwrap_or_else(|| panic!("{name} a64 should allocate a frame: {a:08x?}"));
        let first_br = a
            .iter()
            .position(|&w| {
                (w & 0xFF00_0010) == 0x5400_0000 // b.cond
                    || (w & 0x7E00_0000) == 0x3400_0000 // cbz/cbnz
            })
            .expect("early exit should emit conditional branch");
        assert!(
            first_br < first_prologue_a64,
            "{name} a64: early-exit branch ({first_br}) must precede prologue ({first_prologue_a64}): {a:08x?}"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_non_volatile_pure_asm_cses_and_hoists_while_volatile_and_mem_stay() {
    const SRC: &str = "\
struct S { int a; int b; };
extern void slow(struct S *s);
static inline struct S *get_cur(void) {
    struct S *p;
    __asm__(\"mrs %0, sp_el0\" : \"=r\"(p));
    return p;
}
static inline struct S *get_cur_vol(void) {
    struct S *p;
    __asm__ volatile(\"mrs %0, sp_el0\" : \"=r\"(p));
    return p;
}
void pure_cse_across_barrier(void) {
    struct S *t = get_cur();
    t->a--;
    __asm__ volatile(\"\" ::: \"memory\");
    if (get_cur()->b) slow(get_cur());
}
long volatile_kept(void) {
    return (long)get_cur_vol() + (long)get_cur_vol();
}
long mem_asm_kept(long *p) {
    long a, b;
    __asm__(\"ldr %0, [%1]\" : \"=r\"(a) : \"r\"(p));
    *p = 7;
    __asm__(\"ldr %0, [%1]\" : \"=r\"(b) : \"r\"(p));
    return a + b;
}
int pure_hoisted_loop(int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s += get_cur()->a;
    return s;
}
";
    let is_mrs = |w: u32| (w & 0xFFF0_0000) == 0xD530_0000;
    let is_ldr_base = |w: u32| (w & 0xFFFF_FC00) == 0xF940_0000;
    let cse_words = a64(SRC, "pure_cse_across_barrier");
    let mrs_cse = cse_words.iter().filter(|&&w| is_mrs(w)).count();
    assert_eq!(
        mrs_cse, 1,
        "pure non-volatile mrs should CSE across memory barrier: {cse_words:08x?}"
    );
    let vol_words = a64(SRC, "volatile_kept");
    let mrs_vol = vol_words.iter().filter(|&&w| is_mrs(w)).count();
    assert_eq!(
        mrs_vol, 2,
        "volatile mrs must not be CSE'd: {vol_words:08x?}"
    );
    let mem_words = a64(SRC, "mem_asm_kept");
    let ldrs = mem_words.iter().filter(|&&w| is_ldr_base(w)).count();
    assert_eq!(
        ldrs, 2,
        "asm template with memory deref must not be CSE'd across a store: {mem_words:08x?}"
    );
    let loop_words = a64(SRC, "pure_hoisted_loop");
    let mrs_pos = loop_words
        .iter()
        .position(|&w| is_mrs(w))
        .expect("hoisted loop should emit mrs");
    let cmp_pos = loop_words
        .iter()
        .position(|&w| (w & 0x7F20_001F) == 0x6B00_001F || (w & 0x7F80_001F) == 0x7100_001F)
        .unwrap_or(loop_words.len());
    let mrs_loop = loop_words.iter().filter(|&&w| is_mrs(w)).count();
    assert!(
        mrs_loop == 1 && mrs_pos < cmp_pos.max(mrs_pos + 1),
        "pure mrs should hoist cleanly once: {loop_words:08x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_call_write_summaries_hoist_disjoint_loop_loads_and_keep_clobbered() {
    const SRC: &str = "
struct State { long a; long b; };
__attribute__((noinline))
static void bump_a(struct State *s, long v) {
    s->a += v;
}
__attribute__((noinline))
static void bump_b(struct State *s, long v) {
    s->b += v;
}
__attribute__((noinline))
static long read_only(const struct State *s) {
    return s->a + s->b;
}
long hoist_disjoint(struct State *s) {
    long acc = 0;
    for (long i = 0; i < s->b; i++) {
        bump_a(s, i);
        acc += i;
    }
    return acc;
}
long keep_clobbered(struct State *s) {
    long acc = 0;
    for (long i = 0; i < s->b; i++) {
        bump_b(s, 1);
        acc += i;
    }
    return acc;
}
long forward_const_across_ro(struct State *s) {
    s->a = 12345;
    long r = read_only(s);
    return r + s->a;
}
";
    let is_mem_load = |i: &X64Insn| {
        matches!(i.op, 0x8B | 0x63 | 0x39 | 0x3B | 0x03 | 0x2B)
            && i.modrm.is_some_and(|m| m >> 6 != 3)
    };
    let dis = x64(SRC, "hoist_disjoint");
    let clob = x64(SRC, "keep_clobbered");
    let dis_call = dis
        .iter()
        .position(|i| i.op == 0xE8)
        .expect("call in hoist_disjoint");
    let clob_call = clob
        .iter()
        .position(|i| i.op == 0xE8)
        .expect("call in keep_clobbered");
    let dis_loads_after = dis[dis_call + 1..]
        .iter()
        .filter(|i| is_mem_load(i))
        .count();
    let clob_loads_after = clob[clob_call + 1..]
        .iter()
        .filter(|i| is_mem_load(i))
        .count();
    assert!(
        dis_loads_after < clob_loads_after,
        "disjoint s->b should hoist before call (after={dis_loads_after} vs clobbered={clob_loads_after})"
    );
    let fwd = x64(SRC, "forward_const_across_ro");
    let fwd_call = fwd
        .iter()
        .position(|i| i.op == 0xE8)
        .expect("call in forward_const_across_ro");
    let fwd_loads_after = fwd[fwd_call + 1..]
        .iter()
        .filter(|i| is_mem_load(i))
        .count();
    assert_eq!(
        fwd_loads_after, 0,
        "constant store to s->a should forward across read_only call: {fwd:?}"
    );
}

/// A callee writes the elements after the first through a pointer that it
/// steps. Its caller reads one of them again after the call: a constant that it
/// stored there before does not stand for it, nor does a read ahead of a loop.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_an_element_that_a_callee_reaches_by_steps_is_read_after_the_call() {
    for body in [
        "while (n--) *p++ = n;",
        "p += 4; while (n--) *--p = n;",
        "for (; n > 0; n--) for (int k = 0; k < 2; k++) *p++ = n;",
        "for (long *q = p; n > 0; n--, p += 2, q = p) for (; q < p + 2; q++) *q = n;",
        "for (long *q = p + 1, *t; n--; t = p, p = q, q = t + 2) *p = n;",
        "steps(p, n);",
    ] {
        let src = format!(
            "__attribute__((noinline)) static void steps(long *p, long n) {{ while (n--) *p++ = n; }}
             __attribute__((noinline)) static void callee(long *p, long n) {{ {body} }}
             long after_a_store(long n) {{
                 long s[4];
                 s[0] = 1; s[1] = 2; s[2] = 3; s[3] = 4;
                 callee(s, n);
                 return s[2];
             }}
             long in_a_loop(long *s, long n) {{
                 long sum = 0;
                 for (long i = 0; i < n; i++) {{ callee(s, 4); sum += s[2]; }}
                 return sum;
             }}"
        );
        for name in ["after_a_store", "in_a_loop"] {
            let code = x64(&src, name);
            let call = code.iter().position(|i| i.op == 0xE8).expect("a call");
            // `mov` and `add` from `16(base)`, or from `s` in the frame.
            let reads = |i: &X64Insn| {
                matches!(i.op, 0x8B | 0x03) && i.modrm.is_some_and(|m| m >> 6 != 3) && i.disp >= 16
            };
            assert!(
                code[call..].iter().any(reads),
                "{name} with {body}: {code:x?}"
            );
        }
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn indirect_tail_calls_lower_as_sibling_jumps_on_x64_and_a64() {
    const SRC: &str = "
long call_long(long (*fn)(long), long x) {
    return fn(x);
}
int call_int(int (*fn)(int, int), int a, int b) {
    return fn(a, b);
}
void call_void(void (*fn)(int), int x) {
    fn(x);
}
";
    for name in ["call_long", "call_int", "call_void"] {
        let insns = x64(SRC, name);
        let has_call = insns
            .iter()
            .any(|i| i.op == 0xE8 || (i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 3) & 7 == 2)));
        let ends_jmp_r = insns
            .last()
            .is_some_and(|i| i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 3) & 7 == 4));
        assert!(!has_call, "x64 {name} should not emit call: {insns:?}");
        assert!(ends_jmp_r, "x64 {name} should end with jmp *reg: {insns:?}");

        let words = a64(SRC, name);
        let has_bl = words
            .iter()
            .any(|&w| (w & 0xFC00_0000) == 0x9400_0000 || (w & 0xFFFF_FC1F) == 0xD63F_0000);
        let ends_br = words
            .last()
            .is_some_and(|&w| (w & 0xFFFF_FC1F) == 0xD61F_0000);
        assert!(!has_bl, "a64 {name} should not emit bl/blr: {words:08x?}");
        assert!(ends_br, "a64 {name} should end with br reg: {words:08x?}");
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn f32_store_forwards_to_subsequent_f32_load() {
    const SRC: &str = "
float bounce_f32(float *p, float x) {
    float y = x + 1.0f;
    *p = y;
    return *p + y;
}
double bounce_f32_to_f64(float *p, float x) {
    float y = x + 1.0f;
    *p = y;
    return (double)(*p) + (double)y;
}
";
    // `movss xmm, [mem]` is F3 0F 10 (mod != 3); `cvtss2sd xmm, [mem]` is F3 0F 5A (mod != 3).
    let is_f32_mem_load =
        |i: &X64Insn| matches!(i.op, 0x0F10 | 0x0F5A) && i.modrm.is_some_and(|m| (m >> 6) != 3);
    for name in ["bounce_f32", "bounce_f32_to_f64"] {
        let insns = x64(SRC, name);
        // Only the constant literal 1.0f (RIP-relative, mod=0 rm=5) may load from memory;
        // no load through pointer `p` (non-RIP mod/rm).
        let ptr_loads = insns
            .iter()
            .filter(|i| {
                is_f32_mem_load(i) && !i.modrm.is_some_and(|m| (m >> 6) == 0 && (m & 7) == 5)
            })
            .count();
        assert_eq!(
            ptr_loads, 0,
            "{name} should forward stored f32 without reloading *p: {insns:?}"
        );
    }
}

/// A `BTI c` entry admits `br` only through x16 or x17, the emitter's scratch
/// pair: under BTI an indirect call in tail position stays a `blr`.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_indirect_tail_call_under_bti_stays_a_call() {
    use crate::{
        CompileOptions, Compiler, Hardening, NativeOptions, OutputKind, emit_native_with_options,
    };
    const SRC: &str = "long call_long(long (*fn)(long), long x) { return fn(x); }";
    let target = Target::LinuxAarch64;
    let program = Compiler::with_options(
        SRC.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        hardening: Hardening {
            bti: true,
            ..Hardening::NONE
        },
        ..NativeOptions::new().with_optimize()
    };
    let obj = crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        emit_native_with_options(&program, target, opts)
    })
    .expect("emit");
    let words = function_words(&obj, "call_long");
    let br = |w: &u32| (w & 0xFFFF_FC1F) == 0xD61F_0000;
    let blr = |w: &u32| (w & 0xFFFF_FC1F) == 0xD63F_0000;
    assert!(
        !words.iter().any(br) && words.iter().any(blr),
        "call_long should call through blr, not jump through br: {words:08x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn early_devirtualize_enables_inlining_of_const_vtable_call() {
    const SRC: &str = "
struct Ops { int (*add)(int, int); };
static int add_impl(int a, int b) { return a + b; }
static const struct Ops OPS = { add_impl };
int run_ops(int x, int y) {
    const struct Ops *o = &OPS;
    return o->add(x, y);
}
";
    let insns = x64(SRC, "run_ops");
    let has_call_or_jmp = insns.iter().any(|i| {
        i.op == 0xE8
            || i.op == 0xE9
            || (i.op == 0xFF && i.modrm.is_some_and(|m| matches!((m >> 3) & 7, 2 | 4)))
    });
    assert!(
        !has_call_or_jmp,
        "run_ops should devirtualize and inline add_impl: {insns:?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_folds_single_use_int_loads_into_alu_cmp_test_and_indirect_transfers() {
    const SRC: &str = "
long sum_arr(const long *a, long n) {
    long s = 0;
    for (long i = 0; i < n; i++) s += a[i];
    return s;
}
int cmp_byte(const unsigned char *p) {
    if (*p == 42) return 1;
    return 0;
}
int test_flags(const unsigned int *p) {
    if (*p & 0x20) return 1;
    return 0;
}
long mul_imm(const long *p) {
    return (*p) * 13;
}
long (*g_fn)(long);
long call_global(long x) {
    long r = g_fn(x);
    return r + 1;
}
struct Vtab { long (*f)(long); };
long call_member(struct Vtab *v, long x) {
    long r = v->f(x);
    return r + v->f(x + 1);
}
int dispatch(const int *ops) {
    static const void *const tbl[3] = { &&L0, &&L1, &&L2 };
    int acc = 0;
    goto *tbl[*ops++];
L0: acc += 1; goto *tbl[*ops++];
L1: acc += 2; goto *tbl[*ops++];
L2: return acc;
}
int sw_dense(int x, int y) {
    switch (x) {
        case 0: return y + 11;
        case 1: return y - 22;
        case 2: return y ^ 33;
        case 3: return y * 3;
        case 4: return y + 55;
        case 5: return y - 66;
        case 6: return y ^ 77;
        case 7: return y * 5;
        case 8: return y + 99;
        case 9: return y - 101;
        default: return y;
    }
}
";
    let mem_op = |i: &X64Insn| i.modrm.is_some_and(|m| (m >> 6) != 3);
    let sum = x64(SRC, "sum_arr");
    assert!(
        sum.iter().any(|i| i.op == 0x03 && mem_op(i)),
        "sum_arr should fold a[i] into add r, [mem]: {sum:?}"
    );
    let cmp = x64(SRC, "cmp_byte");
    assert!(
        cmp.iter()
            .any(|i| i.op == 0x80 && i.modrm.is_some_and(|m| (m >> 6) != 3 && (m >> 3) & 7 == 7)),
        "cmp_byte should fold *p == 42 into cmpb [mem], 42: {cmp:?}"
    );
    let tst = x64(SRC, "test_flags");
    assert!(
        tst.iter()
            .any(|i| i.op == 0xF6 && i.modrm.is_some_and(|m| (m >> 6) != 3 && (m >> 3) & 7 == 0)),
        "test_flags should fold *p & 0x20 into testb [mem], 0x20: {tst:?}"
    );
    let mul = x64(SRC, "mul_imm");
    assert!(
        mul.iter().any(|i| matches!(i.op, 0x6B | 0x69) && mem_op(i)),
        "mul_imm should fold *p * 13 into imul r, [mem], 13: {mul:?}"
    );
    let cg = x64(SRC, "call_global");
    assert!(
        cg.iter()
            .any(|i| i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 6) != 3 && (m >> 3) & 7 == 2)),
        "call_global should emit call *g_fn(%rip): {cg:?}"
    );
    let cm = x64(SRC, "call_member");
    assert!(
        cm.iter()
            .any(|i| i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 6) != 3 && (m >> 3) & 7 == 2)),
        "call_member should emit call *(reg): {cm:?}"
    );
    let disp = x64(SRC, "dispatch");
    assert!(
        disp.iter()
            .any(|i| i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 6) != 3 && (m >> 3) & 7 == 4)),
        "dispatch should fold tbl[*ops++] into jmp *[mem]: {disp:?}"
    );
    let sw = x64(SRC, "sw_dense");
    assert!(
        sw.iter()
            .any(|i| i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 6) != 3 && (m >> 3) & 7 == 4)),
        "sw_dense relocatable jump table should fold into jmp *(base,idx,8): {sw:?}"
    );
    // Also verify 2-GPR pressure stress allocation passes cleanly on all functions.
    #[cfg(feature = "codegen_test")]
    crate::badc_codegen::ssa::reg_alloc::with_allocation_check(|| {
        crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
            object_at(SRC, Target::LinuxX64, true)
        })
    });
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_computed_goto_merge_block_goes_when_every_jump_folds() {
    const SRC: &str = "
int run(const unsigned char *pc) {
    static void *tab[] = { &&op_inc, &&op_dec, &&op_end };
    int acc = 0;
    goto *tab[*pc++];
op_inc:
    acc++;
    goto *tab[*pc++];
op_dec:
    acc--;
    goto *tab[*pc++];
op_end:
    return acc;
}
";
    // `jmp *mem` is FF /4 with mod != 3; the merge block's `jmp *reg` has mod 3.
    let jmp = |i: &X64Insn, reg: bool| {
        i.op == 0xFF
            && i.modrm
                .is_some_and(|m| (m >> 3) & 7 == 4 && ((m >> 6) == 3) == reg)
    };
    let insns = x64(SRC, "run");
    assert!(
        insns.iter().filter(|i| jmp(i, false)).count() >= 3 && !insns.iter().any(|i| jmp(i, true)),
        "every computed goto should jump through memory, with no merge block left: {insns:x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_frame_slots_take_sp_offsets() {
    const SRC: &str = "
void sink_ptr(long *p);
long local_sp_slots(long x) {
    long buf[4];
    buf[0] = x;
    buf[1] = x + 1;
    sink_ptr(buf);
    return buf[0] + buf[1];
}
";
    let is_ldur_stur_fp =
        |w: u32| matches!(w & 0xFFE0_0C00, 0xF840_0000 | 0xF800_0000) && ((w >> 5) & 31) == 29;
    let loc = a64(SRC, "local_sp_slots");
    assert!(
        !loc.iter().any(|&w| is_ldur_stur_fp(w)),
        "local_sp_slots should address static-SP slots off sp, not ldur/stur x29: {loc:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_adjacent_accesses_pair_into_ldp_stp() {
    const SRC: &str = "
struct Pair { long a; long b; };
long sum_pair(const struct Pair *p) { return p->a + p->b; }
void init_pair(struct Pair *p, long x, long y) {
    p->a = x + 1;
    p->b = y + 2;
}
void zero_pair(struct Pair *p) {
    p->a = 0;
    p->b = 0;
}
";
    let is_ldp_x = |w: u32| (w & 0xFFC0_0000) == 0xA940_0000;
    let is_stp_x = |w: u32| (w & 0xFFC0_0000) == 0xA900_0000;
    let sp = a64(SRC, "sum_pair");
    assert!(
        sp.iter().any(|&w| is_ldp_x(w)),
        "sum_pair should combine loads into ldp: {sp:08x?}"
    );
    let ip = a64(SRC, "init_pair");
    assert!(
        ip.iter().any(|&w| is_stp_x(w)),
        "init_pair should combine stores into stp: {ip:08x?}"
    );
    let zp = a64(SRC, "zero_pair");
    assert!(
        zp.iter().any(|&w| is_stp_x(w)),
        "zero_pair should combine zero stores into stp xzr, xzr: {zp:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_bit_tests_branch_across_a_block_and_a_complement_folds_into_bic_orn_eon() {
    const SRC: &str = "
int tbz_across_store(long x, long y, long *out) {
    int c = (x & 0x10) != 0;
    *out = y + 1;
    if (c) return 7;
    return 3;
}
int sign_test64(long x) {
    if (x < 0) return 1;
    return 0;
}
int sign_test32(int x) {
    if (x < 0) return 1;
    return 0;
}
int bitfield_branch(unsigned long x) {
    if ((x >> 5) & 1) return 11;
    return 22;
}
int mask_eq_branch(unsigned long x) {
    if ((x & 8) == 8) return 13;
    return 29;
}
unsigned long do_bic(unsigned long a, unsigned long b) { return a & ~b; }
unsigned long do_orn(unsigned long a, unsigned long b) { return a | ~b; }
unsigned long do_eon(unsigned long a, unsigned long b) { return a ^ ~b; }
";
    let is_tbz_tbnz = |w: u32| (w & 0x7E00_0000) == 0x3600_0000;

    for name in [
        "tbz_across_store",
        "sign_test64",
        "sign_test32",
        "bitfield_branch",
        "mask_eq_branch",
    ] {
        let ws = a64(SRC, name);
        assert!(
            ws.iter().any(|&w| is_tbz_tbnz(w)),
            "a64 {name} should emit tbz/tbnz: {ws:08x?}"
        );
    }

    let bic = a64(SRC, "do_bic");
    assert!(
        bic.iter().any(|&w| (w & 0xFFE0_FC00) == 0x8A20_0000),
        "do_bic should emit bic: {bic:08x?}"
    );
    let orn = a64(SRC, "do_orn");
    assert!(
        orn.iter()
            .any(|&w| (w & 0xFFE0_FC00) == 0xAA20_0000 && ((w >> 5) & 31) != 31),
        "do_orn should emit orn (not mvn): {orn:08x?}"
    );
    let eon = a64(SRC, "do_eon");
    assert!(
        eon.iter().any(|&w| (w & 0xFFE0_FC00) == 0xCA20_0000),
        "do_eon should emit eon: {eon:08x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_callee_saved_order_takes_r13_and_r12_last() {
    const SRC: &str = "
long ext(long);
long two_callee(long a, long b) {
    long r = ext(a);
    return r + a + b;
}
";
    // push r12 is 41 54 and push r13 41 55.
    let tc = x64(SRC, "two_callee");
    assert!(
        !tc.iter()
            .any(|i| (i.rex & 1 != 0) && matches!(i.op, 0x54 | 0x55)),
        "two_callee should take rbx, rbp, r14 or r15 before r12 and r13: {tc:?}"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_and_of_a_complement_selects_andn() {
    const SRC: &str = "
unsigned long andn_rr(unsigned long a, unsigned long b) { return a & ~b; }
unsigned long andn_mem(const unsigned long *p, unsigned long b) { return *p & ~b; }
";
    // BMI1 andn is VEX map 0F38, opcode F2.
    let ar = x64(SRC, "andn_rr");
    assert!(
        ar.iter().any(|i| i.vex && i.op == 0x38F2),
        "andn_rr should emit andn: {ar:?}"
    );
    let am = x64(SRC, "andn_mem");
    assert!(
        am.iter().any(|i| i.vex && i.op == 0x38F2 && !i.reg_form()),
        "andn_mem should fold the load into andn: {am:?}"
    );
}

/// A location updated in place by an and with a complement keeps the
/// complement: `andn` writes a register, so the update is not the
/// memory-destination `and` (opcode 21) of the uncomplemented operand.
#[cfg(badc_x86_64)]
#[test]
fn x64_an_and_assign_of_a_complement_through_a_pointer_takes_andn() {
    const SRC: &str = "
void clear(unsigned long *p, unsigned long m) { *p &= ~m; }
";
    for &optimize in super::optimization_levels() {
        let c = x64_at(SRC, "clear", optimize);
        assert!(
            c.iter().any(|i| i.vex && i.op == 0x38F2)
                && !c.iter().any(|i| !i.vex && i.op == 0x21 && !i.reg_form()),
            "-O{}: {c:?}",
            u8::from(optimize)
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn sparse_switch_onto_few_targets_dispatches_by_bit_mask() {
    const SRC: &str = "
int is_ws(int c) {
    switch (c) {
    case ' ':
    case '\\t':
    case '\\n':
    case '\\r':
        return 1;
    default:
        return 0;
    }
}
";
    // At most the range check and the bit test branch; the shift is shrx.
    let ws = x64(SRC, "is_ws");
    let jccs = ws
        .iter()
        .filter(|i| matches!(i.op, 0x70..=0x7F | 0x0F80..=0x0F8F))
        .count();
    assert!(
        jccs <= 2 && ws.iter().any(|i| i.vex && i.op == 0x38F7),
        "is_ws should test a bit mask (<= 2 jcc and shrx), got {jccs} jcc: {ws:?}"
    );
    let a64_ws = a64(SRC, "is_ws");
    assert!(
        a64_ws.iter().any(|&w| (w & 0x7E00_0000) == 0x3600_0000),
        "a64 is_ws should test the mask bit with tbz / tbnz: {a64_ws:08x?}"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn ipsccp_return_range_and_statically_true_fold() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "
extern void bad_plain(void) __attribute__((error(\"plain not proven\")));
extern void bad_constp(void) __attribute__((error(\"constp not proven\")));
extern int sink(int);
static __attribute__((noinline)) int len(const unsigned char *c) { return 2 + c[1]; }
static __attribute__((noinline)) int f(int size) {
    if (size + 1 < 0)
        bad_plain();
    if (!(__builtin_constant_p(size + 1 >= 0) && (size + 1 >= 0)))
        bad_constp();
    return sink(size);
}
int a(const unsigned char *c) { return f(len(c)); }
";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .expect("both unreachable error calls must fold away");
        assert!(
            !obj.windows(b"bad_plain".len()).any(|w| w == b"bad_plain"),
            "{target:?}: bad_plain survived"
        );
        assert!(
            !obj.windows(b"bad_constp".len()).any(|w| w == b"bad_constp"),
            "{target:?}: bad_constp survived"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn late_inline_runs_after_folds_shrink_without_ipsccp() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    // Callee starts above the inline cap until constant folding removes its
    // dead branch, with no IPSCCP fact tightening on the exported entry.
    const SRC: &str = "
extern int ext(int);
static int helper(int x) {
    int y = x + 1;
    if (0) {
        y = ext(y) + ext(y + 1) + ext(y + 2) + ext(y + 3)
          + ext(y + 4) + ext(y + 5) + ext(y + 6) + ext(y + 7)
          + ext(y + 8) + ext(y + 9) + ext(y + 10) + ext(y + 11)
          + ext(y + 12) + ext(y + 13) + ext(y + 14) + ext(y + 15)
          + ext(y + 16) + ext(y + 17) + ext(y + 18) + ext(y + 19);
    }
    return y * 3 + 2;
}
int entry(int a, int b) {
    return helper(a) + helper(b);
}
";
    let program = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let obj = emit_native_with_options(
        &program,
        Target::LinuxX64,
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        },
    )
    .expect("emit");
    let insns = x64_insns(&function_bytes(&obj, "entry"));
    assert!(
        !insns.iter().any(|i| i.op == 0xE8),
        "entry should inline helper after folds shrink it: {insns:?}"
    );
}

#[test]
fn flags_survive_bswap_guards_16bit_rol() {
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::ssa::selection::flags_survive;
    assert!(flags_survive(&Inst::Bswap { value: 0, width: 4 }, true));
    assert!(flags_survive(&Inst::Bswap { value: 0, width: 8 }, true));
    assert!(!flags_survive(&Inst::Bswap { value: 0, width: 2 }, true));
    assert!(flags_survive(&Inst::Bswap { value: 0, width: 2 }, false));
    assert!(flags_survive(&Inst::AllocaInit(0), true));
    assert!(flags_survive(&Inst::LifetimeEnd(0), true));
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_small_constant_multiplies_use_shift_add_or_sub() {
    const SRC: &str = "\
long m6(long x) { return x * 6; }\n\
long m7(long x) { return x * 7; }\n\
long m10(long x) { return x * 10; }\n\
long m12(long x) { return x * 12; }\n\
long m14(long x) { return x * 14; }\n\
long m15(long x) { return x * 15; }\n\
long m25(long x) { return x * 25; }\n\
long m120(long x) { return x * 120; }\n\
long mn3(long x) { return x * -3; }\n\
long mn7(long x) { return x * -7; }\n\
long mn6(long x) { return x * -6; }\n";
    let mut m = Misses::default();
    for (name, max_words) in [
        ("mn3", 2),
        ("mn7", 2),
        ("m6", 3),
        ("m7", 3),
        ("m10", 3),
        ("m12", 3),
        ("m14", 3),
        ("m15", 3),
        ("m25", 3),
        ("m120", 3),
        ("mn6", 3),
    ] {
        let ws = a64(SRC, name);
        m.expect(
            ws.len() <= max_words && !ws.iter().any(|&w| a64_mul(w)),
            || format!("{name}: expected <= {max_words} words without mul, got {ws:08x?}"),
        );
    }
    m.finish();
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_stack_aggregate_tail_copies_widest_units() {
    const SRC: &str = "\
struct s4 { int a; };\n\
struct s6 { short a, b, c; };\n\
struct s12 { int a, b, c; };\n\
void take4(long, long, long, long, long, long, long, long, struct s4);\n\
void take6(long, long, long, long, long, long, long, long, struct s6);\n\
void take12(long, long, long, long, long, long, long, long, struct s12);\n\
void pass4(struct s4 *p) { take4(0, 1, 2, 3, 4, 5, 6, 7, *p); }\n\
void pass6(struct s6 *p) { take6(0, 1, 2, 3, 4, 5, 6, 7, *p); }\n\
void pass12(struct s12 *p) { take12(0, 1, 2, 3, 4, 5, 6, 7, *p); }\n";
    // Unsigned-offset byte load/store: size == 0b00 (bits 31..30 == 0), bits 29..24 == 0x39.
    let is_byte_mem = |w: u32| (w & 0xFF00_0000) == 0x3900_0000;
    let is_half_mem = |w: u32| (w & 0xFF00_0000) == 0x7900_0000;
    let is_word_mem = |w: u32| (w & 0xFF00_0000) == 0xB900_0000;
    for name in ["pass4", "pass6", "pass12"] {
        let ws = a64(SRC, name);
        assert!(
            !ws.iter().any(|&w| is_byte_mem(w)),
            "{name}: used byte load/store for aligned aggregate tail: {ws:08x?}"
        );
        assert!(
            ws.iter().filter(|&&w| is_word_mem(w)).count() >= 2,
            "{name}: expected 32-bit ldr/str pair: {ws:08x?}"
        );
    }
    let ws6 = a64(SRC, "pass6");
    assert!(
        ws6.iter().filter(|&&w| is_half_mem(w)).count() >= 2,
        "pass6: expected 16-bit ldrh/strh pair: {ws6:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn win_arm64_variadic_call_arg_hints_use_integer_bank() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
struct H { float a, b; };\n\
int vf3(int h, float g, int n, ...);\n\
int vhfa(int h, struct H x, int n, ...);\n\
int call_vf3(int h, float g) { return vf3(h, g, 7); }\n\
int call_vhfa(int h, struct H x) { return vhfa(h, x, 7, 0.5); }\n";
    let program = Compiler::with_options(
        SRC.to_string(),
        Target::WindowsAarch64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new().with_optimize()
    };
    let obj = emit_native_with_options(&program, Target::WindowsAarch64, opts).expect("emit");
    // `mov x2, #7` directly into x2 for both `vf3(h, g, 7)` and `vhfa(h, x, 7, 0.5)`
    // (on Windows ARM64, variadic calls pass `float` and 8-byte `struct H` in x1).
    let mov_x2_7 = 0xD280_00E2u32;
    let mov_x1_7 = 0xD280_00E1u32;
    for name in ["call_vf3", "call_vhfa"] {
        let ws = function_words(&obj, name);
        assert!(
            ws.contains(&mov_x2_7) && !ws.contains(&mov_x1_7),
            "{name}: expected direct mov x2, #7 without integer shift: {ws:08x?}"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_bit_counts_guarded_by_low_word_zero_test_omit_zero_cmov() {
    const SRC: &str = "\
int f_u32(unsigned x) { if (x == 0) return -1; return __builtin_ctz(x); }\n\
int f_i32(int x) { if (x == 0) return -1; return __builtin_ctz((unsigned)x); }\n\
int f_nz(unsigned x) { if (!x) return 32; return __builtin_clz(x); }\n\
int f_gt(int x) { if (x <= 0) return -1; return __builtin_clz((unsigned)x); }\n\
int f_i64(long x) { if (x == 0) return -1; return __builtin_ctzl((unsigned long)x); }\n\
int f_full_vs_32(long x) { if (x == 0) return -1; return __builtin_ctz((unsigned)x); }\n";
    let mut m = Misses::default();
    for name in ["f_u32", "f_i32", "f_nz", "f_gt", "f_i64"] {
        let insns = x64(SRC, name);
        m.expect(!insns.iter().any(|i| i.op == 0x0F44), || {
            format!("{name}: kept cmove guard: {insns:x?}")
        });
    }
    let full = x64(SRC, "f_full_vs_32");
    m.expect(full.iter().any(|i| i.op == 0x0F44), || {
        format!("f_full_vs_32: dropped guard when only full 64-bit value was tested: {full:x?}")
    });
    m.finish();
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_dead_over_aligned_vector_stores_and_frame_region_elided() {
    const SRC: &str = "\
typedef int v16i __attribute__((vector_size(64)));\n\
long get_i16(v16i v) { return (v + v)[14]; }\n";
    let insns = x64(SRC, "get_i16");
    let vec_stores = insns.iter().filter(|i| i.op == 0x0F11).count();
    let vec_loads = insns.iter().filter(|i| i.op == 0x0F10).count();
    assert_eq!(vec_stores, 0, "dead vector stores remain: {insns:x?}");
    assert_eq!(vec_loads, 1, "dead vector half load remains: {insns:x?}");
    let frame_sub = insns
        .iter()
        .find(|i| matches!(i.op, 0x81 | 0x83) && i.modrm == Some(0xEC))
        .expect("sub rsp");
    assert_eq!(
        frame_sub.imm, 0x40,
        "dead over-aligned temporary not compacted: {insns:x?}"
    );
}

/// A call writes its result through x8 (AAPCS64 6.9) whether or not the caller
/// reads it, so the result keeps its place in the over-aligned region when a
/// dead store to another member goes.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_unread_over_aligned_result_keeps_its_place() {
    const SRC: &str = "\
struct wide { _Alignas(32) long d[8]; };\n\
struct wide make(int);\n\
static const int at[2] = { 0, 1 };\n\
int caller(int n) {\n\
    _Alignas(32) int a[8];\n\
    a[0] = n;\n\
    a[1] = 40;\n\
    struct wide w = make(n);\n\
    return a[at[1]] + n;\n\
}\n";
    let ws = a64(SRC, "caller");
    // The base of each `add` / `sub x8, Rn, #imm`.
    let to_x8 = ws.iter().filter(|&&w| w & 0xBF80_001F == 0x9100_0008);
    let bases: Vec<u32> = to_x8.map(|w| w >> 5 & 31).collect();
    assert_eq!(bases, [31], "x8 is not formed from sp: {ws:x?}");
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn early_exit_shrink_wraps_mul_and_global_load() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "
extern long g;
extern void cold(long *);
long f(long n, long m) {
    long buf[4];
    if (__builtin_expect(n < 0, 0)) {
        cold(buf);
        return buf[0] + m;
    }
    return n * 3 + g;
}
";
    // x86-64: hot path returns ahead of the frame (no push or `sub rsp` before first `ret`).
    let x_insns = x64(SRC, "f");
    let x_ret = x_insns
        .iter()
        .position(|i| i.op == 0xC3)
        .expect("x64 early ret");
    let x_hot = &x_insns[..x_ret];
    let x_pushes_or_sub_rsp = x_hot.iter().any(|i| {
        (0x50..=0x57).contains(&i.op)
            || (matches!(i.op, 0x81 | 0x83)
                && i.modrm.is_some_and(|m| ((m >> 3) & 7) == 5 && (m & 7) == 4))
    });
    assert!(
        !x_pushes_or_sub_rsp,
        "x64 hot path should return ahead of frame setup: {x_hot:?}"
    );
    assert!(
        x_hot.iter().any(|i| i.op == 0x8D),
        "x64 hot path should compute n * 3 with lea: {x_hot:?}"
    );

    // AArch64: hot path returns ahead of the frame (no `sub sp` or `stp [sp, ...]` before first `ret`).
    let a_ws = a64(SRC, "f");
    let a_ret = a_ws
        .iter()
        .position(|&w| w == 0xD65F_03C0)
        .expect("a64 early ret");
    let a_hot = &a_ws[..a_ret];
    let a_touches_sp = a_hot.iter().any(|&w| {
        // `sub sp, sp, #imm` or `stp ..., [sp, ...]`
        (w & 0xFF00_03FF) == 0xD100_03FF || ((w & 0x7FC0_03E0) == 0x2980_03E0)
    });
    assert!(
        !a_touches_sp,
        "a64 hot path should return ahead of frame setup: {a_hot:08x?}"
    );

    // Verify relocatable object emission succeeds cleanly for both non-PIC and PIC / Mach-O.
    for (target, pic) in [
        (Target::LinuxX64, false),
        (Target::LinuxX64, true),
        (Target::LinuxAarch64, false),
        (Target::MacOSAarch64, true),
    ] {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let mut opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        opts.pic = pic;
        emit_native_with_options(&program, target, opts).expect("emit relocatable");
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_omit_frame_pointer_frees_x29_on_linux_only() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "int g(int);\n\
int f(int x) { return g(x) + 1; }\n\
int f2(int x) { return g(x) + x; }\n";
    let emit = |target: Target, omit: Option<bool>| {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            omit_frame_pointer: omit,
            ..NativeOptions::new().with_optimize()
        };
        emit_native_with_options(&program, target, opts).expect("emit")
    };
    let mov_fp_sp = 0x9100_03FDu32;
    let obj_linux = emit(Target::LinuxAarch64, Some(true));
    let ws_f = function_words(&obj_linux, "f");
    assert_eq!(ws_f.len(), 5, "linux f should omit x29: {ws_f:08x?}");
    assert_eq!(ws_f[0], 0xF81F_0FFE, "str x30, [sp, #-16]!: {ws_f:08x?}");
    assert!(!ws_f.contains(&mov_fp_sp), "linux f sets x29: {ws_f:08x?}");
    let ws_f2 = function_words(&obj_linux, "f2");
    assert!(
        !ws_f2.iter().any(|&w| a64_is_frame_record(w)) && !ws_f2.contains(&mov_fp_sp),
        "linux f2 should pair callee-saved reg with x30: {ws_f2:08x?}"
    );
    // Without the flag, as with `-fno-omit-frame-pointer`, Linux keeps the
    // record, as gcc and clang do.
    for omit in [None, Some(false)] {
        let ws_keep = function_words(&emit(Target::LinuxAarch64, omit), "f");
        assert!(
            ws_keep.iter().any(|&w| a64_is_frame_record(w)) && ws_keep.contains(&mov_fp_sp),
            "linux {omit:?} should keep x29: {ws_keep:08x?}"
        );
    }
    // macOS and Windows ARM64 always keep the x29 frame record.
    for target in [Target::MacOSAarch64, Target::WindowsAarch64] {
        let obj = emit(target, Some(true));
        let ws = function_words(&obj, "f");
        assert!(
            ws.iter().any(|&w| a64_is_frame_record(w)) && ws.contains(&mov_fp_sp),
            "{target:?} must keep x29 frame record: {ws:08x?}"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_omit_fp_leaf_binary128_never_clobbers_unsaved_lr() {
    let is_bl_or_blr =
        |w: u32| (w & 0xFC00_0000) == 0x9400_0000 || (w & 0xFFFF_FC1F) == 0xD63F_0000;
    // Any store mentioning x30: `stp/str ... x30, [sp, ...]`.
    let saves_x30 = |w: u32| {
        let is_str_x = (w & 0xFFC0_0000) == 0xF900_0000
            || (w & 0xFFE0_0C00) == 0xF800_0C00
            || (w & 0xFFE0_0C00) == 0xF800_0400;
        let is_stp_x = (w & 0xFF40_0000) == 0xA900_0000;
        let rt = w & 31;
        let rt2 = (w >> 10) & 31;
        (is_str_x && rt == 30) || (is_stp_x && (rt == 30 || rt2 == 30))
    };
    let mut m = Misses::default();
    for (fixture, funcs) in [
        ("frame_slots_without_a_red_zone.c", &["widen", "narrow"][..]),
        ("frame_without_pointer_borrows.c", &["x87"][..]),
    ] {
        let src = super::load_fixture(fixture);
        for &name in funcs {
            let ws = a64(&src, name);
            let calls = ws.iter().any(|&w| is_bl_or_blr(w));
            let saves = ws.iter().any(|&w| saves_x30(w));
            m.expect(!calls || saves, || {
                format!("{fixture}::{name} emits bl/blr without saving x30: {ws:08x?}")
            });
        }
    }
    m.finish();
}

/// An asm statement that clobbers x30 keeps the frame record, so even under
/// `-fomit-frame-pointer` the prologue saves the return address it overwrites.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_asm_clobbering_x30_saves_lr() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "void clobber(void) { __asm__ volatile(\"\" ::: \"x30\"); }\n";
    let target = Target::LinuxAarch64;
    let program = Compiler::with_options(
        SRC.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        omit_frame_pointer: Some(true),
        ..NativeOptions::new().with_optimize()
    };
    let obj = crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        emit_native_with_options(&program, target, opts)
    })
    .expect("emit");
    let ws = function_words(&obj, "clobber");
    // An stp or str off sp whose register list holds x30.
    let saves_lr = |w: &u32| {
        let stp = matches!(w & 0xFFC0_0000, 0xA980_0000 | 0xA900_0000)
            && (w & 31 == 30 || (w >> 10) & 31 == 30);
        let str_pre = w & 0xFFE0_0C00 == 0xF800_0C00 && w & 31 == 30;
        (stp || str_pre) && (w >> 5) & 31 == 31
    };
    assert!(
        ws.iter().any(saves_lr),
        "clobber should save x30 in its prologue: {ws:08x?}"
    );
}

/// A store or a splat of a byte reads nothing above it, so the conversions
/// to a byte before it are not there.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_narrow_store_needs_no_extension() {
    const SRC: &str = "typedef signed char v16qi __attribute__((vector_size(16)));\n\
void byte(unsigned char *p, int x) { *p = (unsigned char)x; }\n\
void same(unsigned char *p, unsigned char x) { *p = (signed char)x; }\n\
void half(short *p, long long x) { p[4] = (short)(unsigned short)x; }\n\
v16qi splat(unsigned char x) { return (signed char)x - (v16qi){0}; }\n";
    let mut m = Misses::default();
    for (name, count) in [("byte", 2), ("same", 2), ("half", 2), ("splat", 3)] {
        let (a, x) = (a64(SRC, name), x64(SRC, name));
        m.expect(a.len() == 2, || format!("aarch64 {name}: {a:x?}"));
        m.expect(x.len() == count, || format!("x86-64 {name}: {x:x?}"));
    }
    m.finish();
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn adjacent_gpr_round_trip_copies_elided() {
    let x64_mov_rr = |i: &X64Insn| -> Option<(u8, u8)> {
        if i.op != 0x89 || !i.rex_w() || !i.reg_form() {
            return None;
        }
        let m = i.modrm?;
        let src = ((i.rex & 4) << 1) | ((m >> 3) & 7);
        let dst = ((i.rex & 1) << 3) | (m & 7);
        Some((dst, src))
    };
    let a64_mov_rr = |w: u32| -> Option<(u8, u8)> {
        if (w & 0xFFE0_FFE0) != 0xAA00_03E0 {
            return None;
        }
        Some(((w & 31) as u8, ((w >> 16) & 31) as u8))
    };
    let mut m = Misses::default();
    for (fixture, funcs) in [
        ("divide_operands.c", &["chain", "reread", "six"][..]),
        ("constant_set_again_after_call.c", &["main"][..]),
        ("two_address_operands.c", &["main"][..]),
    ] {
        let src = super::load_fixture(fixture);
        for &name in funcs {
            let insns = x64(&src, name);
            let rt_x64 = insns.windows(2).any(|w| {
                matches!(
                    (x64_mov_rr(&w[0]), x64_mov_rr(&w[1])),
                    (Some((d1, s1)), Some((d2, s2))) if d1 == s2 && s1 == d2
                )
            });
            m.expect(!rt_x64, || {
                format!("{fixture}::{name} on x86-64 kept adjacent round-trip mov: {insns:x?}")
            });
            let ws = a64(&src, name);
            let rt_a64 = ws.windows(2).any(|w| {
                matches!(
                    (a64_mov_rr(w[0]), a64_mov_rr(w[1])),
                    (Some((d1, s1)), Some((d2, s2))) if d1 == s2 && s1 == d2
                )
            });
            m.expect(!rt_a64, || {
                format!("{fixture}::{name} on aarch64 kept adjacent round-trip mov: {ws:08x?}")
            });
        }
    }
    m.finish();
}

/// The code of a function does not depend on the function ahead of it: one
/// that ends in a branch leaves the copies of the next one's parameters known.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_function_is_the_same_behind_one_that_ends_in_a_branch() {
    let ahead = "void spin(volatile long *p) { for (;;) *p = 1; }\n";
    let own = "long h(long, long);\nlong g(long a, long b) { return h(a, b) + a * b; }\n";
    let both = format!("{ahead}{own}");
    let x64 = |src: &str| format!("{:x?}", x64(src, "g"));
    assert_eq!(x64(own), x64(&both), "x86-64");
    let (alone, behind) = (a64(own, "g"), a64(&both, "g"));
    assert_eq!(alone, behind, "aarch64: {alone:08x?} {behind:08x?}");
}

/// `n` functions of the shapes the per-function passes rewrite: loops over
/// arrays, switches, structs in frame slots, floating point, and calls
/// between them.
fn unit_of_many_functions(n: usize) -> String {
    let mut src = String::from(
        "struct pt { int x, y; double w; };\nstatic int tab[64];\n\
         extern int ext(int);\n",
    );
    for i in 0..n {
        let callee = if i > 0 {
            format!("f{}(a - 1, b)", i - 1)
        } else {
            "ext(a)".into()
        };
        src += &match i % 4 {
            0 => format!(
                "int f{i}(int a, int b) {{ int s = 0; for (int k = 0; k < a; k++) \
                 s += tab[(k * {i}) & 63] * b; return s + {callee}; }}\n"
            ),
            1 => format!(
                "int f{i}(int a, int b) {{ switch (a & 7) {{ case 0: return b; \
                 case 1: return b << {}; case 3: return {callee}; case 5: return b / 3; \
                 default: return a ^ {i}; }} }}\n",
                i % 13
            ),
            2 => format!(
                "int f{i}(int a, int b) {{ struct pt p = {{ a, b, a * 0.5 }}; \
                 if (p.x > p.y) {{ p.w += {i}.25; p.x = {callee}; }} \
                 return p.x + p.y + (int)p.w; }}\n"
            ),
            _ => format!(
                "int f{i}(int a, int b) {{ unsigned u = (unsigned)a; \
                 u = (u >> {}) | (u << {}); while (b-- > 0) u = u * 33 + {i}; \
                 return (int)u + (a > 0 ? {callee} : 0); }}\n",
                i % 31 + 1,
                31 - i % 31
            ),
        };
    }
    src
}

/// Functions with records of places in the code: thread-local objects,
/// literals, addresses of labels and functions, imports, and assembly, one
/// with an alignment of its own, and one that spills its parameters.
const FUNCTIONS_WITH_PLACES: &str = "
_Thread_local int own = 3; extern _Thread_local int other; extern int shared; int near = 5;
long g(long, long, long);
int tls(int x) { own += x; return own * other + shared + near; }
double literal(double x) { return x * 0.1 + 2.5e100 / x; }
float literals(float x) { return x * 0.3f + (float)literal(1.7); }
__attribute__((aligned(256))) int apart(int x) { return x * 7 + own; }
int assembly(int x) { __asm__ volatile(\"nop\"); return x + near; }
int behind(int x) { return assembly(x) * 3; }
int jump(int i) {
    static void *const to[] = { &&a, &&b, &&c }; goto *to[i % 3];
a: return 1; b: return own; c: return i;
}
int (*address(int i))(int) { return i ? behind : jump; }
long spilled(long a, long b, long c, long d, long e, long f) {
    long v = g(a, b, a), w = g(v, b, v), x = v * w, y = d ^ c;
    return g(b, x, 0) + g(y, w, 1) + g(e, b, 2) + g(x, a, 3) + g(f, y, 4) + g(a, x, 5)
        + g(d, e, 6) + g(w, w, 7) + g(c, c, 8) + g(v, w, 9);
}
";

/// The code of a function does not depend on the functions around it, so that
/// it is the same however a unit is divided among threads.
#[test]
fn a_function_has_the_same_code_behind_any_other() {
    use crate::badc_codegen::ssa::thread_state::with_settings;
    let src = unit_of_many_functions(12) + FUNCTIONS_WITH_PLACES;
    for target in super::native_targets() {
        for &optimize in super::optimization_levels() {
            let object = || object_at(&src, target, optimize);
            let apart = with_settings(|s| s.single_parts = true, object);
            assert!(object() == apart, "{target:?} optimize={optimize}");
        }
    }
}

/// The code that options add at the entry and at the end of a function has
/// records of places, too: stack guards, thunks, calls for a profile, and
/// areas for patches.
#[test]
fn a_unit_with_entry_and_exit_code_is_the_same_on_one_thread_and_on_four() {
    use crate::badc_codegen::ssa::pool::with_threads;
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    use crate::{
        Hardening, IndirectBranch, PatchableEntry, Profiling, StackProtect, StackProtector,
    };
    let plain = || NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new()
    };
    let guards = NativeOptions {
        stack_protect: StackProtect {
            mode: StackProtector::All,
            ..StackProtect::OFF
        },
        ..plain()
    };
    let thunks = NativeOptions {
        hardening: Hardening {
            indirect_branch: IndirectBranch::ThunkExtern,
            function_return_thunk: true,
            sls_return: true,
            ..Hardening::default()
        },
        ..plain()
    };
    let hooks = NativeOptions {
        patchable_function_entry: PatchableEntry { nops: 5, before: 2 },
        profiling: Profiling {
            enabled: true,
            fentry: true,
            record_mcount: true,
            nop_mcount: false,
        },
        ..plain()
    };
    let profile = NativeOptions {
        profiling: Profiling {
            enabled: true,
            ..Profiling::OFF
        },
        min_function_alignment: 16,
        ..plain()
    };
    let src = unit_of_many_functions(40) + FUNCTIONS_WITH_PLACES;
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let is_x86 = target == Target::LinuxX64;
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.clone(), target, options);
        let program = program.compile().expect("it compiles");
        for (what, options, of_x86) in [
            ("guards", &guards, false),
            ("thunks", &thunks, true),
            ("hooks", &hooks, true),
            ("profile", &profile, true),
        ] {
            if of_x86 && !is_x86 {
                continue;
            }
            for options in [options.clone(), options.clone().with_optimize()] {
                let object = || {
                    let object = emit_native_with_options(&program, target, options.clone());
                    object.unwrap_or_else(|e| panic!("{target:?} {what}: {e}"))
                };
                let [one, four] = [1, 4].map(|n| with_threads(n, object));
                assert!(one == four, "{target:?} {what}");
            }
        }
    }
}

/// A unit's object is the same whatever the threads its lowering runs on.
#[test]
fn a_unit_lowers_to_the_same_object_on_one_thread_and_on_four() {
    use crate::badc_codegen::ssa::pool::with_threads;
    let src = unit_of_many_functions(80) + FUNCTIONS_WITH_PLACES;
    for target in super::native_targets() {
        for &optimize in super::optimization_levels() {
            let one = with_threads(1, || object_at(&src, target, optimize));
            let four = with_threads(4, || object_at(&src, target, optimize));
            assert!(one == four, "{target:?} optimize={optimize}");
        }
    }
}
