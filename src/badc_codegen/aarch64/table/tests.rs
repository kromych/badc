//! Tests for the table-driven AArch64 encoder.
//!
//! Golden cases run everywhere and lock exact words, including the
//! logical-immediate encoder and the rows the design spike found miscoded in
//! the source database. The differential sweep cross-checks the catalog
//! against the native assembler; it is gated on `BADC_FUZZ_ASM=1` plus `clang`
//! and `objdump`, so a bare `cargo test` skips it.

use super::*;

fn x(n: u8) -> Opnd {
    Opnd::Reg {
        num: n,
        is64: true,
        sp: false,
    }
}
/// The stack pointer written as `sp` / `wsp` (register 31, SP spelling).
fn sp(is64: bool) -> Opnd {
    Opnd::Reg {
        num: 31,
        is64,
        sp: true,
    }
}
fn w(n: u8) -> Opnd {
    Opnd::Reg {
        num: n,
        is64: false,
        sp: false,
    }
}
fn m(base: u8) -> Opnd {
    Opnd::Mem {
        base,
        off: 0,
        pre: false,
    }
}
fn enc(mnem: &str, ops: &[Opnd]) -> u32 {
    encode(mnem, ops).unwrap_or_else(|e| panic!("{mnem}: {e}"))
}
fn shift(kind: u8, amount: u8) -> Opnd {
    Opnd::Shift { kind, amount }
}
fn extend(option: u8, amount: u8) -> Opnd {
    Opnd::Extend { option, amount }
}

/// `movi` and `mvni` of 32-bit elements with the `msl` shift of 8 or 16;
/// no other form has an encoding. The words are clang's assembler's.
#[test]
fn movi_and_mvni_take_the_msl_shift() {
    let v = |num: u8, q: bool| Opnd::VecReg { num, size: 2, q };
    for (mnem, ops, word) in [
        (
            "mvni",
            [v(31, false), Opnd::Imm(0x7f), Opnd::Msl(16)],
            0x2F03_D7FFu32,
        ),
        (
            "movi",
            [v(1, false), Opnd::Imm(2), Opnd::Msl(16)],
            0x0F00_D441,
        ),
        (
            "movi",
            [v(2, true), Opnd::Imm(0xff), Opnd::Msl(8)],
            0x4F07_C7E2,
        ),
        (
            "mvni",
            [v(30, true), Opnd::Imm(0x7f), Opnd::Msl(8)],
            0x6F03_C7FE,
        ),
    ] {
        assert_eq!(enc(mnem, &ops), word, "{mnem} {ops:?}");
    }
    assert!(encode("movi", &[v(1, false), Opnd::Imm(2), Opnd::Msl(24)]).is_err());
    let halves = Opnd::VecReg {
        num: 1,
        size: 1,
        q: false,
    };
    assert!(encode("movi", &[halves, Opnd::Imm(2), Opnd::Msl(8)]).is_err());
}

/// The scalar floating-point forms a compiler writes for a contracted
/// multiply-add, a select, a chained comparison, a conversion by a power
/// of two and a zeroed register. The words are clang's assembler's.
#[test]
fn scalar_fp_forms_a_compiler_writes_are_encoded() {
    let d = |num: u8| Opnd::VReg { num, is_d: true };
    let s = |num: u8| Opnd::VReg { num, is_d: false };
    let (eq, mi, vs, lt) = (Opnd::Cond(0), Opnd::Cond(4), Opnd::Cond(6), Opnd::Cond(11));
    for (mnem, ops, word) in [
        ("fmadd", &[d(0), d(1), d(16), d(0)][..], 0x1F50_0020u32),
        ("fmadd", &[s(3), s(4), s(5), s(6)], 0x1F05_1883),
        ("fmsub", &[d(7), d(8), d(9), d(10)], 0x1F49_A907),
        ("fnmadd", &[s(1), s(2), s(3), s(4)], 0x1F23_1041),
        ("fnmsub", &[d(0), d(0), d(0), d(1)], 0x1F60_8400),
        ("fcsel", &[d(1), d(1), d(0), eq], 0x1E60_0C21),
        ("fcsel", &[s(9), s(10), s(11), lt], 0x1E2B_BD49),
        ("fccmp", &[s(1), s(1), Opnd::Imm(0), eq], 0x1E21_0420),
        ("fccmp", &[d(2), d(3), Opnd::Imm(4), mi], 0x1E63_4444),
        ("fccmpe", &[d(2), d(3), Opnd::Imm(15), vs], 0x1E63_645F),
        ("scvtf", &[s(0), w(0), Opnd::Imm(1)], 0x1E02_FC00),
        ("scvtf", &[d(1), x(2), Opnd::Imm(33)], 0x9E42_7C41),
        ("ucvtf", &[d(3), w(4), Opnd::Imm(32)], 0x1E43_8083),
        ("ucvtf", &[s(5), x(6), Opnd::Imm(64)], 0x9E03_00C5),
        ("fcvtzs", &[x(8), d(8), Opnd::Imm(2)], 0x9E58_F908),
        ("fcvtzs", &[w(0), s(1), Opnd::Imm(32)], 0x1E18_8020),
        ("fcvtzu", &[x(3), s(4), Opnd::Imm(64)], 0x9E19_0083),
        ("fcvtzu", &[w(5), d(6), Opnd::Imm(1)], 0x1E59_FCC5),
        ("movi", &[d(0), Opnd::Imm(0)], 0x2F00_E400),
        (
            "movi",
            &[d(7), Opnd::Imm(0xff00_ff00_00ff_ff00u64 as i64)],
            0x2F05_E4C7,
        ),
        ("movi", &[d(31), Opnd::Imm(-1)], 0x2F07_E7FF),
    ] {
        assert_eq!(enc(mnem, ops), word, "{mnem} {ops:?}");
    }
    assert!(encode("fmadd", &[d(0), s(1), d(2), d(3)]).is_err());
    assert!(encode("scvtf", &[s(0), w(0), Opnd::Imm(33)]).is_err());
    assert!(encode("fcvtzs", &[w(0), s(0), Opnd::Imm(33)]).is_err());
    assert!(encode("movi", &[d(0), Opnd::Imm(0x12)]).is_err());
}

/// Register 31 written as `sp` selects the encoding that reads it as the
/// stack pointer.
#[test]
fn stack_pointer_operand_selects_the_extended_form() {
    // add/sub/adds/subs with a register source: the extended-register form
    // (bit 21 set, option = UXTX/UXTW), not the shifted one.
    assert_eq!(enc("add", &[x(0), sp(true), x(0)]), 0x8B2063E0);
    assert_eq!(enc("sub", &[x(2), sp(true), x(3)]), 0xCB2363E2);
    assert_eq!(enc("subs", &[x(2), sp(true), x(3)]), 0xEB2363E2);
    assert_eq!(enc("adds", &[x(2), sp(true), x(3)]), 0xAB2363E2);
    assert_eq!(enc("add", &[sp(true), x(0), x(1)]), 0x8B21601F);
    assert_eq!(enc("add", &[sp(true), sp(true), x(0)]), 0x8B2063FF);
    assert_eq!(enc("sub", &[sp(true), sp(true), x(3)]), 0xCB2363FF);
    // 32-bit forms extend from W with UXTW as the identity option.
    assert_eq!(enc("add", &[w(0), sp(false), w(1)]), 0x0B2143E0);
    assert_eq!(enc("add", &[sp(false), w(0), w(1)]), 0x0B21401F);
    assert_eq!(enc("subs", &[w(1), sp(false), w(3)]), 0x6B2343E1);
    // cmp/cmn alias subs/adds with a zero-register destination.
    assert_eq!(enc("cmp", &[sp(true), x(0)]), 0xEB2063FF);
    assert_eq!(enc("cmn", &[sp(true), x(0)]), 0xAB2063FF);
    assert_eq!(enc("cmp", &[sp(false), w(0)]), 0x6B2043FF);
    // The immediate forms already read 31 as SP.
    assert_eq!(enc("cmp", &[sp(true), Opnd::Imm(16)]), 0xF10043FF);
    assert_eq!(enc("add", &[x(0), sp(true), Opnd::Imm(8)]), 0x910023E0);
    assert_eq!(enc("bic", &[sp(true), x(2), Opnd::Imm(1)]), 0x927FF85F);
    // xzr keeps the shifted form; only the sp spelling moves the encoding.
    assert_eq!(enc("add", &[x(0), x(31), x(1)]), 0x8B0103E0);
    assert_eq!(enc("add", &[x(0), sp(true), x(31)]), 0x8B3F63E0);
    // Memory bases and the SP-capable pointer forms encode 31 directly.
    assert_eq!(enc("ldr", &[x(0), m(31)]), 0xF94003E0);
    assert_eq!(enc("pacia", &[x(1), sp(true)]), 0xDAC103E1);
}

/// Register 31 is the zero register in every other form, so a written `sp`
/// names no encoding there rather than silently reading as `xzr`.
#[test]
fn stack_pointer_rejected_where_31_is_the_zero_register() {
    // Logical shifted-register and immediate flag-setting forms.
    assert!(encode("and", &[sp(true), x(1), x(2)]).is_err());
    assert!(encode("orr", &[sp(true), x(1), x(2)]).is_err());
    assert!(encode("ands", &[sp(true), x(1), Opnd::Imm(1)]).is_err());
    // The extended second source is a zero register, not SP.
    assert!(encode("add", &[x(0), x(1), sp(true)]).is_err());
    // The flag-setting add/sub cannot write SP.
    assert!(encode("adds", &[sp(true), x(1), Opnd::Imm(1)]).is_err());
    assert!(encode("subs", &[sp(true), sp(true), x(3)]).is_err());
    // Plain data processing never names SP.
    assert!(encode("mul", &[sp(true), x(1), x(2)]).is_err());
    assert!(encode("madd", &[x(0), sp(true), x(2), x(3)]).is_err());
}

/// The shifted- and extended-register operand groups.
#[test]
fn register_shift_and_extend_groups() {
    // Shifted register: lsl/lsr/asr on the arithmetic forms, ror on logical.
    assert_eq!(enc("add", &[x(0), x(1), x(2), Opnd::Lsl(3)]), 0x8B020C20);
    assert_eq!(enc("add", &[x(0), x(1), x(2), shift(2, 3)]), 0x8B820C20);
    assert_eq!(enc("add", &[x(0), x(1), x(2), shift(1, 63)]), 0x8B42FC20);
    assert_eq!(enc("and", &[x(0), x(1), x(2), shift(3, 3)]), 0x8AC20C20);
    assert_eq!(enc("add", &[w(0), w(1), w(2), Opnd::Lsl(31)]), 0x0B027C20);
    assert!(encode("add", &[x(0), x(1), x(2), shift(3, 3)]).is_err()); // ror
    assert!(encode("add", &[w(0), w(1), w(2), Opnd::Lsl(32)]).is_err());
    // Extended register: the option fixes the second source's width.
    assert_eq!(enc("add", &[x(0), x(1), w(2), extend(0, 0)]), 0x8B220020);
    assert_eq!(enc("add", &[x(0), x(1), w(2), extend(5, 2)]), 0x8B22A820);
    assert_eq!(
        enc("add", &[x(0), sp(true), w(1), extend(6, 4)]),
        0x8B21D3E0
    );
    assert_eq!(
        enc("add", &[x(0), sp(true), x(1), extend(3, 0)]),
        0x8B2163E0
    );
    assert_eq!(
        enc("add", &[x(0), sp(true), x(1), Opnd::Lsl(3)]),
        0x8B216FE0
    );
    assert_eq!(
        enc("sub", &[x(0), sp(true), x(1), Opnd::Lsl(2)]),
        0xCB216BE0
    );
    assert_eq!(enc("cmp", &[sp(true), x(1), Opnd::Lsl(2)]), 0xEB216BFF);
    assert_eq!(
        enc("add", &[w(0), sp(false), w(1), extend(7, 0)]),
        0x0B21E3E0
    );
    assert!(encode("add", &[x(0), x(1), x(2), extend(0, 0)]).is_err()); // width
    assert!(encode("add", &[x(0), x(1), w(2), extend(0, 5)]).is_err()); // amount
}

#[test]
fn reg3_data_processing() {
    assert_eq!(enc("add", &[x(0), x(1), x(2)]), 0x8B020020); // add x0, x1, x2
    assert_eq!(enc("add", &[w(0), w(1), w(2)]), 0x0B020020); // add w0, w1, w2
    assert_eq!(enc("sub", &[x(3), x(4), x(5)]), 0xCB050083); // sub x3, x4, x5
    assert_eq!(enc("orr", &[x(0), x(1), x(2)]), 0xAA020020); // orr x0, x1, x2
    assert_eq!(enc("and", &[x(9), x(10), x(11)]), 0x8A0B0149); // and x9, x10, x11
    assert_eq!(enc("subs", &[x(0), x(1), x(2)]), 0xEB020020); // subs x0, x1, x2
}

#[test]
fn add_sub_immediate() {
    assert_eq!(enc("add", &[x(0), x(1), Opnd::Imm(1)]), 0x91000420); // add x0, x1, #1
    assert_eq!(enc("add", &[x(0), x(1), Opnd::Imm(0xFFF)]), 0x913FFC20);
    assert_eq!(enc("sub", &[w(2), w(3), Opnd::Imm(4)]), 0x51001062); // sub w2, w3, #4
}

#[test]
fn move_wide() {
    assert_eq!(enc("movz", &[x(0), Opnd::Imm(0x1234)]), 0xD2824680); // movz x0, #0x1234
    assert_eq!(
        enc("movz", &[x(3), Opnd::Imm(0x1234), Opnd::Lsl(16)]),
        0xD2A24683
    ); // movz x3, #0x1234, lsl #16
    assert_eq!(enc("movk", &[x(0), Opnd::Imm(0xABCD)]), 0xF29579A0);
    assert_eq!(enc("movz", &[w(1), Opnd::Imm(0xFF)]), 0x52801FE1);
}

#[test]
fn load_store_immediate() {
    // ldr/str Xt, [Xn, #off]: the offset is scaled by the access size (8).
    assert_eq!(
        enc(
            "ldr",
            &[
                x(0),
                Opnd::Mem {
                    base: 1,
                    off: 0,
                    pre: false
                }
            ]
        ),
        0xF9400020
    );
    assert_eq!(
        enc(
            "ldr",
            &[
                x(0),
                Opnd::Mem {
                    base: 1,
                    off: 8,
                    pre: false
                }
            ]
        ),
        0xF9400420
    );
    assert_eq!(
        enc(
            "str",
            &[
                x(0),
                Opnd::Mem {
                    base: 1,
                    off: 0,
                    pre: false
                }
            ]
        ),
        0xF9000020
    );
    // 32-bit access uses the W-register form (scaled by 4).
    assert_eq!(
        enc(
            "ldr",
            &[
                w(2),
                Opnd::Mem {
                    base: 3,
                    off: 4,
                    pre: false
                }
            ]
        ),
        0xB9400462
    );
    // Pre-index `[Xn, #off]!` and post-index `[Xn], #off` take an unscaled
    // signed byte offset (imm9), unlike the scaled offset form above.
    let pre = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: true,
    };
    let off0 = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    assert_eq!(enc("ldr", &[x(0), pre(1, 16)]), 0xF8410C20);
    assert_eq!(enc("str", &[x(0), pre(1, -8)]), 0xF81F8C20);
    assert_eq!(enc("ldr", &[w(0), pre(1, 4)]), 0xB8404C20);
    assert_eq!(enc("ldr", &[x(0), off0(1), Opnd::Imm(16)]), 0xF8410420); // post
    assert!(encode("ldr", &[x(0), pre(1, 256)]).is_err()); // > imm9
    // An offset the scaled form cannot represent falls back to the unscaled
    // simm9 sibling, exactly as the assembler selects; where neither fits it
    // is an error. Words match the assembler at the selection boundaries.
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    assert_eq!(enc("ldr", &[x(0), mem(1, -8)]), 0xF85F8020); // ldur
    assert_eq!(enc("ldr", &[x(0), mem(1, 4)]), 0xF8404020); // ldur (misaligned)
    assert_eq!(enc("ldr", &[x(0), mem(1, 255)]), 0xF84FF020); // ldur (max imm9)
    assert_eq!(enc("ldr", &[x(0), mem(1, 256)]), 0xF9408020); // scaled again
    assert_eq!(enc("ldr", &[x(0), mem(1, 32760)]), 0xF97FFC20); // max scaled
    assert_eq!(enc("ldrsw", &[x(0), mem(1, -4)]), 0xB89FC020); // ldursw
    assert_eq!(enc("ldrsh", &[x(0), mem(1, 1)]), 0x78801020); // ldursh
    assert_eq!(enc("strh", &[w(0), mem(1, 255)]), 0x780FF020); // sturh
    assert!(encode("ldr", &[x(0), mem(1, 257)]).is_err()); // fits neither
    assert!(encode("ldr", &[x(0), mem(1, 32768)]).is_err());
    assert!(encode("ldr", &[x(0), mem(1, -257)]).is_err());
    // The explicit unscaled/unprivileged mnemonics stay as written.
    assert_eq!(enc("ldur", &[x(0), mem(1, 8)]), 0xF8408020);
    assert_eq!(enc("prfum", &[Opnd::Imm(0), mem(1, -8)]), 0xF89F8020);
}

/// The compare-and-swap pair writes both registers of each pair: an even
/// register and its successor, the successor in no field. The words are the
/// assembler's.
#[test]
fn compare_and_swap_pairs_encode_as_the_assembler_does() {
    let mem = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    assert_eq!(enc("casp", &[x(0), x(1), x(2), x(3), mem(4)]), 0x4820_7C82);
    let sp = Opnd::Mem {
        base: 31,
        off: 0,
        pre: false,
    };
    assert_eq!(enc("caspal", &[w(6), w(7), w(8), w(9), sp]), 0x0866_FFE8);
    assert!(encode("casp", &[x(1), x(2), x(4), x(5), mem(6)]).is_err());
    assert!(encode("casp", &[x(0), x(2), x(4), x(5), mem(6)]).is_err());
}

/// The memory copy and set family (FEAT_MOPS): `[Xd]!`, `[Xs]!` and `Xn!`
/// written back, the three registers distinct and none of the pointers or
/// the size register 31, while a set's value may be xzr. The words are the
/// assembler's.
#[test]
fn memory_copy_and_set_encode_as_the_assembler_does() {
    let wb = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: true,
    };
    assert_eq!(enc("cpyfp", &[wb(1), wb(2), Opnd::RegWb(3)]), 0x1902_0461);
    assert_eq!(enc("setp", &[wb(1), Opnd::RegWb(2), x(31)]), 0x19DF_0441);
    assert_eq!(enc("cpyfen", &[wb(4), wb(5), Opnd::RegWb(6)]), 0x1985_C4C4);
    assert!(encode("cpyfp", &[wb(1), wb(1), Opnd::RegWb(3)]).is_err());
    assert!(encode("cpyfp", &[wb(1), wb(2), Opnd::RegWb(31)]).is_err());
    assert!(encode("setp", &[wb(31), Opnd::RegWb(2), x(3)]).is_err());
}

/// The bitfield aliases of the bfm family: an extract's immr = lsb and imms
/// = lsb + width - 1, an insert's immr = -lsb modulo the register size and
/// imms = width - 1, the field within the register. The words are the
/// assembler's.
#[test]
fn bitfield_aliases_encode_as_the_assembler_does() {
    let imm = Opnd::Imm;
    assert_eq!(enc("ubfx", &[w(1), w(2), imm(4), imm(8)]), 0x5304_2C41);
    assert_eq!(enc("sbfiz", &[x(1), x(2), imm(60), imm(4)]), 0x9344_0C41);
    assert_eq!(enc("bfi", &[w(1), w(2), imm(0), imm(32)]), 0x3300_7C41);
    assert_eq!(enc("bfxil", &[x(1), x(2), imm(63), imm(1)]), 0xB37F_FC41);
    assert_eq!(enc("bfc", &[w(1), imm(8), imm(4)]), 0x3318_0FE1);
    assert!(encode("ubfx", &[w(1), w(2), imm(30), imm(4)]).is_err());
}

/// `ins` and its `mov` spelling between elements (the source index in imm4,
/// above as many zeros as the element size), `frecpx` (the database's rows
/// carry a second source) and `sm3tt2b` (its element written `Vm.4[i]`).
/// The words are the assembler's.
#[test]
fn element_inserts_frecpx_and_sm3_encode_as_the_assembler_does() {
    let e = |num: u8, size: u8, index: u8| Opnd::VecElem { num, size, index };
    assert_eq!(enc("ins", &[e(1, 1, 2), e(3, 1, 7)]), 0x6E0A_7461);
    assert_eq!(enc("mov", &[e(2, 2, 1), e(5, 2, 3)]), 0x6E0C_64A2);
    assert_eq!(enc("ins", &[e(1, 3, 1), e(3, 3, 0)]), 0x6E18_0461);
    assert!(encode("ins", &[e(1, 1, 2), e(3, 2, 1)]).is_err());
    assert_eq!(
        enc(
            "frecpx",
            &[
                Opnd::VReg {
                    num: 1,
                    is_d: false
                },
                Opnd::VReg {
                    num: 2,
                    is_d: false
                }
            ]
        ),
        0x5EA1_F841
    );
    let h = |num| Opnd::VScalar { num, size: 1 };
    assert_eq!(enc("frecpx", &[h(1), h(2)]), 0x5EF9_F841);
    let v = |num: u8| Opnd::VecReg {
        num,
        size: 2,
        q: true,
    };
    assert_eq!(enc("sm3tt2b", &[v(1), v(2), e(3, 2, 3)]), 0xCE43_BC41);
}

/// The fixed-point conversions between a general and an FP register (scale =
/// 64 - fbits, fbits 1 to the general register's width) and the scalar `dup`
/// of an element, the `mov` spelling's form. The words are the assembler's.
#[test]
fn fixed_point_and_scalar_dup_rows_encode_as_the_assembler_does() {
    let (s, d) = (
        |num| Opnd::VReg { num, is_d: false },
        |num| Opnd::VReg { num, is_d: true },
    );
    let imm = Opnd::Imm;
    assert_eq!(enc("scvtf", &[s(0), w(0), imm(1)]), 0x1E02_FC00);
    assert_eq!(enc("fcvtzs", &[x(8), d(8), imm(2)]), 0x9E58_F908);
    assert_eq!(enc("ucvtf", &[d(3), w(4), imm(32)]), 0x1E43_8083);
    assert_eq!(enc("fcvtzu", &[x(3), s(4), imm(64)]), 0x9E19_0083);
    assert!(encode("ucvtf", &[d(3), w(4), imm(33)]).is_err());
    let e = |num: u8, size: u8, index: u8| Opnd::VecElem { num, size, index };
    assert_eq!(enc("mov", &[d(19), e(0, 3, 1)]), 0x5E18_0413);
    assert_eq!(
        enc("dup", &[Opnd::VScalar { num: 1, size: 0 }, e(2, 0, 15)]),
        0x5E1F_0441
    );
}

/// `umov` of a word or doubleword element and `ins` from a general register,
/// rows the database lacks, and their `mov` spellings: the umov alias is
/// defined for a word or doubleword alone. The words are the assembler's.
#[test]
fn element_moves_encode_as_the_assembler_does() {
    let e = |num: u8, size: u8, index: u8| Opnd::VecElem { num, size, index };
    assert_eq!(enc("umov", &[w(1), e(2, 2, 3)]), 0x0E1C_3C41);
    assert_eq!(enc("umov", &[x(1), e(2, 3, 1)]), 0x4E18_3C41);
    assert_eq!(enc("ins", &[e(1, 1, 2), w(3)]), 0x4E0A_1C61);
    assert_eq!(enc("ins", &[e(1, 3, 1), x(3)]), 0x4E18_1C61);
    assert_eq!(enc("mov", &[w(0), e(1, 2, 1)]), 0x0E0C_3C20);
    assert_eq!(enc("mov", &[x(0), e(1, 3, 1)]), 0x4E18_3C20);
    assert_eq!(enc("mov", &[e(0, 0, 1), w(1)]), 0x4E03_1C20);
    assert_eq!(enc("mov", &[e(0, 3, 1), x(1)]), 0x4E18_1C20);
    assert!(encode("mov", &[w(0), e(1, 0, 1)]).is_err());
    assert!(encode("mov", &[w(0), e(1, 1, 1)]).is_err());
}

/// The widening half-precision multiply-adds of two and four lanes, and by
/// element. The words are the assembler's.
#[test]
fn fmlal_rows_encode_as_the_assembler_does() {
    let v = |num, size, q| Opnd::VecReg { num, size, q };
    let element = |num, index| Opnd::VecElem {
        num,
        size: 1,
        index,
    };
    let (s, p) = (v(1, 2, false), Opnd::VecPair);
    assert_eq!(enc("fmlal2", &[s, p(2), p(3)]), 0x2E23_CC41);
    assert_eq!(enc("fmlsl", &[s, p(2), p(31)]), 0x0EBF_EC41);
    assert_eq!(enc("fmlsl2", &[s, p(2), element(3, 5)]), 0x2F93_C841);
    let wide = [v(1, 2, true), v(2, 1, false), element(15, 7)];
    assert_eq!(enc("fmlsl", &wide), 0x4FBF_4841);
}

/// The Q = 1 trn1 / trn2 rows take 2D (the database's lack it), the scalar
/// saturating rows place their fixed size in `sz`, and the vector usdot's
/// second source is the first's arrangement. The words are the assembler's.
#[test]
fn trn_saturating_and_usdot_rows_encode_as_the_assembler_does() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let d3 = [v(1, 3, true), v(2, 3, true), v(3, 3, true)];
    assert_eq!(enc("trn1", &d3), 0x4EC3_2841);
    assert_eq!(enc("trn2", &d3), 0x4EC3_6841);
    let b = |num| Opnd::VScalar { num, size: 0 };
    let h = |num| Opnd::VScalar { num, size: 1 };
    let d = |num| Opnd::VReg { num, is_d: true };
    assert_eq!(enc("sqadd", &[b(1), b(2), b(3)]), 0x5E23_0C41);
    assert_eq!(enc("uqsub", &[h(1), h(2), h(3)]), 0x7E63_2C41);
    assert_eq!(enc("sqabs", &[d(1), d(2)]), 0x5EE0_7841);
    let dot = [v(1, 2, false), v(2, 0, false), v(3, 0, false)];
    assert_eq!(enc("usdot", &dot), 0x0E83_9C41);
    let sp = Opnd::Mem {
        base: 31,
        off: -32,
        pre: true,
    };
    assert_eq!(enc("stp", &[Opnd::QReg(1), Opnd::QReg(2), sp]), 0xADBF_0BE1);
}

/// The SIMD&FP register pairs and the dot products by a group element. The
/// words are the assembler's.
#[test]
fn pairs_and_dot_products_encode_as_the_assembler_does() {
    let mem = |off: i64, pre: bool| Opnd::Mem { base: 3, off, pre };
    let (s, d) = (
        |num| Opnd::VReg { num, is_d: false },
        |num| Opnd::VReg { num, is_d: true },
    );
    assert_eq!(enc("ldp", &[s(1), s(2), mem(-8, false)]), 0x2D7F_0861);
    let q = Opnd::QReg;
    assert_eq!(
        enc("ldp", &[q(1), q(2), mem(0, false), Opnd::Imm(32)]),
        0xACC1_0861
    );
    assert_eq!(enc("stp", &[d(1), d(2), mem(16, true)]), 0x6D81_0861);
    assert_eq!(enc("ldnp", &[q(1), q(2), mem(0, false)]), 0xAC40_0861);
    let v = |num: u8, size: u8| Opnd::VecReg { num, size, q: true };
    let e = Opnd::VecElem {
        num: 3,
        size: 2,
        index: 3,
    };
    assert_eq!(enc("usdot", &[v(1, 2), v(2, 0), e]), 0x4FA3_F841);
    assert_eq!(
        enc(
            "sdot",
            &[
                v(0, 2),
                v(1, 0),
                Opnd::VecElem {
                    num: 2,
                    size: 2,
                    index: 1
                }
            ]
        ),
        0x4FA2_E020
    );
}

/// The SIMD modified immediate: cmode and op chosen from the value, the
/// element size and an `lsl` or `msl` shift, the 64-bit movi a byte mask,
/// and mvni only on halfwords and words. The words are the assembler's.
#[test]
fn modified_immediates_encode_as_the_assembler_does() {
    let v = |size: u8, q: bool| Opnd::VecReg { num: 1, size, q };
    let imm = Opnd::Imm;
    let (lsl, msl) = (Opnd::Lsl, Opnd::Msl);
    assert_eq!(enc("movi", &[v(2, true), imm(0x5A), lsl(24)]), 0x4F02_6741);
    assert_eq!(enc("movi", &[v(2, true), imm(0x5A), msl(16)]), 0x4F02_D741);
    assert_eq!(enc("movi", &[v(1, true), imm(0xFF), lsl(8)]), 0x4F07_A7E1);
    assert_eq!(enc("movi", &[v(0, true), imm(0x5A)]), 0x4F02_E741);
    let mask = imm(0xFF00_FF00_FF00_FF00u64 as i64);
    assert_eq!(enc("movi", &[v(3, true), mask]), 0x6F05_E541);
    assert_eq!(
        enc("movi", &[Opnd::VReg { num: 1, is_d: true }, imm(0xFF)]),
        0x2F00_E421
    );
    assert_eq!(enc("mvni", &[v(2, false), imm(0x5A), msl(8)]), 0x2F02_C741);
    assert_eq!(enc("orr", &[v(1, false), imm(0x5A), lsl(8)]), 0x0F02_B741);
    assert_eq!(enc("bic", &[v(2, true), imm(0x5A), lsl(16)]), 0x6F02_5741);
    assert!(encode("mvni", &[v(0, true), imm(0x5A)]).is_err());
    assert!(encode("movi", &[v(3, false), imm(0)]).is_err());
}

/// `fmov` of an 8-bit FP constant, in one field for a scalar and split as a
/// modified immediate for a vector, and the moves of a D register's upper
/// half, whose index the form fixes at 1. The words are the assembler's.
#[test]
fn fmov_rows_encode_as_the_assembler_does() {
    let fp = Opnd::FpImm;
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let d1 = |index| Opnd::VecElem {
        num: 1,
        size: 3,
        index,
    };
    assert_eq!(
        enc(
            "fmov",
            &[
                Opnd::VReg {
                    num: 1,
                    is_d: false
                },
                fp(0x70)
            ]
        ),
        0x1E2E_1001
    );
    assert_eq!(
        enc("fmov", &[Opnd::VReg { num: 1, is_d: true }, fp(0x84)]),
        0x1E70_9001
    );
    assert_eq!(
        enc("fmov", &[Opnd::VScalar { num: 1, size: 1 }, fp(0x60)]),
        0x1EEC_1001
    );
    assert_eq!(enc("fmov", &[v(1, 2, true), fp(0x70)]), 0x4F03_F601);
    assert_eq!(enc("fmov", &[v(1, 3, true), fp(0xC0)]), 0x6F06_F401);
    assert_eq!(enc("fmov", &[d1(1), x(2)]), 0x9EAF_0041);
    let d2 = Opnd::VecElem {
        num: 2,
        size: 3,
        index: 1,
    };
    assert_eq!(enc("fmov", &[x(1), d2]), 0x9EAE_0041);
    assert!(encode("fmov", &[d1(0), x(2)]).is_err());
}

/// The register lists of the structure loads and stores and the table
/// lookups: a lane, a whole list and a replicating load, with a post-index
/// by a register or by the transfer's size; the database's post-index ld4 /
/// st4 lane rows (R clear), ld3 / st3 amounts (ld2's) and `fcvtx` rows
/// (fcvtxn's) corrected. The words are the assembler's.
#[test]
fn structure_and_table_rows_encode_as_the_assembler_does() {
    let mem = Opnd::Mem {
        base: 2,
        off: 0,
        pre: false,
    };
    let list = |count: u8, size: u8, q: bool| Opnd::VecList {
        first: 1,
        count,
        size,
        q,
    };
    let lane = |count: u8, size: u8, index: u8| Opnd::VecListLane {
        first: 1,
        count,
        size,
        index,
    };
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    assert_eq!(enc("ld4", &[lane(4, 0, 5), mem, Opnd::Imm(4)]), 0x0DFF_3441);
    assert_eq!(enc("st4", &[lane(4, 2, 3), mem, x(3)]), 0x4DA3_B041);
    assert_eq!(
        enc("ld3", &[list(3, 2, true), mem, Opnd::Imm(48)]),
        0x4CDF_4841
    );
    assert!(encode("ld3", &[list(3, 2, true), mem, Opnd::Imm(32)]).is_err());
    let d2 = Opnd::VReg { num: 2, is_d: true };
    assert_eq!(
        enc(
            "fcvtxn",
            &[
                Opnd::VReg {
                    num: 1,
                    is_d: false
                },
                d2
            ]
        ),
        0x7E61_6841
    );
    assert_eq!(enc("fcvtxn", &[v(1, 2, false), v(2, 3, true)]), 0x2E61_6841);
    let table = Opnd::VecList {
        first: 2,
        count: 1,
        size: 0,
        q: true,
    };
    assert_eq!(
        enc("tbl", &[v(1, 0, false), table, v(3, 0, false)]),
        0x0E03_0041
    );
    assert_eq!(enc("ld1", &[lane(1, 1, 7), mem]), 0x4D40_5841);
    assert_eq!(
        enc("ld2r", &[list(2, 1, true), mem, Opnd::Imm(4)]),
        0x4DFF_C441
    );
    assert_eq!(enc("st1", &[list(4, 3, true), mem, x(3)]), 0x4C83_2C41);
}

/// The vector `sqdmull` rows (the database's carry sqdmulh's opcode), a
/// fixed arrangement over an `sz` field (`cnt`, `rev16`), `shll`'s written
/// element width, the `sxtl` / `uxtl` aliases' size-only immh, and the
/// 128-bit `pmull` element. The words are the assembler's.
#[test]
fn long_and_fixed_size_rows_encode_as_the_assembler_does() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let imm = Opnd::Imm;
    assert_eq!(
        enc("sqdmull", &[v(1, 3, true), v(2, 2, false), v(3, 2, false)]),
        0x0EA3_D041
    );
    assert_eq!(
        enc("sqdmull2", &[v(1, 2, true), v(2, 1, true), v(3, 1, true)]),
        0x4E63_D041
    );
    assert_eq!(enc("cnt", &[v(1, 0, true), v(2, 0, true)]), 0x4E20_5841);
    assert_eq!(enc("rev16", &[v(1, 0, false), v(2, 0, false)]), 0x0E20_1841);
    assert_eq!(
        enc("shll", &[v(1, 2, true), v(2, 1, false), imm(16)]),
        0x2E61_3841
    );
    assert_eq!(
        enc("shll2", &[v(1, 1, true), v(2, 0, true), imm(8)]),
        0x6E21_3841
    );
    assert!(encode("shll", &[v(1, 2, true), v(2, 1, false), imm(8)]).is_err());
    assert_eq!(enc("sxtl", &[v(1, 3, true), v(2, 2, false)]), 0x0F20_A441);
    assert_eq!(enc("uxtl2", &[v(1, 1, true), v(2, 0, true)]), 0x6F08_A441);
    assert_eq!(
        enc("pmull", &[v(1, 4, true), v(2, 3, false), v(3, 3, false)]),
        0x0EE3_E041
    );
    assert_eq!(
        enc("pmull2", &[v(1, 1, true), v(2, 0, true), v(3, 0, true)]),
        0x4E23_E041
    );
}

/// The by-element forms: the index in its low and high parts (L, or L:M,
/// and H), a halfword element's register in four bits, and the database's
/// 4S fmla / fmls / fmul (D size), vector sqdmlal / sqdmlsl (bit 28) and
/// bfmlalb / bfmlalt (bit 10) rows corrected. v16 has no halfword element
/// form. The words are the assembler's.
#[test]
fn by_element_rows_encode_as_the_assembler_does() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let e = |num: u8, size: u8, index: u8| Opnd::VecElem { num, size, index };
    let s = |num| Opnd::VReg { num, is_d: false };
    assert_eq!(
        enc("fmla", &[v(1, 2, true), v(2, 2, true), e(3, 2, 3)]),
        0x4FA3_1841
    );
    assert_eq!(
        enc("fmul", &[v(1, 1, true), v(2, 1, true), e(15, 1, 7)]),
        0x4F3F_9841
    );
    assert!(encode("fmul", &[v(1, 1, true), v(2, 1, true), e(16, 1, 7)]).is_err());
    assert_eq!(
        enc("mla", &[v(1, 1, false), v(2, 1, false), e(3, 1, 7)]),
        0x2F73_0841
    );
    assert_eq!(
        enc("sqdmlal", &[v(1, 3, true), v(2, 2, false), e(3, 2, 1)]),
        0x0FA3_3041
    );
    assert_eq!(
        enc("sqdmlsl2", &[v(1, 2, true), v(2, 1, true), e(3, 1, 5)]),
        0x4F53_7841
    );
    assert_eq!(enc("fmul", &[s(1), s(2), e(3, 2, 2)]), 0x5F83_9841);
    assert_eq!(
        enc("bfmlalt", &[v(1, 2, true), v(2, 1, true), e(3, 1, 6)]),
        0x4FE3_F841
    );
}

/// The element forms (`dup` by element, `smov`, `umov`), the widening and
/// narrowing shifts the database names with an `Rx` destination or a fixed
/// size over the form's arrangements, its `fcvtn{2}` rows with the
/// arrangements swapped and `fcvtxn2` spelled `fcvtx2`, and an FP8 form.
/// A conversion of the wrong direction is no fcvtn. The words are the
/// assembler's.
#[test]
fn element_and_conversion_rows_encode_as_the_assembler_does() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let e = |num: u8, size: u8, index: u8| Opnd::VecElem { num, size, index };
    let imm = Opnd::Imm;
    assert_eq!(enc("fcvtn", &[v(1, 1, false), v(2, 2, true)]), 0x0E21_6841);
    assert_eq!(enc("fcvtn", &[v(1, 2, false), v(2, 3, true)]), 0x0E61_6841);
    assert_eq!(enc("fcvtn2", &[v(1, 1, true), v(2, 2, true)]), 0x4E21_6841);
    assert_eq!(enc("fcvtxn2", &[v(1, 2, true), v(2, 3, true)]), 0x6E61_6841);
    assert!(encode("fcvtn", &[v(1, 2, true), v(2, 1, false)]).is_err());
    assert_eq!(enc("dup", &[v(1, 1, true), e(2, 1, 5)]), 0x4E16_0441);
    assert_eq!(enc("smov", &[x(1), e(2, 2, 3)]), 0x4E1C_2C41);
    assert_eq!(enc("umov", &[w(1), e(2, 0, 15)]), 0x0E1F_3C41);
    assert_eq!(
        enc("sshll", &[v(1, 1, true), v(2, 0, false), imm(3)]),
        0x0F0B_A441
    );
    assert_eq!(
        enc("ushll2", &[v(1, 3, true), v(2, 2, true), imm(31)]),
        0x6F3F_A441
    );
    assert_eq!(
        enc("sqshrn", &[v(1, 0, false), v(2, 1, true), imm(8)]),
        0x0F08_9441
    );
    let fp8 = [v(1, 1, false), v(2, 0, false), v(3, 0, false)];
    assert_eq!(enc("fdot", &fp8), 0x0E43_FC41);
}

/// The compares with zero (the database's vector `cmeq` rows carry cmle's
/// U), the rows that list the other Q's arrangements (the base word's Q
/// decides), a destructive scalar `Dx` and a byte store. The words are the
/// assembler's.
#[test]
fn zero_compares_and_q_rows_encode_as_the_assembler_does() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let d = |num| Opnd::VReg { num, is_d: true };
    let zero = Opnd::Imm(0);
    assert_eq!(
        enc("cmeq", &[v(1, 0, true), v(2, 0, true), zero]),
        0x4E20_9841
    );
    assert_eq!(
        enc("cmeq", &[v(1, 0, false), v(2, 0, false), zero]),
        0x0E20_9841
    );
    assert_eq!(
        enc("cmge", &[v(1, 2, true), v(2, 2, true), zero]),
        0x6EA0_8841
    );
    assert_eq!(
        enc("cmlt", &[v(1, 2, false), v(2, 2, false), zero]),
        0x0EA0_A841
    );
    assert_eq!(enc("cmeq", &[d(1), d(2), zero]), 0x5EE0_9841);
    let byte3 = [v(1, 0, false), v(2, 0, false), v(3, 0, false)];
    assert_eq!(enc("sqadd", &byte3), 0x0E23_0C41);
    assert_eq!(enc("sqabs", &[v(1, 1, false), v(2, 1, false)]), 0x0E60_7841);
    assert_eq!(enc("sli", &[d(1), d(2), Opnd::Imm(63)]), 0x7F7F_5441);
    let mr = Opnd::MemReg {
        base: 2,
        index: 3,
        option: 0b011,
        shift: None,
    };
    assert_eq!(
        enc("str", &[Opnd::VScalar { num: 1, size: 0 }, mr]),
        0x3C23_6841
    );
}

/// The shift-by-immediate rows put the element size and the amount in
/// immh:immb, and the widening and narrowing ones size their wide operands
/// one step up; the database's `sqrshrun` (sqrshrn's opcode), vector `uqshrn`
/// (no U) and vector `sqxtun` (sqxtn's word) rows are corrected. The words
/// are the assembler's.
#[test]
fn shift_and_narrowing_rows_encode_as_the_assembler_does() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let (b1, h2) = (
        Opnd::VScalar { num: 1, size: 0 },
        Opnd::VScalar { num: 2, size: 1 },
    );
    let d = |num| Opnd::VReg { num, is_d: true };
    let imm = Opnd::Imm;
    assert_eq!(enc("sqrshrun", &[b1, h2, imm(1)]), 0x7F0F_8C41);
    assert_eq!(
        enc("sqrshrun", &[v(1, 0, false), v(2, 1, true), imm(3)]),
        0x2F0D_8C41
    );
    assert_eq!(
        enc("sqrshrun2", &[v(1, 2, true), v(2, 3, true), imm(32)]),
        0x6F20_8C41
    );
    assert_eq!(
        enc("uqshrn", &[v(1, 2, false), v(2, 3, true), imm(1)]),
        0x2F3F_9441
    );
    assert_eq!(
        enc("uqshrn2", &[v(1, 0, true), v(2, 1, true), imm(8)]),
        0x6F08_9441
    );
    assert_eq!(enc("sqxtun", &[v(1, 2, false), v(2, 3, true)]), 0x2EA1_2841);
    assert_eq!(enc("sqxtun2", &[v(1, 0, true), v(2, 1, true)]), 0x6E21_2841);
    assert_eq!(
        enc("shl", &[v(1, 3, true), v(2, 3, true), imm(63)]),
        0x4F7F_5441
    );
    assert_eq!(enc("sshr", &[d(1), d(2), imm(64)]), 0x5F40_0441);
    assert!(encode("sshr", &[d(1), d(2), imm(0)]).is_err());
    let wide = [v(1, 0, true), v(2, 1, true), v(3, 1, true)];
    assert_eq!(enc("addhn2", &wide), 0x4E23_4041);
    assert_eq!(
        enc("saddl", &[v(1, 2, true), v(2, 1, false), v(3, 1, false)]),
        0x0E63_0041
    );
}

/// The vector rows the database miscodes, corrected: the bitwise selects
/// without bit 24, `dup` from a GP register with the one-hot imm5 of the
/// S and D sizes, and `fabd` S and D with bit 21 (and Q for 4S). The words
/// are the assembler's.
#[test]
fn vector_rows_encode_as_the_assembler_does() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    let three = |size, q| [v(1, size, q), v(2, size, q), v(3, size, q)];
    for (m, (b8, b16)) in [
        ("bsl", (0x2E63_1C41, 0x6E63_1C41)),
        ("bit", (0x2EA3_1C41, 0x6EA3_1C41)),
        ("bif", (0x2EE3_1C41, 0x6EE3_1C41)),
    ] {
        assert_eq!(enc(m, &three(0, false)), b8, "{m} 8b");
        assert_eq!(enc(m, &three(0, true)), b16, "{m} 16b");
    }
    assert_eq!(enc("dup", &[v(1, 2, false), w(2)]), 0x0E04_0C41);
    assert_eq!(enc("dup", &[v(1, 2, true), w(2)]), 0x4E04_0C41);
    assert_eq!(enc("dup", &[v(1, 3, true), x(2)]), 0x4E08_0C41);
    assert_eq!(enc("fabd", &three(2, false)), 0x2EA3_D441);
    assert_eq!(enc("fabd", &three(2, true)), 0x6EA3_D441);
    assert_eq!(enc("fabd", &three(3, true)), 0x6EE3_D441);
}

/// The scalar ASIMD rows come from the database with its miscoded ones
/// corrected (`sqxtun` carrying `sqxtn`'s word, `facge` / `facgt` D without
/// bit 21, `fsqrt` S and D with the next wider `ftype`); a Q register's
/// register offset scales by 16; and a half-precision form the hand-written
/// arms reject reaches the catalog. The words are the assembler's.
#[test]
fn scalar_simd_rows_encode_as_the_assembler_does() {
    let s = |num| Opnd::VReg { num, is_d: false };
    let d = |num| Opnd::VReg { num, is_d: true };
    let b = |num| Opnd::VScalar { num, size: 0 };
    let h = |num| Opnd::VScalar { num, size: 1 };
    assert_eq!(enc("sqxtun", &[b(1), h(2)]), 0x7E212841);
    assert_eq!(enc("sqxtun", &[s(9), d(10)]), 0x7EA12949);
    assert_eq!(enc("facge", &[d(0), d(0), d(1)]), 0x7E61EC00);
    assert_eq!(enc("facgt", &[d(0), d(1), d(0)]), 0x7EE0EC20);
    assert_eq!(enc("fsqrt", &[s(0), s(1)]), 0x1E21C020);
    assert_eq!(enc("fsqrt", &[d(0), d(1)]), 0x1E61C020);
    let mr = |option: u8, shift: Option<u8>| Opnd::MemReg {
        base: 2,
        index: 7,
        option,
        shift,
    };
    assert_eq!(enc("ldr", &[Opnd::QReg(1), mr(0b110, Some(0))]), 0x3CE7C841);
    assert_eq!(enc("ldr", &[Opnd::QReg(1), mr(0b011, Some(4))]), 0x3CE77841);
    assert_eq!(enc("fcvtzu", &[w(9), h(10)]), 0x1EF90149);
    assert_eq!(enc("fmov", &[h(1), w(2)]), 0x1EE70041);
    assert_eq!(enc("fcvt", &[h(3), d(4)]), 0x1E63C083);
}

#[test]
fn load_store_register_offset() {
    // ldr/str Xt, [Xn, Rm{, <ext> #s}]: option 3 = LSL/UXTX, 6 = SXTW, 2 = UXTW.
    // A shift selects the S bit only at the access-size log2 (3 for X, 2 for W).
    let mr = |index: u8, option: u8, shift: Option<u8>| Opnd::MemReg {
        base: 1,
        index,
        option,
        shift,
    };
    assert_eq!(enc("ldr", &[x(0), mr(2, 0b011, None)]), 0xF8626820);
    assert_eq!(enc("ldr", &[x(0), mr(2, 0b011, Some(3))]), 0xF8627820);
    assert_eq!(enc("str", &[x(0), mr(2, 0b011, None)]), 0xF8226820);
    assert_eq!(enc("str", &[x(0), mr(2, 0b011, Some(3))]), 0xF8227820);
    assert_eq!(enc("ldr", &[w(0), mr(2, 0b011, None)]), 0xB8626820);
    assert_eq!(enc("ldr", &[w(0), mr(2, 0b011, Some(2))]), 0xB8627820);
    assert_eq!(enc("ldr", &[x(0), mr(2, 0b110, None)]), 0xF862C820); // sxtw
    assert_eq!(enc("ldr", &[x(0), mr(2, 0b110, Some(3))]), 0xF862D820);
    assert_eq!(enc("ldr", &[x(0), mr(2, 0b010, None)]), 0xF8624820); // uxtw
    assert_eq!(enc("str", &[w(0), mr(2, 0b010, Some(2))]), 0xB8225820);
    // A shift that is neither zero nor the access-size log2 is rejected.
    assert!(encode("ldr", &[x(0), mr(2, 0b011, Some(2))]).is_err());
    // The subword sizes share the base word `0x38200800 | size<<30 | opc<<22`.
    assert_eq!(enc("ldrb", &[w(0), mr(2, 0b011, None)]), 0x38626820);
    assert_eq!(enc("strb", &[w(0), mr(2, 0b011, None)]), 0x38226820);
    assert_eq!(enc("ldrh", &[w(0), mr(2, 0b011, None)]), 0x78626820);
    assert_eq!(enc("ldrh", &[w(0), mr(2, 0b011, Some(1))]), 0x78627820);
    assert_eq!(enc("strh", &[w(0), mr(2, 0b011, None)]), 0x78226820);
    assert_eq!(enc("ldrsb", &[x(0), mr(2, 0b011, None)]), 0x38A26820);
    assert_eq!(enc("ldrsh", &[x(0), mr(2, 0b011, None)]), 0x78A26820);
    assert_eq!(enc("ldrsw", &[x(0), mr(2, 0b011, None)]), 0xB8A26820);
    assert_eq!(enc("ldrsw", &[x(0), mr(2, 0b011, Some(2))]), 0xB8A27820);
    // A byte access has no scaling shift (log2 zero): a #1 shift is rejected,
    // and a written `lsl #0` is the S = 1 encoding, as the assembler emits.
    assert!(encode("ldrb", &[w(0), mr(2, 0b011, Some(1))]).is_err());
    assert_eq!(enc("ldrb", &[w(0), mr(2, 0b011, Some(0))]), 0x38627820);
    // For wider accesses a written #0 keeps S = 0.
    assert_eq!(enc("ldrh", &[w(0), mr(2, 0b011, Some(0))]), 0x78626820);
}

#[test]
fn load_store_writeback() {
    // Pre-index `[Xn, #off]!` and post-index `[Xn], #off` are distinct
    // catalog shapes taking an unscaled simm9, across every access size.
    // Words match the assembler.
    let pre = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: true,
    };
    let post0 = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    assert_eq!(enc("ldrb", &[w(0), pre(1, 4)]), 0x38404C20);
    assert_eq!(enc("ldrh", &[w(0), pre(1, 4)]), 0x78404C20);
    assert_eq!(enc("strh", &[w(0), pre(1, 2)]), 0x78002C20);
    assert_eq!(enc("strb", &[w(0), pre(1, 255)]), 0x380FFC20);
    assert_eq!(enc("ldrsw", &[x(0), pre(1, -8)]), 0xB89F8C20);
    assert_eq!(enc("str", &[w(0), pre(1, -256)]), 0xB8100C20);
    assert_eq!(enc("ldrsb", &[x(0), post0(1), Opnd::Imm(-4)]), 0x389FC420);
    assert_eq!(enc("ldrsh", &[w(0), post0(1), Opnd::Imm(6)]), 0x78C06420);
    assert_eq!(enc("ldrb", &[w(0), post0(1), Opnd::Imm(-256)]), 0x38500420);
    assert_eq!(enc("strb", &[w(0), post0(1), Opnd::Imm(17)]), 0x38011420);
    assert_eq!(enc("ldr", &[w(0), post0(1), Opnd::Imm(255)]), 0xB84FF420);
    // A post-index offset must ride the trailing operand: an offset inside the
    // brackets has no encoding (it would be silently dropped otherwise).
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    assert!(encode("ldr", &[x(0), mem(1, 8), Opnd::Imm(16)]).is_err());
    // A base-only shape rejects a nonzero offset outright (ldar has no
    // offset field).
    assert!(encode("ldar", &[w(0), mem(1, 8)]).is_err());
    assert!(encode("ldar", &[w(0), mem(1, 0)]).is_ok());
}

#[test]
fn sys_op_dc_ic_tlbi() {
    // The base word carries op1/CRn/CRm/op2 with Rt empty; the encoder ORs in
    // the register operand, or xzr (31) when there is none. Words match clang.
    assert_eq!(enc("dc", &[Opnd::SysOp(0xD50B_7A20), x(0)]), 0xD50B_7A20); // dc cvac, x0
    assert_eq!(enc("dc", &[Opnd::SysOp(0xD50B_7A20)]), 0xD50B_7A3F); // dc cvac (xzr)
    assert_eq!(enc("tlbi", &[Opnd::SysOp(0xD508_8700)]), 0xD508_871F); // tlbi vmalle1
    assert_eq!(enc("tlbi", &[Opnd::SysOp(0xD508_8720), x(3)]), 0xD508_8723); // tlbi vae1, x3
    assert_eq!(enc("ic", &[Opnd::SysOp(0xD508_7100)]), 0xD508_711F); // ic ialluis
    // `at`/`sys` share the same path.
    assert_eq!(enc("at", &[Opnd::SysOp(0xD508_7800), x(0)]), 0xD508_7800); // at s1e1r, x0
    assert_eq!(enc("sys", &[Opnd::SysOp(0xD50B_7A20), x(0)]), 0xD50B_7A20); // sys #3,c7,c10,#1,x0
    assert_eq!(enc("sys", &[Opnd::SysOp(0xD50B_7E20)]), 0xD50B_7E3F); // sys #3,c7,c14,#1 (xzr)
}

#[test]
fn conditional_compare() {
    // ccmp/ccmn Xn, Xm|#imm5, #nzcv, cond -- cond at bit 12, nzcv at bit 0.
    assert_eq!(
        enc("ccmp", &[x(0), x(1), Opnd::Imm(0), Opnd::Cond(0)]),
        0xFA41_0000
    ); // eq
    assert_eq!(
        enc("ccmp", &[x(0), Opnd::Imm(5), Opnd::Imm(2), Opnd::Cond(1)]),
        0xFA45_1802
    ); // #5, ne
    assert_eq!(
        enc("ccmn", &[x(0), x(1), Opnd::Imm(4), Opnd::Cond(10)]),
        0xBA41_A004
    ); // ge
    assert_eq!(
        enc("ccmp", &[w(0), w(1), Opnd::Imm(0), Opnd::Cond(0)]),
        0x7A41_0000
    ); // 32-bit
}

#[test]
fn bitfield_aliases() {
    // Xd, Xn, #lsb, #width. Extract keeps immr=lsb, imms=lsb+width-1; insert
    // sets immr=-lsb mod regsize, imms=width-1. Words match the assembler.
    let i = Opnd::Imm;
    assert_eq!(enc("ubfx", &[x(0), x(1), i(4), i(8)]), 0xD344_2C20);
    assert_eq!(enc("sbfx", &[x(0), x(1), i(4), i(8)]), 0x9344_2C20);
    assert_eq!(enc("bfxil", &[x(0), x(1), i(4), i(8)]), 0xB344_2C20);
    assert_eq!(enc("ubfiz", &[x(0), x(1), i(4), i(8)]), 0xD37C_1C20);
    assert_eq!(enc("sbfiz", &[x(0), x(1), i(4), i(8)]), 0x937C_1C20);
    assert_eq!(enc("bfi", &[x(0), x(1), i(4), i(8)]), 0xB37C_1C20);
    assert_eq!(enc("ubfx", &[w(0), w(1), i(4), i(8)]), 0x5304_2C20); // 32-bit
    // The base ubfm goes through the catalog with raw immr/imms.
    assert_eq!(enc("ubfm", &[x(0), x(1), i(4), i(11)]), 0xD344_2C20);
    // A field running past the register width is rejected.
    assert!(encode("ubfx", &[w(0), w(1), i(28), i(8)]).is_err());
    assert!(encode("bfi", &[x(0), w(1), i(4), i(8)]).is_err()); // mixed widths
}

#[test]
fn prefetch() {
    // prfm <prfop>, [Xn{, #off | , Rm}]: the prfop code fills the Rt slot; the
    // immediate offset is scaled by 8, the register offset feeds Rm.
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    assert_eq!(enc("prfm", &[Opnd::Imm(0), mem(1, 0)]), 0xF980_0020); // pldl1keep, [x1]
    assert_eq!(enc("prfm", &[Opnd::Imm(19), mem(1, 16)]), 0xF980_0833); // pstl2strm, #16
    let mr = Opnd::MemReg {
        base: 1,
        index: 2,
        option: 0b011,
        shift: None,
    };
    assert_eq!(enc("prfm", &[Opnd::Imm(2), mr]), 0xF8A2_6822); // pldl2keep, [x1, x2]
    // An offset the scaled field cannot hold -- not a multiple of the access
    // size, or negative -- takes the unscaled `prfum` sibling.
    assert_eq!(enc("prfm", &[Opnd::Imm(0), mem(1, 4)]), 0xF880_4020);
    assert_eq!(enc("prfum", &[Opnd::Imm(0), mem(1, 4)]), 0xF880_4020);
    assert_eq!(enc("prfm", &[Opnd::Imm(9), mem(30, -8)]), 0xF89F_83C9); // plil1strm
}

/// The top-half moves of FMOV (general): `fmov Vd.D[1], Xn` and `fmov Xd,
/// Vn.D[1]`. Words from llvm-mc 18.
#[test]
fn fmov_top_half_of_a_vector() {
    let d1 = |num| Opnd::VecElem {
        num,
        size: 3,
        index: 1,
    };
    let xzr = Opnd::Reg {
        num: 31,
        is64: true,
        sp: false,
    };
    assert_eq!(enc("fmov", &[d1(0), x(1)]), 0x9EAF_0020);
    assert_eq!(enc("fmov", &[d1(31), xzr]), 0x9EAF_03FF);
    assert_eq!(enc("fmov", &[d1(7), x(30)]), 0x9EAF_03C7);
    assert_eq!(enc("fmov", &[x(2), d1(3)]), 0x9EAE_0062);
    assert_eq!(enc("fmov", &[x(30), d1(31)]), 0x9EAE_03FE);
    assert_eq!(enc("fmov", &[xzr, d1(5)]), 0x9EAE_00BF);
    // Only lane 1 of a D-element view, only a 64-bit register.
    let lane = |size, index| Opnd::VecElem {
        num: 0,
        size,
        index,
    };
    assert!(encode("fmov", &[lane(3, 0), x(1)]).is_err());
    assert!(encode("fmov", &[lane(2, 1), x(1)]).is_err());
    assert!(encode("fmov", &[lane(3, 1), w(1)]).is_err());
    assert!(encode("fmov", &[w(1), lane(3, 1)]).is_err());
    assert!(encode("fmov", &[lane(3, 1), sp(true)]).is_err());
}

#[test]
fn fmov_gp_fp() {
    let d = |num: u8| Opnd::VReg { num, is_d: true };
    let s = |num: u8| Opnd::VReg { num, is_d: false };
    assert_eq!(enc("fmov", &[x(0), d(0)]), 0x9E66_0000); // Xd, Dn
    assert_eq!(enc("fmov", &[d(0), x(0)]), 0x9E67_0000); // Dd, Xn
    assert_eq!(enc("fmov", &[w(0), s(0)]), 0x1E26_0000); // Wd, Sn
    assert_eq!(enc("fmov", &[s(0), w(0)]), 0x1E27_0000); // Sd, Wn
    assert_eq!(enc("fmov", &[d(0), d(1)]), 0x1E60_4020); // Dd, Dn
    assert_eq!(enc("fmov", &[s(0), s(1)]), 0x1E20_4020); // Sd, Sn
    assert_eq!(enc("fmov", &[x(3), d(5)]), 0x9E66_00A3);
    // A width mismatch (X<->S or W<->D) has no encoding.
    assert!(encode("fmov", &[x(0), s(0)]).is_err());
    assert!(encode("fmov", &[d(0), w(0)]).is_err());
    // The zero register, never the stack pointer.
    assert!(encode("fmov", &[d(0), sp(true)]).is_err());
    assert!(encode("fmov", &[sp(true), d(0)]).is_err());
}

#[test]
fn fp_arithmetic() {
    let d = |num: u8| Opnd::VReg { num, is_d: true };
    let s = |num: u8| Opnd::VReg { num, is_d: false };
    // Two-source: type bit 22 selects double, opcode sits at bit 12.
    assert_eq!(enc("fmul", &[d(0), d(1), d(2)]), 0x1E62_0820);
    assert_eq!(enc("fdiv", &[d(0), d(1), d(2)]), 0x1E62_1820);
    assert_eq!(enc("fadd", &[d(0), d(1), d(2)]), 0x1E62_2820);
    assert_eq!(enc("fsub", &[d(0), d(1), d(2)]), 0x1E62_3820);
    assert_eq!(enc("fmax", &[d(0), d(1), d(2)]), 0x1E62_4820);
    assert_eq!(enc("fnmul", &[d(0), d(1), d(2)]), 0x1E62_8820);
    assert_eq!(enc("fadd", &[s(0), s(1), s(2)]), 0x1E22_2820); // single
    // One-source: single = double base less the type bit.
    assert_eq!(enc("fabs", &[d(0), d(1)]), 0x1E60_C020);
    assert_eq!(enc("fneg", &[d(0), d(1)]), 0x1E61_4020);
    assert_eq!(enc("fsqrt", &[d(0), d(1)]), 0x1E61_C020);
    assert_eq!(enc("fneg", &[s(0), s(1)]), 0x1E21_4020);
    // fcmp/fcmpe set the flags; the result field is the compare opcode: the
    // register form is zero, `#0.0` sets bit 3, and `fcmpe` adds bit 4.
    assert_eq!(enc("fcmp", &[d(1), d(2)]), 0x1E62_2020);
    assert_eq!(enc("fcmp", &[s(1), s(2)]), 0x1E22_2020);
    assert_eq!(enc("fcmp", &[d(1), Opnd::Imm(0)]), 0x1E60_2028); // fcmp d1, #0.0
    assert_eq!(enc("fcmp", &[s(1), Opnd::Imm(0)]), 0x1E20_2028);
    assert_eq!(enc("fcmpe", &[d(1), d(2)]), 0x1E62_2030);
    assert_eq!(enc("fcmpe", &[d(1), Opnd::Imm(0)]), 0x1E60_2038);
    // Mismatched widths and a GP operand have no encoding.
    assert!(encode("fadd", &[d(0), s(1), d(2)]).is_err());
    assert!(encode("fadd", &[d(0), d(1), x(2)]).is_err());
}

#[test]
fn fp_conversions() {
    let d = |num: u8| Opnd::VReg { num, is_d: true };
    let s = |num: u8| Opnd::VReg { num, is_d: false };
    // int -> fp: sf (int width) at bit 31, type (fp width) at bit 22.
    assert_eq!(enc("scvtf", &[d(0), x(1)]), 0x9E62_0020);
    assert_eq!(enc("scvtf", &[s(0), w(1)]), 0x1E22_0020);
    assert_eq!(enc("scvtf", &[d(0), w(1)]), 0x1E62_0020); // int32 -> double
    assert_eq!(enc("scvtf", &[s(0), x(1)]), 0x9E22_0020); // int64 -> single
    assert_eq!(enc("ucvtf", &[d(0), x(1)]), 0x9E63_0020);
    // fp -> int (toward zero).
    assert_eq!(enc("fcvtzs", &[x(0), d(1)]), 0x9E78_0020);
    assert_eq!(enc("fcvtzs", &[w(0), s(1)]), 0x1E38_0020);
    assert_eq!(enc("fcvtzs", &[w(0), d(1)]), 0x1E78_0020);
    assert_eq!(enc("fcvtzu", &[x(0), d(1)]), 0x9E79_0020);
    // fp size conversion.
    assert_eq!(enc("fcvt", &[s(0), d(1)]), 0x1E62_4020); // double -> single
    assert_eq!(enc("fcvt", &[d(0), s(1)]), 0x1E22_C020); // single -> double
    // fcvt needs different widths; a swapped register file has no encoding.
    assert!(encode("fcvt", &[d(0), d(1)]).is_err());
    assert!(encode("scvtf", &[x(0), d(1)]).is_err());
}

#[test]
fn fp_load_store() {
    let d = |num: u8| Opnd::VReg { num, is_d: true };
    let s = |num: u8| Opnd::VReg { num, is_d: false };
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    // Immediate offset scaled by the access size (8 for d, 4 for s).
    assert_eq!(enc("ldr", &[d(0), mem(1, 0)]), 0xFD40_0020);
    assert_eq!(enc("ldr", &[d(0), mem(1, 16)]), 0xFD40_0820);
    assert_eq!(enc("str", &[d(0), mem(1, 8)]), 0xFD00_0420);
    assert_eq!(enc("ldr", &[s(0), mem(1, 0)]), 0xBD40_0020);
    assert_eq!(enc("str", &[s(0), mem(1, 4)]), 0xBD00_0420);
    // Register offset (option 3 = LSL, S selects the size scale).
    let mr = |shift| Opnd::MemReg {
        base: 1,
        index: 2,
        option: 0b011,
        shift,
    };
    assert_eq!(enc("ldr", &[d(0), mr(None)]), 0xFC62_6820);
    assert_eq!(enc("str", &[d(0), mr(Some(3))]), 0xFC22_7820);
    // A misaligned offset falls back to the unscaled form.
    assert_eq!(enc("ldr", &[d(0), mem(1, 4)]), 0xFC40_4020); // ldur d0, [x1, #4]
    // The 128-bit `qN` register: immediate offset scaled by 16, register offset
    // with the size-4 shift.
    let q = Opnd::QReg;
    assert_eq!(enc("ldr", &[q(0), mem(1, 0)]), 0x3DC0_0020);
    assert_eq!(enc("ldr", &[q(0), mem(1, 16)]), 0x3DC0_0420);
    assert_eq!(enc("str", &[q(0), mem(1, 32)]), 0x3D80_0820);
    assert_eq!(enc("ldr", &[q(0), mem(1, 65520)]), 0x3DFF_FC20); // max uimm12
    assert_eq!(enc("ldr", &[q(0), mr(None)]), 0x3CE2_6820);
    assert_eq!(enc("ldr", &[q(0), mr(Some(4))]), 0x3CE2_7820);
    assert_eq!(enc("ldr", &[q(0), mem(1, 8)]), 0x3CC0_8020); // ldur q0, [x1, #8]
    // The byte and half scalar views `bN`/`hN`; a written `lsl #0` on a byte
    // access is the S = 1 form, as the assembler encodes it.
    let b = |num: u8| Opnd::VScalar { num, size: 0 };
    let h = |num: u8| Opnd::VScalar { num, size: 1 };
    assert_eq!(enc("ldr", &[b(0), mem(1, 1)]), 0x3D40_0420);
    assert_eq!(enc("str", &[b(0), mem(1, 3)]), 0x3D00_0C20);
    assert_eq!(enc("ldr", &[h(0), mem(1, 2)]), 0x7D40_0420);
    assert_eq!(enc("str", &[h(0), mem(1, 4)]), 0x7D00_0820);
    assert_eq!(enc("ldr", &[b(0), mr(None)]), 0x3C62_6820);
    assert_eq!(enc("ldr", &[b(0), mr(Some(0))]), 0x3C62_7820);
    assert_eq!(enc("ldr", &[h(0), mr(Some(1))]), 0x7C62_7820);
    assert_eq!(enc("str", &[h(0), mr(None)]), 0x7C22_6820);
    assert_eq!(enc("ldr", &[h(0), mem(1, 1)]), 0x7C40_1020); // ldur h0, [x1, #1]
}

/// An FP/SIMD offset that is negative, misaligned, or beyond the scaled uimm12
/// range takes the unscaled simm9 group, which `ldur`/`stur` also name
/// directly.
#[test]
fn fp_load_store_unscaled() {
    let q = Opnd::QReg;
    let d = |num: u8| Opnd::VReg { num, is_d: true };
    let s = |num: u8| Opnd::VReg { num, is_d: false };
    let b = |num: u8| Opnd::VScalar { num, size: 0 };
    let h = |num: u8| Opnd::VScalar { num, size: 1 };
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    // Negative offsets written as `ldr`/`str`.
    assert_eq!(enc("ldr", &[q(0), mem(1, -16)]), 0x3CDF_0020); // ldr q0, [x1, #-16]
    assert_eq!(enc("str", &[q(0), mem(1, -16)]), 0x3C9F_0020); // str q0, [x1, #-16]
    assert_eq!(enc("ldr", &[q(0), mem(1, -1)]), 0x3CDF_F020); // ldr q0, [x1, #-1]
    assert_eq!(enc("ldr", &[q(0), mem(1, -256)]), 0x3CD0_0020); // min simm9
    assert_eq!(enc("ldr", &[d(0), mem(1, -8)]), 0xFC5F_8020); // ldr d0, [x1, #-8]
    assert_eq!(enc("ldr", &[s(0), mem(1, -4)]), 0xBC5F_C020); // ldr s0, [x1, #-4]
    assert_eq!(enc("str", &[s(0), mem(1, -4)]), 0xBC1F_C020); // str s0, [x1, #-4]
    assert_eq!(enc("ldr", &[b(0), mem(1, -1)]), 0x3C5F_F020); // ldr b0, [x1, #-1]
    assert_eq!(enc("ldr", &[h(0), mem(1, -2)]), 0x7C5F_E020); // ldr h0, [x1, #-2]
    assert_eq!(enc("ldr", &[q(31), mem(31, -256)]), 0x3CD0_03FF); // ldr q31, [sp, #-256]
    // A positive offset inside simm9 but not a multiple of the access size.
    assert_eq!(enc("ldr", &[q(0), mem(1, 255)]), 0x3CCF_F020); // ldr q0, [x1, #255]
    // The `ldur`/`stur` spellings name the same encoding, aligned or not.
    assert_eq!(enc("ldur", &[q(0), mem(1, -16)]), 0x3CDF_0020);
    assert_eq!(enc("ldur", &[q(0), mem(1, 16)]), 0x3CC1_0020);
    assert_eq!(enc("stur", &[q(0), mem(1, 16)]), 0x3C81_0020);
    assert_eq!(enc("ldur", &[b(3), mem(2, -3)]), 0x3C5F_D043);
    assert_eq!(enc("ldur", &[h(4), mem(2, -6)]), 0x7C5F_A044);
    assert_eq!(enc("stur", &[s(5), mem(2, -4)]), 0xBC1F_C045);
    assert_eq!(enc("ldur", &[d(6), mem(2, -8)]), 0xFC5F_8046);
    // An offset that fits neither form has no encoding.
    assert!(encode("str", &[q(7), mem(0, 300)]).is_err());
    assert!(encode("ldr", &[q(0), mem(1, 65536)]).is_err());
    assert!(encode("ldr", &[d(0), mem(1, -257)]).is_err());
    // `ldur`/`stur` have no register-offset or writeback form.
    assert!(
        encode(
            "ldur",
            &[
                q(0),
                Opnd::MemReg {
                    base: 1,
                    index: 2,
                    option: 3,
                    shift: None,
                },
            ],
        )
        .is_err()
    );
    assert!(
        encode(
            "stur",
            &[
                q(0),
                Opnd::Mem {
                    base: 1,
                    off: 16,
                    pre: true,
                },
            ],
        )
        .is_err()
    );
}

#[test]
fn fp_load_store_writeback() {
    let q = Opnd::QReg;
    let d = |num: u8| Opnd::VReg { num, is_d: true };
    let s = |num: u8| Opnd::VReg { num, is_d: false };
    let b = |num: u8| Opnd::VScalar { num, size: 0 };
    let h = |num: u8| Opnd::VScalar { num, size: 1 };
    // Post-index: the address operand carries no offset, the trailing
    // immediate does. imm9 is an unscaled signed byte count.
    let post = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    let i = Opnd::Imm;
    assert_eq!(enc("str", &[q(7), post(0), i(16)]), 0x3C81_0407); // str q7, [x0], #16
    assert_eq!(enc("ldr", &[q(0), post(1), i(16)]), 0x3CC1_0420); // ldr q0, [x1], #16
    assert_eq!(enc("str", &[q(7), post(0), i(-16)]), 0x3C9F_0407); // str q7, [x0], #-16
    assert_eq!(enc("str", &[s(2), post(0), i(4)]), 0xBC00_4402); // str s2, [x0], #4
    assert_eq!(enc("ldr", &[d(3), post(1), i(8)]), 0xFC40_8423); // ldr d3, [x1], #8
    assert_eq!(enc("str", &[b(4), post(0), i(1)]), 0x3C00_1404); // str b4, [x0], #1
    assert_eq!(enc("ldr", &[h(5), post(1), i(2)]), 0x7C40_2425); // ldr h5, [x1], #2
    assert_eq!(enc("str", &[q(31), post(31), i(255)]), 0x3C8F_F7FF); // str q31, [sp], #255
    // Pre-index: the offset rides the address operand and mode is 11.
    let pre = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: true,
    };
    assert_eq!(enc("str", &[q(7), pre(0, 16)]), 0x3C81_0C07); // str q7, [x0, #16]!
    assert_eq!(enc("ldr", &[q(0), pre(1, 16)]), 0x3CC1_0C20); // ldr q0, [x1, #16]!
    assert_eq!(enc("ldr", &[q(31), pre(31, -256)]), 0x3CD0_0FFF); // ldr q31, [sp, #-256]!
    assert_eq!(enc("str", &[s(0), pre(1, -4)]), 0xBC1F_CC20); // str s0, [x1, #-4]!
    assert_eq!(enc("ldr", &[d(0), pre(1, -8)]), 0xFC5F_8C20); // ldr d0, [x1, #-8]!
    assert_eq!(enc("ldr", &[h(0), pre(3, -2)]), 0x7C5F_EC60); // ldr h0, [x3, #-2]!
    assert_eq!(enc("str", &[b(0), post(2), i(-1)]), 0x3C1F_F440); // str b0, [x2], #-1
    // imm9 is unscaled and bounded; an offset inside the brackets of a
    // post-index form has no encoding.
    assert!(encode("ldr", &[q(31), post(31), i(256)]).is_err());
    assert!(encode("str", &[q(0), post(1), i(-257)]).is_err());
    assert!(encode("ldr", &[q(0), pre(1, 256)]).is_err());
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    assert!(encode("ldr", &[q(0), mem(1, 8), i(16)]).is_err());
}

#[test]
fn simd_vector() {
    // `vN.T`: size is the element-size log2, q the 128- vs 64-bit register.
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    // dup Vd.T, Rn: imm5 carries the element size (one-hot); Q the register.
    assert_eq!(enc("dup", &[v(0, 2, true), w(1)]), 0x4E04_0C20); // v0.4s, w1
    assert_eq!(enc("dup", &[v(0, 0, false), w(1)]), 0x0E01_0C20); // v0.8b, w1
    assert_eq!(enc("dup", &[v(0, 3, true), x(1)]), 0x4E08_0C20); // v0.2d, x1
    // Three-same integer add/sub/mul.
    assert_eq!(
        enc("add", &[v(0, 2, true), v(1, 2, true), v(2, 2, true)]),
        0x4EA2_8420
    );
    assert_eq!(
        enc("add", &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]),
        0x4E22_8420
    );
    assert_eq!(
        enc("sub", &[v(0, 2, true), v(1, 2, true), v(2, 2, true)]),
        0x6EA2_8420
    );
    assert_eq!(
        enc("mul", &[v(0, 2, true), v(1, 2, true), v(2, 2, true)]),
        0x4EA2_9C20
    );
    // `mov Vd.T, Vn.T` (vector ORR alias; reference-assembler words).
    assert_eq!(enc("mov", &[v(0, 0, true), v(1, 0, true)]), 0x4EA1_1C20);
    assert_eq!(enc("mov", &[v(5, 0, false), v(9, 0, false)]), 0x0EA9_1D25);
    assert_eq!(enc("mov", &[v(31, 0, true), v(30, 0, true)]), 0x4EBE_1FDF);
    assert_eq!(enc("mov", &[v(0, 1, true), v(1, 1, true)]), 0x4EA1_1C20);
    assert!(encode("mov", &[v(0, 1, true), v(1, 2, true)]).is_err());
    // Polynomial multiply (byte arrangement only).
    assert_eq!(
        enc("pmul", &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]),
        0x6E22_9C20
    );
    assert_eq!(
        enc("pmul", &[v(5, 0, false), v(6, 0, false), v(7, 0, false)]),
        0x2E27_9CC5
    );
    assert_eq!(
        enc("pmul", &[v(31, 0, true), v(30, 0, true), v(29, 0, true)]),
        0x6E3D_9FDF
    );
    assert!(encode("pmul", &[v(0, 1, true), v(1, 1, true), v(2, 1, true)]).is_err());
    // SHA3 eor3 (three-source xor, .16b only).
    assert_eq!(
        enc(
            "eor3",
            &[v(0, 0, true), v(1, 0, true), v(2, 0, true), v(3, 0, true)]
        ),
        0xCE02_0C20
    );
    assert_eq!(
        enc(
            "eor3",
            &[
                v(31, 0, true),
                v(30, 0, true),
                v(29, 0, true),
                v(28, 0, true)
            ]
        ),
        0xCE1D_73DF
    );
    assert!(
        encode(
            "eor3",
            &[
                v(0, 0, false),
                v(1, 0, false),
                v(2, 0, false),
                v(3, 0, false)
            ]
        )
        .is_err()
    );
    // Compares and min/max (also three-same, on .4s here).
    let t = |m: &str| enc(m, &[v(0, 2, true), v(1, 2, true), v(2, 2, true)]);
    assert_eq!(t("cmeq"), 0x6EA2_8C20);
    assert_eq!(t("cmgt"), 0x4EA2_3420);
    assert_eq!(t("cmge"), 0x4EA2_3C20);
    assert_eq!(t("cmhi"), 0x6EA2_3420);
    assert_eq!(t("cmhs"), 0x6EA2_3C20);
    assert_eq!(t("cmtst"), 0x4EA2_8C20);
    assert_eq!(t("smax"), 0x4EA2_6420);
    assert_eq!(t("smin"), 0x4EA2_6C20);
    assert_eq!(t("umax"), 0x6EA2_6420);
    assert_eq!(t("umin"), 0x6EA2_6C20);
    // Logical (byte arrangement only).
    assert_eq!(
        enc("and", &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]),
        0x4E22_1C20
    );
    assert_eq!(
        enc("orr", &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]),
        0x4EA2_1C20
    );
    assert_eq!(
        enc("eor", &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]),
        0x6E22_1C20
    );
    let b = |m: &str| enc(m, &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]);
    assert_eq!(b("bic"), 0x4E62_1C20);
    assert_eq!(b("orn"), 0x4EE2_1C20);
    // Mismatched arrangements and a non-byte logical op are rejected; GP `add`
    // and `bic` (register operands) still reach the catalog.
    assert!(encode("add", &[v(0, 2, true), v(1, 0, true), v(2, 2, true)]).is_err());
    assert!(encode("and", &[v(0, 2, true), v(1, 2, true), v(2, 2, true)]).is_err());
    assert_eq!(enc("add", &[x(0), x(1), x(2)]), 0x8B02_0020);
    assert_eq!(enc("bic", &[x(0), x(1), x(2)]), 0x8A22_0020);
}

/// `cmtst Vd.T, Vn.T, Vm.T` is the U = 0 sibling of the register `cmeq` and
/// covers every arrangement.
#[test]
fn simd_cmtst() {
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    assert_eq!(
        enc("cmtst", &[v(0, 0, true), v(7, 0, true), v(8, 0, true)]),
        0x4E28_8CE0 // cmtst v0.16b, v7.16b, v8.16b
    );
    assert_eq!(
        enc("cmtst", &[v(0, 0, false), v(1, 0, false), v(2, 0, false)]),
        0x0E22_8C20 // cmtst v0.8b, v1.8b, v2.8b
    );
    assert_eq!(
        enc("cmtst", &[v(0, 1, false), v(1, 1, false), v(2, 1, false)]),
        0x0E62_8C20 // cmtst v0.4h, v1.4h, v2.4h
    );
    assert_eq!(
        enc("cmtst", &[v(3, 1, true), v(4, 1, true), v(5, 1, true)]),
        0x4E65_8C83 // cmtst v3.8h, v4.8h, v5.8h
    );
    assert_eq!(
        enc("cmtst", &[v(0, 2, false), v(1, 2, false), v(2, 2, false)]),
        0x0EA2_8C20 // cmtst v0.2s, v1.2s, v2.2s
    );
    assert_eq!(
        enc("cmtst", &[v(0, 3, true), v(1, 3, true), v(2, 3, true)]),
        0x4EE2_8C20 // cmtst v0.2d, v1.2d, v2.2d
    );
    // `.1d` is reserved and mismatched arrangements have no encoding.
    assert!(encode("cmtst", &[v(0, 3, false), v(1, 3, false), v(2, 3, false)]).is_err());
    assert!(encode("cmtst", &[v(0, 2, true), v(1, 2, false), v(2, 2, true)]).is_err());
}

#[test]
fn fp_vector() {
    let s4 = |m: &str| {
        enc(
            m,
            &[
                Opnd::VecReg {
                    num: 0,
                    size: 2,
                    q: true,
                },
                Opnd::VecReg {
                    num: 1,
                    size: 2,
                    q: true,
                },
                Opnd::VecReg {
                    num: 2,
                    size: 2,
                    q: true,
                },
            ],
        )
    };
    // FP three-same on .4s; sz bit selects double, each base bakes the opcode.
    assert_eq!(s4("fadd"), 0x4E22_D420);
    assert_eq!(s4("fsub"), 0x4EA2_D420);
    assert_eq!(s4("fmul"), 0x6E22_DC20);
    assert_eq!(s4("fdiv"), 0x6E22_FC20);
    assert_eq!(s4("fmax"), 0x4E22_F420);
    assert_eq!(s4("fmin"), 0x4EA2_F420);
    assert_eq!(s4("fcmeq"), 0x4E22_E420);
    assert_eq!(s4("fcmgt"), 0x6EA2_E420);
    assert_eq!(s4("fcmge"), 0x6E22_E420);
    // The sz bit for .2d, the Q bit for .2s.
    let d2 = |n: u8| Opnd::VecReg {
        num: n,
        size: 3,
        q: true,
    };
    assert_eq!(enc("fadd", &[d2(0), d2(1), d2(2)]), 0x4E62_D420);
    let s2 = |n: u8| Opnd::VecReg {
        num: n,
        size: 2,
        q: false,
    };
    assert_eq!(enc("fadd", &[s2(0), s2(1), s2(2)]), 0x0E22_D420);
    // FP vector needs 2s/4s/2d; a byte arrangement is rejected. Scalar fadd
    // (VReg operands) still reaches the scalar arm.
    let b8 = |n: u8| Opnd::VecReg {
        num: n,
        size: 0,
        q: false,
    };
    assert!(encode("fadd", &[b8(0), b8(1), b8(2)]).is_err());
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    assert_eq!(enc("fadd", &[d(0), d(1), d(2)]), 0x1E62_2820);
}

/// The halving, rounding-halving, shift-by-register, absolute-difference
/// accumulate and pairwise max/min three-same ops; the halving ops and the
/// pairwise forms have no 64-bit lanes. Words from clang's assembler.
#[test]
fn vector_three_same_integer_families() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    assert_eq!(
        enc("shadd", &[v(1, 0, false), v(2, 0, false), v(3, 0, false)]),
        0x0E23_0441
    );
    assert_eq!(
        enc("uhadd", &[v(1, 2, true), v(2, 2, true), v(3, 2, true)]),
        0x6EA3_0441
    );
    assert_eq!(
        enc("srhadd", &[v(1, 1, true), v(2, 1, true), v(3, 1, true)]),
        0x4E63_1441
    );
    assert_eq!(
        enc("urhadd", &[v(1, 0, true), v(2, 0, true), v(3, 0, true)]),
        0x6E23_1441
    );
    assert_eq!(
        enc("shsub", &[v(1, 2, false), v(2, 2, false), v(3, 2, false)]),
        0x0EA3_2441
    );
    assert_eq!(
        enc("uhsub", &[v(1, 1, false), v(2, 1, false), v(3, 1, false)]),
        0x2E63_2441
    );
    assert_eq!(
        enc("sshl", &[v(1, 3, true), v(2, 3, true), v(3, 3, true)]),
        0x4EE3_4441
    );
    assert_eq!(
        enc("ushl", &[v(1, 0, false), v(2, 0, false), v(3, 0, false)]),
        0x2E23_4441
    );
    assert_eq!(
        enc("sqshl", &[v(1, 2, true), v(2, 2, true), v(3, 2, true)]),
        0x4EA3_4C41
    );
    assert_eq!(
        enc("uqshl", &[v(1, 1, true), v(2, 1, true), v(3, 1, true)]),
        0x6E63_4C41
    );
    assert_eq!(
        enc("srshl", &[v(1, 0, true), v(2, 0, true), v(3, 0, true)]),
        0x4E23_5441
    );
    assert_eq!(
        enc("urshl", &[v(1, 3, true), v(2, 3, true), v(3, 3, true)]),
        0x6EE3_5441
    );
    assert_eq!(
        enc("saba", &[v(1, 1, true), v(2, 1, true), v(3, 1, true)]),
        0x4E63_7C41
    );
    assert_eq!(
        enc("uaba", &[v(1, 2, false), v(2, 2, false), v(3, 2, false)]),
        0x2EA3_7C41
    );
    assert_eq!(
        enc("smaxp", &[v(1, 0, false), v(2, 0, false), v(3, 0, false)]),
        0x0E23_A441
    );
    assert_eq!(
        enc("umaxp", &[v(1, 2, true), v(2, 2, true), v(3, 2, true)]),
        0x6EA3_A441
    );
    assert_eq!(
        enc("sminp", &[v(1, 1, false), v(2, 1, false), v(3, 1, false)]),
        0x0E63_AC41
    );
    assert_eq!(
        enc("uminp", &[v(1, 2, false), v(2, 2, false), v(3, 2, false)]),
        0x2EA3_AC41
    );
    assert!(encode("shadd", &[v(1, 3, true), v(2, 3, true), v(3, 3, true)]).is_err());
    assert!(encode("smaxp", &[v(1, 3, true), v(2, 3, true), v(3, 3, true)]).is_err());
}

/// The scalar three-same forms over d (and s for the saturating ops); the
/// compares and shifts have no s form. Words from clang's assembler.
#[test]
fn scalar_three_same() {
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    let s = |n: u8| Opnd::VReg {
        num: n,
        is_d: false,
    };
    assert_eq!(enc("cmeq", &[d(1), d(2), d(3)]), 0x7EE3_8C41);
    assert_eq!(enc("cmtst", &[d(1), d(2), d(3)]), 0x5EE3_8C41);
    assert_eq!(enc("cmgt", &[d(1), d(2), d(3)]), 0x5EE3_3441);
    assert_eq!(enc("cmge", &[d(1), d(2), d(3)]), 0x5EE3_3C41);
    assert_eq!(enc("cmhi", &[d(1), d(2), d(3)]), 0x7EE3_3441);
    assert_eq!(enc("cmhs", &[d(1), d(2), d(3)]), 0x7EE3_3C41);
    assert_eq!(enc("sqadd", &[d(1), d(2), d(3)]), 0x5EE3_0C41);
    assert_eq!(enc("uqadd", &[d(1), d(2), d(3)]), 0x7EE3_0C41);
    assert_eq!(enc("sqsub", &[d(1), d(2), d(3)]), 0x5EE3_2C41);
    assert_eq!(enc("uqsub", &[d(1), d(2), d(3)]), 0x7EE3_2C41);
    assert_eq!(enc("sqadd", &[s(1), s(2), s(3)]), 0x5EA3_0C41);
    assert_eq!(enc("sshl", &[d(1), d(2), d(3)]), 0x5EE3_4441);
    assert_eq!(enc("ushl", &[d(1), d(2), d(3)]), 0x7EE3_4441);
    assert_eq!(enc("srshl", &[d(1), d(2), d(3)]), 0x5EE3_5441);
    assert_eq!(enc("urshl", &[d(1), d(2), d(3)]), 0x7EE3_5441);
    assert_eq!(enc("sqshl", &[d(1), d(2), d(3)]), 0x5EE3_4C41);
    assert_eq!(enc("uqshl", &[d(1), d(2), d(3)]), 0x7EE3_4C41);
    assert_eq!(enc("add", &[d(0), d(1), d(2)]), 0x5EE2_8420);
    assert_eq!(enc("sub", &[d(0), d(1), d(2)]), 0x7EE2_8420);
    assert_eq!(enc("add", &[d(7), d(7), d(16)]), 0x5EF0_84E7);
    assert!(encode("add", &[s(1), s(2), s(3)]).is_err());
    assert!(encode("cmeq", &[s(1), s(2), s(3)]).is_err());
    assert!(encode("mul", &[d(1), d(2), d(3)]).is_err());
}

/// The leading-bit counts, the saturating sign ops and the FP estimates,
/// vector and scalar. Words from clang's assembler.
#[test]
fn vector_one_source_counts_and_estimates() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    let s = |n: u8| Opnd::VReg {
        num: n,
        is_d: false,
    };
    assert_eq!(enc("clz", &[v(1, 2, true), v(2, 2, true)]), 0x6EA0_4841);
    assert_eq!(enc("cls", &[v(1, 0, false), v(2, 0, false)]), 0x0E20_4841);
    assert_eq!(enc("sqabs", &[v(1, 3, true), v(2, 3, true)]), 0x4EE0_7841);
    assert_eq!(enc("sqneg", &[v(1, 1, true), v(2, 1, true)]), 0x6E60_7841);
    assert_eq!(enc("frecpe", &[v(1, 2, true), v(2, 2, true)]), 0x4EA1_D841);
    assert_eq!(enc("frecpe", &[v(1, 3, true), v(2, 3, true)]), 0x4EE1_D841);
    assert_eq!(
        enc("frsqrte", &[v(1, 2, false), v(2, 2, false)]),
        0x2EA1_D841
    );
    assert_eq!(enc("abs", &[d(1), d(2)]), 0x5EE0_B841);
    assert_eq!(enc("neg", &[d(1), d(2)]), 0x7EE0_B841);
    assert_eq!(enc("sqabs", &[d(1), d(2)]), 0x5EE0_7841);
    assert_eq!(enc("sqneg", &[d(1), d(2)]), 0x7EE0_7841);
    assert_eq!(enc("frecpe", &[d(1), d(2)]), 0x5EE1_D841);
    assert_eq!(enc("urecpe", &[v(1, 2, true), v(2, 2, true)]), 0x4EA1_C841);
    assert_eq!(
        enc("shll", &[v(1, 1, true), v(2, 0, false), Opnd::Imm(8)]),
        0x2E21_3841
    );
    assert_eq!(
        enc("shll2", &[v(1, 2, true), v(2, 1, true), Opnd::Imm(16)]),
        0x6E61_3841
    );
    assert_eq!(
        enc("shll", &[v(1, 3, true), v(2, 2, false), Opnd::Imm(32)]),
        0x2EA1_3841
    );
    assert!(encode("shll", &[v(1, 1, true), v(2, 0, false), Opnd::Imm(7)]).is_err());
    assert_eq!(
        enc("sadalp", &[v(1, 1, false), v(2, 0, false)]),
        0x0E20_6841
    );
    assert_eq!(enc("uadalp", &[v(1, 3, true), v(2, 2, true)]), 0x6EA0_6841);
    assert_eq!(
        enc("sqshlu", &[v(1, 0, true), v(2, 0, true), Opnd::Imm(3)]),
        0x6F0B_6441
    );
    assert_eq!(enc("sqshlu", &[d(1), d(2), Opnd::Imm(5)]), 0x7F45_6441);
    let v3 = |op: &str, s: u8, q: bool| enc(op, &[v(1, s, q), v(2, s, q), v(3, s, q)]);
    assert_eq!(v3("fmaxnm", 2, true), 0x4E23_C441);
    assert_eq!(v3("fminnm", 3, true), 0x4EE3_C441);
    assert_eq!(v3("fmaxp", 2, false), 0x2E23_F441);
    assert_eq!(v3("fminp", 2, true), 0x6EA3_F441);
    assert_eq!(v3("fmaxnmp", 3, true), 0x6E63_C441);
    assert_eq!(v3("fminnmp", 2, true), 0x6EA3_C441);
    assert_eq!(v3("fmulx", 2, true), 0x4E23_DC41);
    let e = |num: u8, size: u8, index: u8| Opnd::VecElem { num, size, index };
    assert_eq!(
        enc("sdot", &[v(1, 2, true), v(2, 0, true), v(3, 0, true)]),
        0x4E83_9441
    );
    assert_eq!(
        enc("udot", &[v(1, 2, false), v(2, 0, false), v(3, 0, false)]),
        0x2E83_9441
    );
    assert_eq!(
        enc("sdot", &[v(1, 2, true), v(2, 0, true), e(19, 2, 3)]),
        0x4FB3_E841
    );
    assert_eq!(
        enc("udot", &[v(1, 2, false), v(2, 0, false), e(3, 2, 1)]),
        0x2FA3_E041
    );
    assert_eq!(
        enc("usdot", &[v(1, 2, true), v(2, 0, true), v(3, 0, true)]),
        0x4E83_9C41
    );
    assert_eq!(
        enc("usdot", &[v(1, 2, false), v(2, 0, false), e(3, 2, 2)]),
        0x0F83_F841
    );
    assert_eq!(
        enc("sudot", &[v(1, 2, true), v(2, 0, true), e(19, 2, 1)]),
        0x4F33_F041
    );
    assert_eq!(
        enc("smmla", &[v(1, 2, true), v(2, 0, true), v(3, 0, true)]),
        0x4E83_A441
    );
    assert_eq!(
        enc("ummla", &[v(1, 2, true), v(2, 0, true), v(3, 0, true)]),
        0x6E83_A441
    );
    assert_eq!(
        enc("usmmla", &[v(1, 2, true), v(2, 0, true), v(3, 0, true)]),
        0x4E83_AC41
    );
    assert!(encode("sudot", &[v(1, 2, true), v(2, 0, true), v(3, 0, true)]).is_err());
    assert_eq!(
        enc("mul", &[v(1, 1, false), v(2, 1, false), e(3, 1, 5)]),
        0x0F53_8841
    );
    assert_eq!(
        enc("mla", &[v(1, 2, true), v(2, 2, true), e(19, 2, 3)]),
        0x6FB3_0841
    );
    assert_eq!(
        enc("mls", &[v(1, 1, true), v(2, 1, true), e(15, 1, 7)]),
        0x6F7F_4841
    );
    assert_eq!(
        enc("sqdmulh", &[v(1, 2, true), v(2, 2, true), e(20, 2, 1)]),
        0x4FB4_C041
    );
    assert_eq!(
        enc("sqrdmulh", &[v(1, 1, true), v(2, 1, true), e(3, 1, 2)]),
        0x4F63_D041
    );
    assert_eq!(
        enc("sqrdmlah", &[v(1, 1, false), v(2, 1, false), e(3, 1, 6)]),
        0x2F63_D841
    );
    assert_eq!(
        enc("sqrdmlsh", &[v(1, 2, true), v(2, 2, true), e(17, 2, 2)]),
        0x6F91_F841
    );
    assert_eq!(
        enc("fmul", &[v(1, 2, true), v(2, 2, true), e(18, 2, 3)]),
        0x4FB2_9841
    );
    assert_eq!(
        enc("fmul", &[v(1, 3, true), v(2, 3, true), e(18, 3, 1)]),
        0x4FD2_9841
    );
    assert_eq!(enc("fmul", &[d(1), d(2), e(18, 3, 1)]), 0x5FD2_9841);
    assert_eq!(
        enc("fmla", &[v(1, 2, false), v(2, 2, false), e(3, 2, 1)]),
        0x0FA3_1041
    );
    assert_eq!(
        enc("fmls", &[v(1, 3, true), v(2, 3, true), e(31, 3, 0)]),
        0x4FDF_5041
    );
    assert_eq!(
        enc("fmulx", &[v(1, 2, true), v(2, 2, true), e(3, 2, 2)]),
        0x6F83_9841
    );
    assert_eq!(enc("fmla", &[d(1), d(2), e(3, 3, 1)]), 0x5FC3_1841);
    assert_eq!(enc("fmulx", &[d(1), d(2), e(19, 3, 0)]), 0x7FD3_9041);
    assert_eq!(
        enc("sqdmull", &[v(1, 2, true), v(2, 1, false), e(3, 1, 7)]),
        0x0F73_B841
    );
    assert_eq!(
        enc("sqdmlal2", &[v(1, 3, true), v(2, 2, true), e(21, 2, 3)]),
        0x4FB5_3841
    );
    assert_eq!(
        enc("sqdmlsl", &[v(1, 2, true), v(2, 1, false), e(3, 1, 1)]),
        0x0F53_7041
    );
    assert!(encode("mul", &[v(1, 1, true), v(2, 1, true), e(16, 1, 0)]).is_err());
    assert_eq!(v3("sqdmulh", 1, true), 0x4E63_B441);
    assert_eq!(v3("sqrdmulh", 2, false), 0x2EA3_B441);
    assert_eq!(v3("sqrdmlah", 1, false), 0x2E43_8441);
    assert_eq!(v3("sqrdmlsh", 2, true), 0x6E83_8C41);
    assert_eq!(
        enc("sqdmull", &[v(1, 2, true), v(2, 1, false), v(3, 1, false)]),
        0x0E63_D041
    );
    assert_eq!(
        enc("sqdmull2", &[v(1, 3, true), v(2, 2, true), v(3, 2, true)]),
        0x4EA3_D041
    );
    assert_eq!(
        enc("sqdmlal", &[v(1, 3, true), v(2, 2, false), v(3, 2, false)]),
        0x0EA3_9041
    );
    assert_eq!(
        enc("sqdmlsl2", &[v(1, 2, true), v(2, 1, true), v(3, 1, true)]),
        0x4E63_B041
    );
    assert_eq!(enc("fmulx", &[d(1), d(2), d(3)]), 0x5E63_DC41);
    assert_eq!(enc("fabd", &[d(1), d(2), d(3)]), 0x7EE3_D441);
    assert_eq!(enc("fabd", &[s(1), s(2), s(3)]), 0x7EA3_D441);
    assert_eq!(enc("fmaxnm", &[d(1), d(2), d(3)]), 0x1E63_6841);
    assert_eq!(enc("fminnm", &[d(1), d(2), d(3)]), 0x1E63_7841);
    assert_eq!(enc("fmaxv", &[s(1), v(2, 2, true)]), 0x6E30_F841);
    assert_eq!(enc("fminv", &[s(1), v(2, 2, true)]), 0x6EB0_F841);
    assert_eq!(enc("fmaxnmv", &[s(1), v(2, 2, true)]), 0x6E30_C841);
    assert_eq!(enc("fminnmv", &[s(1), v(2, 2, true)]), 0x6EB0_C841);
    let i = Opnd::Imm;
    assert_eq!(
        enc("scvtf", &[v(1, 2, true), v(2, 2, true), i(3)]),
        0x4F3D_E441
    );
    assert_eq!(
        enc("ucvtf", &[v(1, 3, true), v(2, 3, true), i(64)]),
        0x6F40_E441
    );
    assert_eq!(
        enc("fcvtzs", &[v(1, 2, false), v(2, 2, false), i(1)]),
        0x0F3F_FC41
    );
    assert_eq!(
        enc("fcvtzu", &[v(1, 2, true), v(2, 2, true), i(32)]),
        0x6F20_FC41
    );
    assert_eq!(enc("scvtf", &[d(1), d(2), i(5)]), 0x5F7B_E441);
    assert_eq!(enc("fcvtzu", &[d(1), d(2), i(7)]), 0x7F79_FC41);
    assert_eq!(enc("fcvtns", &[v(1, 2, true), v(2, 2, true)]), 0x4E21_A841);
    assert_eq!(enc("fcvtnu", &[v(1, 3, true), v(2, 3, true)]), 0x6E61_A841);
    assert_eq!(
        enc("fcvtms", &[v(1, 2, false), v(2, 2, false)]),
        0x0E21_B841
    );
    assert_eq!(enc("fcvtps", &[v(1, 3, true), v(2, 3, true)]), 0x4EE1_A841);
    assert_eq!(enc("fcvtau", &[v(1, 3, true), v(2, 3, true)]), 0x6E61_C841);
    assert_eq!(enc("fcvtns", &[d(1), d(2)]), 0x5E61_A841);
    assert_eq!(enc("fcvtzs", &[d(1), d(2)]), 0x5EE1_B841);
    assert_eq!(enc("ucvtf", &[d(1), d(2)]), 0x7E61_D841);
    assert!(encode("fcvtns", &[v(1, 2, true), v(2, 2, true), i(3)]).is_err());
    assert_eq!(v3("facge", 2, true), 0x6E23_EC41);
    assert_eq!(v3("facgt", 3, true), 0x6EE3_EC41);
    assert_eq!(enc("facge", &[d(1), d(2), d(3)]), 0x7E63_EC41);
    assert_eq!(enc("facgt", &[s(1), s(2), s(3)]), 0x7EA3_EC41);
    assert_eq!(
        enc("addhn", &[v(1, 0, false), v(2, 1, true), v(3, 1, true)]),
        0x0E23_4041
    );
    assert_eq!(
        enc("raddhn", &[v(1, 1, false), v(2, 2, true), v(3, 2, true)]),
        0x2E63_4041
    );
    assert_eq!(
        enc("subhn", &[v(1, 2, false), v(2, 3, true), v(3, 3, true)]),
        0x0EA3_6041
    );
    assert_eq!(
        enc("rsubhn", &[v(1, 0, false), v(2, 1, true), v(3, 1, true)]),
        0x2E23_6041
    );
    assert_eq!(enc("suqadd", &[v(1, 0, true), v(2, 0, true)]), 0x4E20_3841);
    assert_eq!(enc("usqadd", &[v(1, 2, true), v(2, 2, true)]), 0x6EA0_3841);
    assert_eq!(enc("suqadd", &[d(1), d(2)]), 0x5EE0_3841);
    assert_eq!(enc("usqadd", &[d(1), d(2)]), 0x7EE0_3841);
    assert_eq!(enc("frecpx", &[s(1), s(2)]), 0x5EA1_F841);
    assert_eq!(enc("frecpx", &[d(1), d(2)]), 0x5EE1_F841);
    assert_eq!(enc("fcvtxn", &[v(1, 2, false), v(2, 3, true)]), 0x2E61_6841);
    assert_eq!(enc("fcvtxn2", &[v(1, 2, true), v(2, 3, true)]), 0x6E61_6841);
    assert_eq!(v3("sqrshl", 0, false), 0x0E23_5C41);
    assert_eq!(v3("uqrshl", 3, true), 0x6EE3_5C41);
    assert_eq!(enc("sqrshl", &[d(1), d(2), d(3)]), 0x5EE3_5C41);
    let z = Opnd::Imm(0);
    assert_eq!(enc("cmeq", &[v(1, 2, true), v(2, 2, true), z]), 0x4EA0_9841);
    assert_eq!(
        enc("cmge", &[v(1, 0, false), v(2, 0, false), z]),
        0x2E20_8841
    );
    assert_eq!(enc("cmgt", &[v(1, 3, true), v(2, 3, true), z]), 0x4EE0_8841);
    assert_eq!(enc("cmle", &[v(1, 1, true), v(2, 1, true), z]), 0x6E60_9841);
    assert_eq!(enc("cmlt", &[v(1, 0, true), v(2, 0, true), z]), 0x4E20_A841);
    assert_eq!(enc("cmlt", &[d(1), d(2), z]), 0x5EE0_A841);
    assert_eq!(
        enc("fcmge", &[v(1, 3, true), v(2, 3, true), z]),
        0x6EE0_C841
    );
    assert_eq!(
        enc("fcmgt", &[v(1, 2, false), v(2, 2, false), z]),
        0x0EA0_C841
    );
    assert_eq!(
        enc("fcmle", &[v(1, 2, true), v(2, 2, true), z]),
        0x6EA0_D841
    );
    assert_eq!(enc("fcmeq", &[d(1), d(2), z]), 0x5EE0_D841);
    assert_eq!(enc("fcmlt", &[s(1), s(2), z]), 0x5EA0_E841);
    assert!(encode("cmeq", &[s(1), s(2), z]).is_err());
    assert_eq!(
        enc("ursqrte", &[v(1, 2, false), v(2, 2, false)]),
        0x2EA1_C841
    );
    assert_eq!(enc("frsqrte", &[d(1), d(2)]), 0x7EE1_D841);
    assert_eq!(enc("frecpe", &[s(1), s(2)]), 0x5EA1_D841);
    assert!(encode("clz", &[v(1, 3, true), v(2, 3, true)]).is_err());
    assert!(encode("abs", &[s(1), s(2)]).is_err());
    // The half-precision vector form (FEAT_FP16).
    assert_eq!(enc("frecpe", &[v(1, 1, true), v(2, 1, true)]), 0x4EF9_D841);
}

/// The Newton-Raphson steps frecps/frsqrts, vector and scalar.
#[test]
fn fp_reciprocal_steps() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    let s = |n: u8| Opnd::VReg {
        num: n,
        is_d: false,
    };
    assert_eq!(
        enc("frecps", &[v(1, 2, true), v(2, 2, true), v(3, 2, true)]),
        0x4E23_FC41
    );
    assert_eq!(
        enc("frsqrts", &[v(1, 3, true), v(2, 3, true), v(3, 3, true)]),
        0x4EE3_FC41
    );
    assert_eq!(enc("frecps", &[d(1), d(2), d(3)]), 0x5E63_FC41);
    assert_eq!(enc("frsqrts", &[s(1), s(2), s(3)]), 0x5EA3_FC41);
}

/// The accumulating, rounding and saturating shifts by immediate, vector and
/// d scalar, and the scalar shift-and-insert. Words from clang's assembler.
#[test]
fn vector_and_scalar_shift_immediate_families() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    assert_eq!(
        enc("ssra", &[v(1, 0, false), v(2, 0, false), Opnd::Imm(3)]),
        0x0F0D_1441
    );
    assert_eq!(
        enc("usra", &[v(1, 3, true), v(2, 3, true), Opnd::Imm(64)]),
        0x6F40_1441
    );
    assert_eq!(
        enc("srshr", &[v(1, 1, false), v(2, 1, false), Opnd::Imm(16)]),
        0x0F10_2441
    );
    assert_eq!(
        enc("urshr", &[v(1, 2, true), v(2, 2, true), Opnd::Imm(1)]),
        0x6F3F_2441
    );
    assert_eq!(
        enc("srsra", &[v(1, 0, true), v(2, 0, true), Opnd::Imm(8)]),
        0x4F08_3441
    );
    assert_eq!(
        enc("ursra", &[v(1, 2, false), v(2, 2, false), Opnd::Imm(5)]),
        0x2F3B_3441
    );
    assert_eq!(
        enc("sqshl", &[v(1, 1, true), v(2, 1, true), Opnd::Imm(15)]),
        0x4F1F_7441
    );
    assert_eq!(
        enc("uqshl", &[v(1, 0, false), v(2, 0, false), Opnd::Imm(0)]),
        0x2F08_7441
    );
    assert_eq!(enc("ssra", &[d(1), d(2), Opnd::Imm(3)]), 0x5F7D_1441);
    assert_eq!(enc("usra", &[d(1), d(2), Opnd::Imm(64)]), 0x7F40_1441);
    assert_eq!(enc("srshr", &[d(1), d(2), Opnd::Imm(1)]), 0x5F7F_2441);
    assert_eq!(enc("urshr", &[d(1), d(2), Opnd::Imm(33)]), 0x7F5F_2441);
    assert_eq!(enc("srsra", &[d(1), d(2), Opnd::Imm(7)]), 0x5F79_3441);
    assert_eq!(enc("ursra", &[d(1), d(2), Opnd::Imm(2)]), 0x7F7E_3441);
    assert_eq!(enc("sqshl", &[d(1), d(2), Opnd::Imm(63)]), 0x5F7F_7441);
    assert_eq!(enc("uqshl", &[d(1), d(2), Opnd::Imm(0)]), 0x7F40_7441);
    assert_eq!(enc("sli", &[d(1), d(2), Opnd::Imm(3)]), 0x7F43_5441);
    assert_eq!(enc("sri", &[d(1), d(2), Opnd::Imm(64)]), 0x7F40_4441);
    assert!(encode("ssra", &[v(1, 0, false), v(2, 0, false), Opnd::Imm(0)]).is_err());
    assert!(encode("sqshl", &[v(1, 0, false), v(2, 0, false), Opnd::Imm(8)]).is_err());
    assert!(encode("sri", &[d(1), d(2), Opnd::Imm(0)]).is_err());
    assert!(encode("sli", &[d(1), d(2), Opnd::Imm(64)]).is_err());
}

/// The pairwise scalar sum, the long pairwise adds and the wide add and
/// subtract. Words from clang's assembler.
#[test]
fn pairwise_long_and_wide() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    assert_eq!(enc("addp", &[d(1), v(2, 3, true)]), 0x5EF1_B841);
    assert_eq!(
        enc("saddlp", &[v(1, 1, false), v(2, 0, false)]),
        0x0E20_2841
    );
    assert_eq!(enc("uaddlp", &[v(1, 2, true), v(2, 1, true)]), 0x6E60_2841);
    assert_eq!(
        enc("saddlp", &[v(1, 3, false), v(2, 2, false)]),
        0x0EA0_2841
    );
    assert_eq!(enc("uaddlp", &[v(1, 3, true), v(2, 2, true)]), 0x6EA0_2841);
    assert_eq!(
        enc("saddw", &[v(1, 1, true), v(2, 1, true), v(3, 0, false)]),
        0x0E23_1041
    );
    assert_eq!(
        enc("uaddw2", &[v(1, 2, true), v(2, 2, true), v(3, 1, true)]),
        0x6E63_1041
    );
    assert_eq!(
        enc("ssubw", &[v(1, 3, true), v(2, 3, true), v(3, 2, false)]),
        0x0EA3_3041
    );
    assert_eq!(
        enc("usubw2", &[v(1, 1, true), v(2, 1, true), v(3, 0, true)]),
        0x6E23_3041
    );
    assert!(encode("saddlp", &[v(1, 1, false), v(2, 0, true)]).is_err());
    assert!(encode("saddw", &[v(1, 1, true), v(2, 1, true), v(3, 0, true)]).is_err());
    assert!(encode("saddw2", &[v(1, 1, true), v(2, 1, true), v(3, 0, false)]).is_err());
}

/// The lane conversions, the words clang's assembler gives `v1, v2`.
#[test]
fn fp_vector_conversions() {
    let reg = |num: u8, (size, q): (u8, bool)| Opnd::VecReg { num, size, q };
    let v = |size: u8, q: bool| [reg(1, (size, q)), reg(2, (size, q))];
    assert_eq!(enc("scvtf", &v(2, false)), 0x0E21_D841);
    assert_eq!(enc("scvtf", &v(2, true)), 0x4E21_D841);
    assert_eq!(enc("scvtf", &v(3, true)), 0x4E61_D841);
    assert_eq!(enc("ucvtf", &v(2, true)), 0x6E21_D841);
    assert_eq!(enc("ucvtf", &v(3, true)), 0x6E61_D841);
    assert_eq!(enc("fcvtzs", &v(2, false)), 0x0EA1_B841);
    assert_eq!(enc("fcvtzs", &v(2, true)), 0x4EA1_B841);
    assert_eq!(enc("fcvtzs", &v(3, true)), 0x4EE1_B841);
    assert_eq!(enc("fcvtzu", &v(2, true)), 0x6EA1_B841);
    assert_eq!(enc("fcvtzu", &v(3, true)), 0x6EE1_B841);
    assert_eq!(enc("scvtf", &v(1, true)), 0x4E79_D841);
    let pair = |dst: (u8, bool), src: (u8, bool)| [reg(1, dst), reg(2, src)];
    assert_eq!(enc("fcvtl", &pair((3, true), (2, false))), 0x0E61_7841);
    assert_eq!(enc("fcvtl2", &pair((3, true), (2, true))), 0x4E61_7841);
    assert_eq!(enc("fcvtn", &pair((2, false), (3, true))), 0x0E61_6841);
    assert_eq!(enc("fcvtn2", &pair((2, true), (3, true))), 0x4E61_6841);
    assert!(encode("fcvtl", &pair((3, true), (2, true))).is_err());
}

#[test]
fn scalar_shift_and_shift_left_long() {
    // The AdvSIMD scalar shifts by immediate take the 64-bit element only;
    // sshll/ushll take esize + shift over the source element size, and
    // sxtl/uxtl are their shift-0 aliases.
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    assert_eq!(enc("shl", &[d(8), d(8), Opnd::Imm(56)]), 0x5F78_5508);
    assert_eq!(enc("ushr", &[d(29), d(22), Opnd::Imm(26)]), 0x7F66_06DD);
    assert_eq!(enc("ushr", &[d(0), d(1), Opnd::Imm(64)]), 0x7F40_0420);
    assert_eq!(enc("sshr", &[d(2), d(3), Opnd::Imm(1)]), 0x5F7F_0462);
    assert!(encode("shl", &[d(0), d(1), Opnd::Imm(64)]).is_err());
    assert!(encode("ushr", &[d(0), d(1), Opnd::Imm(0)]).is_err());
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    assert_eq!(enc("uxtl", &[v(28, 2, true), v(28, 1, false)]), 0x2F10_A79C);
    assert_eq!(enc("uxtl2", &[v(1, 1, true), v(2, 0, true)]), 0x6F08_A441);
    assert_eq!(enc("sxtl", &[v(0, 3, true), v(1, 2, false)]), 0x0F20_A420);
    let ushll = [v(0, 1, true), v(1, 0, false), Opnd::Imm(7)];
    assert_eq!(enc("ushll", &ushll), 0x2F0F_A420);
    let sshll2 = [v(3, 3, true), v(4, 2, true), Opnd::Imm(31)];
    assert_eq!(enc("sshll2", &sshll2), 0x4F3F_A483);
    assert!(encode("uxtl", &[v(0, 2, true), v(1, 2, true)]).is_err());
    assert!(encode("uxtl2", &[v(0, 2, true), v(1, 1, false)]).is_err());
    assert!(encode("ushll", &[v(0, 1, true), v(1, 0, false), Opnd::Imm(8)]).is_err());
}

#[test]
fn vector_shift() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let sh = |m: &str, size: u8, q: bool, amt: i64| {
        enc(m, &[v(0, size, q), v(1, size, q), Opnd::Imm(amt)])
    };
    // shl: immh:immb = esize + shift; the arrangement rides the field, not a size
    // slot. shift 0..esize-1 is valid.
    assert_eq!(sh("shl", 2, true, 3), 0x4F23_5420); // .4s #3
    assert_eq!(sh("shl", 0, true, 1), 0x4F09_5420); // .16b #1
    assert_eq!(sh("shl", 3, true, 7), 0x4F47_5420); // .2d #7
    assert_eq!(sh("shl", 1, true, 5), 0x4F15_5420); // .8h #5
    assert_eq!(sh("shl", 2, true, 0), 0x4F20_5420); // .4s #0 (min)
    // sshr/ushr: immh:immb = 2*esize - shift; U at bit 29 picks unsigned. shift
    // 1..esize is valid (esize is the max, not esize-1).
    assert_eq!(sh("sshr", 2, true, 3), 0x4F3D_0420);
    assert_eq!(sh("ushr", 2, true, 3), 0x6F3D_0420);
    assert_eq!(sh("sshr", 0, true, 8), 0x4F08_0420); // .16b #8 (max)
    assert_eq!(sh("ushr", 3, true, 64), 0x6F40_0420); // .2d #64 (max)
    assert_eq!(sh("sshr", 2, true, 32), 0x4F20_0420); // .4s #32 (max)
    // Out-of-range amounts and the reserved .1d arrangement are rejected.
    assert!(encode("shl", &[v(0, 2, true), v(1, 2, true), Opnd::Imm(32)]).is_err());
    assert!(encode("sshr", &[v(0, 2, true), v(1, 2, true), Opnd::Imm(0)]).is_err());
    assert!(encode("sshr", &[v(0, 2, true), v(1, 2, true), Opnd::Imm(33)]).is_err());
    assert!(encode("shl", &[v(0, 3, false), v(1, 3, false), Opnd::Imm(1)]).is_err());
    // shrn/rshrn narrow while shifting: immh:immb is 2*esize - shift over the
    // DESTINATION element size, the source being one size wider and always
    // 128-bit; the `2` form writes the upper half.
    let nr = |m: &str, ds: u8, dq: bool, amt: i64, rd: u8, rn: u8| {
        enc(m, &[v(rd, ds, dq), v(rn, ds + 1, true), Opnd::Imm(amt)])
    };
    assert_eq!(nr("shrn", 2, false, 26, 30, 21), 0x0F26_86BE);
    assert_eq!(nr("shrn", 0, false, 1, 0, 1), 0x0F0F_8420);
    assert_eq!(nr("shrn2", 0, true, 8, 2, 3), 0x4F08_8462);
    assert_eq!(nr("rshrn", 1, false, 16, 4, 5), 0x0F10_8CA4);
    assert_eq!(nr("rshrn2", 2, true, 32, 6, 7), 0x4F20_8CE6);
    assert_eq!(nr("shrn", 1, false, 7, 8, 9), 0x0F19_8528);
    assert_eq!(nr("rshrn2", 1, true, 3, 10, 11), 0x4F1D_8D6A);
    // The `2` form needs the 128-bit destination and the base form the 64-bit
    // one; the source must be one size wider and 128-bit; the amount is
    // 1..esize of the destination.
    assert!(encode("shrn", &[v(0, 2, true), v(1, 3, true), Opnd::Imm(4)]).is_err());
    assert!(encode("shrn2", &[v(0, 2, false), v(1, 3, true), Opnd::Imm(4)]).is_err());
    assert!(encode("shrn", &[v(0, 2, false), v(1, 3, false), Opnd::Imm(4)]).is_err());
    assert!(encode("shrn", &[v(0, 2, false), v(1, 2, true), Opnd::Imm(4)]).is_err());
    assert!(encode("shrn", &[v(0, 2, false), v(1, 3, true), Opnd::Imm(0)]).is_err());
    assert!(encode("shrn", &[v(0, 2, false), v(1, 3, true), Opnd::Imm(33)]).is_err());
}

/// Widening multiply by one element of the second source.
#[test]
fn vector_widening_by_element() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let e = |n: u8, size: u8, index: u8| Opnd::VecElem {
        num: n,
        size,
        index,
    };
    // Word elements: the index is H:L and M carries Vm's high bit, so Vm spans
    // v0..v31.
    assert_eq!(
        enc("umull", &[v(23, 3, true), v(14, 2, false), e(7, 2, 2)]),
        0x2F87_A9D7
    );
    assert_eq!(
        enc("umlal", &[v(19, 3, true), v(11, 2, false), e(6, 2, 0)]),
        0x2F86_2173
    );
    assert_eq!(
        enc("umull2", &[v(3, 3, true), v(14, 2, true), e(31, 2, 3)]),
        0x6FBF_A9C3
    );
    assert_eq!(
        enc("umlsl", &[v(7, 3, true), v(8, 2, false), e(16, 2, 1)]),
        0x2FB0_6107
    );
    assert_eq!(
        enc("umlal2", &[v(13, 3, true), v(14, 2, true), e(20, 2, 0)]),
        0x6F94_21CD
    );
    assert_eq!(
        enc("smull2", &[v(15, 3, true), v(16, 2, true), e(17, 2, 2)]),
        0x4F91_AA0F
    );
    assert_eq!(
        enc("smlsl", &[v(20, 3, true), v(21, 2, false), e(22, 2, 3)]),
        0x0FB6_6AB4
    );
    // Halfword elements: the index is H:L:M, which leaves Vm four bits.
    assert_eq!(
        enc("smull", &[v(0, 2, true), v(1, 1, false), e(15, 1, 7)]),
        0x0F7F_A820
    );
    assert_eq!(
        enc("smlal2", &[v(5, 2, true), v(6, 1, true), e(15, 1, 5)]),
        0x4F5F_28C5
    );
    assert_eq!(
        enc("smlsl2", &[v(9, 2, true), v(10, 1, true), e(3, 1, 2)]),
        0x4F63_6149
    );
    assert_eq!(
        enc("smlal", &[v(11, 2, true), v(12, 1, false), e(0, 1, 0)]),
        0x0F40_218B
    );
    assert_eq!(
        enc("umlsl2", &[v(18, 2, true), v(19, 1, true), e(14, 1, 6)]),
        0x6F6E_6A72
    );
    // A halfword element selects Vm from v0..v15; the destination must be one
    // size wider and 128-bit; the element size must match the sources; and the
    // `2` form reads 128-bit sources.
    assert!(encode("umlal", &[v(3, 2, true), v(14, 1, false), e(16, 1, 0)]).is_err());
    assert!(encode("umull", &[v(3, 2, true), v(14, 2, false), e(7, 2, 0)]).is_err());
    assert!(encode("umull", &[v(3, 3, false), v(14, 2, false), e(7, 2, 0)]).is_err());
    assert!(encode("umull2", &[v(3, 3, true), v(14, 2, false), e(7, 2, 0)]).is_err());
    assert!(encode("umull", &[v(3, 3, true), v(14, 2, false), e(7, 1, 0)]).is_err());
    assert!(encode("umull", &[v(3, 3, true), v(14, 2, false), e(7, 2, 4)]).is_err());
    // Byte and doubleword elements have no by-element widening form.
    assert!(encode("umull", &[v(3, 1, true), v(14, 0, false), e(7, 0, 0)]).is_err());
    assert!(encode("saddl", &[v(3, 3, true), v(14, 2, false), e(7, 2, 0)]).is_err());
}

#[test]
fn vector_lane_transfer() {
    let ve = |n: u8, size: u8, index: u8| Opnd::VecElem {
        num: n,
        size,
        index,
    };
    // umov Rd, Vn.T[i]: imm5 = (index << (size+1)) | (1<<size); the destination
    // width is fixed by the element (W for b/h/s, X for d, Q following).
    assert_eq!(enc("umov", &[w(0), ve(1, 2, 0)]), 0x0E04_3C20); // .s[0]
    assert_eq!(enc("umov", &[w(0), ve(1, 2, 3)]), 0x0E1C_3C20); // .s[3]
    assert_eq!(enc("umov", &[x(0), ve(1, 3, 1)]), 0x4E18_3C20); // .d[1]
    assert_eq!(enc("umov", &[w(0), ve(1, 0, 5)]), 0x0E0B_3C20); // .b[5]
    assert_eq!(enc("umov", &[w(0), ve(1, 1, 2)]), 0x0E0A_3C20); // .h[2]
    // smov Rd, Vn.T[i]: sign-extends; Q follows the chosen destination width.
    assert_eq!(enc("smov", &[w(0), ve(1, 0, 5)]), 0x0E0B_2C20); // Wd <- b
    assert_eq!(enc("smov", &[x(0), ve(1, 1, 2)]), 0x4E0A_2C20); // Xd <- h
    // ins Vd.T[i], Rn (and the `mov` alias): Q fixed, source width follows the
    // element.
    assert_eq!(enc("ins", &[ve(0, 2, 1), w(2)]), 0x4E0C_1C40); // .s[1] <- w2
    assert_eq!(enc("ins", &[ve(0, 3, 1), x(2)]), 0x4E18_1C40); // .d[1] <- x2
    assert_eq!(enc("ins", &[ve(0, 0, 5), w(2)]), 0x4E0B_1C40); // .b[5] <- w2
    assert_eq!(enc("mov", &[ve(0, 2, 1), w(2)]), 0x4E0C_1C40); // alias
    // Width mismatches are rejected: umov of a d element into W, smov whose
    // element is as wide as the destination, ins of a d element from W.
    assert!(encode("umov", &[w(0), ve(1, 3, 0)]).is_err());
    assert!(encode("smov", &[w(0), ve(1, 2, 0)]).is_err());
    assert!(encode("ins", &[ve(0, 3, 0), w(2)]).is_err());
}

#[test]
fn vector_immediate() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    // movi: 8-bit value split abc:defgh; cmode picks element size and shift.
    assert_eq!(enc("movi", &[v(0, 2, true), Opnd::Imm(0)]), 0x4F00_0400); // .4s #0
    assert_eq!(enc("movi", &[v(0, 0, true), Opnd::Imm(0)]), 0x4F00_E400); // .16b #0
    assert_eq!(enc("movi", &[v(0, 2, true), Opnd::Imm(1)]), 0x4F00_0420); // .4s #1
    assert_eq!(enc("movi", &[v(0, 2, true), Opnd::Imm(0xFF)]), 0x4F07_07E0); // .4s #0xff
    assert_eq!(enc("movi", &[v(0, 1, true), Opnd::Imm(2)]), 0x4F00_8440); // .8h #2
    assert_eq!(enc("movi", &[v(0, 3, true), Opnd::Imm(0)]), 0x6F00_E400); // .2d #0
    // The lsl shift selects the higher-cmode word/half variants.
    assert_eq!(
        enc("movi", &[v(0, 2, true), Opnd::Imm(1), Opnd::Lsl(8)]),
        0x4F00_2420
    );
    assert_eq!(
        enc("movi", &[v(0, 2, true), Opnd::Imm(1), Opnd::Lsl(16)]),
        0x4F00_4420
    );
    // mvni sets the op bit; not defined for byte or .2d.
    assert_eq!(enc("mvni", &[v(0, 2, true), Opnd::Imm(0)]), 0x6F00_0400);
    assert!(encode("mvni", &[v(0, 0, true), Opnd::Imm(0)]).is_err());
    // .2d replicates each immediate bit to a byte; non-0x00/0xFF bytes and an
    // out-of-range 8-bit value are rejected.
    assert!(encode("movi", &[v(0, 3, true), Opnd::Imm(0x1122)]).is_err());
    assert!(encode("movi", &[v(0, 2, true), Opnd::Imm(256)]).is_err());
    assert!(encode("movi", &[v(0, 2, true), Opnd::Imm(1), Opnd::Lsl(20)]).is_err());
    // The logical immediates orr/bic share the group with the odd cmodes; bic
    // sets op (bit 29).
    let li = |m: &str, d: Opnd, imm: i64, sh: u32| {
        if sh == 0 {
            enc(m, &[d, Opnd::Imm(imm)])
        } else {
            enc(m, &[d, Opnd::Imm(imm), Opnd::Lsl(sh)])
        }
    };
    assert_eq!(li("orr", v(27, 2, false), 1, 16), 0x0F00_543B); // orr v27.2s, #1, lsl #16
    assert_eq!(li("orr", v(0, 2, true), 255, 0), 0x4F07_17E0); // orr v0.4s, #255
    assert_eq!(li("orr", v(1, 1, false), 3, 8), 0x0F00_B461); // orr v1.4h, #3, lsl #8
    assert_eq!(li("orr", v(2, 1, true), 3, 0), 0x4F00_9462); // orr v2.8h, #3
    assert_eq!(li("orr", v(0, 2, true), 3, 24), 0x4F00_7460); // orr v0.4s, #3, lsl #24
    assert_eq!(li("bic", v(27, 2, false), 1, 16), 0x2F00_543B); // bic v27.2s, #1, lsl #16
    assert_eq!(li("bic", v(0, 2, true), 255, 0), 0x6F07_17E0); // bic v0.4s, #255
    // Only the half and word arrangements have a logical-immediate form, and
    // the half one shifts by 0 or 8.
    assert!(encode("orr", &[v(0, 0, true), Opnd::Imm(3)]).is_err()); // .16b
    assert!(encode("orr", &[v(0, 3, true), Opnd::Imm(3)]).is_err()); // .2d
    assert!(encode("bic", &[v(0, 1, true), Opnd::Imm(3), Opnd::Lsl(16)]).is_err());
    // The three-register vector logical forms keep their encoding.
    let t = |m: &str| enc(m, &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]);
    assert_eq!(t("orr"), 0x4EA2_1C20); // orr v0.16b, v1.16b, v2.16b
    assert_eq!(t("bic"), 0x4E62_1C20); // bic v0.16b, v1.16b, v2.16b
}

#[test]
fn vector_one_source() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let u = |m: &str, size: u8| enc(m, &[v(0, size, true), v(1, size, true)]);
    // Sign, bitwise, popcount, reverses -- each base bakes U and the opcode.
    assert_eq!(u("abs", 2), 0x4EA0_B820); // .4s
    assert_eq!(u("neg", 2), 0x6EA0_B820);
    assert_eq!(u("not", 0), 0x6E20_5820); // .16b
    assert_eq!(u("cnt", 0), 0x4E20_5820);
    assert_eq!(u("rev64", 2), 0x4EA0_0820);
    assert_eq!(u("rev32", 0), 0x6E20_0820);
    assert_eq!(u("rev16", 0), 0x4E20_1820);
    // FP unary on 2s/4s/2d.
    assert_eq!(u("fneg", 2), 0x6EA0_F820); // .4s
    assert_eq!(u("fabs", 3), 0x4EE0_F820); // .2d
    assert_eq!(u("fsqrt", 2), 0x6EA1_F820);
    // Scalar fneg/fabs (VReg) still reach the scalar arm.
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    assert_eq!(enc("fneg", &[d(0), d(1)]), 0x1E61_4020);
    assert_eq!(enc("fabs", &[d(0), d(1)]), 0x1E60_C020);
    // Element-size bounds: rev16 is byte-only, cnt is byte-only, fneg needs
    // 2s/4s/2d, and .1d is reserved for the all-size ops.
    assert!(encode("rev16", &[v(0, 2, true), v(1, 2, true)]).is_err()); // not .4s
    assert!(encode("cnt", &[v(0, 1, true), v(1, 1, true)]).is_err()); // not .8h
    assert!(encode("fneg", &[v(0, 0, true), v(1, 0, true)]).is_err()); // not .16b
    assert!(encode("neg", &[v(0, 3, false), v(1, 3, false)]).is_err()); // .1d
}

#[test]
fn vector_three_same_batch3() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let t = |m: &str| enc(m, &[v(0, 2, true), v(1, 2, true), v(2, 2, true)]); // .4s
    // Saturating add/sub, multiply-accumulate, absolute difference, pairwise.
    assert_eq!(t("sqadd"), 0x4EA2_0C20);
    assert_eq!(t("uqadd"), 0x6EA2_0C20);
    assert_eq!(t("sqsub"), 0x4EA2_2C20);
    assert_eq!(t("uqsub"), 0x6EA2_2C20);
    assert_eq!(t("mla"), 0x4EA2_9420);
    assert_eq!(t("mls"), 0x6EA2_9420);
    assert_eq!(t("sabd"), 0x4EA2_7420);
    assert_eq!(t("uabd"), 0x6EA2_7420);
    assert_eq!(t("addp"), 0x4EA2_BC20);
    // FP multiply-accumulate, absolute difference, pairwise.
    assert_eq!(t("fmla"), 0x4E22_CC20);
    assert_eq!(t("fmls"), 0x4EA2_CC20);
    assert_eq!(t("fabd"), 0x6EA2_D420);
    assert_eq!(t("faddp"), 0x6E22_D420);
    // Element-size bounds match the ISA: add/addp reach 2d, mul/smax/mla do not,
    // and .1d is reserved.
    assert_eq!(
        enc("add", &[v(0, 3, true), v(1, 3, true), v(2, 3, true)]),
        0x4EE2_8420
    );
    assert!(encode("mul", &[v(0, 3, true), v(1, 3, true), v(2, 3, true)]).is_err());
    assert!(encode("smax", &[v(0, 3, true), v(1, 3, true), v(2, 3, true)]).is_err());
    assert!(encode("mla", &[v(0, 3, true), v(1, 3, true), v(2, 3, true)]).is_err());
    assert!(encode("add", &[v(0, 3, false), v(1, 3, false), v(2, 3, false)]).is_err());
}

#[test]
fn vector_widen_narrow() {
    let vr = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    // Widening (long): dst element is twice the source width; size field is the
    // source width, U selects unsigned, the `2` suffix reads 128-bit sources.
    assert_eq!(
        enc("saddl", &[vr(0, 1, true), vr(1, 0, false), vr(2, 0, false)]),
        0x0E22_0020
    ); // .8h <- .8b
    assert_eq!(
        enc("uaddl", &[vr(0, 1, true), vr(1, 0, false), vr(2, 0, false)]),
        0x2E22_0020
    );
    assert_eq!(
        enc("ssubl", &[vr(0, 2, true), vr(1, 1, false), vr(2, 1, false)]),
        0x0E62_2020
    ); // .4s <- .4h
    assert_eq!(
        enc("smull", &[vr(0, 1, true), vr(1, 0, false), vr(2, 0, false)]),
        0x0E22_C020
    );
    assert_eq!(
        enc("umlal", &[vr(0, 2, true), vr(1, 1, false), vr(2, 1, false)]),
        0x2E62_8020
    );
    assert_eq!(
        enc("smlsl", &[vr(0, 1, true), vr(1, 0, false), vr(2, 0, false)]),
        0x0E22_A020
    );
    // `2` variants read the upper half of 128-bit sources.
    assert_eq!(
        enc("saddl2", &[vr(0, 1, true), vr(1, 0, true), vr(2, 0, true)]),
        0x4E22_0020
    );
    assert_eq!(
        enc("smull2", &[vr(0, 3, true), vr(1, 2, true), vr(2, 2, true)]),
        0x4EA2_C020
    );
    // Narrowing: dst element is half the source; size field is the destination.
    assert_eq!(enc("xtn", &[vr(0, 0, false), vr(1, 1, true)]), 0x0E21_2820); // .8b <- .8h
    assert_eq!(enc("xtn2", &[vr(0, 0, true), vr(1, 1, true)]), 0x4E21_2820); // .16b <- .8h
    assert_eq!(
        enc("sqxtn", &[vr(0, 0, false), vr(1, 1, true)]),
        0x0E21_4820
    );
    assert_eq!(
        enc("uqxtn", &[vr(0, 1, false), vr(1, 2, true)]),
        0x2E61_4820
    ); // .4h <- .4s
    assert_eq!(
        enc("sqxtun", &[vr(0, 0, false), vr(1, 1, true)]),
        0x2E21_2820
    );
    // Bad size relationships are rejected: widen dst not one wider, narrow
    // source not 128-bit, and a `2` form on 64-bit sources.
    assert!(encode("saddl", &[vr(0, 2, true), vr(1, 0, false), vr(2, 0, false)]).is_err());
    assert!(encode("xtn", &[vr(0, 0, false), vr(1, 1, false)]).is_err());
    assert!(
        encode(
            "saddl2",
            &[vr(0, 1, true), vr(1, 0, false), vr(2, 0, false)]
        )
        .is_err()
    );
}

#[test]
fn simd_ld_st_multi() {
    let list = |first: u8, count: u8, size: u8, q: bool| Opnd::VecList {
        first,
        count,
        size,
        q,
    };
    let mem = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    // ld1 with 1..4 registers of one arrangement; Rt is the first register, the
    // opcode encodes the count, L (bit 22) marks the load.
    assert_eq!(enc("ld1", &[list(0, 1, 2, true), mem(1)]), 0x4C40_7820); // {v0.4s}
    assert_eq!(enc("ld1", &[list(0, 1, 0, true), mem(1)]), 0x4C40_7020); // {v0.16b}
    assert_eq!(enc("st1", &[list(0, 1, 2, true), mem(1)]), 0x4C00_7820);
    assert_eq!(enc("ld1", &[list(0, 2, 2, true), mem(1)]), 0x4C40_A820);
    assert_eq!(enc("ld1", &[list(0, 3, 2, true), mem(1)]), 0x4C40_6820);
    assert_eq!(enc("ld1", &[list(0, 4, 2, true), mem(1)]), 0x4C40_2820);
    assert_eq!(enc("st1", &[list(0, 2, 3, true), mem(1)]), 0x4C00_AC20); // {v0,v1}.2d
    assert_eq!(enc("ld1", &[list(0, 1, 0, false), mem(1)]), 0x0C40_7020); // {v0.8b}
    // ld2/ld3/ld4 need exactly 2/3/4 registers.
    assert_eq!(enc("ld2", &[list(0, 2, 2, true), mem(1)]), 0x4C40_8820);
    assert!(encode("ld2", &[list(0, 1, 2, true), mem(1)]).is_err());
    assert!(encode("ld3", &[list(0, 2, 2, true), mem(1)]).is_err());
    // Post-index: `, #imm` (imm = list byte size, Rm = 31) or `, Xm` (Rm = Xm);
    // the writeback bit (23) is set.
    assert_eq!(
        enc("ld1", &[list(0, 1, 2, true), mem(1), Opnd::Imm(16)]),
        0x4CDF_7820
    );
    assert_eq!(
        enc("ld1", &[list(0, 2, 2, true), mem(1), Opnd::Imm(32)]),
        0x4CDF_A820
    );
    assert_eq!(
        enc("st1", &[list(0, 1, 0, true), mem(1), Opnd::Imm(16)]),
        0x4C9F_7020
    );
    assert_eq!(
        enc("ld1", &[list(0, 1, 0, false), mem(1), Opnd::Imm(8)]),
        0x0CDF_7020
    );
    assert_eq!(
        enc("ld1", &[list(0, 1, 2, true), mem(1), x(2)]),
        0x4CC2_7820
    );
    assert_eq!(
        enc("st1", &[list(0, 2, 2, true), mem(1), x(2)]),
        0x4C82_A820
    );
    assert_eq!(
        enc("ld2", &[list(0, 2, 2, true), mem(1), Opnd::Imm(32)]),
        0x4CDF_8820
    );
    // A wrong immediate increment (not the list byte size) is rejected.
    assert!(encode("ld1", &[list(0, 1, 2, true), mem(1), Opnd::Imm(8)]).is_err());
    // A non-zero offset needs the post-index form, not yet accepted here.
    assert!(
        encode(
            "ld1",
            &[
                list(0, 1, 2, true),
                Opnd::Mem {
                    base: 1,
                    off: 16,
                    pre: false
                }
            ]
        )
        .is_err()
    );
}

#[test]
fn simd_ld1r() {
    let list = |first: u8, size: u8, q: bool| Opnd::VecList {
        first,
        count: 1,
        size,
        q,
    };
    let mem = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    // Load-replicate: one element broadcast to all lanes; size in bits 11..10.
    assert_eq!(enc("ld1r", &[list(0, 2, true), mem(1)]), 0x4D40_C820); // .4s
    assert_eq!(enc("ld1r", &[list(0, 0, true), mem(1)]), 0x4D40_C020); // .16b
    assert_eq!(enc("ld1r", &[list(0, 3, true), mem(1)]), 0x4D40_CC20); // .2d
    assert_eq!(enc("ld1r", &[list(0, 1, true), mem(1)]), 0x4D40_C420); // .8h
    // Post-index: immediate = element size (1<<size bytes), or a register.
    assert_eq!(
        enc("ld1r", &[list(0, 2, true), mem(1), Opnd::Imm(4)]),
        0x4DDF_C820
    );
    assert_eq!(enc("ld1r", &[list(0, 2, true), mem(1), x(2)]), 0x4DC2_C820);
    // A wrong immediate increment and a multi-register list are rejected.
    assert!(encode("ld1r", &[list(0, 2, true), mem(1), Opnd::Imm(16)]).is_err());
    let l = |first: u8, count: u8, size: u8, q: bool| Opnd::VecList {
        first,
        count,
        size,
        q,
    };
    assert!(encode("ld1r", &[l(0, 2, 2, true), mem(1)]).is_err());
    // ld2r/ld3r/ld4r replicate 2/3/4 registers: opcode 0xC (1/2) or 0xE (3/4),
    // R (bit 21) set for the even counts.
    assert_eq!(enc("ld2r", &[l(0, 2, 2, true), mem(1)]), 0x4D60_C820);
    assert_eq!(enc("ld3r", &[l(0, 3, 0, true), mem(1)]), 0x4D40_E020);
    assert_eq!(enc("ld4r", &[l(0, 4, 3, true), mem(1)]), 0x4D60_EC20);
    // The register count must match the structure.
    assert!(encode("ld2r", &[l(0, 1, 2, true), mem(1)]).is_err());
    assert!(encode("ld3r", &[l(0, 4, 2, true), mem(1)]).is_err());
    // Post-index by the replicated byte size (count << size).
    assert_eq!(
        enc("ld2r", &[l(0, 2, 2, true), mem(1), Opnd::Imm(8)]),
        0x4DFF_C820
    );
}

/// Single-structure lane load/store `<ld1..ld4|st1..st4> {Vt.T, ..}[i], [Xn]`
/// with its three addressing modes.
#[test]
fn simd_ld_st_single_lane() {
    let ll = |first: u8, count: u8, size: u8, index: u8| Opnd::VecListLane {
        first,
        count,
        size,
        index,
    };
    let mem = |base: u8| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    // One register: the lane index is bit-sliced across Q (30), S (12) and size
    // (11..10); opcode bits 15..14 are the element class. L (bit 22) marks the
    // load.
    assert_eq!(enc("ld1", &[ll(0, 1, 2, 2), mem(1)]), 0x4D40_8020); // {v0.s}[2]
    assert_eq!(enc("st1", &[ll(0, 1, 2, 2), mem(1)]), 0x4D00_8020);
    assert_eq!(enc("ld1", &[ll(0, 1, 0, 5), mem(1)]), 0x0D40_1420); // {v0.b}[5]
    assert_eq!(enc("ld1", &[ll(0, 1, 3, 1), mem(1)]), 0x4D40_8420); // {v0.d}[1]
    assert_eq!(enc("ld1", &[ll(0, 1, 1, 3), mem(1)]), 0x0D40_5820); // {v0.h}[3]
    assert_eq!(enc("st1", &[ll(0, 1, 3, 0), mem(1)]), 0x0D00_8420); // {v0.d}[0]
    // Post-index by the transferred size, or by a register.
    assert_eq!(
        enc("ld1", &[ll(0, 1, 2, 2), mem(1), Opnd::Imm(4)]),
        0x4DDF_8020
    );
    assert_eq!(enc("ld1", &[ll(0, 1, 2, 2), mem(1), x(2)]), 0x4DC2_8020);
    // Two, three and four registers: the structure splits across R (21) and the
    // low opcode bit (13), and sets the immediate increment to count << size.
    assert_eq!(enc("ld2", &[ll(0, 2, 0, 11), mem(1)]), 0x4D60_0C20);
    assert_eq!(enc("st2", &[ll(4, 2, 1, 6), mem(1)]), 0x4D20_5024);
    assert_eq!(
        enc("ld2", &[ll(0, 2, 2, 1), mem(1), Opnd::Imm(8)]),
        0x0DFF_9020
    );
    assert_eq!(enc("st2", &[ll(2, 2, 3, 1), mem(1), x(5)]), 0x4DA5_8422);
    assert_eq!(enc("ld3", &[ll(0, 3, 0, 15), mem(1)]), 0x4D40_3C20);
    assert_eq!(
        enc("st3", &[ll(7, 3, 1, 0), mem(1), Opnd::Imm(6)]),
        0x0D9F_6027
    );
    assert_eq!(enc("ld3", &[ll(0, 3, 2, 3), mem(1), x(9)]), 0x4DC9_B020);
    assert_eq!(enc("st3", &[ll(0, 3, 3, 0), mem(1)]), 0x0D00_A420);
    assert_eq!(
        enc("ld4", &[ll(0, 4, 0, 7), mem(1), Opnd::Imm(4)]),
        0x0DFF_3C20
    );
    assert_eq!(
        enc("st4", &[ll(19, 4, 2, 0), mem(0), Opnd::Imm(16)]),
        0x0DBF_A013
    );
    assert_eq!(enc("ld4", &[ll(0, 4, 1, 4), mem(1)]), 0x4D60_6020);
    assert_eq!(enc("st4", &[ll(0, 4, 3, 1), mem(1), x(3)]), 0x4DA3_A420);
    assert_eq!(enc("ld4", &[ll(0, 4, 2, 2), mem(1), x(2)]), 0x4DE2_A020);
    // A list wrapping past v31 keeps the first register in Rt.
    assert_eq!(enc("st4", &[ll(30, 4, 2, 3), mem(1)]), 0x4D20_B03E);
    assert_eq!(enc("ld3", &[ll(31, 3, 0, 3), mem(5)]), 0x0D40_2CBF);
    assert_eq!(
        enc("ld4", &[ll(29, 4, 0, 15), mem(1), Opnd::Imm(4)]),
        0x4DFF_3C3D
    );
    assert_eq!(
        enc("st2", &[ll(31, 2, 3, 1), mem(1), Opnd::Imm(16)]),
        0x4DBF_843F
    );
    assert_eq!(enc("ld2", &[ll(31, 2, 2, 2), mem(1), x(7)]), 0x4DE7_803F);
    // A wrong immediate increment, a count that does not match the structure,
    // and a non-plain address are rejected.
    assert!(encode("ld1", &[ll(0, 1, 2, 2), mem(1), Opnd::Imm(8)]).is_err());
    assert!(encode("st4", &[ll(0, 4, 2, 0), mem(1), Opnd::Imm(8)]).is_err());
    assert!(encode("ld4", &[ll(0, 3, 2, 0), mem(1)]).is_err());
    assert!(encode("ld1", &[ll(0, 2, 2, 0), mem(1)]).is_err());
    assert!(
        encode(
            "ld2",
            &[
                ll(0, 2, 2, 0),
                Opnd::Mem {
                    base: 1,
                    off: 8,
                    pre: false
                }
            ]
        )
        .is_err()
    );
    // The bare element operand `vN.T[i]` is the umov/ins lane, not a list:
    // the `ld1` lane form takes it braced, so the encoder rejects it.
    assert!(
        encode(
            "ld1",
            &[
                Opnd::VecElem {
                    num: 0,
                    size: 2,
                    index: 2
                },
                mem(1)
            ]
        )
        .is_err()
    );
}

#[test]
fn poly_multiply() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let x = |n: u8| Opnd::Reg {
        num: n,
        is64: true,
        sp: false,
    };
    // Byte form widens .8b/.16b to .8h; pmull2 reads the upper 64-bit halves.
    assert_eq!(
        enc("pmull", &[v(0, 1, true), v(1, 0, false), v(2, 0, false)]),
        0x0E22_E020
    );
    assert_eq!(
        enc("pmull2", &[v(0, 1, true), v(1, 0, true), v(2, 0, true)]),
        0x4E22_E020
    );
    // Dword form widens .1d/.2d to .1q (the size-4 element used for GHASH).
    assert_eq!(
        enc("pmull", &[v(0, 4, true), v(1, 3, false), v(2, 3, false)]),
        0x0EE2_E020
    );
    assert_eq!(
        enc("pmull2", &[v(0, 4, true), v(1, 3, true), v(2, 3, true)]),
        0x4EE2_E020
    );
    // pmull needs 64-bit sources, pmull2 needs 128-bit, and the destination must
    // match the source width.
    assert!(encode("pmull", &[v(0, 1, true), v(1, 0, true), v(2, 0, true)]).is_err());
    assert!(encode("pmull2", &[v(0, 4, true), v(1, 3, false), v(2, 3, false)]).is_err());
    assert!(encode("pmull", &[v(0, 2, true), v(1, 0, false), v(2, 0, false)]).is_err());
    // .1q exists only for pmull: dup and vector shift reject it, and dup also
    // rejects the single-lane .1d.
    assert!(encode("dup", &[v(0, 4, true), x(1)]).is_err()); // .1q
    assert!(encode("dup", &[v(0, 3, false), x(1)]).is_err()); // .1d
    assert!(encode("shl", &[v(0, 4, true), v(1, 4, true), Opnd::Imm(1)]).is_err()); // .1q
}

#[test]
fn fp_immediate() {
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    let s = |n: u8| Opnd::VReg {
        num: n,
        is_d: false,
    };
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let fp = Opnd::FpImm;
    // Scalar fmov: type bit selects double, the 8-bit VFP value sits at bit 13.
    assert_eq!(enc("fmov", &[d(0), fp(0x70)]), 0x1E6E_1000); // 1.0
    assert_eq!(enc("fmov", &[d(0), fp(0x00)]), 0x1E60_1000); // 2.0
    assert_eq!(enc("fmov", &[d(0), fp(0xF0)]), 0x1E7E_1000); // -1.0
    assert_eq!(enc("fmov", &[s(0), fp(0x70)]), 0x1E2E_1000); // 1.0 single
    // Vector fmov: cmode 1111, op (bit 29) selects the .2d form.
    assert_eq!(enc("fmov", &[v(0, 2, true), fp(0x70)]), 0x4F03_F600); // .4s 1.0
    assert_eq!(enc("fmov", &[v(0, 3, true), fp(0x70)]), 0x6F03_F600); // .2d 1.0
    assert_eq!(enc("fmov", &[v(0, 2, true), fp(0x80)]), 0x4F04_F400); // .4s -2.0
    // Vector fmov immediate needs 2s/4s/2d; a byte arrangement and .1d reject.
    assert!(encode("fmov", &[v(0, 0, true), fp(0x70)]).is_err());
    assert!(encode("fmov", &[v(0, 3, false), fp(0x70)]).is_err());
}

#[test]
fn table_lookup() {
    let v = |n: u8, q: bool| Opnd::VecReg { num: n, size: 0, q };
    let tab = |first: u8, count: u8| Opnd::VecList {
        first,
        count,
        size: 0,
        q: true,
    };
    // tbl: len (bits 14..13) is the table count minus one; Q from the dst/index.
    assert_eq!(
        enc("tbl", &[v(0, true), tab(1, 1), v(2, true)]),
        0x4E02_0020
    );
    assert_eq!(
        enc("tbl", &[v(0, false), tab(1, 1), v(2, false)]),
        0x0E02_0020
    ); // .8b
    assert_eq!(
        enc("tbl", &[v(0, true), tab(1, 2), v(3, true)]),
        0x4E03_2020
    );
    assert_eq!(
        enc("tbl", &[v(0, true), tab(1, 3), v(4, true)]),
        0x4E04_4020
    );
    assert_eq!(
        enc("tbl", &[v(0, true), tab(1, 4), v(5, true)]),
        0x4E05_6020
    );
    // tbx sets bit 12.
    assert_eq!(
        enc("tbx", &[v(0, true), tab(1, 1), v(2, true)]),
        0x4E02_1020
    );
    assert_eq!(
        enc("tbx", &[v(0, true), tab(1, 2), v(3, true)]),
        0x4E03_3020
    );
    // A mismatched dst/index arrangement and a non-.16b table are rejected.
    assert!(encode("tbl", &[v(0, true), tab(1, 1), v(2, false)]).is_err());
    assert!(
        encode(
            "tbl",
            &[
                v(0, true),
                Opnd::VecList {
                    first: 1,
                    count: 1,
                    size: 2,
                    q: true
                },
                v(2, true)
            ]
        )
        .is_err()
    );
}

#[test]
fn across_lane_reduction() {
    let b = |n: u8| Opnd::VScalar { num: n, size: 0 };
    let h = |n: u8| Opnd::VScalar { num: n, size: 1 };
    let s = |n: u8| Opnd::VReg {
        num: n,
        is_d: false,
    };
    let d = |n: u8| Opnd::VReg { num: n, is_d: true };
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    // addv/maxv/minv reduce to a scalar at the source element size (b/h/s).
    assert_eq!(enc("addv", &[b(0), v(1, 0, true)]), 0x4E31_B820); // .16b -> b
    assert_eq!(enc("addv", &[h(0), v(1, 1, true)]), 0x4E71_B820); // .8h  -> h
    assert_eq!(enc("addv", &[s(0), v(1, 2, true)]), 0x4EB1_B820); // .4s  -> s
    assert_eq!(enc("smaxv", &[b(0), v(1, 0, true)]), 0x4E30_A820);
    assert_eq!(enc("sminv", &[h(0), v(1, 1, true)]), 0x4E71_A820);
    assert_eq!(enc("umaxv", &[s(0), v(1, 2, true)]), 0x6EB0_A820);
    assert_eq!(enc("uminv", &[b(0), v(1, 0, true)]), 0x6E31_A820);
    // Long reductions widen the destination one element size.
    assert_eq!(enc("saddlv", &[h(0), v(1, 0, true)]), 0x4E30_3820); // .16b -> h
    assert_eq!(enc("uaddlv", &[s(0), v(1, 1, true)]), 0x6E70_3820); // .8h  -> s
    assert_eq!(enc("saddlv", &[d(0), v(1, 2, true)]), 0x4EB0_3820); // .4s  -> d
    // A destination of the wrong width, a .2d source, and a long reduction whose
    // destination is not widened are all rejected.
    assert!(encode("addv", &[s(0), v(1, 0, true)]).is_err()); // .16b needs b
    assert!(encode("addv", &[b(0), v(1, 3, true)]).is_err()); // .2d not a reduction
    assert!(encode("saddlv", &[b(0), v(1, 0, true)]).is_err()); // needs the wider h
}

#[test]
fn crypto() {
    let v = |n: u8, size: u8| Opnd::VecReg {
        num: n,
        size,
        q: true,
    };
    // AES round steps on .16b.
    assert_eq!(enc("aese", &[v(0, 0), v(1, 0)]), 0x4E28_4820);
    assert_eq!(enc("aesd", &[v(0, 0), v(1, 0)]), 0x4E28_5820);
    assert_eq!(enc("aesmc", &[v(0, 0), v(1, 0)]), 0x4E28_6820);
    assert_eq!(enc("aesimc", &[v(0, 0), v(1, 0)]), 0x4E28_7820);
    // SHA update steps on .4s.
    assert_eq!(enc("sha256su0", &[v(0, 2), v(1, 2)]), 0x5E28_2820);
    assert_eq!(enc("sha1su1", &[v(0, 2), v(1, 2)]), 0x5E28_1820);
    assert_eq!(enc("sha256su1", &[v(0, 2), v(1, 2), v(2, 2)]), 0x5E02_6020);
    // SHA256 hash update: Qd, Qn, Vm.4s.
    let q = Opnd::QReg;
    assert_eq!(enc("sha256h", &[q(0), q(1), v(2, 2)]), 0x5E02_4020);
    assert_eq!(enc("sha256h2", &[q(0), q(1), v(2, 2)]), 0x5E02_5020);
    // SHA1 hash update: Qd, Sn, Vm.4s; the base word selects the round.
    let s = |n: u8| Opnd::VReg {
        num: n,
        is_d: false,
    };
    assert_eq!(enc("sha1c", &[q(12), s(7), v(4, 2)]), 0x5E04_00EC); // sha1c q12, s7, v4.4s
    assert_eq!(enc("sha1c", &[q(0), s(1), v(2, 2)]), 0x5E02_0020);
    assert_eq!(enc("sha1p", &[q(0), s(1), v(2, 2)]), 0x5E02_1020);
    assert_eq!(enc("sha1m", &[q(0), s(1), v(2, 2)]), 0x5E02_2020);
    // Wrong arrangements are rejected (AES needs .16b, SHA needs .4s).
    assert!(encode("aese", &[v(0, 2), v(1, 2)]).is_err());
    assert!(encode("sha256su0", &[v(0, 0), v(1, 0)]).is_err());
    assert!(encode("sha256h", &[q(0), q(1), v(2, 0)]).is_err());
    assert!(encode("sha1c", &[q(0), s(1), v(2, 3)]).is_err()); // needs .4s
    assert!(encode("sha1c", &[q(0), q(1), v(2, 2)]).is_err()); // the round value is Sn
}

#[test]
fn vector_permute() {
    let v = |n: u8, size: u8, q: bool| Opnd::VecReg { num: n, size, q };
    let p = |m: &str| enc(m, &[v(0, 2, true), v(1, 2, true), v(2, 2, true)]);
    // zip/uzp/trn on .4s; each base bakes the opcode, size at bit 22, Q at 30.
    assert_eq!(p("zip1"), 0x4E82_3820);
    assert_eq!(p("zip2"), 0x4E82_7820);
    assert_eq!(p("uzp1"), 0x4E82_1820);
    assert_eq!(p("uzp2"), 0x4E82_5820);
    assert_eq!(p("trn1"), 0x4E82_2820);
    assert_eq!(p("trn2"), 0x4E82_6820);
    // The size field tracks the arrangement; .1d (size 3, no Q) is reserved.
    assert_eq!(
        enc("zip1", &[v(0, 0, true), v(1, 0, true), v(2, 0, true)]),
        0x4E02_3820
    ); // .16b
    assert_eq!(
        enc("zip1", &[v(0, 3, true), v(1, 3, true), v(2, 3, true)]),
        0x4EC2_3820
    ); // .2d
    assert!(encode("zip1", &[v(0, 3, false), v(1, 3, false), v(2, 3, false)]).is_err());
    // ext: byte-only, imm4 selects the starting byte of Vm:Vn.
    assert_eq!(
        enc(
            "ext",
            &[v(0, 0, true), v(1, 0, true), v(2, 0, true), Opnd::Imm(4)]
        ),
        0x6E02_2020
    );
    // A non-byte arrangement and an out-of-range index are rejected.
    assert!(
        encode(
            "ext",
            &[v(0, 2, true), v(1, 2, true), v(2, 2, true), Opnd::Imm(1)]
        )
        .is_err()
    );
    assert!(
        encode(
            "ext",
            &[v(0, 0, true), v(1, 0, true), v(2, 0, true), Opnd::Imm(16)]
        )
        .is_err()
    );
}

#[test]
fn load_store_pair() {
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    // stp/ldp Xt1, Xt2, [Xn, #off]: signed offset scaled by the access size.
    assert_eq!(enc("stp", &[x(0), x(1), mem(2, 0)]), 0xA9000440);
    assert_eq!(enc("stp", &[x(0), x(1), mem(2, 16)]), 0xA9010440);
    assert_eq!(enc("ldp", &[x(0), x(1), mem(2, 16)]), 0xA9410440);
    assert_eq!(enc("stp", &[x(0), x(1), mem(2, -64)]), 0xA93C0440); // min imm7
    assert_eq!(enc("stp", &[w(0), w(1), mem(2, 8)]), 0x29010440); // W scaled by 4
    // Pre-index writeback `[Xn, #off]!` and post-index `[Xn], #off` (the offset
    // a trailing operand); both write the base back.
    let mem_pre = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: true,
    };
    assert_eq!(enc("stp", &[x(0), x(1), mem_pre(31, -16)]), 0xA9BF07E0);
    assert_eq!(enc("stp", &[w(0), w(1), mem_pre(31, -8)]), 0x29BF07E0);
    assert_eq!(
        enc("ldp", &[x(0), x(1), mem(31, 0), Opnd::Imm(16)]),
        0xA8C107E0
    );
    // A mismatched width, an unaligned offset, and an out-of-range offset are
    // rejected rather than silently mis-encoded.
    assert!(encode("stp", &[x(0), w(1), mem(2, 0)]).is_err());
    assert!(encode("stp", &[x(0), x(1), mem(2, 4)]).is_err()); // not a multiple of 8
    assert!(encode("stp", &[x(0), x(1), mem(2, 512)]).is_err()); // imm7 overflow
}

#[test]
fn mov_alias() {
    // mov Rd, Rm is orr Rd, xzr, Rm; the width follows the destination.
    assert_eq!(enc("mov", &[x(0), x(1)]), 0xAA0103E0);
    assert_eq!(enc("mov", &[w(0), w(1)]), 0x2A0103E0);
    assert_eq!(enc("mov", &[x(0), x(31)]), 0xAA1F03E0); // mov x0, xzr
    // mov Rd, #imm is movz Rd, #imm for a 16-bit immediate.
    assert_eq!(enc("mov", &[x(0), Opnd::Imm(5)]), 0xD28000A0);
    assert_eq!(enc("mov", &[w(3), Opnd::Imm(42)]), 0x52800543);
    // A 16-bit chunk at a higher position keeps the movz form, shifted.
    assert_eq!(enc("mov", &[x(0), Opnd::Imm(0x10000)]), 0xD2A00020);
    assert_eq!(enc("mov", &[w(2), Opnd::Imm(0x10000)]), 0x52A00022);
    assert_eq!(enc("mov", &[x(1), Opnd::Imm(0x5_0000_0000)]), 0xD2C000A1);
    // A value whose complement is a chunk is movn.
    assert_eq!(enc("mov", &[w(0), Opnd::Imm(-14)]), 0x128001A0);
    assert_eq!(enc("mov", &[x(0), Opnd::Imm(-1)]), 0x92800000);
    // Neither: a bitmask immediate through orr Rd, ZR, #imm.
    assert_eq!(enc("mov", &[x(0), Opnd::Imm(0xFFFF_FFFF)]), 0xB2407FE0);
    assert_eq!(enc("mov", &[w(5), Opnd::Imm(0x3333_3333)]), 0x3200E7E5);
    // A value that is none of the three has no `mov` form.
    assert!(encode("mov", &[x(0), Opnd::Imm(0x1234567)]).is_err());
    // (mov Rd, sp / mov sp, Rd are rewritten to add ..., #0 by the parser.)
}

#[test]
fn mvn_alias() {
    // mvn Rd, Rm, {sop #n} is orn Rd, zr, Rm, {sop #n}; the width follows
    // the destination and every logical shift is admitted (llvm-mc words).
    assert_eq!(enc("mvn", &[x(0), x(1)]), 0xAA2103E0);
    assert_eq!(enc("mvn", &[w(0), w(1)]), 0x2A2103E0);
    assert_eq!(enc("mvn", &[x(8), x(8)]), 0xAA2803E8);
    assert_eq!(enc("mvn", &[x(0), x(31)]), 0xAA3F03E0); // mvn x0, xzr
    assert_eq!(enc("mvn", &[x(0), x(1), shift(0, 4)]), 0xAA2113E0);
    assert_eq!(enc("mvn", &[w(0), w(1), shift(3, 3)]), 0x2AE10FE0);
    assert_eq!(enc("mvn", &[x(2), x(3), shift(2, 63)]), 0xAAA3FFE2);
    assert_eq!(enc("mvn", &[w(5), w(6), shift(1, 17)]), 0x2A6647E5);
    assert_eq!(enc("mvn", &[x(0), x(1)]), enc("orn", &[x(0), x(31), x(1)]));
    // A mixed width and a stack-pointer operand have no form.
    assert!(encode("mvn", &[x(0), w(1)]).is_err());
    assert!(encode("mvn", &[x(0), sp(true)]).is_err());
}

#[test]
fn sve_forms_check_sizes_predicates_and_tied_registers() {
    let z = |num, size| Opnd::ZReg {
        num,
        size: Some(size),
    };
    let p = |num, size| Opnd::PReg {
        num,
        size: Some(size),
    };
    let pm = |num| Opnd::PRegQ { num, merge: true };
    let pz = |num| Opnd::PRegQ { num, merge: false };
    assert_eq!(enc("add", &[z(3, 3), pm(1), z(3, 3), z(4, 3)]), 0x04C00483);
    // The element sizes of one form agree; a widening form pairs two.
    assert!(encode("add", &[z(0, 2), z(1, 2), z(2, 3)]).is_err());
    assert_eq!(enc("sdot", &[z(0, 3), z(1, 1), z(2, 1)]), 0x44C20020);
    assert!(encode("sdot", &[z(0, 3), z(1, 0), z(2, 0)]).is_err());
    // A size the form does not have: saddv of doublewords, fadd of bytes.
    assert!(
        encode(
            "saddv",
            &[
                Opnd::VReg { num: 0, is_d: true },
                Opnd::PReg { num: 0, size: None },
                z(0, 3)
            ]
        )
        .is_err()
    );
    assert!(encode("fadd", &[z(1, 0), z(2, 0), z(3, 0)]).is_err());
    // The governing predicate of a three-bit field is p0 to p7; the merging
    // form takes no `/z`.
    assert!(encode("add", &[z(3, 3), pm(8), z(3, 3), z(4, 3)]).is_err());
    assert!(encode("add", &[z(3, 3), pz(1), z(3, 3), z(4, 3)]).is_err());
    assert_eq!(enc("movprfx", &[z(7, 2), pz(2), z(8, 2)]), 0x04902907);
    assert_eq!(enc("movprfx", &[z(7, 2), pm(2), z(8, 2)]), 0x04912907);
    // The destructive forms name the destination twice.
    assert!(encode("add", &[z(3, 3), pm(1), z(5, 3), z(4, 3)]).is_err());
    // A byte element takes no `lsl #8`.
    assert_eq!(enc("add", &[z(5, 1), z(5, 1), Opnd::Imm(512)]), 0x2560E045);
    assert!(encode("add", &[z(5, 0), z(5, 0), Opnd::Imm(512)]).is_err());
    assert_eq!(enc("ptrue", &[p(0, 2)]), 0x2598E3E0);
}

#[test]
fn sve_negations_and_reductions_take_their_operand_fields() {
    // The source is at bit 5, the destination at bit 0.
    let z = |num, size| Opnd::ZReg {
        num,
        size: Some(size),
    };
    let pm = |num| Opnd::PRegQ { num, merge: true };
    let p = |num| Opnd::PReg { num, size: None };
    let v = |num, size: u8| match size {
        0 | 1 => Opnd::VScalar { num, size },
        _ => Opnd::VReg {
            num,
            is_d: size == 3,
        },
    };
    assert_eq!(enc("neg", &[z(0, 3), pm(0), z(1, 3)]), 0x04D7A020);
    assert_eq!(enc("fneg", &[z(7, 1), pm(2), z(9, 1)]), 0x045DA927);
    assert_eq!(enc("andv", &[v(0, 2), p(0), z(1, 2)]), 0x049A2020);
    assert_eq!(enc("eorv", &[v(5, 3), p(3), z(4, 3)]), 0x04D92C85);
    assert_eq!(enc("fmaxv", &[v(9, 3), p(6), z(2, 3)]), 0x65C63849);
    assert_eq!(enc("fminv", &[v(1, 2), p(0), z(3, 2)]), 0x65872061);
    assert_eq!(enc("fmaxnmv", &[v(0, 2), p(0), z(1, 2)]), 0x65842020);
    assert_eq!(enc("fminnmv", &[v(3, 1), p(1), z(17, 1)]), 0x65452623);
}

#[test]
fn sve_vector_length_and_element_count() {
    // llvm-mc 22.1.8 (-mattr=+sve) words. The pattern defaults to ALL and the
    // multiplier to 1; register 31 is xzr except in addvl / addpl, whose
    // operands read and write sp.
    let pat = Opnd::SvePattern;
    let mul = Opnd::SveMul;
    let imm = Opnd::Imm;
    assert_eq!(enc("rdvl", &[x(0), imm(1)]), 0x04BF5020);
    assert_eq!(enc("rdvl", &[x(1), imm(-32)]), 0x04BF5401);
    assert_eq!(enc("rdvl", &[x(30), imm(31)]), 0x04BF53FE);
    assert_eq!(enc("rdvl", &[x(31), imm(1)]), 0x04BF503F);
    assert_eq!(enc("addvl", &[sp(true), sp(true), imm(-2)]), 0x043F57DF);
    assert_eq!(enc("addvl", &[x(0), x(1), imm(1)]), 0x04215020);
    assert_eq!(enc("addvl", &[x(2), sp(true), imm(31)]), 0x043F53E2);
    assert_eq!(enc("addpl", &[x(0), x(1), imm(-32)]), 0x04615400);
    assert_eq!(enc("addpl", &[sp(true), x(3), imm(7)]), 0x046350FF);
    assert_eq!(enc("cntb", &[x(0)]), 0x0420E3E0);
    assert_eq!(enc("cntb", &[x(0), pat(31)]), 0x0420E3E0);
    assert_eq!(enc("cntb", &[x(0), pat(0)]), 0x0420E000);
    assert_eq!(enc("cntb", &[x(0), pat(1), mul(16)]), 0x042FE020);
    assert_eq!(enc("cntb", &[x(0), pat(14)]), 0x0420E1C0);
    assert_eq!(enc("cntb", &[x(0), pat(31), mul(1)]), 0x0420E3E0);
    assert_eq!(enc("cnth", &[x(1), pat(13), mul(4)]), 0x0463E1A1);
    assert_eq!(enc("cntw", &[x(2), pat(30)]), 0x04A0E3C2);
    assert_eq!(enc("cntd", &[x(3), pat(29), mul(2)]), 0x04E1E3A3);
    assert_eq!(enc("incb", &[x(0)]), 0x0430E3E0);
    assert_eq!(enc("incb", &[x(0), pat(31), mul(16)]), 0x043FE3E0);
    assert_eq!(enc("inch", &[x(1), pat(7)]), 0x0470E0E1);
    assert_eq!(enc("incw", &[x(2), pat(8), mul(3)]), 0x04B2E102);
    assert_eq!(enc("incd", &[x(3), pat(9)]), 0x04F0E123);
    assert_eq!(enc("decb", &[x(4)]), 0x0430E7E4);
    assert_eq!(enc("dech", &[x(5), pat(10), mul(5)]), 0x0474E545);
    assert_eq!(enc("decw", &[x(6), pat(11)]), 0x04B0E566);
    assert_eq!(enc("decd", &[x(7), pat(12), mul(9)]), 0x04F8E587);
    assert_eq!(enc("sqincb", &[x(0)]), 0x0430F3E0);
    assert_eq!(enc("sqincb", &[x(0), w(0)]), 0x0420F3E0);
    assert_eq!(enc("sqincb", &[x(0), w(0), pat(31), mul(3)]), 0x0422F3E0);
    assert_eq!(enc("sqinch", &[x(1), pat(2)]), 0x0470F041);
    assert_eq!(enc("sqincw", &[x(2), w(2), pat(3)]), 0x04A0F062);
    assert_eq!(enc("sqincd", &[x(3), pat(4), mul(16)]), 0x04FFF083);
    assert_eq!(enc("sqdecb", &[x(4), w(4)]), 0x0420FBE4);
    assert_eq!(enc("sqdech", &[x(5)]), 0x0470FBE5);
    assert_eq!(enc("sqdecw", &[x(6), w(6), pat(0), mul(2)]), 0x04A1F806);
    assert_eq!(enc("sqdecd", &[x(7), pat(5)]), 0x04F0F8A7);
    assert_eq!(enc("uqincb", &[x(0)]), 0x0430F7E0);
    assert_eq!(enc("uqincb", &[w(0)]), 0x0420F7E0);
    assert_eq!(enc("uqincb", &[w(0), pat(31), mul(3)]), 0x0422F7E0);
    assert_eq!(enc("uqinch", &[x(1), pat(6)]), 0x0470F4C1);
    assert_eq!(enc("uqincw", &[w(2), pat(3)]), 0x04A0F462);
    assert_eq!(enc("uqincd", &[x(3), pat(4), mul(16)]), 0x04FFF483);
    assert_eq!(enc("uqdecb", &[w(4)]), 0x0420FFE4);
    assert_eq!(enc("uqdech", &[x(5)]), 0x0470FFE5);
    assert_eq!(enc("uqdecw", &[w(6), pat(0), mul(2)]), 0x04A1FC06);
    assert_eq!(enc("uqdecd", &[x(7), pat(5)]), 0x04F0FCA7);
    // Rejected: the unsigned 32-bit form's register
    // pair, a pair naming two registers, a W count, an out-of-range
    // immediate or multiplier, and a multiplier with no pattern before it.
    assert!(encode("uqincb", &[x(0), w(0)]).is_err());
    assert!(encode("sqincb", &[x(0), w(1)]).is_err());
    assert!(encode("cntb", &[w(0)]).is_err());
    assert!(encode("rdvl", &[x(0), imm(32)]).is_err());
    assert!(encode("addvl", &[x(0), x(1), imm(-33)]).is_err());
    assert!(encode("cntb", &[x(0), pat(31), mul(17)]).is_err());
    assert!(encode("cntb", &[x(0), pat(31), mul(0)]).is_err());
    assert!(encode("incb", &[x(0), mul(2)]).is_err());
    assert!(encode("rdvl", &[sp(true), imm(1)]).is_err());
}

#[test]
fn sve_and_sme_register_state_moves() {
    // llvm-mc 21.1 (-mattr=+sve,+sme) words: LDR/STR of a vector and of a
    // predicate register at a vector-length-scaled offset, the FFR moves,
    // pfalse, rdsvl, and LDR/STR of a ZA array vector, whose address repeats
    // the vector offset. Register 31 as a base is sp.
    let z = |num| Opnd::ZReg { num, size: None };
    let p = |num| Opnd::PReg { num, size: None };
    let pb = |num| Opnd::PReg { num, size: Some(0) };
    let vl = |base, off| Opnd::MemVl { base, off };
    let at = |base| Opnd::Mem {
        base,
        off: 0,
        pre: false,
    };
    let za = |select, off| Opnd::ZaVec { select, off };
    let imm = Opnd::Imm;
    assert_eq!(enc("ldr", &[z(0), at(0)]), 0x85804000);
    assert_eq!(enc("ldr", &[z(31), vl(1, 31)]), 0x85835C3F);
    assert_eq!(enc("ldr", &[z(5), vl(31, -256)]), 0x85A043E5);
    assert_eq!(enc("str", &[z(1), vl(2, 255)]), 0xE59F5C41);
    assert_eq!(enc("str", &[z(0), at(0)]), 0xE5804000);
    assert_eq!(enc("ldr", &[p(0), at(0)]), 0x85800000);
    assert_eq!(enc("ldr", &[p(15), vl(1, 15)]), 0x85811C2F);
    assert_eq!(enc("str", &[p(3), vl(2, -256)]), 0xE5A00043);
    assert_eq!(enc("str", &[p(0), at(0)]), 0xE5800000);
    assert_eq!(enc("rdffr", &[pb(0)]), 0x2519F000);
    assert_eq!(enc("rdffr", &[pb(15)]), 0x2519F00F);
    assert_eq!(enc("wrffr", &[pb(0)]), 0x25289000);
    assert_eq!(enc("wrffr", &[pb(15)]), 0x252891E0);
    assert_eq!(enc("pfalse", &[pb(0)]), 0x2518E400);
    assert_eq!(enc("pfalse", &[pb(15)]), 0x2518E40F);
    assert_eq!(enc("rdsvl", &[x(0), imm(1)]), 0x04BF5820);
    assert_eq!(enc("rdsvl", &[x(30), imm(-32)]), 0x04BF5C1E);
    assert_eq!(enc("rdsvl", &[x(5), imm(31)]), 0x04BF5BE5);
    assert_eq!(enc("ldr", &[za(12, 0), at(0)]), 0xE1000000);
    assert_eq!(enc("ldr", &[za(15, 15), vl(1, 15)]), 0xE100602F);
    assert_eq!(enc("str", &[za(13, 3), vl(31, 3)]), 0xE12023E3);
    assert_eq!(enc("str", &[za(12, 0), at(5)]), 0xE12000A0);
    // What llvm-mc rejects: an offset outside -256..255 or a byte offset, an
    // element-size suffix on the moved register and none on the FFR operand,
    // a select register outside w12..w15, a ZA offset outside 0..15 or not
    // repeated in the address, rdsvl #32 and rdsvl sp.
    assert!(encode("ldr", &[z(0), vl(0, 256)]).is_err());
    assert!(encode("ldr", &[p(0), vl(0, -257)]).is_err());
    assert!(
        encode(
            "ldr",
            &[
                z(0),
                Opnd::Mem {
                    base: 0,
                    off: 1,
                    pre: false
                }
            ]
        )
        .is_err()
    );
    assert!(
        encode(
            "ldr",
            &[
                Opnd::ZReg {
                    num: 0,
                    size: Some(0)
                },
                at(0)
            ]
        )
        .is_err()
    );
    assert!(encode("rdffr", &[p(0)]).is_err());
    assert!(
        encode(
            "pfalse",
            &[Opnd::PReg {
                num: 0,
                size: Some(1)
            }]
        )
        .is_err()
    );
    assert!(encode("ldr", &[za(11, 0), at(0)]).is_err());
    assert!(encode("ldr", &[za(12, 16), vl(0, 16)]).is_err());
    assert!(encode("ldr", &[za(12, 1), at(0)]).is_err());
    assert!(encode("ldr", &[za(12, 1), vl(0, 2)]).is_err());
    assert!(encode("rdsvl", &[x(0), imm(32)]).is_err());
    assert!(encode("rdsvl", &[sp(true), imm(1)]).is_err());
}

#[test]
fn ror_immediate_is_the_extr_alias() {
    // ror Rd, Rn, #n is extr Rd, Rn, Rn, #n; the register form stays rorv.
    assert_eq!(enc("ror", &[x(0), x(0), Opnd::Imm(1)]), 0x93C00400);
    assert_eq!(enc("ror", &[w(0), w(0), Opnd::Imm(16)]), 0x13804000);
    assert_eq!(enc("ror", &[x(3), x(4), Opnd::Imm(63)]), 0x93C4FC83);
    assert_eq!(enc("ror", &[x(0), x(1), x(2)]), 0x9AC22C20);
    // The shift amount is bounded by the register width.
    assert!(encode("ror", &[w(0), w(0), Opnd::Imm(32)]).is_err());
}

#[test]
fn add_sub_immediate_picks_the_shift() {
    // A 12-bit value encodes unshifted; a multiple of 4096 that does not fit
    // takes the sh bit, as the assembler does.
    assert_eq!(enc("add", &[w(1), w(0), Opnd::Imm(65536)]), 0x11404001);
    assert_eq!(enc("add", &[x(1), x(0), Opnd::Imm(4095)]), 0x913FFC01);
    assert_eq!(enc("sub", &[x(1), x(0), Opnd::Imm(4096)]), 0xD1400401);
    // A written shift fixes it: the value is the raw field, not pre-shifted.
    assert_eq!(
        enc("add", &[w(1), w(0), Opnd::Imm(16), Opnd::Lsl(12)]),
        0x11404001
    );
    assert_eq!(
        enc("add", &[x(1), x(0), Opnd::Imm(1), Opnd::Lsl(0)]),
        0x91000401
    );
    // Neither representable nor a legal written shift.
    assert!(encode("add", &[x(1), x(0), Opnd::Imm(0x1001)]).is_err());
    assert!(encode("add", &[x(1), x(0), Opnd::Imm(1), Opnd::Lsl(4)]).is_err());
}

#[test]
fn catalog_is_sorted() {
    // encode() binary-searches the catalog by mnemonic; the generator emits it
    // sorted. Lock the invariant.
    let forms = super::super::isa_a64_table::FORMS;
    assert!(
        forms.windows(2).all(|w| w[0].mnemonic <= w[1].mnemonic),
        "isa_a64_table::FORMS must be sorted by mnemonic"
    );
}

#[test]
fn multiply_and_conditional_select() {
    // mul = madd with the zero register as addend.
    assert_eq!(enc("mul", &[x(0), x(1), x(2)]), 0x9B027C20); // mul x0, x1, x2
    assert_eq!(enc("mul", &[w(0), w(1), w(2)]), 0x1B027C20); // mul w0, w1, w2
    // csel Xd, Xn, Xm, <cond>: the 4-bit condition sits at bit 12.
    assert_eq!(enc("csel", &[x(0), x(1), x(2), Opnd::Cond(1)]), 0x9A821020); // ne
    assert_eq!(enc("csel", &[x(3), x(4), x(5), Opnd::Cond(0)]), 0x9A850083); // eq
    assert_eq!(enc("csel", &[w(0), w(1), w(2), Opnd::Cond(12)]), 0x1A82C020); // gt
}

#[test]
fn conditional_select_family() {
    // csinc/csinv/csneg place the written condition directly at bit 12.
    assert_eq!(enc("csinc", &[x(0), x(1), x(2), Opnd::Cond(1)]), 0x9A821420); // csinc x0, x1, x2, ne
    assert_eq!(
        enc("csinc", &[w(1), w(2), w(3), Opnd::Cond(11)]),
        0x1A83B441
    ); // csinc w1, w2, w3, lt
    assert_eq!(
        enc("csinv", &[x(3), x(4), x(5), Opnd::Cond(11)]),
        0xDA85B083
    ); // csinv x3, x4, x5, lt
    assert_eq!(
        enc("csneg", &[x(3), x(4), x(5), Opnd::Cond(11)]),
        0xDA85B483
    ); // csneg x3, x4, x5, lt
    assert_eq!(
        enc("csneg", &[w(20), w(21), w(22), Opnd::Cond(10)]),
        0x5A96A6B4
    ); // csneg w20, w21, w22, ge
    // cset/csetm fold Rn = Rm = zr into the base and store the inverted
    // condition.
    assert_eq!(enc("cset", &[x(0), Opnd::Cond(11)]), 0x9A9FA7E0); // cset x0, lt
    assert_eq!(enc("cset", &[w(7), Opnd::Cond(1)]), 0x1A9F07E7); // cset w7, ne
    assert_eq!(enc("csetm", &[x(2), Opnd::Cond(12)]), 0xDA9FD3E2); // csetm x2, gt
    // al/nv have no inversion; the aliases reject them.
    assert!(encode("cset", &[x(0), Opnd::Cond(14)]).is_err());
    assert!(encode("csetm", &[w(0), Opnd::Cond(15)]).is_err());
}

#[test]
fn data_processing_registers() {
    // 2-source divide.
    assert_eq!(enc("udiv", &[x(0), x(1), x(2)]), 0x9AC20820); // udiv x0, x1, x2
    assert_eq!(enc("udiv", &[w(0), w(1), w(2)]), 0x1AC20820); // udiv w0, w1, w2
    assert_eq!(enc("sdiv", &[x(3), x(4), x(5)]), 0x9AC50C83); // sdiv x3, x4, x5
    // 3-source multiply with the addend fixed to the zero register.
    assert_eq!(enc("mneg", &[x(0), x(1), x(2)]), 0x9B02FC20); // mneg x0, x1, x2
    assert_eq!(enc("smulh", &[x(0), x(1), x(2)]), 0x9B427C20); // smulh x0, x1, x2
    assert_eq!(enc("umulh", &[x(0), x(1), x(2)]), 0x9BC27C20); // umulh x0, x1, x2
    // bit count / bit reverse.
    assert_eq!(enc("cls", &[x(0), x(1)]), 0xDAC01420); // cls x0, x1
    assert_eq!(enc("clz", &[x(0), x(1)]), 0xDAC01020); // clz x0, x1
    assert_eq!(enc("rbit", &[w(0), w(1)]), 0x5AC00020); // rbit w0, w1
    // 3-source multiply-accumulate: the addend Ra sits at bit 10.
    assert_eq!(enc("madd", &[x(0), x(1), x(2), x(3)]), 0x9B020C20); // madd x0, x1, x2, x3
    assert_eq!(enc("madd", &[w(0), w(1), w(2), w(3)]), 0x1B020C20); // madd w0, w1, w2, w3
    assert_eq!(enc("msub", &[x(3), x(4), x(5), x(6)]), 0x9B059883); // msub x3, x4, x5, x6
    // byte reverse: rev is 32-bit only, rev32 64-bit only, rev16 both.
    assert_eq!(enc("rev", &[w(0), w(1)]), 0x5AC00820); // rev w0, w1
    assert_eq!(enc("rev16", &[x(0), x(1)]), 0xDAC00420); // rev16 x0, x1
    assert_eq!(enc("rev32", &[x(0), x(1)]), 0xDAC00820); // rev32 x0, x1
}

#[test]
fn system_register_move() {
    // mrs Xt, <sysreg> = 0xD5200000 | field<<5 | Rt; msr <sysreg>, Xt =
    // 0xD5000000 | field<<5 | Rt. CTR_EL0 field 0xD801 is cross-checked against
    // the pattern-matched encoding 0xD53B0020.
    assert_eq!(enc("mrs", &[x(0), Opnd::SysReg(0xD801)]), 0xD53B0020);
    assert_eq!(enc("mrs", &[x(5), Opnd::SysReg(0xD801)]), 0xD53B0025);
    assert_eq!(enc("msr", &[Opnd::SysReg(0xD801), x(0)]), 0xD51B0020);
    // Named/family fields and the generic S-form (op0=0), full words per clang.
    assert_eq!(enc("mrs", &[x(0), Opnd::SysReg(0xC801)]), 0xD539_0020); // clidr_el1
    assert_eq!(enc("mrs", &[x(0), Opnd::SysReg(0x8004)]), 0xD530_0080); // dbgbvr0_el1
    assert_eq!(enc("mrs", &[x(0), Opnd::SysReg(0xDF40)]), 0xD53B_E800); // pmevcntr0_el0
    assert_eq!(enc("mrs", &[x(0), Opnd::SysReg(0x1881)]), 0xD523_1020); // s0_3_c1_c0_1
    assert_eq!(enc("msr", &[Opnd::SysReg(0x1881), x(0)]), 0xD503_1020); // msr s0_3_c1_c0_1, x0
}

#[test]
fn shifts_by_immediate() {
    assert_eq!(enc("lsl", &[x(0), x(1), Opnd::Imm(4)]), 0xD37CEC20); // lsl x0, x1, #4
    assert_eq!(enc("lsr", &[x(0), x(1), Opnd::Imm(4)]), 0xD344FC20); // lsr x0, x1, #4
    assert_eq!(enc("asr", &[w(0), w(1), Opnd::Imm(3)]), 0x13037C20); // asr w0, w1, #3
}

#[test]
fn logical_immediate_encoder() {
    // The verified bitmask encoder: field is N<<12 | immr<<6 | imms.
    let field = |n: u32, immr: u32, imms: u32| (n << 12) | (immr << 6) | imms;
    assert_eq!(encode_logical_imm(0xFF, true), Some(field(1, 0, 7)));
    assert_eq!(
        encode_logical_imm(0xF0F0_F0F0_F0F0_F0F0, true),
        Some(field(0, 4, 0x33))
    );
    assert_eq!(encode_logical_imm(0x1, true), Some(field(1, 0, 0)));
    assert_eq!(
        encode_logical_imm(0xFFFF_FFFF_FFFF_FFF0, true),
        Some(field(1, 60, 0x3B))
    );
    // Not encodable: zero, all-ones, and (for W) a value with high bits set.
    assert_eq!(encode_logical_imm(0, true), None);
    assert_eq!(encode_logical_imm(u64::MAX, true), None);
    assert_eq!(encode_logical_imm(0x1_0000_0000, false), None);

    // Applied through `and`: `and x0, x1, #0xff`.
    assert_eq!(enc("and", &[x(0), x(1), Opnd::Imm(0xFF)]), 0x92401C20);
    assert_eq!(enc("orr", &[x(5), x(6), Opnd::Imm(0x1)]), 0xB24000C5); // orr x5, x6, #1
    assert_eq!(enc("and", &[w(0), w(1), Opnd::Imm(-16)]), 0x121C6C20); // and w0, w1, #0xfffffff0
    let high = Opnd::Imm(0x1_0000_000F); // neither zero- nor sign-filled above bit 31
    assert!(encode("and", &[w(0), w(1), high]).is_err());
}

#[test]
fn bic_immediate_is_and_of_complement() {
    // `bic Rd, Rn, #imm` assembles as `and Rd, Rn, #~imm`, the complement taken
    // at the operand width.
    // bic x0, x1, #(1<<55) == and x0, x1, #0xff7fffffffffffff
    assert_eq!(enc("bic", &[x(0), x(1), Opnd::Imm(1 << 55)]), 0x9248F820);
    // bic w0, w1, #0xf == and w0, w1, #0xfffffff0
    assert_eq!(enc("bic", &[w(0), w(1), Opnd::Imm(0xF)]), 0x121C6C20);
    // The complement of -1 is 0, which is not a valid bitmask, so
    // `bic x0, x1, #-1` is rejected.
    assert!(encode("bic", &[x(0), x(1), Opnd::Imm(-1)]).is_err());
}

/// Differential sweeps found seven database rows disagreeing with the
/// architecture; the generator corrects them (DB_FIXES). Encoding the
/// corrected forms locks the true bits -- had the raw rows shipped, the bytes
/// would be wrong.
#[test]
fn corrected_database_rows_encode_true_bits() {
    // `sub` shares the arithmetic class; a straightforward reg3 word.
    assert_eq!(enc("sub", &[x(0), x(1), x(2)]), 0xCB020020);
    // subps: the shipped row lacked the S bit (carried subp's opcode).
    assert_eq!(enc("subps", &[x(0), x(1), x(2)]), 0xBAC20020);
    // crc32x/crc32cx: the shipped rows named W destinations X.
    assert_eq!(enc("crc32x", &[w(1), w(2), x(3)]), 0x9AC34C41);
    // (ret / cbz / dsb are in the follow-on system/branch surface; their
    // corrections are recorded in tools/gen_isa_a64.py DB_FIXES.)
}

/// The signature classifier catalogs every GP row the field model expresses;
/// lock one word per newly covered class (all verified against the assembler).
#[test]
fn classified_catalog_growth() {
    assert_eq!(enc("adc", &[x(1), x(2), x(3)]), 0x9A030041); // carry arithmetic
    assert_eq!(enc("smull", &[x(1), w(2), w(3)]), 0x9B237C41); // mixed-width multiply
    assert_eq!(enc("umaddl", &[x(1), w(2), w(3), x(4)]), 0x9BA31041);
    assert_eq!(enc("extr", &[x(1), x(2), x(3), Opnd::Imm(5)]), 0x93C31441);
    assert_eq!(enc("ror", &[x(1), x(2), x(3)]), 0x9AC32C41); // rorv alias
    assert_eq!(enc("rev64", &[x(5), x(6)]), 0xDAC00CC5); // rev X spelling
    assert_eq!(enc("svc", &[Opnd::Imm(1)]), 0xD4000021); // exception class
    assert_eq!(enc("hint", &[Opnd::Imm(7)]), 0xD50320FF);
    assert_eq!(enc("nop", &[]), 0xD503201F); // zero-operand class
    // chkfeat's spelling is newer than the local assembler; the base equals
    // its architectural `hint #40` identity.
    assert_eq!(enc("chkfeat", &[]), 0xD503251F);
}

/// Base-register memory operands and positional register fields (Rs/Rt/Rt2/Rd2,
/// and Rd/Rn at written positions the fixed model rejected). One word per newly
/// covered class, all verified against the assembler.
#[test]
fn memory_and_positional_registers() {
    // Load-acquire / store-release: the data register feeds Rd/Rs at bit 0, the
    // base feeds Rn at bit 5. SP is base register 31.
    assert_eq!(enc("stlr", &[w(0), m(1)]), 0x889FFC20); // stlr w0, [x1]
    assert_eq!(enc("stlr", &[x(2), m(3)]), 0xC89FFC62);
    assert_eq!(enc("ldar", &[x(6), m(7)]), 0xC8DFFCE6);
    assert_eq!(enc("ldar", &[x(0), m(31)]), 0xC8DFFFE0); // ldar x0, [sp]
    // Compare-and-swap: Rs at bit 16, Rt at bit 0, base at bit 5. The word form
    // sets bit 23 (the corrected database row).
    assert_eq!(enc("cas", &[w(8), w(9), m(10)]), 0x88A87D49);
    assert_eq!(enc("cas", &[x(11), x(12), m(13)]), 0xC8AB7DAC);
    assert_eq!(enc("casb", &[w(8), w(9), m(10)]), 0x08A87D49); // byte form unchanged
    // Atomic memory ops share the Rs@16 / Rt@0 / base layout.
    assert_eq!(enc("swp", &[w(14), w(15), m(16)]), 0xB82E820F);
    assert_eq!(enc("ldadd", &[x(17), x(18), m(19)]), 0xF8310272);
    // Compare-and-swap-pair: Rs@16, Rt@0, base@5; the 2nd/4th operands are the
    // implied Rs+1 / Rt+1 (validated, not encoded). Bit 30 is the 64-bit form,
    // bit 22 acquire, bit 15 release.
    assert_eq!(enc("casp", &[x(0), x(1), x(2), x(3), m(4)]), 0x48207C82);
    assert_eq!(enc("caspal", &[x(0), x(1), x(2), x(3), m(4)]), 0x4860FC82);
    assert_eq!(enc("casp", &[w(0), w(1), w(2), w(3), m(4)]), 0x08207C82);
    assert_eq!(enc("caspa", &[x(4), x(5), x(6), x(7), m(8)]), 0x48647D06);
    assert_eq!(enc("caspl", &[w(2), w(3), w(4), w(5), m(6)]), 0x0822FCC4);
    // A malformed pair -- odd base, non-consecutive, or mismatched width --
    // cannot be encoded and is rejected, never silently mis-encoded.
    assert!(encode("casp", &[x(1), x(2), x(3), x(4), m(5)]).is_err()); // odd Rs
    assert!(encode("casp", &[x(0), x(3), x(2), x(3), m(4)]).is_err()); // gap
    assert!(encode("casp", &[w(0), x(1), x(2), x(3), m(4)]).is_err()); // width
    // Store-exclusive: the status register is Rd at bit 16 (not bit 0); the
    // stored value may be wider than the status register.
    assert_eq!(enc("stlxr", &[w(20), w(21), m(22)]), 0x8814FED5);
    assert_eq!(enc("stlxr", &[w(23), x(24), m(25)]), 0xC817FF38);
    // Exclusive load/store singles, the shapes the `Q` constraint
    // substitution feeds. Words match clang.
    assert_eq!(enc("ldxr", &[w(0), m(2)]), 0x885F7C40); // ldxr w0, [x2]
    assert_eq!(enc("ldaxr", &[x(0), m(1)]), 0xC85FFC20); // ldaxr x0, [x1]
    assert_eq!(enc("stxr", &[w(1), w(0), m(2)]), 0x88017C40); // stxr w1, w0, [x2]
    assert_eq!(enc("stlxr", &[w(1), x(0), m(2)]), 0xC801FC40); // stlxr w1, x0, [x2]
    // Load/store exclusive pair: Rd2/Rs2 at bit 10.
    assert_eq!(enc("ldaxp", &[x(0), x(1), m(2)]), 0xC87F8440);
    assert_eq!(enc("stxp", &[w(3), w(4), w(5), m(6)]), 0x882314C4);
    // Non-acquire load-exclusive pair `ldxp` (ldaxp with the acquire bit
    // cleared), the load half of the pre-LSE cmpxchg128 loop. Words match
    // clang: ldxp x1,x2,[x0]=0xC87F0801, ldxp w8,w9,[x10]=0x887F2548.
    assert_eq!(enc("ldxp", &[x(0), x(1), m(2)]), 0xC87F0440);
    assert_eq!(enc("ldxp", &[w(0), w(1), m(2)]), 0x887F0440);
    assert_eq!(enc("ldxp", &[x(1), x(2), m(0)]), 0xC87F0801);
    assert_eq!(enc("ldxp", &[w(8), w(9), m(10)]), 0x887F2548);
    assert_eq!(enc("ldaxp", &[x(5), x(6), m(7)]), 0xC87F98E5);
    assert_eq!(enc("stlxp", &[w(0), x(1), x(2), m(3)]), 0xC8208861);
    assert_eq!(enc("stlxp", &[w(4), x(5), x(6), m(7)]), 0xC82498E5);
    assert_eq!(enc("stxp", &[w(0), x(1), x(2), m(3)]), 0xC8200861);
    // Register at written index 0 mapping to Rn (no Rd operand): relaxing the
    // fixed slot order.
    assert_eq!(enc("blr", &[x(9)]), 0xD63F0120);
    assert_eq!(enc("cmn", &[x(5), x(6)]), 0xAB0600BF);
    assert_eq!(enc("cmn", &[w(7), Opnd::Imm(10)]), 0x310028FF);
    assert_eq!(enc("cmpp", &[x(3), x(4)]), 0xBAC4007F);
}

/// FEAT_LSUI unprivileged atomics: the read-modify-write family in both widths
/// and all four orderings, and the 64-bit-only compare-and-swap forms. The
/// architecture has no exclusive-or member, so the family stops at
/// add/clear/set/swap.
#[test]
fn lsui_unprivileged_atomics() {
    assert_eq!(enc("ldtadd", &[w(0), w(1), m(2)]), 0x19200441);
    assert_eq!(enc("ldtadd", &[x(3), x(4), m(5)]), 0x592304A4);
    assert_eq!(enc("ldtadda", &[w(6), w(7), m(8)]), 0x19A60507);
    assert_eq!(enc("ldtadda", &[x(9), x(10), m(11)]), 0x59A9056A);
    assert_eq!(enc("ldtaddl", &[w(12), w(13), m(14)]), 0x196C05CD);
    assert_eq!(enc("ldtaddl", &[x(15), x(16), m(17)]), 0x596F0630);
    assert_eq!(enc("ldtaddal", &[w(18), w(19), m(20)]), 0x19F20693);
    assert_eq!(enc("ldtaddal", &[x(21), x(22), m(23)]), 0x59F506F6);
    assert_eq!(enc("ldtclr", &[w(24), w(25), m(26)]), 0x19381759);
    assert_eq!(enc("ldtclr", &[x(27), x(28), m(29)]), 0x593B17BC);
    assert_eq!(enc("ldtclra", &[w(30), w(0), m(1)]), 0x19BE1420);
    assert_eq!(enc("ldtclra", &[x(2), x(3), m(4)]), 0x59A21483);
    assert_eq!(enc("ldtclrl", &[w(5), w(6), m(7)]), 0x196514E6);
    assert_eq!(enc("ldtclrl", &[x(8), x(9), m(10)]), 0x59681549);
    assert_eq!(enc("ldtclral", &[w(11), w(12), m(13)]), 0x19EB15AC);
    assert_eq!(enc("ldtclral", &[x(14), x(15), m(16)]), 0x59EE160F);
    assert_eq!(enc("ldtset", &[w(17), w(18), m(19)]), 0x19313672);
    assert_eq!(enc("ldtset", &[x(20), x(21), m(22)]), 0x593436D5);
    assert_eq!(enc("ldtseta", &[w(23), w(24), m(25)]), 0x19B73738);
    assert_eq!(enc("ldtseta", &[x(26), x(27), m(28)]), 0x59BA379B);
    assert_eq!(enc("ldtsetl", &[w(29), w(30), m(0)]), 0x197D341E);
    assert_eq!(enc("ldtsetl", &[x(1), x(2), m(3)]), 0x59613462);
    assert_eq!(enc("ldtsetal", &[w(4), w(5), m(6)]), 0x19E434C5);
    assert_eq!(enc("ldtsetal", &[x(7), x(8), m(9)]), 0x59E73528);
    assert_eq!(enc("swpt", &[w(10), w(11), m(12)]), 0x192A858B);
    assert_eq!(enc("swpt", &[x(13), x(14), m(15)]), 0x592D85EE);
    assert_eq!(enc("swpta", &[w(16), w(17), m(18)]), 0x19B08651);
    assert_eq!(enc("swpta", &[x(19), x(20), m(21)]), 0x59B386B4);
    assert_eq!(enc("swptl", &[w(22), w(23), m(24)]), 0x19768717);
    assert_eq!(enc("swptl", &[x(25), x(26), m(27)]), 0x5979877A);
    assert_eq!(enc("swptal", &[w(28), w(29), m(30)]), 0x19FC87DD);
    assert_eq!(enc("swptal", &[x(0), x(1), m(2)]), 0x59E08441);
    assert_eq!(enc("cast", &[x(3), x(4), m(5)]), 0xC9837CA4);
    assert_eq!(enc("casat", &[x(6), x(7), m(8)]), 0xC9C67D07);
    assert_eq!(enc("caslt", &[x(9), x(10), m(11)]), 0xC989FD6A);
    assert_eq!(enc("casalt", &[x(12), x(13), m(14)]), 0xC9CCFDCD);
    // The compare-and-swap forms have no 32-bit variant.
    assert!(encode("casalt", &[w(0), w(1), m(2)]).is_err());
    assert!(encode("ldteor", &[x(0), x(1), m(2)]).is_err());
}

/// Memory operands carrying an immediate offset (the unscaled/unprivileged
/// signed imm9 and the byte unsigned imm12) and the standalone signed
/// immediate (`smax`/`smin` imm8). One word per class, all verified against
/// the assembler. The offset feeds a `SImm`/`UImm` field from the same memory
/// operand whose base feeds `Rn`.
#[test]
fn signed_and_offset_immediates() {
    let mem = |base: u8, off: i64| Opnd::Mem {
        base,
        off,
        pre: false,
    };
    // Unscaled/unprivileged signed imm9 (bit 12): sign-encoded two's complement.
    assert_eq!(enc("ldtr", &[w(0), mem(1, -4)]), 0xB85FC820); // ldtr w0, [x1, #-4]
    assert_eq!(enc("ldtr", &[x(2), mem(3, 255)]), 0xF84FF862); // max imm9
    assert_eq!(enc("sttr", &[w(4), mem(5, -256)]), 0xB81008A4); // min imm9
    assert_eq!(enc("ldur", &[x(6), mem(7, -1)]), 0xF85FF0E6);
    assert_eq!(enc("stur", &[w(8), mem(9, 0)]), 0xB8000128);
    assert_eq!(enc("ldtrsw", &[x(4), mem(5, -256)]), 0xB89008A4);
    // Sign-extending byte/halfword loads carry opc[23:22] inverted: the 32-bit
    // (Wd) variant is opc=11, the 64-bit (Xd) opc=10 (corrected from the db).
    assert_eq!(enc("ldtrsb", &[w(1), mem(2, -8)]), 0x38DF8841);
    assert_eq!(enc("ldtrsb", &[x(1), mem(2, -8)]), 0x389F8841);
    assert_eq!(enc("ldtrsh", &[w(1), mem(2, -8)]), 0x78DF8841);
    assert_eq!(enc("ldursb", &[x(1), mem(2, -8)]), 0x389F8041);
    assert_eq!(enc("ldapur", &[x(0), mem(1, -4)]), 0xD95FC020);
    assert_eq!(enc("stlur", &[w(2), mem(3, 5)]), 0x99005062);
    // Byte unsigned imm12 (bit 10, scale 1): a raw unsigned field.
    assert_eq!(enc("ldrb", &[w(0), mem(1, 5)]), 0x39401420);
    assert_eq!(enc("strb", &[w(2), mem(3, 4095)]), 0x393FFC62); // max imm12
    // Standalone signed imm8 (bit 10).
    assert_eq!(enc("smax", &[w(0), w(1), Opnd::Imm(-1)]), 0x11C3FC20);
    assert_eq!(enc("smax", &[x(2), x(3), Opnd::Imm(127)]), 0x91C1FC62);
    assert_eq!(enc("smin", &[w(4), w(5), Opnd::Imm(-128)]), 0x11CA00A4);
    // Range checks reject values the field cannot hold.
    assert!(encode("ldtr", &[w(0), mem(1, 256)]).is_err()); // > imm9 max
    assert!(encode("ldtr", &[w(0), mem(1, -257)]).is_err()); // < imm9 min
    assert!(encode("smax", &[w(0), w(1), Opnd::Imm(128)]).is_err()); // > imm8 max
}

#[cfg(feature = "std")]
mod differential {
    use super::super::super::isa_a64_table;
    use super::super::*;
    use alloc::string::String;
    use alloc::vec::Vec;
    use std::process::Command;

    #[track_caller]
    fn enabled() -> bool {
        let runs = |tool| Command::new(tool).arg("--version").output().is_ok();
        std::env::var("BADC_FUZZ_ASM").is_ok()
            && crate::c5::tests::requires("clang and objdump", runs("clang") && runs("objdump"))
    }

    fn hash(b: &[u8]) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for &x in b {
            h = (h ^ x as u64).wrapping_mul(0x100000001b3);
        }
        h
    }

    /// Assembler invocations to try in order: the native target first, then
    /// cross targets with the extensions the native default rejects. An
    /// assembler that does not know a feature name refuses its whole set, so
    /// the newer names are a set of their own.
    const ARGSETS: &[&[&str]] = &[
        &["--target=arm64-apple-darwin"],
        &[
            "--target=aarch64-linux-gnu",
            "-march=armv9.5a+memtag+tme+cpa+gcs",
        ],
        &[
            "--target=aarch64-linux-gnu",
            "-march=armv9.5a+aes+sha3+sm4+sve2-aes+sve2-sm4+sve2-sha3+sve2-bitperm+f32mm+f64mm",
        ],
        &[
            "--target=aarch64-linux-gnu",
            "-march=armv9.5a+the+rcpc3+d128+lse128+lsui+ite",
        ],
        &[
            "--target=aarch64-linux-gnu",
            "-march=armv9.5a+fp8+fp8dot2+fp8dot4+fp8fma",
        ],
    ];

    /// Assemble one A64 instruction and return its 32-bit word, or None if
    /// every argset rejects it.
    fn clang_word(itxt: &str) -> Option<u32> {
        ARGSETS.iter().find_map(|args| clang_word_with(itxt, args))
    }

    fn clang_word_with(itxt: &str, args: &[&str]) -> Option<u32> {
        let stem = alloc::format!("{:x}", hash(itxt.as_bytes()));
        let base = crate::c5::tests::unique_temp_path("badc-a64", &stem, "");
        let s = base.with_extension("s");
        let o = base.with_extension("o");
        std::fs::write(&s, alloc::format!(".text\n{itxt}\n")).ok()?;
        let out = Command::new("clang")
            .args(args)
            .arg("-c")
            .arg(&s)
            .arg("-o")
            .arg(&o)
            .output()
            .ok()?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&s);
            return None;
        }
        let dis = Command::new("objdump").arg("-d").arg(&o).output().ok()?;
        let _ = std::fs::remove_file(&s);
        let _ = std::fs::remove_file(&o);
        let text = String::from_utf8_lossy(&dis.stdout);
        // "       0: 8b020020    \tadd\tx0, x1, x2"
        for line in text.lines() {
            if let Some(colon) = line.find(':') {
                let after = line[colon + 1..].trim_start();
                let hexword: String = after
                    .chars()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .collect();
                if hexword.len() == 8
                    && line[..colon].trim().bytes().all(|b| b.is_ascii_hexdigit())
                    && !line[..colon].trim().is_empty()
                {
                    return u32::from_str_radix(&hexword, 16).ok();
                }
            }
        }
        None
    }

    /// The words of one assembler run over `lines`, one instruction per line;
    /// `Err` holds the indices of the lines it rejected (empty when the run
    /// failed without naming a line).
    fn assemble_batch(lines: &[&str], args: &[&str]) -> Result<Vec<u32>, Vec<usize>> {
        let mut src = String::from(".text\n");
        for l in lines {
            src.push_str(l);
            src.push('\n');
        }
        let stem = alloc::format!("{:x}", hash(src.as_bytes()));
        let base = crate::c5::tests::unique_temp_path("badc-a64b", &stem, "");
        let (s, o) = (base.with_extension("s"), base.with_extension("o"));
        std::fs::write(&s, &src).map_err(|_| Vec::new())?;
        let out = Command::new("clang")
            .args(args)
            .arg("-c")
            .arg(&s)
            .arg("-o")
            .arg(&o)
            .output();
        let _ = std::fs::remove_file(&s);
        let out = out.map_err(|_| Vec::new())?;
        if !out.status.success() {
            // "<path>:<line>:<col>: error: ..."; line 1 is the `.text` directive.
            let err = String::from_utf8_lossy(&out.stderr);
            let mut rejected: Vec<usize> = err
                .lines()
                .filter(|l| l.contains(": error:"))
                .filter_map(|l| l.split(':').nth(1)?.parse::<usize>().ok())
                .filter_map(|n| n.checked_sub(2))
                .filter(|&i| i < lines.len())
                .collect();
            rejected.dedup();
            return Err(rejected);
        }
        let dis = Command::new("objdump").arg("-d").arg(&o).output();
        let _ = std::fs::remove_file(&o);
        let dis = dis.map_err(|_| Vec::new())?;
        let text = String::from_utf8_lossy(&dis.stdout);
        let mut words = Vec::new();
        for line in text.lines() {
            let Some(colon) = line.find(':') else {
                continue;
            };
            let addr = line[..colon].trim();
            let hexword: String = line[colon + 1..]
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_hexdigit())
                .collect();
            if hexword.len() == 8 && !addr.is_empty() && addr.bytes().all(|b| b.is_ascii_hexdigit())
            {
                words.push(u32::from_str_radix(&hexword, 16).map_err(|_| Vec::new())?);
            }
        }
        Ok(words)
    }

    /// [`clang_word`] over many lines with one assembler run per argset and
    /// pass: each pass drops the lines the previous one rejected. A `movprfx`
    /// constrains the instruction after it, so it is assembled alone.
    fn clang_words(txts: &[String]) -> Vec<Option<u32>> {
        let mut out = alloc::vec![None; txts.len()];
        let mut pending: Vec<usize> = Vec::new();
        for (i, t) in txts.iter().enumerate() {
            if t.starts_with("movprfx") {
                out[i] = clang_word(t);
            } else {
                pending.push(i);
            }
        }
        for args in ARGSETS {
            let mut set = pending.clone();
            while !set.is_empty() {
                let lines: Vec<&str> = set.iter().map(|&i| txts[i].as_str()).collect();
                match assemble_batch(&lines, args) {
                    Ok(words) if words.len() == set.len() => {
                        for (&i, w) in set.iter().zip(words) {
                            out[i] = Some(w);
                        }
                        break;
                    }
                    Err(rejected) if !rejected.is_empty() => {
                        let mut k = 0;
                        set.retain(|_| {
                            k += 1;
                            !rejected.contains(&(k - 1))
                        });
                    }
                    // A line that is not one word, or a run that names no
                    // line: assemble each alone.
                    _ => {
                        for &i in &set {
                            out[i] = clang_word_with(&txts[i], args);
                        }
                        break;
                    }
                }
            }
            pending.retain(|&i| out[i].is_none());
        }
        out
    }

    /// The `.T` suffix of an SVE element size log2.
    fn sve_t(size: u8) -> char {
        ['b', 'h', 's', 'd', 'q'][size as usize]
    }

    /// The assembler spelling of a VFP imm8 constant, `+-(16 + frac) / 16 *
    /// 2^exp` with `exp` from the inverted-b:c:d exponent bits.
    fn vfp_text(code: u8) -> String {
        let cd = i32::from(code >> 4 & 3);
        let exp = if code & 0x40 != 0 { cd - 3 } else { cd + 1 };
        let v = f64::from(16 + (code & 15)) / 16.0 * 2f64.powi(exp);
        alloc::format!("#{}{v:?}", if code & 0x80 != 0 { "-" } else { "" })
    }

    /// The element sizes `(a, b)` a form with element-sized slots is swept at:
    /// its size field's allocated values, the sizes its agreement field
    /// admits, or every size, the assembler deciding which exist.
    fn form_sizes(f: &Form) -> Vec<(u8, u8)> {
        if !f.ops.iter().any(|p| {
            matches!(
                p,
                A64Op::Zt | A64Op::Pt | A64Op::ZtElem | A64Op::Vt(_) | A64Op::VtList(..)
            )
        }) {
            return alloc::vec![(0, 0)];
        }
        for fl in f.fields {
            match *fl {
                Field::SveSize { sizes, .. } => {
                    return sizes
                        .iter()
                        .filter(|&&s| s != 0xFF)
                        .map(|&s| (s & 15, s >> 4))
                        .collect();
                }
                Field::VecSize { b, sizes, .. } => {
                    return (0..4)
                        .filter(|s| sizes >> s & 1 != 0)
                        .map(|s| (s, s + u8::from(b != 0)))
                        .collect();
                }
                Field::SveSizeAgree { sizes, .. } => {
                    return (0..5)
                        .filter(|s| sizes >> s & 1 != 0)
                        .map(|s| (s, s))
                        .collect();
                }
                _ => {}
            }
        }
        (0..4).map(|s| (s, s)).collect()
    }

    /// Each slot's element size log2 at the form sizes `(a, b)`.
    fn slot_sizes(f: &Form, (sa, sb): (u8, u8)) -> Vec<u8> {
        let b = f.fields.iter().find_map(|fl| match *fl {
            Field::SveSize { b, .. } | Field::VecSize { b, .. } => Some(b),
            _ => None,
        });
        f.ops
            .iter()
            .enumerate()
            .map(|(i, p)| match *p {
                A64Op::Zs(k)
                | A64Op::Ps(k)
                | A64Op::Fpr(k)
                | A64Op::Vec(k, _)
                | A64Op::VecElem(k)
                | A64Op::VecList(_, k, _)
                | A64Op::VecLane(_, k)
                | A64Op::ZElem(k)
                | A64Op::ZList(_, k)
                | A64Op::ZMem(k)
                | A64Op::ZMemReg(k, _) => k,
                A64Op::VecGroup(_) => 2,
                A64Op::VecPair => 1,
                _ if b.is_some_and(|b| b >> i & 1 != 0) => sb,
                _ => sa,
            })
            .collect()
    }

    /// The register number a slot takes from `regs`: a tied slot repeats the
    /// slot it names, and a narrow register field limits the number.
    fn slot_num(f: &Form, regs: &[u8; 4], i: usize) -> u8 {
        let tied = f.fields.iter().find_map(|fl| match *fl {
            Field::SameReg { op, first } if op as usize == i => Some(first as usize),
            _ => None,
        });
        if let Some(first) = tied {
            return slot_num(f, regs, first);
        }
        // A register pair: an even register, then its successor.
        for fl in f.fields {
            match *fl {
                Field::RegPair { op } if op as usize == i => return regs[i % 4] & !1,
                Field::RegPair { op } if op as usize + 1 == i => {
                    return slot_num(f, regs, op as usize) + 1;
                }
                _ => {}
            }
        }
        let mut n = regs[i % 4] + 4 * (i / 4) as u8;
        for fl in f.fields {
            match *fl {
                Field::PLow { op, .. } if op as usize == i => n &= 7,
                Field::ZLow { op, width, .. } if op as usize == i => n &= (1 << width) - 1,
                _ => {}
            }
        }
        if matches!(
            f.ops[i],
            A64Op::P | A64Op::Pt | A64Op::Ps(_) | A64Op::PgM | A64Op::PgZ | A64Op::PgMZ
        ) {
            n &= 15;
        }
        n
    }

    fn xn(n: u8) -> Opnd {
        Opnd::Reg {
            num: n,
            is64: true,
            sp: false,
        }
    }

    fn cond_name(c: u8) -> &'static str {
        [
            "eq", "ne", "cs", "cc", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le",
            "al", "nv",
        ][c as usize & 15]
    }

    /// The field consuming the operand slot at `idx`.
    fn field_for(f: &Form, idx: usize) -> Option<Field> {
        f.fields.iter().copied().find(|fl| match *fl {
            Field::UImm { op, .. }
            | Field::SImm { op, .. }
            | Field::ScaledUImm { op, .. }
            | Field::ScaledSImm { op, .. }
            | Field::LogicalImm { op, .. }
            | Field::LogicalImmNot { op, .. }
            | Field::AddSubImm { op, .. }
            | Field::MovImm { op }
            | Field::MovHw { op }
            | Field::LslAlias { op, .. }
            | Field::ShrAlias { op }
            | Field::Shift { op, .. }
            | Field::Extend { op, .. }
            | Field::Cond { op, .. }
            | Field::SvePattern { op, .. }
            | Field::SveMul { op, .. }
            | Field::PredMerge { op, .. }
            | Field::SveImm8 { op, .. }
            | Field::SveShiftImm { op, .. }
            | Field::VecShiftImm { op, .. }
            | Field::ImmIs { op, .. }
            | Field::ModImm { op, .. }
            | Field::ImmIsElems { op, .. }
            | Field::ElemIndexIs { op, .. }
            | Field::FBitsScale { op, .. }
            | Field::Bitfield { op, .. }
            | Field::SveLogicalImm { op, .. }
            | Field::SveFpPair { op, .. }
            | Field::VfpImm8 { op, .. }
            | Field::VfpImm8Split { op }
            | Field::SveIndex { op, .. }
            | Field::SveDupIndex { op, .. }
            | Field::SplitImm { op, .. }
            | Field::SveMemVl { op, .. }
            | Field::SveZMem { op, .. }
            | Field::SveZMemReg { op, .. } => op as usize == idx,
            _ => false,
        })
    }

    /// A representative in-range offset for a memory slot that carries one
    /// (negative for the signed forms, positive for the unsigned ones, scaled
    /// where the field scales), or None for a base-only memory operand.
    fn mem_off(f: &Form, idx: usize) -> Option<i64> {
        f.fields.iter().find_map(|fl| match *fl {
            Field::SImm { op, .. } if op as usize == idx => Some(-8),
            Field::UImm { op, .. } if op as usize == idx => Some(8),
            Field::ScaledSImm { op, scale, .. } if op as usize == idx => Some(-(scale as i64)),
            Field::ScaledUImm { op, scale, .. } if op as usize == idx => Some(scale as i64),
            _ => None,
        })
    }

    /// Candidates for a non-register slot, derived from its field kind:
    /// rendered text plus the operand, `None` for an omitted optional shift.
    /// An index, a vector-base offset or an index extend is carried as an
    /// `Imm` the register slot's rendering reads. `sz` is each slot's
    /// element size log2.
    fn slot_cands(f: &Form, idx: usize, sz: &[u8]) -> Vec<Option<(String, Opnd)>> {
        let is64 = matches!(f.ops.first(), Some(A64Op::X));
        let imm = |v: i64| Some((alloc::format!("#{v}"), Opnd::Imm(v)));
        let fp = |code: u8| {
            Some(if code == 0xFF {
                (String::from("#0.0"), Opnd::Imm(0))
            } else {
                (vfp_text(code), Opnd::FpImm(code))
            })
        };
        if f.fields
            .iter()
            .any(|fl| matches!(*fl, Field::SveImm8 { shift_op, .. } if shift_op as usize == idx))
        {
            return alloc::vec![
                None,
                Some((String::from("lsl #0"), Opnd::Lsl(0))),
                Some((String::from("lsl #8"), Opnd::Lsl(8))),
            ];
        }
        // A modified immediate's shift: the amounts its element size takes,
        // `msl` the word moves'.
        if let Some(Field::ModImm { vop, kind, .. }) =
            f.fields.iter().copied().find(
                |fl| matches!(*fl, Field::ModImm { shift_op, .. } if shift_op as usize == idx),
            )
        {
            let lsl = |s: u32| Some((alloc::format!("lsl #{s}"), Opnd::Lsl(s)));
            let msl = |s: u32| Some((alloc::format!("msl #{s}"), Opnd::Msl(s)));
            return match sz[vop as usize] {
                1 => alloc::vec![None, lsl(8)],
                2 if kind < 2 => alloc::vec![None, lsl(8), lsl(24), msl(8), msl(16)],
                2 => alloc::vec![None, lsl(8), lsl(24)],
                _ => alloc::vec![None],
            };
        }
        // A bitfield alias's width slot follows its lsb slot.
        if f.fields
            .iter()
            .any(|fl| matches!(*fl, Field::Bitfield { op, .. } if op as usize + 1 == idx))
        {
            return [1i64, 8, 16].iter().map(|&v| imm(v)).collect();
        }
        // The add/sub-immediate shift slot is named by its value field, not by
        // a field of its own.
        if f.fields
            .iter()
            .any(|fl| matches!(*fl, Field::AddSubImm { shift_op, .. } if shift_op as usize == idx))
        {
            return alloc::vec![
                None,
                Some((String::from("lsl #0"), Opnd::Lsl(0))),
                Some((String::from("lsl #12"), Opnd::Lsl(12))),
            ];
        }
        match field_for(f, idx) {
            Some(Field::UImm { width, .. }) => {
                let max = (1i64 << width) - 1;
                let mut vs = alloc::vec![1i64, 5, max];
                vs.retain(|v| *v <= max);
                vs.dedup();
                vs.into_iter().map(imm).collect()
            }
            Some(Field::SImm { width, .. }) => {
                // Two's-complement field: exercise the extremes and a negative.
                let bound = 1i64 << (width - 1);
                [-bound, -1, bound - 1].iter().map(|&v| imm(v)).collect()
            }
            Some(Field::ScaledSImm { width, scale, .. }) => {
                let (bound, scale) = (1i64 << (width - 1), scale as i64);
                [-bound * scale, -scale, (bound - 1) * scale]
                    .iter()
                    .map(|&v| imm(v))
                    .collect()
            }
            Some(Field::ScaledUImm { width, scale, .. }) => {
                let (max, scale) = ((1i64 << width) - 1, scale as i64);
                [scale, max * scale].iter().map(|&v| imm(v)).collect()
            }
            Some(Field::LogicalImm { is64, .. } | Field::LogicalImmNot { is64, .. }) => if is64 {
                &[
                    0xFFi64,
                    1,
                    0xF0F0_F0F0_F0F0_F0F0u64 as i64,
                    0x0000_FFFF_0000_FFFF,
                ][..]
            } else {
                &[0xFFi64, 1, 0xF0F0_F0F0u32 as i64, 0xFFFF][..]
            }
            .iter()
            .map(|&v| imm(v))
            .collect(),
            // 4096 has no 12-bit form: the encoder must pick the shifted one.
            Some(Field::AddSubImm { .. }) => [1i64, 4095, 4096].iter().map(|&v| imm(v)).collect(),
            Some(Field::MovImm { .. }) => [0x1234i64, 0, 0xFFFF].iter().map(|&v| imm(v)).collect(),
            Some(Field::MovHw { .. }) => {
                let lsl = |s: u32| Some((alloc::format!("lsl #{s}"), Opnd::Lsl(s)));
                let mut vs = alloc::vec![None, lsl(16)];
                if is64 {
                    vs.push(lsl(48));
                }
                vs
            }
            Some(Field::LslAlias { is64, .. }) => {
                let w = if is64 { 64 } else { 32 };
                [1i64, 4, w - 1].iter().map(|&v| imm(v)).collect()
            }
            Some(Field::ShrAlias { .. }) => {
                let w = if is64 { 64 } else { 32 };
                [1i64, 4, w - 1].iter().map(|&v| imm(v)).collect()
            }
            Some(Field::Shift { is64, ror, .. }) => {
                let w = if is64 { 64 } else { 32 };
                let mut vs = alloc::vec![
                    None,
                    Some((String::from("lsl #1"), Opnd::Lsl(1))),
                    Some((String::from("lsr #3"), Opnd::Shift { kind: 1, amount: 3 },)),
                    Some((
                        alloc::format!("asr #{}", w - 1),
                        Opnd::Shift {
                            kind: 2,
                            amount: w - 1,
                        },
                    )),
                ];
                if ror {
                    vs.push(Some((
                        String::from("ror #5"),
                        Opnd::Shift { kind: 3, amount: 5 },
                    )));
                }
                vs
            }
            // The extend is always written out: an absent one would leave an
            // operand list the shifted-register form also expresses, and the
            // assembler (like the encoder) prefers that form there.
            Some(Field::Extend { is64, .. }) => {
                let e = |t: &str, option: u8, amount: u8| {
                    Some((String::from(t), Opnd::Extend { option, amount }))
                };
                let mut vs = alloc::vec![
                    e("uxtb", 0, 0),
                    e("uxth #1", 1, 1),
                    e("uxtw #4", 2, 4),
                    e("sxtb #2", 4, 2),
                    e("sxth", 5, 0),
                    e("sxtw #3", 6, 3),
                    e("uxtx", 3, 0),
                    e("sxtx #1", 7, 1),
                ];
                if is64 {
                    vs.push(Some((String::from("lsl #2"), Opnd::Lsl(2))));
                }
                vs
            }
            Some(Field::Cond { inv, .. }) => {
                let mut cs = alloc::vec![1u8, 11];
                if !inv {
                    cs.push(14); // al: valid only where the condition is direct
                }
                cs.into_iter()
                    .map(|c| Some((String::from(cond_name(c)), Opnd::Cond(c))))
                    .collect()
            }
            // A written multiplier needs a written pattern ahead of it, so the
            // pattern is always spelled and the multiplier is optional.
            Some(Field::SvePattern { .. }) => {
                [("all", 31u8), ("pow2", 0), ("vl256", 13), ("#14", 14)]
                    .iter()
                    .map(|&(t, p)| Some((String::from(t), Opnd::SvePattern(p))))
                    .collect()
            }
            Some(Field::SveMul { .. }) => alloc::vec![
                None,
                Some((String::from("mul #16"), Opnd::SveMul(16))),
                Some((String::from("mul #3"), Opnd::SveMul(3))),
            ],
            Some(Field::PredMerge { .. }) => alloc::vec![imm(1), imm(0)],
            Some(Field::SveImm8 { signed: true, .. }) => {
                [-128i64, -1, 127, -256].iter().map(|&v| imm(v)).collect()
            }
            Some(Field::SveImm8 { .. }) => [0i64, 1, 255, 512].iter().map(|&v| imm(v)).collect(),
            Some(Field::ImmIs { value, .. }) => alloc::vec![imm(i64::from(value))],
            Some(Field::ModImm { vop, .. }) if sz[vop as usize] == 3 => {
                alloc::vec![imm(0xFF00_FF00_FF00_FF00u64 as i64), imm(0), imm(-1)]
            }
            Some(Field::ModImm { .. }) => alloc::vec![imm(0x5A), imm(0), imm(0xFF)],
            Some(Field::ElemIndexIs { index, .. }) => alloc::vec![imm(i64::from(index))],
            Some(Field::FBitsScale { max, .. }) => alloc::vec![imm(1), imm(i64::from(max))],
            Some(Field::Bitfield { .. }) => [0i64, 4, 8].iter().map(|&v| imm(v)).collect(),
            Some(Field::ImmIsElems { vop, count, .. }) => {
                alloc::vec![imm(i64::from(count) << sz[vop as usize])]
            }
            Some(
                Field::SveShiftImm { zop: vop, left, .. } | Field::VecShiftImm { vop, left, .. },
            ) => {
                let es = 8i64 << sz[vop as usize];
                let vs = if left { [0, 1, es - 1] } else { [1, 2, es] };
                vs.iter().map(|&v| imm(v)).collect()
            }
            Some(Field::SveLogicalImm { .. }) => {
                [1i64, 0xF0, 0x7E].iter().map(|&v| imm(v)).collect()
            }
            Some(Field::SveFpPair { zero, one, .. }) => alloc::vec![fp(zero), fp(one)],
            Some(Field::VfpImm8 { .. } | Field::VfpImm8Split { .. }) => {
                [0x70u8, 0x60, 0xF0, 0x7F].iter().map(|&c| fp(c)).collect()
            }
            Some(Field::SplitImm { lo_w, hi_w, .. } | Field::SveIndex { lo_w, hi_w, .. }) => {
                [0i64, 1, (1 << (lo_w + hi_w)) - 1]
                    .iter()
                    .map(|&v| imm(v))
                    .collect()
            }
            Some(Field::SveDupIndex { op, .. }) => [0i64, 1, (64 >> sz[op as usize]) - 1]
                .iter()
                .map(|&v| imm(v))
                .collect(),
            Some(Field::SveZMem { msz, .. }) => [0i64, 1 << msz, 31 << msz]
                .iter()
                .map(|&v| imm(v))
                .collect(),
            Some(Field::SveMemVl { scale, .. }) => {
                let scale = i64::from(scale);
                [0, -8 * scale, 7 * scale].iter().map(|&v| imm(v)).collect()
            }
            // The index modifier: 0 none, 1 `lsl`, 2 `uxtw`, 3 `sxtw`.
            Some(Field::SveZMemReg { .. }) => match f.ops[idx] {
                A64Op::ZMemReg(_, 0) => alloc::vec![imm(0)],
                A64Op::ZMemReg(_, 1) => alloc::vec![imm(1)],
                _ => alloc::vec![imm(2), imm(3)],
            },
            _ => Vec::new(),
        }
    }

    /// Every name in the generated system-register table must encode as the
    /// assembler does: `mrs x0, NAME` (or `msr NAME, x0` for a write-only
    /// register) equals the base word with the table's 16-bit selector
    /// spliced in. Names the local assembler does not know are skipped.
    #[test]
    fn sysreg_table_matches_assembler() {
        if !enabled() {
            return;
        }
        let (mut checked, mut skipped) = (0usize, 0usize);
        for &(name, field) in super::super::super::sysreg_a64_table::SYSREGS {
            let want_r = 0xD530_0000 | ((u32::from(field) & 0x7FFF) << 5);
            let want_w = 0xD510_0000 | ((u32::from(field) & 0x7FFF) << 5);
            let got = clang_word(&alloc::format!("mrs x0, {name}"))
                .map(|w| (w, want_r))
                .or_else(|| clang_word(&alloc::format!("msr {name}, x0")).map(|w| (w, want_w)));
            match got {
                Some((w, want)) => {
                    assert_eq!(w, want, "sysreg `{name}` (selector {field:#06x})");
                    assert_eq!(super::super::super::asm::sysreg_field(name), Some(field));
                    checked += 1;
                }
                None => skipped += 1,
            }
        }
        assert!(checked > 500, "only {checked} registers checked");
        std::eprintln!("sysreg table: {checked} verified, {skipped} unknown to the assembler");
    }

    /// The same for the `dc` / `ic` / `at` / `tlbi` operation tables: each
    /// name's word equals the `sys`-alias base with the table's selector.
    #[test]
    fn sysop_tables_match_assembler() {
        if !enabled() {
            return;
        }
        use super::super::super::sysreg_a64_table::{AT_OPS, DC_OPS, IC_OPS, TLBI_OPS};
        let (mut checked, mut skipped) = (0usize, 0usize);
        for (mnem, table) in [
            ("dc", DC_OPS),
            ("ic", IC_OPS),
            ("at", AT_OPS),
            ("tlbi", TLBI_OPS),
        ] {
            for &(name, sel) in table {
                let sel = u32::from(sel);
                let base = 0xD508_0000
                    | ((sel >> 11) << 16)
                    | (((sel >> 7) & 15) << 12)
                    | (((sel >> 3) & 15) << 8)
                    | ((sel & 7) << 5);
                // The register-taking spelling covers both: an operation with
                // no register operand encodes Rt = 31, which the assembler
                // also accepts written as `xzr`.
                let got = clang_word(&alloc::format!("{mnem} {name}, x0"))
                    .map(|w| (w, base))
                    .or_else(|| {
                        clang_word(&alloc::format!("{mnem} {name}")).map(|w| (w, base | 31))
                    });
                match got {
                    Some((w, want)) => {
                        assert_eq!(w, want, "`{mnem} {name}` (selector {sel:#06x})");
                        assert_eq!(super::super::super::asm::sysop_base(mnem, name), Some(base));
                        checked += 1;
                    }
                    None => skipped += 1,
                }
            }
        }
        assert!(checked > 100, "only {checked} operations checked");
        std::eprintln!("sysop tables: {checked} verified, {skipped} unknown to the assembler");
    }

    /// Sweep the catalog itself: synthesize operands for every form from its
    /// operand pattern, at each element size it has, and require the encoded
    /// word to equal the assembler's. Register numbers avoid 31, so no zr/sp
    /// alias re-canonicalization can shift the assembler's word choice.
    /// `bad` (encoded, disagrees) and `gap` (assembler accepts, encode
    /// refuses) both fail, as does a form with a slot the sweep cannot
    /// spell: an operand list short of the form's is no test of it. `skip`
    /// counts cases the local assemblers reject; a mnemonic none of whose
    /// cases assemble is reported.
    #[test]
    fn differential_sweep() {
        if !enabled() {
            return;
        }
        type Case = (String, Vec<Opnd>, &'static str);
        let regsets: [[u8; 4]; 3] = [[1, 2, 3, 4], [9, 10, 11, 12], [20, 21, 22, 23]];
        let mut cases: Vec<Case> = Vec::new();
        // An `sp` case with the text of the case it varies.
        let mut sp_cases: Vec<(Case, String)> = Vec::new();
        let mut unspelled: std::collections::BTreeSet<&'static str> = Default::default();
        for f in isa_a64_table::FORMS {
            for fsz in form_sizes(f) {
                let sz = slot_sizes(f, fsz);
                let cands: Vec<Vec<Option<(String, Opnd)>>> = f
                    .ops
                    .iter()
                    .enumerate()
                    .map(|(i, p)| match p {
                        A64Op::X
                        | A64Op::W
                        | A64Op::RegAny
                        | A64Op::Mem
                        | A64Op::MemPre
                        | A64Op::MemReg => Vec::new(),
                        _ => slot_cands(f, i, &sz),
                    })
                    .collect();
                let build = |regs: &[u8; 4], slot: usize, pick: usize, sp_slot: usize| {
                    let mut txt: Vec<String> = Vec::new();
                    let mut ops: Vec<Opnd> = Vec::new();
                    let cand = |i: usize| match cands[i].get(if i == slot { pick } else { 0 }) {
                        Some(Some((t, o))) => Some((t.clone(), *o)),
                        _ => None,
                    };
                    let carried = |i: usize| match cand(i) {
                        Some((_, Opnd::Imm(v))) => Some(v),
                        _ => None,
                    };
                    let base = |i: usize| {
                        if i == sp_slot {
                            (31, String::from("sp"))
                        } else {
                            (regs[i % 4], alloc::format!("x{}", regs[i % 4]))
                        }
                    };
                    // The extended register's width follows the written extend.
                    let ext_is64 = f
                        .ops
                        .iter()
                        .position(|p| matches!(p, A64Op::OptExt))
                        .and_then(|e| cands[e].get(if e == slot { pick } else { 0 })?.as_ref())
                        .is_some_and(|(_, o)| match o {
                            Opnd::Extend { option, .. } => option & 3 == 3,
                            _ => true, // `lsl` in an extended group is uxtx
                        });
                    for (i, p) in f.ops.iter().enumerate() {
                        let n = slot_num(f, regs, i);
                        match *p {
                            A64Op::X | A64Op::W | A64Op::RegAny => {
                                let is64 = match p {
                                    A64Op::X => true,
                                    A64Op::W => false,
                                    _ => ext_is64,
                                };
                                let sp = i == sp_slot;
                                txt.push(match (sp, is64) {
                                    (true, true) => String::from("sp"),
                                    (true, false) => String::from("wsp"),
                                    (false, _) => {
                                        alloc::format!("{}{}", if is64 { 'x' } else { 'w' }, n)
                                    }
                                });
                                ops.push(Opnd::Reg {
                                    num: if sp { 31 } else { n },
                                    is64,
                                    sp,
                                });
                            }
                            A64Op::Mem | A64Op::MemPre => {
                                let pre = matches!(p, A64Op::MemPre);
                                let (b, bt) = base(i);
                                let off = mem_off(f, i).unwrap_or(0);
                                txt.push(match (pre, off) {
                                    (false, 0) => alloc::format!("[{bt}]"),
                                    (false, _) => alloc::format!("[{bt}, #{off}]"),
                                    // A writeback with no offset (`cpyfp [x1]!`).
                                    (true, _) if mem_off(f, i).is_none() => {
                                        alloc::format!("[{bt}]!")
                                    }
                                    (true, _) => alloc::format!("[{bt}, #{off}]!"),
                                });
                                ops.push(Opnd::Mem { base: b, off, pre });
                            }
                            // x7 is outside every regset, so the index never
                            // collides with a base or data register. An SVE
                            // index is shifted by its memory size.
                            A64Op::MemReg => {
                                let (b, bt) = base(i);
                                let shift = f.fields.iter().find_map(|fl| match *fl {
                                    Field::SveMemReg { op, msz, .. }
                                        if op as usize == i && msz != 0 =>
                                    {
                                        Some(msz)
                                    }
                                    _ => None,
                                });
                                txt.push(match shift {
                                    Some(s) => alloc::format!("[{bt}, x7, lsl #{s}]"),
                                    None => alloc::format!("[{bt}, x7]"),
                                });
                                ops.push(Opnd::MemReg {
                                    base: b,
                                    index: 7,
                                    option: 0b011,
                                    shift,
                                });
                            }
                            A64Op::Z | A64Op::Zt | A64Op::Zs(_) => {
                                let size = (*p != A64Op::Z).then_some(sz[i]);
                                txt.push(match size {
                                    Some(s) => alloc::format!("z{n}.{}", sve_t(s)),
                                    None => alloc::format!("z{n}"),
                                });
                                ops.push(Opnd::ZReg { num: n, size });
                            }
                            A64Op::P | A64Op::Pt | A64Op::Ps(_) => {
                                let size = (*p != A64Op::P).then_some(sz[i]);
                                txt.push(match size {
                                    Some(s) => alloc::format!("p{n}.{}", sve_t(s)),
                                    None => alloc::format!("p{n}"),
                                });
                                ops.push(Opnd::PReg { num: n, size });
                            }
                            A64Op::PgM | A64Op::PgZ | A64Op::PgMZ => {
                                let merge = match p {
                                    A64Op::PgM => true,
                                    A64Op::PgZ => false,
                                    _ => carried(i) != Some(0),
                                };
                                txt.push(alloc::format!("p{n}/{}", if merge { 'm' } else { 'z' }));
                                ops.push(Opnd::PRegQ { num: n, merge });
                            }
                            A64Op::Vec(_, q) | A64Op::Vt(q) => {
                                let size = sz[i];
                                let lanes = (64u32 << u8::from(q)) >> (3 + size);
                                let t = ['b', 'h', 's', 'd', 'q'][usize::from(size)];
                                txt.push(alloc::format!("v{n}.{lanes}{t}"));
                                ops.push(Opnd::VecReg { num: n, size, q });
                            }
                            A64Op::XWb => {
                                txt.push(alloc::format!("x{n}!"));
                                ops.push(Opnd::RegWb(n));
                            }
                            A64Op::Fpr(k) => {
                                txt.push(alloc::format!("{}{n}", sve_t(k)));
                                ops.push(match k {
                                    0 | 1 => Opnd::VScalar { num: n, size: k },
                                    2 | 3 => Opnd::VReg {
                                        num: n,
                                        is_d: k == 3,
                                    },
                                    _ => Opnd::QReg(n),
                                });
                            }
                            A64Op::ZList(count, k) => {
                                let regs: Vec<String> = (0..count)
                                    .map(|j| alloc::format!("z{}.{}", (n + j) % 32, sve_t(k)))
                                    .collect();
                                txt.push(alloc::format!("{{{}}}", regs.join(", ")));
                                ops.push(Opnd::ZList {
                                    first: n,
                                    count,
                                    size: k,
                                });
                            }
                            A64Op::VecList(count, _, q) | A64Op::VtList(count, q) => {
                                let size = sz[i];
                                let lanes = (64u32 << u8::from(q)) >> (3 + size);
                                let t = ['b', 'h', 's', 'd', 'q'][usize::from(size)];
                                let regs: Vec<String> = (0..count)
                                    .map(|k| alloc::format!("v{}.{lanes}{t}", (n + k) % 32))
                                    .collect();
                                txt.push(alloc::format!("{{{}}}", regs.join(", ")));
                                ops.push(Opnd::VecList {
                                    first: n,
                                    count,
                                    size,
                                    q,
                                });
                            }
                            A64Op::VecLane(count, k) => {
                                let index = carried(i).unwrap_or(0) as u8;
                                let t = ['b', 'h', 's', 'd'][usize::from(k)];
                                let regs: Vec<String> = (0..count)
                                    .map(|j| alloc::format!("v{}.{t}", (n + j) % 32))
                                    .collect();
                                txt.push(alloc::format!("{{{}}}[{index}]", regs.join(", ")));
                                ops.push(Opnd::VecListLane {
                                    first: n,
                                    count,
                                    size: k,
                                    index,
                                });
                            }
                            A64Op::VecGroup(k) => {
                                let index = carried(i).unwrap_or(0) as u8;
                                let t = ["4b", "2h"][usize::from(k)];
                                txt.push(alloc::format!("v{n}.{t}[{index}]"));
                                ops.push(Opnd::VecElem {
                                    num: n,
                                    size: 2,
                                    index,
                                });
                            }
                            A64Op::VecPair => {
                                txt.push(alloc::format!("v{n}.2h"));
                                ops.push(Opnd::VecPair(n));
                            }
                            A64Op::VecElem(k) => {
                                let index = carried(i).unwrap_or(0) as u8;
                                let t = ['b', 'h', 's', 'd'][usize::from(k)];
                                txt.push(alloc::format!("v{n}.{t}[{index}]"));
                                ops.push(Opnd::VecElem {
                                    num: n,
                                    size: k,
                                    index,
                                });
                            }
                            A64Op::ZElem(_) | A64Op::ZtElem => {
                                let index = carried(i).unwrap_or(0) as u8;
                                txt.push(alloc::format!("z{n}.{}[{index}]", sve_t(sz[i])));
                                ops.push(Opnd::ZElem {
                                    num: n,
                                    size: sz[i],
                                    index,
                                });
                            }
                            A64Op::ZMem(k) => {
                                let off = carried(i).unwrap_or(0);
                                txt.push(if off == 0 {
                                    alloc::format!("[z{n}.{}]", sve_t(k))
                                } else {
                                    alloc::format!("[z{n}.{}, #{off}]", sve_t(k))
                                });
                                ops.push(Opnd::ZMem {
                                    base: n,
                                    size: k,
                                    off,
                                });
                            }
                            A64Op::ZMemReg(k, kind) => {
                                let (b, bt) = base(i);
                                let msz = f.fields.iter().find_map(|fl| match *fl {
                                    Field::SveZMemReg { op, msz, .. } if op as usize == i => {
                                        Some(msz)
                                    }
                                    _ => None,
                                });
                                let ext = carried(i).unwrap_or(0) as u8;
                                let amount = if kind == 1 || kind == 3 { msz } else { None };
                                let m = match (ext, amount) {
                                    (0, _) => String::new(),
                                    (1, Some(a)) => alloc::format!(", lsl #{a}"),
                                    (e, a) => alloc::format!(
                                        ", {}{}",
                                        if e == 3 { "sxtw" } else { "uxtw" },
                                        a.map_or(String::new(), |a| alloc::format!(" #{a}"))
                                    ),
                                };
                                txt.push(alloc::format!("[{bt}, z7.{}{m}]", sve_t(k)));
                                ops.push(Opnd::ZMemReg {
                                    base: b,
                                    index: 7,
                                    size: k,
                                    ext,
                                    amount,
                                });
                            }
                            A64Op::MemVl => {
                                let (b, bt) = base(i);
                                let off = carried(i).unwrap_or(0);
                                txt.push(if off == 0 {
                                    alloc::format!("[{bt}]")
                                } else {
                                    alloc::format!("[{bt}, #{off}, mul vl]")
                                });
                                ops.push(Opnd::MemVl { base: b, off });
                            }
                            A64Op::Zero => {
                                // The FP compares write `#0.0`, the integer ones `#0`.
                                let fp = f.mnemonic.starts_with('f');
                                txt.push(String::from(if fp { "#0.0" } else { "#0" }));
                                ops.push(Opnd::Imm(0));
                            }
                            A64Op::OptLsl
                            | A64Op::OptModShift
                            | A64Op::OptShift
                            | A64Op::OptExt
                            | A64Op::OptPattern
                            | A64Op::OptMul => {
                                if let Some((t, o)) = cand(i) {
                                    txt.push(t);
                                    ops.push(o);
                                }
                            }
                            _ => {
                                let (t, o) = cand(i)?;
                                txt.push(t);
                                ops.push(o);
                            }
                        }
                    }
                    let txt = if txt.is_empty() {
                        String::from(f.mnemonic)
                    } else {
                        alloc::format!("{} {}", f.mnemonic, txt.join(", "))
                    };
                    Some((txt, ops, f.mnemonic))
                };
                let Some(first) = build(&regsets[0], usize::MAX, 0, usize::MAX) else {
                    unspelled.insert(f.mnemonic);
                    continue;
                };
                let has_regs = f.ops.iter().any(|p| {
                    !matches!(
                        p,
                        A64Op::Imm
                            | A64Op::OptLsl
                            | A64Op::OptShift
                            | A64Op::OptExt
                            | A64Op::Cond
                            | A64Op::OptPattern
                            | A64Op::OptMul
                            | A64Op::FImm
                            | A64Op::FImm8
                            | A64Op::Zero
                    )
                });
                let first_txt = first.0.clone();
                cases.push(first);
                for regs in regsets.iter().skip(1).take(if has_regs { 2 } else { 0 }) {
                    cases.extend(build(regs, usize::MAX, 0, usize::MAX));
                }
                for (i, c) in cands.iter().enumerate() {
                    for pick in 1..c.len() {
                        cases.extend(build(&regsets[0], i, pick, usize::MAX));
                    }
                }
                // Every register and memory slot written as `sp`: the assembler
                // and the encoder must agree on whether register 31 names the
                // stack pointer there, and on the word when it does.
                for (i, p) in f.ops.iter().enumerate() {
                    if matches!(
                        p,
                        A64Op::X
                            | A64Op::W
                            | A64Op::RegAny
                            | A64Op::Mem
                            | A64Op::MemPre
                            | A64Op::MemReg
                            | A64Op::MemVl
                            | A64Op::ZMemReg(..)
                    ) && let Some(c) = build(&regsets[0], usize::MAX, 0, i)
                    {
                        sp_cases.push((c, first_txt.clone()));
                    }
                }
                // Register-offset extend variants: every option, both S encodings.
                if let Some(mi) = f.ops.iter().position(|p| matches!(p, A64Op::MemReg))
                    && let Some(sl2) = f.fields.iter().find_map(|fl| match *fl {
                        Field::MemRegIdx { sl2, .. } => Some(sl2),
                        _ => None,
                    })
                {
                    let variants: [(String, u8, Option<u8>); 4] = [
                        (alloc::format!("x7, lsl #{sl2}"), 0b011, Some(sl2)),
                        (String::from("w7, uxtw"), 0b010, None),
                        (alloc::format!("w7, sxtw #{sl2}"), 0b110, Some(sl2)),
                        (String::from("x7, sxtx"), 0b111, None),
                    ];
                    for (itxt, option, shift) in variants {
                        let (txt, mut ops, m) = build(&regsets[0], usize::MAX, 0, usize::MAX)
                            .expect("the form spelled above");
                        let txt = txt.replace("x7]", &alloc::format!("{itxt}]"));
                        ops[mi] = Opnd::MemReg {
                            base: regsets[0][mi],
                            index: 7,
                            option,
                            shift,
                        };
                        cases.push((txt, ops, m));
                    }
                }
            }
        }
        cases.sort_by(|a, b| a.0.cmp(&b.0));
        cases.dedup_by(|a, b| a.0 == b.0);

        let (mut ok, mut bad, mut gap, mut skip) = (0, 0, 0, 0);
        let mut fails: Vec<String> = Vec::new();
        let mut gaps: Vec<String> = Vec::new();
        let mut accepted: std::collections::BTreeSet<&str> = Default::default();
        let mut rejected: std::collections::BTreeSet<&'static str> = Default::default();
        let mut assembled: std::collections::BTreeSet<String> = Default::default();
        let txts: Vec<String> = cases.iter().map(|c| c.0.clone()).collect();
        for ((txt, ops, m), want) in cases.iter().zip(clang_words(&txts)) {
            let Some(want) = want else {
                skip += 1;
                rejected.insert(m);
                continue;
            };
            accepted.insert(m);
            assembled.insert(txt.clone());
            // The row itself, which a hand-written form ahead of it would
            // otherwise answer for, and the whole encoder.
            if let Ok(got) = encode(m, ops)
                && got != want
            {
                bad += 1;
                fails.push(alloc::format!(
                    "{txt}: encode gives {got:08x} want {want:08x}"
                ));
            }
            match encode_catalog(m, ops) {
                Ok(got) if got == want => ok += 1,
                Ok(got) => {
                    bad += 1;
                    if fails.len() < 40 {
                        fails.push(alloc::format!("{txt}: got {got:08x} want {want:08x}"));
                    }
                }
                Err(e) => {
                    gap += 1;
                    if gaps.len() < 40 {
                        gaps.push(alloc::format!("{txt}: {e}"));
                    }
                }
            }
        }
        // An `sp` operand must encode exactly where the assembler encodes one
        // and be rejected exactly where the assembler rejects it; a silently
        // zero-register encoding is the failure this guards. A case whose
        // register-numbered spelling the assembler rejects says nothing.
        sp_cases.retain(|(_, of)| assembled.contains(of));
        let (mut sp_ok, mut sp_bad) = (0, 0);
        let sp_txts: Vec<String> = sp_cases.iter().map(|((t, ..), _)| t.clone()).collect();
        for (((txt, ops, m), _), want) in sp_cases.iter().zip(clang_words(&sp_txts)) {
            match (want, encode(m, ops)) {
                (Some(want), Ok(got)) if got == want => sp_ok += 1,
                (None, Err(_)) => sp_ok += 1,
                (want, got) => {
                    sp_bad += 1;
                    if fails.len() < 40 {
                        fails.push(alloc::format!(
                            "{txt}: got {} want {}",
                            match got {
                                Ok(w) => alloc::format!("{w:08x}"),
                                Err(e) => e,
                            },
                            match want {
                                Some(w) => alloc::format!("{w:08x}"),
                                None => String::from("(rejected)"),
                            }
                        ));
                    }
                }
            }
        }
        for f in &fails {
            std::eprintln!("  FAIL {f}");
        }
        for g in &gaps {
            std::eprintln!("  GAP {g}");
        }
        std::eprintln!(
            "a64 differential_sweep: forms={} cases={} OK={ok} BAD={bad} GAP={gap} SKIP={skip} \
             sp_cases={} sp_OK={sp_ok} sp_BAD={sp_bad}",
            isa_a64_table::FORMS.len(),
            cases.len(),
            sp_cases.len()
        );
        let never: Vec<&str> = rejected.difference(&accepted).copied().collect();
        if !never.is_empty() {
            std::eprintln!("  never assembled (assembler rejects): {}", never.join(" "));
        }
        let unspelled: Vec<&str> = unspelled.into_iter().collect();
        assert!(
            unspelled.is_empty(),
            "forms with an operand the sweep cannot spell: {unspelled:?}"
        );
        assert_eq!(bad, 0, "A64 catalog words disagree with the assembler");
        assert_eq!(sp_bad, 0, "sp operands disagree with the assembler");
        assert_eq!(gap, 0, "synthesized catalog operands failed to encode");
    }

    /// Cross-check the logical-immediate encoder against the assembler for
    /// every canonical bitmask element size, both 64- and 32-bit.
    #[test]
    fn logical_immediate_matches_assembler() {
        if !enabled() {
            return;
        }
        let mut checked = 0;
        let mut bad = 0;
        // A representative spread of masks per element size.
        let masks64: &[u64] = &[
            0xFF,
            0x1,
            0xF0F0_F0F0_F0F0_F0F0,
            0xFFFF_FFFF_FFFF_FFF0,
            0x0000_FFFF_0000_FFFF,
            0x8000_0000_0000_0001,
            0xAAAA_AAAA_AAAA_AAAA,
            0x3FFF_FFFF_FFFF_FFFF,
        ];
        for &mask in masks64 {
            let Some(want) = clang_word(&alloc::format!("and x0, x1, #{mask}")) else {
                continue;
            };
            let got = encode("and", &[xn(0), xn(1), Opnd::Imm(mask as i64)]).unwrap();
            checked += 1;
            if got != want {
                bad += 1;
                std::eprintln!("  logimm {mask:#x}: got {got:08x} want {want:08x}");
            }
        }
        std::eprintln!("a64 logical_immediate: checked={checked} bad={bad}");
        assert_eq!(
            bad, 0,
            "logical-immediate encoding disagrees with the assembler"
        );
    }
}

/// The SHA3, SM3 and SM4 forms and `fjcvtzs`, each word as LLVM's
/// assembler encodes it.
#[test]
fn sha3_sm3_sm4_and_jscvt_forms() {
    let v = |num: u8, size: u8| Opnd::VecReg { num, size, q: true };
    let s = |n| v(n, 2);
    assert_eq!(
        enc("bcax", &[v(1, 0), v(2, 0), v(3, 0), v(4, 0)]),
        0xCE23_1041
    );
    assert_eq!(enc("rax1", &[v(1, 3), v(2, 3), v(3, 3)]), 0xCE63_8C41);
    assert_eq!(
        enc("xar", &[v(1, 3), v(2, 3), v(3, 3), Opnd::Imm(63)]),
        0xCE83_FC41
    );
    assert!(encode("xar", &[v(1, 3), v(2, 3), v(3, 3), Opnd::Imm(64)]).is_err());
    assert_eq!(enc("sm3ss1", &[s(1), s(2), s(3), s(4)]), 0xCE43_1041);
    let lane = |index| Opnd::VecElem {
        num: 3,
        size: 2,
        index,
    };
    for (m, index, word) in [
        ("sm3tt1a", 3, 0xCE43_B041),
        ("sm3tt1b", 1, 0xCE43_9441),
        ("sm3tt2a", 2, 0xCE43_A841),
        ("sm3tt2b", 0, 0xCE43_8C41),
    ] {
        assert_eq!(enc(m, &[s(1), s(2), lane(index)]), word, "{m}");
    }
    assert_eq!(enc("sm3partw1", &[s(1), s(2), s(3)]), 0xCE63_C041);
    assert_eq!(enc("sm3partw2", &[s(1), s(2), s(3)]), 0xCE63_C441);
    assert_eq!(enc("sm4e", &[s(1), s(2)]), 0xCEC0_8441);
    assert_eq!(enc("sm4ekey", &[s(1), s(2), s(3)]), 0xCE63_C841);
    assert!(encode("sm4e", &[v(1, 3), v(2, 3)]).is_err());
    assert_eq!(
        enc("fjcvtzs", &[w(3), Opnd::VReg { num: 5, is_d: true }]),
        0x1E7E_00A3
    );
}

/// The FP roundings, scalar and vector, each word as LLVM's assembler
/// encodes it.
#[test]
fn frint_forms() {
    let d = |num| Opnd::VReg { num, is_d: true };
    let s = |num| Opnd::VReg { num, is_d: false };
    let v = |num: u8, size: u8, q: bool| Opnd::VecReg { num, size, q };
    assert_eq!(enc("frintn", &[d(0), d(1)]), 0x1E64_4020);
    assert_eq!(enc("frint32z", &[s(0), s(1)]), 0x1E28_4020);
    assert_eq!(enc("frint64x", &[d(2), d(3)]), 0x1E69_C062);
    for (m, word) in [
        ("frintn", 0x4E21_8820),
        ("frintp", 0x4EA1_8820),
        ("frintm", 0x4E21_9820),
        ("frintz", 0x4EA1_9820),
        ("frinta", 0x6E21_8820),
        ("frintx", 0x6E21_9820),
        ("frinti", 0x6EA1_9820),
        ("frint32z", 0x4E21_E820),
        ("frint32x", 0x6E21_E820),
        ("frint64z", 0x4E21_F820),
    ] {
        assert_eq!(enc(m, &[v(0, 2, true), v(1, 2, true)]), word, "{m}");
    }
    assert_eq!(enc("frintn", &[v(0, 3, true), v(1, 3, true)]), 0x4E61_8820);
    assert_eq!(
        enc("frintn", &[v(0, 2, false), v(1, 2, false)]),
        0x0E21_8820
    );
    assert_eq!(
        enc("frint64x", &[v(0, 3, true), v(1, 3, true)]),
        0x6E61_F820
    );
    assert!(encode("frintn", &[v(0, 3, false), v(1, 3, false)]).is_err());
}

/// MOV (register) and MOV (vector) are ORR aliases (Arm ARM): `orr Rd, ZR,
/// Rm` and `orr Vd.T, Vn.T, Vn.T`; `uxtw Xd, Wn` is `orr Wd, WZR, Wn`, whose
/// W-register write zeroes the upper half.
#[test]
fn the_move_aliases_encode_as_their_orr_forms() {
    for (rd, rm) in (0..31u8).flat_map(|a| (0..31u8).map(move |b| (a, b))) {
        let fields = (u32::from(rm) << 16) | u32::from(rd);
        assert_eq!(enc("mov", &[x(rd), x(rm)]), 0xAA00_03E0 | fields);
        assert_eq!(enc("mov", &[w(rd), w(rm)]), 0x2A00_03E0 | fields);
        assert_eq!(enc("uxtw", &[x(rd), w(rm)]), 0x2A00_03E0 | fields);
        for q in [false, true] {
            let v = |num| Opnd::VecReg { num, size: 0, q };
            let word = (u32::from(q) << 30) | 0x0EA0_1C00 | (u32::from(rm) << 5) | fields;
            assert_eq!(enc("mov", &[v(rd), v(rm)]), word);
        }
    }
}

/// MOV (register) names two registers of one width (Arm ARM); a W and an X
/// register are refused rather than encoded at the destination's width.
#[test]
fn a_register_move_of_two_widths_is_refused() {
    for (dst, src) in [(w(0), x(1)), (x(0), w(1))] {
        assert!(encode("mov", &[dst, src]).is_err(), "{dst:?} {src:?}");
    }
}
