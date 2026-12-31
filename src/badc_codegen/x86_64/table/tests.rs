//! Tests for the table-driven x86-64 encoder.
//!
//! The golden cases run everywhere and lock exact encodings. The differential
//! sweep and the seeded fuzzer cross-check the catalog against the system
//! assembler; both are gated on `BADC_FUZZ_ASM=1` and the presence of
//! `clang` + `objdump`, so a bare `cargo test` skips them.

use super::*;

/// `encode_into_disp32` names the displacement of a base-less indexed
/// operand: the four bytes ahead of the immediate, if any.
#[test]
fn disp32_field_precedes_the_immediate() {
    let disp: i32 = 0x1122_3344;
    let at = |scale: u8, width: u8| Opnd::IndexMem {
        index: 1,
        scale,
        disp,
        width,
    };
    let cases = [
        (Mnem::Mov, Some(8), [r(10, 8), at(8, 8)], 0),
        (Mnem::Movzx, None, [r(0, 8), at(1, 1)], 0),
        (Mnem::Mov, Some(4), [at(4, 4), r(6, 4)], 0),
        (Mnem::Mov, Some(2), [at(2, 2), Opnd::Imm(7)], 2),
        (Mnem::Mov, Some(8), [at(8, 8), Opnd::Imm(-1)], 4),
        (Mnem::Cmp, Some(4), [at(4, 4), Opnd::Imm(0)], 1),
        (Mnem::Cmp, Some(1), [at(1, 1), Opnd::Imm(0)], 1),
    ];
    for (mnem, width, ops, imm) in cases {
        let mut code = crate::badc_codegen::ssa::code_buf::CodeBuf::from(alloc::vec![0xcc]);
        let field = encode_into_disp32(&mut code, mnem, width, &ops);
        assert_eq!(
            code[field..field + 4],
            disp.to_le_bytes(),
            "{mnem:?} {ops:?}"
        );
        assert_eq!(code.len(), field + 4 + imm, "{mnem:?} {ops:?}");
    }
}

fn enc(mnem: &str, ops: &[Opnd]) -> Vec<u8> {
    let m = Mnem::from_name(mnem).unwrap_or_else(|| panic!("no such mnemonic `{mnem}`"));
    encode(m, None, ops).unwrap_or_else(|e| panic!("{mnem}: {e}"))
}

fn r(num: u8, width: u8) -> Opnd {
    Opnd::Reg { num, width }
}
fn m(base: u8, width: u8) -> Opnd {
    Opnd::Mem {
        base,
        index: None,
        scale: 1,
        disp: 0,
        width,
    }
}
fn md(base: u8, disp: i32, width: u8) -> Opnd {
    Opnd::Mem {
        base,
        index: None,
        scale: 1,
        disp,
        width,
    }
}
fn msib(base: u8, index: u8, scale: u8, disp: i32, width: u8) -> Opnd {
    Opnd::Mem {
        base,
        index: Some(index),
        scale,
        disp,
        width,
    }
}
fn mrip(disp: i32, width: u8) -> Opnd {
    Opnd::RipRel { disp, width }
}

#[test]
fn alu_reg_reg_widths() {
    // add: 8/16/32/64-bit register-to-register, low and high registers.
    assert_eq!(enc("add", &[r(0, 1), r(3, 1)]), [0x00, 0xd8]); // add al, bl
    assert_eq!(enc("add", &[r(0, 2), r(3, 2)]), [0x66, 0x01, 0xd8]); // add ax, bx
    assert_eq!(enc("add", &[r(0, 4), r(3, 4)]), [0x01, 0xd8]); // add eax, ebx
    assert_eq!(enc("add", &[r(0, 8), r(3, 8)]), [0x48, 0x01, 0xd8]); // add rax, rbx
    assert_eq!(enc("add", &[r(0, 8), r(8, 8)]), [0x4c, 0x01, 0xc0]); // add rax, r8
    assert_eq!(enc("add", &[r(8, 8), r(0, 8)]), [0x49, 0x01, 0xc0]); // add r8, rax
    // the byte-register REX for sil/dil.
    assert_eq!(enc("add", &[r(6, 1), r(7, 1)]), [0x40, 0x00, 0xfe]); // add sil, dil
}

#[test]
fn alu_reg_mem_and_imm() {
    // load / store direction picks 03 (RM) vs 01 (MR).
    assert_eq!(enc("add", &[r(0, 8), m(6, 8)]), [0x48, 0x03, 0x06]); // add rax, [rsi]
    assert_eq!(enc("add", &[m(6, 8), r(0, 8)]), [0x48, 0x01, 0x06]); // add [rsi], rax
    // imm8 sign-extended form (83 /0) vs imm32 form (81 /0) by value range.
    assert_eq!(
        enc("add", &[r(0, 8), Opnd::Imm(7)]),
        [0x48, 0x83, 0xc0, 0x07]
    );
    // rax + imm32: the accumulator form (05 id, 6 bytes) is shorter than the
    // 81 /0 id form (7 bytes), so shortest-wins picks it (as the assembler does).
    assert_eq!(
        enc("add", &[r(0, 8), Opnd::Imm(0x1234)]),
        [0x48, 0x05, 0x34, 0x12, 0x00, 0x00]
    );
    // a non-accumulator destination has no short form: 81 /0 id.
    assert_eq!(
        enc("add", &[r(3, 8), Opnd::Imm(0x1234)]),
        [0x48, 0x81, 0xc3, 0x34, 0x12, 0x00, 0x00]
    );
    // sub uses /5; the extension digit rides ModRM.reg.
    assert_eq!(enc("sub", &[r(1, 4), Opnd::Imm(3)]), [0x83, 0xe9, 0x03]); // sub ecx, 3
}

#[test]
fn shifts_and_unary() {
    // shl r/m, imm8 (C1 /4); shl r/m, 1 (D1 /4); shl r/m, cl (D3 /4).
    assert_eq!(
        enc("shl", &[r(0, 8), Opnd::Imm(3)]),
        [0x48, 0xc1, 0xe0, 0x03]
    );
    assert_eq!(enc("shl", &[r(0, 8), r(1, 1)]), [0x48, 0xd3, 0xe0]); // shl rax, cl
    assert_eq!(enc("neg", &[r(2, 4)]), [0xf7, 0xda]); // neg edx
    assert_eq!(enc("bswap", &[r(0, 8)]), [0x48, 0x0f, 0xc8]); // bswap rax
    assert_eq!(enc("bswap", &[r(8, 4)]), [0x41, 0x0f, 0xc8]); // bswap r8d
}

#[test]
fn atomics_and_system() {
    // xadd / cmpxchg into memory (the lock prefix is emitted separately).
    assert_eq!(enc("xadd", &[m(7, 8), r(0, 8)]), [0x48, 0x0f, 0xc1, 0x07]);
    assert_eq!(enc("cmpxchg", &[m(7, 4), r(1, 4)]), [0x0f, 0xb1, 0x0f]);
    // nullary system ops.
    assert_eq!(enc("rdtsc", &[]), [0x0f, 0x31]);
    assert_eq!(enc("rdtscp", &[]), [0x0f, 0x01, 0xf9]);
    assert_eq!(enc("cli", &[]), [0xfa]);
    assert_eq!(enc("hlt", &[]), [0xf4]);
    assert_eq!(enc("cpuid", &[]), [0x0f, 0xa2]);
    assert_eq!(enc("xgetbv", &[]), [0x0f, 0x01, 0xd0]);
}

#[test]
fn double_precision_and_ext_moves() {
    // movzx / movsx keep the source and destination widths distinct.
    assert_eq!(enc("movzx", &[r(1, 8), m(2, 1)]), [0x48, 0x0f, 0xb6, 0x0a]); // movzx rcx, byte [rdx]
    assert_eq!(enc("movsxd", &[r(0, 8), r(1, 4)]), [0x48, 0x63, 0xc1]); // movsxd rax, ecx
    // A byte source of spl/bpl/sil/dil takes a REX even though the operation
    // width is that of the wider destination; without it the encoding names
    // ah/ch/dh/bh instead.
    assert_eq!(enc("movsx", &[r(4, 4), r(7, 1)]), [0x40, 0x0f, 0xbe, 0xe7]); // movsx esp, dil
    assert_eq!(
        enc("movzx", &[r(3, 2), r(5, 1)]),
        [0x66, 0x40, 0x0f, 0xb6, 0xdd]
    ); // movzx bx, bpl
    assert_eq!(enc("movsx", &[r(4, 4), r(3, 1)]), [0x0f, 0xbe, 0xe3]); // movsx esp, bl: no REX
}

#[test]
fn immediate_reduced_to_operation_width() {
    // An immediate wider than the operation is reduced to the operation
    // width. Form selection still sees the value as written, so a short imm8
    // form is chosen only when the untruncated value fits it.
    let imm = |v: i64| Opnd::Imm(v);
    // mov: no imm8 form, so the imm32/imm16/imm8 field truncates.
    assert_eq!(
        enc("mov", &[r(0, 4), imm(!0xfa1e_0ff3i64)]),
        [0xb8, 0x0c, 0xf0, 0xe1, 0x05]
    );
    assert_eq!(
        enc("mov", &[r(0, 2), imm(0x12345)]),
        [0x66, 0xb8, 0x45, 0x23]
    );
    assert_eq!(enc("mov", &[r(0, 1), imm(0x1234)]), [0xb0, 0x34]);
    // A 64-bit mov of a value beyond imm32 takes the imm64 (movabs) form.
    assert_eq!(
        enc("mov", &[r(0, 8), imm(0x1_ffff_ffff)]),
        [0x48, 0xb8, 0xff, 0xff, 0xff, 0xff, 0x01, 0x00, 0x00, 0x00]
    );
    // The accumulator imm32 forms, truncated.
    assert_eq!(
        enc("add", &[r(0, 4), imm(0x1_ffff_ffff)]),
        [0x05, 0xff, 0xff, 0xff, 0xff]
    );
    assert_eq!(
        enc("and", &[r(0, 4), imm(!0xffi64)]),
        [0x25, 0x00, 0xff, 0xff, 0xff]
    );
    // -256 fits imm32 under a 64-bit operation: no truncation, no movabs.
    assert_eq!(
        enc("and", &[r(0, 8), imm(!0xffi64)]),
        [0x48, 0x25, 0x00, 0xff, 0xff, 0xff]
    );
    // -16 fits imm8, so the short form wins over the truncating imm32 one.
    assert_eq!(enc("or", &[r(0, 4), imm(-16)]), [0x83, 0xc8, 0xf0]);
    // 0x100000001 does not fit imm8 as written, so the imm32 form is chosen
    // and only then truncated -- not the 3-byte `83 f8 01`.
    assert_eq!(
        enc("cmp", &[r(0, 4), imm(0x1_0000_0001)]),
        [0x3d, 0x01, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        enc("sub", &[r(1, 4), imm(0x1_ffff_ff01)]),
        [0x81, 0xe9, 0x01, 0xff, 0xff, 0xff]
    );
    // A byte operation reduces to one byte whatever the field carries, shift
    // counts included; clang's integrated assembler rejects the shift forms.
    assert_eq!(enc("shl", &[r(0, 1), imm(0x1234)]), [0xc0, 0xe0, 0x34]);
    assert_eq!(enc("rol", &[r(0, 1), imm(0x1ff)]), [0xc0, 0xc0, 0xff]);
    assert_eq!(enc("add", &[r(0, 1), imm(0x1234)]), [0x04, 0x34]);
}

#[test]
fn immediate_narrower_than_operation_is_rejected() {
    // A field narrower than the operation still has to hold the value as
    // written, so these are rejected rather than truncated.
    let m = |n: &str| Mnem::from_name(n).unwrap();
    // add r64, imm32 (sign-extended): no imm64 form to fall back on.
    assert!(encode(m("add"), None, &[r(0, 8), Opnd::Imm(0x1_ffff_ffff)]).is_err());
    // shl r32, imm8: the field is a byte whatever the operation width.
    assert!(encode(m("shl"), None, &[r(0, 4), Opnd::Imm(0x101)]).is_err());
    // push imm32 under the 64-bit default operation width.
    assert!(encode(m("push"), None, &[Opnd::Imm(0x1_ffff_ffff)]).is_err());
}

#[test]
fn setcc_byte_forms() {
    // 0F 90+cc /0 with an r/m8 operand; the reg field is a zero extension.
    // High byte registers (sil, r10b) take the REX / REX.B prefix, verified
    // byte-identical to the assembler.
    assert_eq!(enc("sete", &[r(0, 1)]), [0x0f, 0x94, 0xc0]); // sete al
    assert_eq!(enc("setne", &[r(3, 1)]), [0x0f, 0x95, 0xc3]); // setne bl
    assert_eq!(enc("setl", &[r(1, 1)]), [0x0f, 0x9c, 0xc1]); // setl cl
    assert_eq!(enc("setg", &[r(2, 1)]), [0x0f, 0x9f, 0xc2]); // setg dl
    assert_eq!(enc("seta", &[r(6, 1)]), [0x40, 0x0f, 0x97, 0xc6]); // seta sil
    assert_eq!(enc("setbe", &[r(10, 1)]), [0x41, 0x0f, 0x96, 0xc2]); // setbe r10b
    // An alias spelling encodes identically to its canonical form.
    assert_eq!(enc("setz", &[r(0, 1)]), enc("sete", &[r(0, 1)]));
    assert_eq!(enc("setnge", &[r(0, 1)]), enc("setl", &[r(0, 1)]));
}

#[test]
fn cmov_forms() {
    // 0F 40+cc /r: reg is the destination, r/m the source, width from the
    // operands. Verified byte-identical to the assembler.
    assert_eq!(enc("cmove", &[r(0, 8), r(6, 8)]), [0x48, 0x0f, 0x44, 0xc6]); // cmove rax, rsi
    assert_eq!(enc("cmovl", &[r(2, 4), r(1, 4)]), [0x0f, 0x4c, 0xd1]); // cmovl edx, ecx
    assert_eq!(enc("cmovg", &[r(9, 8), r(8, 8)]), [0x4d, 0x0f, 0x4f, 0xc8]); // cmovg r9, r8
    // Alias spellings match their canonical condition.
    assert_eq!(
        enc("cmovnle", &[r(0, 8), r(1, 8)]),
        enc("cmovg", &[r(0, 8), r(1, 8)])
    );
    assert_eq!(
        enc("cmovz", &[r(0, 8), r(1, 8)]),
        enc("cmove", &[r(0, 8), r(1, 8)])
    );
}

#[test]
fn accumulator_extend_and_fences() {
    // Accumulator sign-extends: the 64-bit forms carry REX.W on a nullary
    // opcode. AT&T spellings alias the Intel ones.
    assert_eq!(enc("cwde", &[]), [0x98]);
    assert_eq!(enc("cdqe", &[]), [0x48, 0x98]);
    assert_eq!(enc("cdq", &[]), [0x99]);
    assert_eq!(enc("cqo", &[]), [0x48, 0x99]);
    assert_eq!(enc("cltq", &[]), enc("cdqe", &[]));
    assert_eq!(enc("cqto", &[]), enc("cqo", &[]));
    // Fences carry their full second opcode byte.
    assert_eq!(enc("lfence", &[]), [0x0f, 0xae, 0xe8]);
    assert_eq!(enc("mfence", &[]), [0x0f, 0xae, 0xf0]);
    assert_eq!(enc("sfence", &[]), [0x0f, 0xae, 0xf8]);
}

#[test]
fn system_and_rng_ops() {
    // Nullary system opcodes, including the three-byte 0F 01 group and the
    // REX.W iretq.
    assert_eq!(enc("syscall", &[]), [0x0f, 0x05]);
    assert_eq!(enc("sysret", &[]), [0x0f, 0x07]);
    assert_eq!(enc("swapgs", &[]), [0x0f, 0x01, 0xf8]);
    assert_eq!(enc("clts", &[]), [0x0f, 0x06]);
    assert_eq!(enc("ud2", &[]), [0x0f, 0x0b]);
    assert_eq!(enc("lahf", &[]), [0x9f]);
    assert_eq!(enc("sahf", &[]), [0x9e]);
    assert_eq!(enc("xgetbv", &[]), [0x0f, 0x01, 0xd0]);
    assert_eq!(enc("iretq", &[]), [0x48, 0xcf]);
    // rdrand / rdseed take the register in r/m (reg field is the extension);
    // movnti stores a register to memory (MR).
    assert_eq!(enc("rdrand", &[r(0, 4)]), [0x0f, 0xc7, 0xf0]); // rdrand eax
    assert_eq!(enc("rdseed", &[r(0, 8)]), [0x48, 0x0f, 0xc7, 0xf8]); // rdseed rax
    assert_eq!(enc("movnti", &[m(6, 4), r(0, 4)]), [0x0f, 0xc3, 0x06]); // movnti [rsi], eax
}

#[test]
fn sizeless_memory_ops() {
    // No operand-size prefix regardless of the operand's declared width; the
    // reg field is the opcode extension. fxsave64 carries REX.W.
    assert_eq!(enc("clflush", &[m(0, 8)]), [0x0f, 0xae, 0x38]); // clflush [rax] (/7)
    assert_eq!(enc("clflush", &[m(0, 2)]), [0x0f, 0xae, 0x38]); // width irrelevant, no 66
    assert_eq!(enc("prefetcht0", &[m(0, 8)]), [0x0f, 0x18, 0x08]); // /1
    assert_eq!(enc("prefetchw", &[m(0, 8)]), [0x0f, 0x0d, 0x08]); // 0F 0D /1
    assert_eq!(enc("fxsave", &[m(0, 8)]), [0x0f, 0xae, 0x00]); // /0
    assert_eq!(enc("fxsave64", &[m(0, 8)]), [0x48, 0x0f, 0xae, 0x00]); // REX.W /0
    assert_eq!(enc("lgdt", &[m(0, 8)]), [0x0f, 0x01, 0x10]); // /2
    assert_eq!(enc("sidt", &[m(0, 8)]), [0x0f, 0x01, 0x08]); // /1
    // A descriptor-table operand's declared width is not the operation width
    // the size suffix names (`lgdtl` in a 16-bit stub).
    for w in [1, 2, 4] {
        assert_eq!(enc("lgdt", &[md(13, 8, w)]), [0x41, 0x0f, 0x01, 0x55, 0x08]);
        assert_eq!(enc("sidt", &[m(0, w)]), [0x0f, 0x01, 0x08]);
    }
}

#[test]
fn memory_displacement() {
    // mov r64, [base + disp] across the mod-field and special-base cases.
    assert_eq!(enc("mov", &[r(1, 8), md(0, 0, 8)]), [0x48, 0x8b, 0x08]); // [rax]
    assert_eq!(
        enc("mov", &[r(1, 8), md(0, 8, 8)]),
        [0x48, 0x8b, 0x48, 0x08]
    ); // [rax+8] disp8
    assert_eq!(
        enc("mov", &[r(1, 8), md(0, 0x1000, 8)]),
        [0x48, 0x8b, 0x88, 0x00, 0x10, 0x00, 0x00]
    ); // [rax+0x1000] disp32
    assert_eq!(
        enc("mov", &[r(1, 8), md(5, 0, 8)]),
        [0x48, 0x8b, 0x4d, 0x00]
    ); // [rbp] forced disp8=0
    assert_eq!(
        enc("mov", &[r(1, 8), md(5, -4, 8)]),
        [0x48, 0x8b, 0x4d, 0xfc]
    ); // [rbp-4]
    assert_eq!(
        enc("mov", &[r(1, 8), md(4, 16, 8)]),
        [0x48, 0x8b, 0x4c, 0x24, 0x10]
    ); // [rsp+16] SIB
    assert_eq!(
        enc("mov", &[r(1, 8), md(13, 8, 8)]),
        [0x49, 0x8b, 0x4d, 0x08]
    ); // [r13+8] REX.B
}

#[test]
fn memory_sib() {
    // base + scaled index (+ disp): the SIB byte packs scale / index / base.
    assert_eq!(
        enc("mov", &[r(1, 8), msib(0, 3, 4, 0, 8)]),
        [0x48, 0x8b, 0x0c, 0x98]
    ); // [rax+rbx*4]
    assert_eq!(
        enc("mov", &[r(1, 8), msib(0, 3, 4, 8, 8)]),
        [0x48, 0x8b, 0x4c, 0x98, 0x08]
    ); // [rax+rbx*4+8]
    assert_eq!(
        enc("mov", &[r(1, 8), msib(8, 9, 8, 0, 8)]),
        [0x4b, 0x8b, 0x0c, 0xc8]
    ); // [r8+r9*8] REX.X/B
    assert_eq!(
        enc("mov", &[r(1, 8), msib(5, 0, 2, 0, 8)]),
        [0x48, 0x8b, 0x4c, 0x45, 0x00]
    ); // [rbp+rax*2] forced disp8=0
}

#[test]
fn memory_rip_relative() {
    // mod=00 rm=101 with a disp32: RIP-relative, no base/index, no REX.B.
    assert_eq!(
        enc("mov", &[r(1, 8), mrip(8, 8)]),
        [0x48, 0x8b, 0x0d, 0x08, 0x00, 0x00, 0x00]
    ); // mov rcx, [rip+8]
    assert_eq!(
        enc("lea", &[r(0, 8), mrip(-16, 8)]),
        [0x48, 0x8d, 0x05, 0xf0, 0xff, 0xff, 0xff]
    ); // lea rax, [rip-16]
    // A high destination register still takes REX.R; the base contributes no REX.B.
    assert_eq!(
        enc("mov", &[r(8, 8), mrip(0, 8)]),
        [0x4c, 0x8b, 0x05, 0x00, 0x00, 0x00, 0x00]
    ); // mov r8, [rip]
}

#[test]
fn widened_catalog_encodings() {
    // Branch families: the Rel operand is the raw displacement (the asm
    // layer resolves labels); rel8 wins when the value fits, call has no
    // rel8 form. Register / memory indirect branches ride FF /2, /4.
    assert_eq!(enc("jmp", &[Opnd::Imm(-2)]), [0xeb, 0xfe]);
    assert_eq!(enc("je", &[Opnd::Imm(-2)]), [0x74, 0xfe]);
    assert_eq!(
        enc("jmp", &[Opnd::Imm(0x1000)]),
        [0xe9, 0x00, 0x10, 0x00, 0x00]
    );
    assert_eq!(
        enc("call", &[Opnd::Imm(-5)]),
        [0xe8, 0xfb, 0xff, 0xff, 0xff]
    );
    assert_eq!(enc("jmp", &[r(0, 8)]), [0xff, 0xe0]);
    assert_eq!(enc("call", &[r(0, 8)]), [0xff, 0xd0]);
    assert_eq!(enc("jmp", &[m(0, 8)]), [0xff, 0x20]);
    // Double-shifts: MR with the count in imm8 or cl.
    assert_eq!(
        enc("shld", &[r(0, 8), r(3, 8), Opnd::Imm(5)]),
        [0x48, 0x0f, 0xa4, 0xd8, 0x05]
    );
    assert_eq!(
        enc("shrd", &[r(0, 4), r(3, 4), r(1, 1)]),
        [0x0f, 0xad, 0xd8]
    );
    // 16-bit push/pop take the operand-size prefix; push imm encodes 6A/68
    // (the 66 68 iw pushw-immediate row is excluded as mandatory-66).
    assert_eq!(enc("push", &[r(1, 2)]), [0x66, 0x51]);
    assert_eq!(enc("pop", &[r(1, 2)]), [0x66, 0x59]);
    assert_eq!(enc("push", &[Opnd::Imm(7)]), [0x6a, 0x07]);
    assert_eq!(
        enc("push", &[Opnd::Imm(0x1234)]),
        [0x68, 0x34, 0x12, 0x00, 0x00]
    );
    // Fixed-16-bit system forms take no operand-size prefix (their width is
    // baked into the opcode); the width-group forms of str/sldt do.
    assert_eq!(enc("lldt", &[r(1, 2)]), [0x0f, 0x00, 0xd1]);
    assert_eq!(enc("ltr", &[r(1, 2)]), [0x0f, 0x00, 0xd9]);
    assert_eq!(enc("str", &[r(1, 2)]), [0x66, 0x0f, 0x00, 0xc9]);
    // in/out: fixed al/ax/eax and dx widths select the form, no prefix for
    // the byte form.
    assert_eq!(enc("in", &[r(0, 1), r(2, 2)]), [0xec]);
    assert_eq!(enc("in", &[r(0, 2), r(2, 2)]), [0x66, 0xed]);
    assert_eq!(enc("in", &[r(0, 4), r(2, 2)]), [0xed]);
    assert_eq!(enc("out", &[r(2, 2), r(0, 1)]), [0xee]);
    // movabs spells the 64-bit immediate mov.
    assert_eq!(
        enc("movabs", &[r(0, 8), Opnd::Imm(0x1122334455)]),
        [0x48, 0xb8, 0x55, 0x44, 0x33, 0x22, 0x11, 0x00, 0x00, 0x00]
    );
    // bt-group immediate forms (0F BA /4../7).
    assert_eq!(
        enc("bt", &[r(0, 8), Opnd::Imm(5)]),
        [0x48, 0x0f, 0xba, 0xe0, 0x05]
    );
    assert_eq!(
        enc("btr", &[r(0, 4), Opnd::Imm(3)]),
        [0x0f, 0xba, 0xf0, 0x03]
    );
    // 16-bit accumulator xchg keeps the 90+r short form under the prefix;
    // the 32-bit self-exchange must use 87 /r (0x90 is NOP, which skips the
    // zero-extension), and cmpxchg8b takes no REX.W (that selects
    // cmpxchg16b).
    assert_eq!(enc("xchg", &[r(0, 2), r(3, 2)]), [0x66, 0x93]);
    assert_eq!(enc("xchg", &[r(0, 4), r(0, 4)]), [0x87, 0xc0]);
    assert_eq!(enc("cmpxchg8b", &[m(6, 8)]), [0x0f, 0xc7, 0x0e]);
    // Mandatory F2/F3/66 prefixes ride Form::pp, emitted after the derived
    // operand-size prefix and before REX, matching the assembler's order.
    assert_eq!(enc("pause", &[]), [0xf3, 0x90]);
    assert_eq!(
        enc("popcnt", &[r(0, 8), r(3, 8)]),
        [0xf3, 0x48, 0x0f, 0xb8, 0xc3]
    );
    assert_eq!(
        enc("popcnt", &[r(1, 2), r(2, 2)]),
        [0x66, 0xf3, 0x0f, 0xb8, 0xca]
    );
    assert_eq!(enc("lzcnt", &[r(0, 4), r(3, 4)]), [0xf3, 0x0f, 0xbd, 0xc3]);
    // 0F38-map forms: adcx carries a mandatory 66, movbe none.
    assert_eq!(
        enc("adcx", &[r(0, 8), r(3, 8)]),
        [0x66, 0x48, 0x0f, 0x38, 0xf6, 0xc3]
    );
    assert_eq!(enc("movbe", &[r(0, 4), m(6, 4)]), [0x0f, 0x38, 0xf0, 0x06]);
    let encoded = enc("encodekey256", &[r(1, 4), r(0, 4)]);
    assert_eq!(encoded, [0xf3, 0x0f, 0x38, 0xfb, 0xc8]);
    let encoded = enc("aesdecwide256kl", &[md(1, 8, 0)]);
    assert_eq!(encoded, [0xf3, 0x0f, 0x38, 0xd8, 0x59, 0x08]);
    // Immediates must fit their field; an out-of-range value falls through
    // to a wider form rather than truncating (push 0x1234 skips pushw's iw).
    assert!(
        encode(
            Mnem::from_name("bt").unwrap(),
            None,
            &[r(0, 8), Opnd::Imm(0x1234)]
        )
        .is_err()
    );
}

// ------------------------------------------------------------------
// `.code16` / `.code32`.
// ------------------------------------------------------------------

fn enc_in(mode: Mode, addr: u8, mnem: &str, w: Option<u8>, ops: &[Opnd]) -> Vec<u8> {
    let m = Mnem::from_name(mnem).unwrap_or_else(|| panic!("no such mnemonic `{mnem}`"));
    encode_in(mode, addr, m, w, ops).unwrap_or_else(|e| panic!("{mnem}: {e}"))
}

/// A 16-bit operand against the accumulator is the one width where the
/// `05 iw` accumulator form and the `83 /n ib` sign-extended form are the
/// same length. The sign-extended one is taken, in every mode; an immediate
/// outside the signed-byte range has no such form and takes the accumulator
/// one.
#[test]
fn word_accumulator_alu_immediate_assembles() {
    // Mnemonic, its `83 /n` ModRM byte for `%ax`, and its accumulator opcode.
    let group: &[(&str, u8, u8)] = &[
        ("add", 0xc0, 0x05),
        ("or", 0xc8, 0x0d),
        ("adc", 0xd0, 0x15),
        ("sbb", 0xd8, 0x1d),
        ("and", 0xe0, 0x25),
        ("sub", 0xe8, 0x2d),
        ("xor", 0xf0, 0x35),
        ("cmp", 0xf8, 0x3d),
    ];
    for &(mnem, modrm, acc) in group {
        for (mode, addr, prefix) in [
            (Mode::Bits16, 2u8, &[][..]),
            (Mode::Bits32, 4, &[0x66][..]),
            (Mode::Bits64, 8, &[0x66][..]),
        ] {
            let e = |imm: i64| enc_in(mode, addr, mnem, None, &[r(0, 2), Opnd::Imm(imm)]);
            let want = |tail: &[u8]| [prefix, tail].concat();
            for imm in [0i64, 1, 127, -1, -128] {
                assert_eq!(
                    e(imm),
                    want(&[0x83, modrm, imm as u8]),
                    "{mnem} ${imm} ({mode:?})"
                );
            }
            // Past the signed-byte range only the accumulator form matches.
            assert_eq!(e(128), want(&[acc, 0x80, 0x00]), "{mnem} $128 ({mode:?})");
        }
    }
    // A non-accumulator destination has only the ModRM forms, and the 8-bit
    // and wider operand sizes are not ties: the accumulator form is shorter
    // at 8 bits and the sign-extended one is shorter above 16.
    assert_eq!(
        enc("add", &[r(3, 2), Opnd::Imm(1)]),
        [0x66, 0x83, 0xc3, 0x01]
    );
    assert_eq!(enc("add", &[r(0, 1), Opnd::Imm(1)]), [0x04, 0x01]);
    assert_eq!(enc("add", &[r(0, 4), Opnd::Imm(1)]), [0x83, 0xc0, 0x01]);
    assert_eq!(
        enc("add", &[r(0, 8), Opnd::Imm(1)]),
        [0x48, 0x83, 0xc0, 0x01]
    );
    // `test` has no sign-extended form, so the accumulator one stands.
    assert_eq!(
        enc("test", &[r(0, 2), Opnd::Imm(1)]),
        [0x66, 0xa9, 0x01, 0x00]
    );
}

#[test]
fn code16_operand_size_prefix_assembles() {
    let e = |mnem: &str, w: Option<u8>, ops: &[Opnd]| enc_in(Mode::Bits16, 2, mnem, w, ops);
    // 16-bit is the default operand size; 32-bit takes the 66 prefix.
    assert_eq!(e("mov", None, &[r(3, 2), r(0, 2)]), [0x89, 0xc3]);
    assert_eq!(e("mov", None, &[r(3, 4), r(0, 4)]), [0x66, 0x89, 0xc3]);
    assert_eq!(e("xor", None, &[r(3, 4), r(3, 4)]), [0x66, 0x31, 0xdb]);
    assert_eq!(
        e("mov", None, &[r(1, 2), Opnd::Imm(11)]),
        [0xb9, 0x0b, 0x00]
    );
    assert_eq!(
        e("shl", None, &[r(3, 4), Opnd::Imm(4)]),
        [0x66, 0xc1, 0xe3, 0x04]
    );
    assert_eq!(
        e("sub", None, &[r(4, 2), Opnd::Imm(44)]),
        [0x83, 0xec, 0x2c]
    );
    // The stack and near-branch group's default is the mode's, not 64-bit.
    assert_eq!(e("push", None, &[r(6, 2)]), [0x56]);
    assert_eq!(e("push", None, &[r(6, 4)]), [0x66, 0x56]);
    assert_eq!(e("pop", None, &[r(7, 2)]), [0x5f]);
    // An operandless form takes the size its AT&T suffix names.
    assert_eq!(e("ret", None, &[]), [0xc3]);
    assert_eq!(e("ret", Some(2), &[]), [0xc3]);
    assert_eq!(e("ret", Some(4), &[]), [0x66, 0xc3]);
    // An extending move's operand size is its destination's.
    assert_eq!(
        e("movzx", Some(4), &[r(0, 4), r(2, 1)]),
        [0x66, 0x0f, 0xb6, 0xc2]
    );
    assert_eq!(e("movzx", Some(2), &[r(0, 2), r(0, 1)]), [0x0f, 0xb6, 0xc0]);
    assert_eq!(
        e("movzx", Some(4), &[r(4, 4), r(4, 2)]),
        [0x66, 0x0f, 0xb7, 0xe4]
    );
    // `B8+rd mov` is a width class the catalog splits by immediate width;
    // the 32-bit member still takes the prefix outside 32-bit mode. The 8-bit
    // member (`B0+rb`) is its own opcode and never does.
    assert_eq!(
        e("mov", None, &[r(0, 4), Opnd::Imm(0x1234_5678)]),
        [0x66, 0xb8, 0x78, 0x56, 0x34, 0x12]
    );
    assert_eq!(
        e("mov", None, &[r(3, 4), Opnd::Imm(0x1122_3344)]),
        [0x66, 0xbb, 0x44, 0x33, 0x22, 0x11]
    );
    assert_eq!(e("mov", None, &[r(0, 2), Opnd::Imm(7)]), [0xb8, 0x07, 0x00]);
    assert_eq!(e("mov", None, &[r(0, 1), Opnd::Imm(7)]), [0xb0, 0x07]);
    // A form whose operand size is baked into the opcode takes no prefix.
    assert_eq!(e("lldt", None, &[r(0, 2)]), [0x0f, 0x00, 0xd0]);
    assert_eq!(e("in", None, &[r(0, 2), r(2, 2)]), [0xed]);
    assert_eq!(e("in", None, &[r(0, 4), r(2, 2)]), [0x66, 0xed]);
    // The three-operand imul the AT&T two-operand spelling folds into.
    assert_eq!(
        e("imul", None, &[r(0, 4), r(0, 4), Opnd::Imm(0x0101_0101)]),
        [0x66, 0x69, 0xc0, 0x01, 0x01, 0x01, 0x01]
    );
    // A descriptor-table op reads `m16&16` / `m16&32` / `m16&64`; the second
    // element's width takes the prefix. `clflush` and the save / restore area
    // ops ignore their operand's width in every mode.
    assert_eq!(e("lgdt", Some(4), &[m(3, 4)]), [0x66, 0x0f, 0x01, 0x17]);
    assert_eq!(e("lgdt", Some(2), &[m(3, 2)]), [0x0f, 0x01, 0x17]);
    assert_eq!(e("lidt", Some(4), &[m(3, 4)]), [0x66, 0x0f, 0x01, 0x1f]);
    assert_eq!(e("clflush", None, &[m(3, 2)]), [0x0f, 0xae, 0x3f]);
}

/// The stack group's immediate follows the operation width: an operand-width
/// (`iv`) field for the `68` form, the `66` prefix when the width is not the
/// mode's stack default, and no 32-bit member in long mode nor a 64-bit one
/// elsewhere.
#[test]
fn stack_group_immediates_follow_the_operation_width() {
    let i = Opnd::Imm;
    assert_eq!(
        enc_in(Mode::Bits16, 2, "push", Some(2), &[i(0)]),
        [0x6a, 0x00]
    );
    assert_eq!(
        enc_in(Mode::Bits16, 2, "push", Some(4), &[i(0)]),
        [0x66, 0x6a, 0x00]
    );
    assert_eq!(
        enc_in(Mode::Bits16, 2, "push", None, &[i(0x1234)]),
        [0x68, 0x34, 0x12]
    );
    assert_eq!(
        enc_in(Mode::Bits16, 2, "push", Some(4), &[i(0x12345)]),
        [0x66, 0x68, 0x45, 0x23, 0x01, 0x00]
    );
    assert_eq!(
        enc_in(Mode::Bits32, 4, "push", Some(2), &[i(0)]),
        [0x66, 0x6a, 0x00]
    );
    assert_eq!(
        enc_in(Mode::Bits64, 8, "push", Some(2), &[i(0)]),
        [0x66, 0x6a, 0x00]
    );
    assert_eq!(
        enc_in(Mode::Bits64, 8, "push", Some(2), &[i(-129)]),
        [0x66, 0x68, 0x7f, 0xff]
    );
    assert_eq!(
        enc_in(Mode::Bits64, 8, "push", Some(8), &[i(0)]),
        [0x6a, 0x00]
    );
    let push = Mnem::from_name("push").unwrap();
    assert!(encode_in(Mode::Bits64, 8, push, Some(4), &[i(0)]).is_err());
    assert!(encode_in(Mode::Bits16, 2, push, Some(8), &[i(0)]).is_err());
    assert!(encode_in(Mode::Bits32, 4, push, Some(8), &[i(0)]).is_err());
}

#[test]
fn code16_addressing_assembles() {
    let e = |addr: u8, mnem: &str, ops: &[Opnd]| enc_in(Mode::Bits16, addr, mnem, None, ops);
    // The 16-bit r/m forms: base and index are limited to bx / bp with si / di,
    // and there is no SIB byte.
    assert_eq!(e(2, "mov", &[r(0, 2), m(3, 2)]), [0x8b, 0x07]);
    assert_eq!(e(2, "mov", &[r(0, 2), m(6, 2)]), [0x8b, 0x04]);
    assert_eq!(e(2, "mov", &[r(0, 2), m(7, 2)]), [0x8b, 0x05]);
    // bp has no no-displacement form: rm=110 with mod=00 is the base-less one.
    assert_eq!(e(2, "mov", &[r(0, 2), m(5, 2)]), [0x8b, 0x46, 0x00]);
    assert_eq!(e(2, "mov", &[r(0, 2), msib(3, 6, 1, 0, 2)]), [0x8b, 0x00]);
    assert_eq!(e(2, "mov", &[r(0, 2), msib(3, 7, 1, 0, 2)]), [0x8b, 0x01]);
    assert_eq!(e(2, "mov", &[r(0, 2), msib(5, 6, 1, 0, 2)]), [0x8b, 0x02]);
    assert_eq!(e(2, "mov", &[r(0, 2), msib(5, 7, 1, 0, 2)]), [0x8b, 0x03]);
    assert_eq!(e(2, "mov", &[r(0, 2), md(3, 4, 2)]), [0x8b, 0x47, 0x04]);
    assert_eq!(
        e(2, "mov", &[r(0, 2), md(3, 0x1234, 2)]),
        [0x8b, 0x87, 0x34, 0x12]
    );
    assert_eq!(
        e(2, "mov", &[r(0, 2), msib(5, 6, 1, 4, 2)]),
        [0x8b, 0x42, 0x04]
    );
    assert_eq!(
        e(2, "mov", &[r(0, 2), md(7, 0x100, 2)]),
        [0x8b, 0x85, 0x00, 0x01]
    );
    // A base-less absolute address is rm=110 plus disp16.
    assert_eq!(
        e(
            2,
            "mov",
            &[
                r(3, 2),
                Opnd::AbsMem {
                    disp: 0x1234,
                    width: 2
                }
            ]
        ),
        [0x8b, 0x1e, 0x34, 0x12]
    );
    // A 32-bit address takes the 67 prefix and the 32-bit r/m forms; the 67
    // precedes the operand-size 66.
    assert_eq!(
        e(4, "mov", &[r(7, 2), md(4, 0x44, 2)]),
        [0x67, 0x8b, 0x7c, 0x24, 0x44]
    );
    assert_eq!(e(4, "mov", &[r(0, 4), m(3, 4)]), [0x67, 0x66, 0x8b, 0x03]);
    assert_eq!(
        e(4, "mov", &[r(0, 4), msib(0, 3, 4, 0, 4)]),
        [0x67, 0x66, 0x8b, 0x04, 0x98]
    );
}

#[test]
fn code32_assembles() {
    let e = |addr: u8, mnem: &str, w: Option<u8>, ops: &[Opnd]| {
        enc_in(Mode::Bits32, addr, mnem, w, ops)
    };
    // 32-bit is the default operand size; 16-bit takes the 66 prefix.
    assert_eq!(e(4, "mov", None, &[r(3, 4), r(0, 4)]), [0x89, 0xc3]);
    assert_eq!(e(4, "mov", None, &[r(3, 2), r(0, 2)]), [0x66, 0x89, 0xc3]);
    assert_eq!(e(4, "push", None, &[r(6, 4)]), [0x56]);
    assert_eq!(e(4, "push", None, &[r(6, 2)]), [0x66, 0x56]);
    assert_eq!(e(4, "pop", None, &[r(7, 4)]), [0x5f]);
    assert_eq!(e(4, "ret", None, &[]), [0xc3]);
    assert_eq!(e(4, "ret", Some(2), &[]), [0x66, 0xc3]);
    assert_eq!(
        e(4, "movzx", Some(4), &[r(0, 4), r(0, 2)]),
        [0x0f, 0xb7, 0xc0]
    );
    assert_eq!(
        e(4, "movzx", Some(2), &[r(0, 2), r(0, 1)]),
        [0x66, 0x0f, 0xb6, 0xc0]
    );
    // The `B8+rd mov` class the other way round: 32 is the default here.
    assert_eq!(
        e(4, "mov", None, &[r(0, 4), Opnd::Imm(0x1234_5678)]),
        [0xb8, 0x78, 0x56, 0x34, 0x12]
    );
    assert_eq!(
        e(4, "mov", None, &[r(0, 2), Opnd::Imm(0x1234)]),
        [0x66, 0xb8, 0x34, 0x12]
    );
    assert_eq!(e(4, "lldt", None, &[r(0, 2)]), [0x0f, 0x00, 0xd0]);
    assert_eq!(e(4, "lgdt", Some(4), &[m(3, 4)]), [0x0f, 0x01, 0x13]);
    assert_eq!(e(4, "lgdt", Some(2), &[m(3, 2)]), [0x66, 0x0f, 0x01, 0x13]);
    // A base-less absolute address is rm=101 plus disp32; only long mode reads
    // that as RIP-relative and needs the base-less SIB.
    assert_eq!(
        e(
            4,
            "mov",
            None,
            &[
                r(3, 4),
                Opnd::AbsMem {
                    disp: 0x1234_5678,
                    width: 4
                }
            ]
        ),
        [0x8b, 0x1d, 0x78, 0x56, 0x34, 0x12]
    );
    assert_eq!(
        encode(
            Mnem::Mov,
            None,
            &[
                r(3, 4),
                Opnd::AbsMem {
                    disp: 0x1234_5678,
                    width: 4
                }
            ]
        )
        .unwrap(),
        [0x8b, 0x1c, 0x25, 0x78, 0x56, 0x34, 0x12]
    );
    assert_eq!(
        e(4, "mov", None, &[r(0, 4), md(4, 8, 4)]),
        [0x8b, 0x44, 0x24, 0x08]
    );
    // A 16-bit address takes the 67 prefix and the 16-bit r/m forms.
    assert_eq!(
        e(2, "mov", None, &[r(0, 2), m(3, 2)]),
        [0x67, 0x66, 0x8b, 0x07]
    );
}

#[test]
fn modes_without_rex_reject_long_mode_forms() {
    let mv = Mnem::Mov;
    for mode in [Mode::Bits16, Mode::Bits32] {
        let addr = mode.addrsize();
        // 64-bit operands, r8..r15 and RIP-relative addressing all need REX or
        // long-mode ModRM, which these modes have not.
        assert!(encode_in(mode, addr, mv, None, &[r(3, 8), r(0, 8)]).is_err());
        assert!(encode_in(mode, addr, mv, None, &[r(8, 4), r(0, 4)]).is_err());
        assert!(encode_in(mode, addr, mv, None, &[r(0, 4), mrip(0, 4)]).is_err());
        // The mode's two address sizes are the only encodable ones.
        assert!(encode_in(mode, 8, mv, None, &[r(0, 4), m(3, 4)]).is_err());
    }
    // 16-bit addressing has no encoding in long mode.
    assert!(encode_in(Mode::Bits64, 2, mv, None, &[r(0, 4), m(3, 4)]).is_err());
    // Only bx / bp with si / di form a 16-bit address.
    assert!(encode_in(Mode::Bits16, 2, mv, None, &[r(0, 2), m(0, 2)]).is_err());
    assert!(encode_in(Mode::Bits16, 2, mv, None, &[r(0, 2), msib(3, 5, 1, 0, 2)]).is_err());
    assert!(encode_in(Mode::Bits16, 2, mv, None, &[r(0, 2), msib(3, 6, 2, 0, 2)]).is_err());
}

#[test]
fn catalog_is_sorted() {
    // encode() binary-searches the catalog by mnemonic, which is correct only
    // if the generator emitted it sorted. Lock the invariant.
    let forms = super::super::isa_x86_table::FORMS;
    assert!(
        forms.windows(2).all(|w| w[0].mnemonic <= w[1].mnemonic),
        "isa_x86_table::FORMS must be sorted by mnemonic"
    );
}

// ------------------------------------------------------------------
// Differential + fuzz harness against the system assembler.
// ------------------------------------------------------------------

#[cfg(feature = "std")]
mod differential {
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

    const REG64: &[&str] = &[
        "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12",
        "r13", "r14", "r15",
    ];
    const REG32: &[&str] = &[
        "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d",
        "r12d", "r13d", "r14d", "r15d",
    ];
    const REG16: &[&str] = &[
        "ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w",
        "r13w", "r14w", "r15w",
    ];
    const REG8: &[&str] = &[
        "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b",
        "r13b", "r14b", "r15b",
    ];

    fn rname(num: u8, width: u8) -> &'static str {
        match width {
            1 => REG8[num as usize],
            2 => REG16[num as usize],
            4 => REG32[num as usize],
            _ => REG64[num as usize],
        }
    }

    fn intel(mnem: &str, ops: &[Opnd]) -> String {
        let mut parts = Vec::new();
        for o in ops {
            parts.push(match *o {
                Opnd::Reg { num, width } => String::from(rname(num, width)),
                // ModRM field value 4..8, the legacy high-byte registers.
                Opnd::HighByteReg(num) => {
                    String::from(crate::badc_codegen::x86_64::asm::GPR_HB[num as usize - 4])
                }
                Opnd::Mem {
                    base,
                    index,
                    scale,
                    disp,
                    width,
                } => {
                    let sz = match width {
                        1 => "byte",
                        2 => "word",
                        4 => "dword",
                        _ => "qword",
                    };
                    let b = REG64[base as usize];
                    let idx = match index {
                        Some(i) => alloc::format!(" + {}*{scale}", REG64[i as usize]),
                        None => String::new(),
                    };
                    if disp == 0 {
                        alloc::format!("{sz} ptr [{b}{idx}]")
                    } else {
                        let sign = if disp < 0 { "-" } else { "+" };
                        alloc::format!("{sz} ptr [{b}{idx} {sign} {}]", disp.unsigned_abs())
                    }
                }
                Opnd::IndexMem {
                    index,
                    scale,
                    disp,
                    width,
                } => {
                    let sz = match width {
                        1 => "byte",
                        2 => "word",
                        4 => "dword",
                        _ => "qword",
                    };
                    let sign = if disp < 0 { "-" } else { "+" };
                    alloc::format!(
                        "{sz} ptr [{}*{scale} {sign} {}]",
                        REG64[index as usize],
                        disp.unsigned_abs()
                    )
                }
                Opnd::RipRel { disp, width } => {
                    let sz = match width {
                        1 => "byte",
                        2 => "word",
                        4 => "dword",
                        _ => "qword",
                    };
                    let sign = if disp < 0 { "-" } else { "+" };
                    alloc::format!("{sz} ptr [rip {sign} {}]", disp.unsigned_abs())
                }
                Opnd::AbsMem { disp, width } => {
                    let sz = match width {
                        1 => "byte",
                        2 => "word",
                        4 => "dword",
                        _ => "qword",
                    };
                    alloc::format!("{sz} ptr [{disp}]")
                }
                Opnd::Imm(v) => alloc::format!("{v}"),
            });
        }
        if parts.is_empty() {
            String::from(mnem)
        } else {
            alloc::format!("{mnem} {}", parts.join(", "))
        }
    }

    /// A decoded instruction: the prefix words the disassembler left unfolded
    /// (`rex.WB urdmsr`), the base mnemonic and the operand tokens.
    #[derive(Debug, PartialEq, Eq)]
    struct Insn {
        prefix: Vec<String>,
        mnem: String,
        ops: Vec<String>,
    }

    /// An assembled instruction: its bytes and the disassembler's reading.
    #[derive(Debug)]
    struct Decoded {
        bytes: Vec<u8>,
        insn: Insn,
    }

    /// Assemble `src`, disassemble the result, and return the single
    /// instruction it decodes to. Errors carry the tool invocation and its
    /// output so a CI log is diagnosable on its own. A content-derived
    /// scratch name collides whenever two concurrent callers assemble the
    /// same text, which alias mnemonics guarantee (`sal r9b, cl` and
    /// `shl r9b, cl` are one encoding); the loser then reads a file the
    /// winner has already removed.
    fn assemble_and_decode(src: &str, prefix: &str) -> Result<Decoded, String> {
        let base = crate::c5::tests::unique_temp_path("badc", prefix, "");
        let s = base.with_extension("s");
        let o = base.with_extension("o");
        let clean = |s: &std::path::Path, o: &std::path::Path| {
            let _ = std::fs::remove_file(s);
            let _ = std::fs::remove_file(o);
        };
        std::fs::write(&s, src).map_err(|e| alloc::format!("write {}: {e}", s.display()))?;
        let asm_cmd = alloc::format!(
            "clang --target=x86_64-linux-gnu -c {} -o {}",
            s.display(),
            o.display()
        );
        let out = Command::new("clang")
            .args(["--target=x86_64-linux-gnu", "-c"])
            .arg(&s)
            .arg("-o")
            .arg(&o)
            .output()
            .map_err(|e| alloc::format!("spawn `{asm_cmd}`: {e}"))?;
        if !out.status.success() {
            clean(&s, &o);
            return Err(alloc::format!(
                "assemble failed ({}) `{asm_cmd}` src={src:?} stderr={:?}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let dis_cmd = alloc::format!("objdump -d {}", o.display());
        let dis = Command::new("objdump")
            .arg("-d")
            .arg(&o)
            .output()
            .map_err(|e| alloc::format!("spawn `{dis_cmd}`: {e}"))?;
        clean(&s, &o);
        let text = String::from_utf8_lossy(&dis.stdout);
        let mut insns: Vec<Decoded> = Vec::new();
        for (bytes, insn) in text.lines().filter_map(insn_line) {
            match insns.last_mut() {
                Some(last) if insn.is_empty() => last.bytes.extend(bytes),
                _ => insns.push(Decoded {
                    bytes,
                    insn: normalize(insn),
                }),
            }
        }
        if dis.status.success() && insns.len() == 1 {
            return Ok(insns.pop().unwrap());
        }
        Err(alloc::format!(
            "decoded to {} instructions ({}) `{dis_cmd}` src={src:?} stdout={:?} stderr={:?}",
            insns.len(),
            dis.status,
            text.trim(),
            String::from_utf8_lossy(&dis.stderr).trim()
        ))
    }

    /// Decode an encoder-produced byte string back to an instruction.
    fn disasm(bytes: &[u8]) -> Result<Decoded, String> {
        let src = alloc::format!(
            ".text\n.byte {}\n",
            bytes
                .iter()
                .map(|b| alloc::format!("0x{b:02x}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        let d = assemble_and_decode(&src, "asm")?;
        if d.bytes != bytes {
            return Err(alloc::format!(
                "decoded {} of {}",
                hex(&d.bytes),
                hex(bytes)
            ));
        }
        Ok(d)
    }

    /// An objdump listing line: an indented hexadecimal address, `:`, the
    /// instruction's bytes as hex pairs, then its text. Bytes with no text
    /// continue the previous instruction (GNU objdump wraps after seven); the
    /// file-format header also ends in `:` but has no leading indent.
    fn insn_line(line: &str) -> Option<(Vec<u8>, &str)> {
        if !line.starts_with(char::is_whitespace) {
            return None;
        }
        let (addr, mut rest) = line.trim_start().split_once(':')?;
        if addr.is_empty() || !addr.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut bytes = Vec::new();
        loop {
            rest = rest.trim_start();
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            match (end == 2)
                .then(|| u8::from_str_radix(&rest[..2], 16).ok())
                .flatten()
            {
                Some(b) => {
                    bytes.push(b);
                    rest = &rest[2..];
                }
                None => return Some((bytes, rest.trim_end())),
            }
        }
    }

    /// A prefix objdump prints as a word of its own when it does not fold
    /// it into the instruction it precedes.
    fn is_prefix_word(w: &str) -> bool {
        w.starts_with("rex")
            || matches!(
                w,
                "data16"
                    | "data32"
                    | "addr16"
                    | "addr32"
                    | "lock"
                    | "rep"
                    | "repe"
                    | "repz"
                    | "repne"
                    | "repnz"
                    | "cs"
                    | "ds"
                    | "es"
                    | "fs"
                    | "gs"
                    | "ss"
                    | "notrack"
                    | "bnd"
            )
    }

    /// Normalize an AT&T disassembly to an [`Insn`] with size suffixes,
    /// immediate spelling, and `%`/`movabs`/`nop` aliasing folded out, so a
    /// legal-but-different form choice does not read as a mismatch. A
    /// prefix word ahead of the mnemonic is kept apart from it.
    fn normalize(dis: &str) -> Insn {
        let dis = dis.split('#').next().unwrap_or("").trim();
        let mut prefix = Vec::new();
        let mut rest = dis;
        let mut mn;
        loop {
            let mut it = rest.splitn(2, char::is_whitespace);
            mn = it.next().unwrap_or("").to_string();
            rest = it.next().unwrap_or("").trim();
            if rest.is_empty() || !is_prefix_word(&mn) {
                break;
            }
            prefix.push(mn);
        }
        if mn == "movabs" {
            mn = String::from("mov");
        }
        if mn == "nop" && rest.is_empty() {
            return Insn {
                prefix,
                mnem: mn,
                ops: Vec::new(),
            };
        }
        // Drop a trailing AT&T size suffix (addq -> add) but keep movzbq-style
        // compound mnemonics distinct.
        if !matches!(mn.as_str(), "call" | "jmp")
            && mn.len() > 3
            && mn.ends_with(['b', 'w', 'l', 'q'])
            && !mn.starts_with("movz")
            && !mn.starts_with("movs")
        {
            mn.pop();
        }
        let mut ops = Vec::new();
        if !rest.is_empty() {
            for o in rest.split(',') {
                let o = o.trim();
                if o.starts_with('$') {
                    ops.push(String::from("IMM"));
                } else {
                    ops.push(o.replace('%', ""));
                }
            }
        }
        if mn == "xchg" {
            // 86/87 encodes either operand order; the assembler and the
            // catalog may pick opposite reg/rm assignments of the same
            // exchange, so compare the operand multiset.
            ops.sort();
        }
        Insn {
            prefix,
            mnem: mn,
            ops,
        }
    }

    /// The legacy prefixes of an encoding, sorted, and whether its REX has W.
    /// R, X and B follow the operand placement, which a direction-bit swap
    /// between two encodings of one instruction moves; W selects the operation.
    fn prefixes(bytes: &[u8]) -> (Vec<u8>, bool) {
        let n = bytes
            .iter()
            .take_while(|&&b| {
                matches!(
                    b,
                    0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65 | 0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3
                )
            })
            .count();
        let mut legacy = bytes[..n].to_vec();
        legacy.sort_unstable();
        (legacy, matches!(bytes.get(n), Some(b) if b & 0xF8 == 0x48))
    }

    /// Whether the encoder's output stands for the assembler's instruction. The
    /// disassembler folds a prefix it ignores into the instruction, so the text
    /// cannot show a REX.W or `66` the reference lacks; the bytes can.
    fn agrees(got: &Decoded, intent: &Decoded) -> bool {
        got.insn == intent.insn
            && got.bytes.len() == intent.bytes.len()
            && prefixes(&got.bytes) == prefixes(&intent.bytes)
    }

    /// Forms whose register-register operand order LLVM assigns differently.
    /// badc puts the data register in ModRM.rm and the MSR index in ModRM.reg
    /// for both directions of the user MSR pair, as the immediate forms do;
    /// LLVM exchanges the two for `urdmsr` alone. A case for such a form
    /// agrees when the reference decodes the same instruction with its two
    /// operands exchanged; the tally counts it apart, so the divergence stays
    /// visible without turning the run red.
    const OPERAND_ORDER_DIVERGENT: &[&str] = &["urdmsr"];

    fn agrees_with_operands_exchanged(got: &Decoded, intent: &Decoded) -> bool {
        OPERAND_ORDER_DIVERGENT.contains(&got.insn.mnem.as_str())
            && got.insn.mnem == intent.insn.mnem
            && got.insn.prefix == intent.insn.prefix
            && got.insn.ops.len() == 2
            && intent.insn.ops.len() == 2
            && got.insn.ops[0] == intent.insn.ops[1]
            && got.insn.ops[1] == intent.insn.ops[0]
            && got.bytes.len() == intent.bytes.len()
            && prefixes(&got.bytes) == prefixes(&intent.bytes)
    }

    /// The instruction the assembler produces for a case, i.e. the intent the
    /// encoder must match. `None` means the assembler rejected the text, which
    /// the caller counts as a skip.
    fn clang_intent(itxt: &str) -> Option<Decoded> {
        let src = alloc::format!(".intel_syntax noprefix\n.text\n{itxt}\n");
        match assemble_and_decode(&src, "int") {
            Ok(v) => Some(v),
            Err(e) => {
                if std::env::var("BADC_FUZZ_DEBUG").is_ok() {
                    std::eprintln!("intent asm fail [{itxt}]: {e}");
                }
                None
            }
        }
    }

    /// Outcome tallies of a differential run. The contract is *never wrong,
    /// may be incomplete*: `bad` (the encoder produced bytes that decode to a
    /// different instruction than intended, or differ from the assembler's
    /// in length or prefixes) is the hard failure; `gap` (the assembler
    /// accepts the instruction but the catalog has no form for it) is
    /// reported, not fatal; `skip` is a case the assembler itself rejects;
    /// `divergent` is a case the two reference toolchains would encode
    /// differently ([`OPERAND_ORDER_DIVERGENT`]).
    struct Tally {
        ok: usize,
        bad: usize,
        gap: usize,
        skip: usize,
        divergent: usize,
        fails: Vec<String>,
        gaps: Vec<String>,
    }

    /// Assemble each case's intent, encode it through the table, disassemble
    /// the result, and require the two decode to the same instruction with
    /// the same length and prefixes.
    fn check(cases: &[(&str, Vec<Opnd>)]) -> Tally {
        let mut t = Tally {
            ok: 0,
            bad: 0,
            gap: 0,
            skip: 0,
            divergent: 0,
            fails: Vec::new(),
            gaps: Vec::new(),
        };
        for (mnem, ops) in cases {
            let itxt = intel(mnem, ops);
            let Some(intent) = clang_intent(&itxt) else {
                t.skip += 1;
                continue;
            };
            let Some(m) = Mnem::from_name(mnem) else {
                t.skip += 1;
                continue;
            };
            match encode(m, None, ops) {
                Ok(bytes) => match disasm(&bytes) {
                    Ok(got) if agrees(&got, &intent) => t.ok += 1,
                    Ok(got) if agrees_with_operands_exchanged(&got, &intent) => t.divergent += 1,
                    Ok(got) => {
                        t.bad += 1;
                        if t.fails.len() < 40 {
                            t.fails.push(alloc::format!(
                                "{itxt}: got {:?} want {:?} bytes={} ref={}",
                                got.insn,
                                intent.insn,
                                hex(&bytes),
                                hex(&intent.bytes)
                            ));
                        }
                    }
                    Err(e) => {
                        t.bad += 1;
                        t.fails
                            .push(alloc::format!("{itxt}: disasm {e} bytes={}", hex(&bytes)));
                    }
                },
                Err(_) => {
                    t.gap += 1;
                    if t.gaps.len() < 20 {
                        t.gaps.push(itxt);
                    }
                }
            }
        }
        t
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| alloc::format!("{x:02x}")).collect()
    }

    fn r(num: u8, width: u8) -> Opnd {
        Opnd::Reg { num, width }
    }
    fn m(base: u8, width: u8) -> Opnd {
        Opnd::Mem {
            base,
            index: None,
            scale: 1,
            disp: 0,
            width,
        }
    }
    fn md(base: u8, disp: i32, width: u8) -> Opnd {
        Opnd::Mem {
            base,
            index: None,
            scale: 1,
            disp,
            width,
        }
    }
    fn msib(base: u8, index: u8, scale: u8, disp: i32, width: u8) -> Opnd {
        Opnd::Mem {
            base,
            index: Some(index),
            scale,
            disp,
            width,
        }
    }
    fn mrip(disp: i32, width: u8) -> Opnd {
        Opnd::RipRel { disp, width }
    }

    /// The operation widths a form's width classes admit: the `v` / `y`
    /// groups instantiate at each member width, fixed-width forms once.
    fn form_widths(f: &Form) -> &'static [u8] {
        let has = |w: W| {
            f.ops.iter().any(|&p| {
                matches!(p,
                    OpPat::Reg(x) | OpPat::Rm(x) | OpPat::Mem(x) | OpPat::Fixed(_, x) if x == w)
            })
        };
        if has(W::V) {
            &[2, 4, 8]
        } else if has(W::Y) {
            &[4, 8]
        } else {
            &[8]
        }
    }

    /// Effective operation width of an instantiation: the widest register /
    /// memory slot (what `op_width` will see). A byte-only form sits in the
    /// fixed-width bucket, so `opw` alone is not it.
    fn effective_width(f: &Form, opw: u8) -> u8 {
        f.ops
            .iter()
            .filter_map(|&p| match p {
                OpPat::Reg(w) | OpPat::Rm(w) | OpPat::Mem(w) | OpPat::Fixed(_, w) => wbytes(w, opw),
                _ => None,
            })
            .max()
            .unwrap_or(opw)
    }

    /// Bytes an immediate of class `c` holds: its own field for a fixed-width
    /// class, the effective operand width `eff` for the operand-width ones.
    /// `enter`'s and `xabort`'s are fixed-width with no register operand to
    /// set `eff`.
    fn imm_width(c: ImmC, eff: u8) -> u8 {
        match c {
            ImmC::Ib | ImmC::Imms8 => 1,
            ImmC::Iw => 2,
            _ => eff,
        }
    }

    /// A random immediate that `width` bytes can express. An out-of-range
    /// value is not a catalog gap: the encoder refuses to truncate (the
    /// assembler silently does), so drawing one only removes the case from
    /// coverage and inflates the gap tally.
    fn rnd_imm(width: u8, raw: u64) -> Opnd {
        let span: i64 = match width {
            1 => 0x100,
            2 => 0x10000,
            _ => 0x3000,
        };
        Opnd::Imm((raw % span as u64) as i64 - span / 2)
    }

    /// Synthesize differential cases for one form at one operation width.
    /// Each slot gets a small choice set (low / high registers, a register
    /// and a memory shape for r/m, a small and a wide immediate); the cases
    /// cycle the slots' choices index-aligned rather than taking the full
    /// cartesian product. `Rel` forms are skipped: their operand is a branch
    /// target at the assembler level but a raw displacement here, so the
    /// golden tests lock them instead.
    fn cases_for_form(f: &Form, opw: u8, out: &mut Vec<(&'static str, Vec<Opnd>)>) {
        let eff = effective_width(f, opw);
        let mut slots: Vec<Vec<Opnd>> = Vec::new();
        for &p in f.ops {
            let choices = match p {
                OpPat::Rel(_) => return,
                OpPat::Reg(w) => match wbytes(w, opw) {
                    Some(wb) => vec![r(3, wb), r(9, wb)],
                    None => return,
                },
                OpPat::Rm(w) => match wbytes(w, opw) {
                    Some(wb) => vec![r(3, wb), r(9, wb), m(6, wb)],
                    None => return,
                },
                OpPat::Mem(w) => match wbytes(w, opw) {
                    Some(wb) => vec![m(6, wb), md(13, 8, wb)],
                    None => return,
                },
                OpPat::MemAny => vec![m(6, 8), md(13, 8, 1)],
                OpPat::Fixed(n, w) => match wbytes(w, opw) {
                    Some(wb) => vec![r(n, wb)],
                    None => return,
                },
                OpPat::Imm(ImmC::One) => vec![Opnd::Imm(1)],
                OpPat::Imm(ImmC::Iq) => vec![Opnd::Imm(7), Opnd::Imm(0x1122334455)],
                // The wide value stays inside the immediate's width so a
                // byte-immediate form is not asked for an unencodable case.
                // 0xff sits in 0x80..=0xff, the only window where a byte field
                // the operation reads at its own width and one it sign-extends
                // differ.
                OpPat::Imm(c) => vec![
                    Opnd::Imm(7),
                    Opnd::Imm(if imm_width(c, eff) == 1 { 0x45 } else { 0x2345 }),
                    Opnd::Imm(0xff),
                ],
            };
            slots.push(choices);
        }
        let n = slots.iter().map(Vec::len).max().unwrap_or(1);
        for k in 0..n {
            out.push((f.mnemonic, slots.iter().map(|c| c[k % c.len()]).collect()));
        }
    }

    /// Every cataloged form instantiated at every width it admits, deduped:
    /// the case list is derived from the tables themselves, so a form added by
    /// the generator or supplemented by hand is fuzzed without touching this
    /// file.
    fn derived_cases() -> Vec<(&'static str, Vec<Opnd>)> {
        let mut cases: Vec<(&'static str, Vec<Opnd>)> = Vec::new();
        let generated = super::super::super::isa_x86_table::FORMS.iter();
        for f in generated.chain(super::super::FORMS_SUPPLEMENT) {
            for &opw in form_widths(f) {
                cases_for_form(f, opw, &mut cases);
            }
        }
        let mut seen = std::collections::HashSet::new();
        cases.retain(|(m, ops)| seen.insert(alloc::format!("{m} {ops:?}")));
        cases
    }

    /// The bytes `.intel_syntax noprefix` text assembles to through the
    /// file-scope assembler, or its errors.
    fn assemble_intel(itxt: &str) -> Result<Vec<u8>, String> {
        use crate::badc_codegen::asm::AsmSectionItem;
        let src = alloc::format!(".intel_syntax noprefix\n{itxt}\n");
        let mut blocks = crate::badc_codegen::asm::extract_file_scope_asm_sections(
            &src,
            crate::badc_codegen::asm::GNU_X64,
        )
        .map_err(|e| alloc::format!("{e:?}"))?;
        crate::badc_codegen::x86_64::emit::encode_x86_file_asm_section_code(
            &mut blocks,
            crate::badc_codegen::ElfClass::Elf64,
        )
        .map_err(|e| alloc::format!("{e:?}"))?;
        let mut out = Vec::new();
        for b in &blocks {
            for li in &b.items {
                if let AsmSectionItem::CodeBytes { bytes, .. } = &li.item {
                    out.extend_from_slice(bytes);
                }
            }
        }
        Ok(out)
    }

    /// Every cataloged form, written in Intel syntax, assembles to the bytes
    /// the table encodes it to: the Intel front restates each operand shape
    /// and size in the AT&T syntax the assembler reads.
    #[test]
    fn intel_syntax_assembles_every_form_as_the_table_encodes_it() {
        let (mut agree, mut differ) = (0usize, Vec::new());
        for (mnem, ops) in derived_cases() {
            // Catalog spellings no assembler reads: the two-operand hint
            // `nop` and the `pushw` row, which clang refuses in both syntaxes.
            if mnem == "pushw" || (mnem == "nop" && ops.len() == 2) {
                continue;
            }
            let Some(m) = Mnem::from_name(mnem) else {
                continue;
            };
            let Ok(want) = encode(m, None, &ops) else {
                continue;
            };
            let itxt = intel(mnem, &ops);
            match assemble_intel(&itxt) {
                Ok(got) if got == want => agree += 1,
                Ok(got) => differ.push(alloc::format!("{itxt}: {} want {}", hex(&got), hex(&want))),
                Err(e) => differ.push(alloc::format!("{itxt}: {e}")),
            }
        }
        std::eprintln!("intel: {agree} agree, {} differ", differ.len());
        assert!(
            differ.is_empty(),
            "{} of {} forms differ:\n  {}",
            differ.len(),
            agree + differ.len(),
            differ
                .iter()
                .take(60)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n  ")
        );
    }

    fn sweep_cases() -> Vec<(&'static str, Vec<Opnd>)> {
        let mut cases = derived_cases();
        // Base + displacement across the special bases (rbp/r13 forced disp8,
        // rsp/r12 SIB) and displacement sizes (zero, disp8, disp32, negative).
        for &(base, disp) in &[
            (0i32, 0i32),
            (0, 8),
            (0, 0x1000),
            (3, -4),
            (5, 0),
            (5, -128),
            (5, 0x2000),
            (4, 0),
            (4, 16),
            (12, 8),
            (13, 0),
            (13, 256),
        ] {
            let base = base as u8;
            for mnem in ["mov", "add", "cmp"] {
                cases.push((mnem, vec![r(1, 8), md(base, disp, 8)]));
                cases.push((mnem, vec![md(base, disp, 8), r(1, 8)]));
            }
        }
        // SIB: base + index*scale (+ disp). Index skips rsp (4), whose SIB slot
        // means "no index". The high registers exercise REX.X / REX.B.
        for &base in &[0u8, 3, 5, 8, 12, 13] {
            for &index in &[0u8, 3, 9, 13] {
                for &scale in &[1u8, 2, 4, 8] {
                    for &disp in &[0i32, 8, -4, 0x1000] {
                        cases.push(("mov", vec![r(1, 8), msib(base, index, scale, disp, 8)]));
                    }
                }
            }
        }
        // RIP-relative across destination registers and displacement signs.
        for &reg in &[0u8, 1, 8, 15] {
            for &disp in &[0i32, 8, -16, 0x1234] {
                cases.push(("mov", vec![r(reg, 8), mrip(disp, 8)]));
                cases.push(("lea", vec![r(reg, 8), mrip(disp, 8)]));
            }
        }
        cases
    }

    #[test]
    fn differential_sweep() {
        if !enabled() {
            return;
        }
        let t = check(&sweep_cases());
        for f in &t.fails {
            std::eprintln!("  FAIL {f}");
        }
        std::eprintln!(
            "differential_sweep: OK={} BAD={} GAP={} SKIP={} DIVERGENT={}",
            t.ok,
            t.bad,
            t.gap,
            t.skip,
            t.divergent
        );
        // The sweep is derived from the catalog, so it must be complete
        // (every case has a form) as well as correct.
        assert_eq!(t.bad, 0, "table encodings disagree with the assembler");
        assert_eq!(
            t.gap, 0,
            "sweep case not covered by the catalog: {:?}",
            t.gaps
        );
    }

    /// Seeded deterministic fuzzer: draw a random catalog form, a random
    /// admissible width, and random operands (registers, memory shapes with
    /// displacement / SIB / RIP-relative, immediates), and cross-check the
    /// encoding against the assembler. Form-driven, so a catalog addition
    /// is fuzzed without touching this list.
    #[test]
    fn seeded_fuzz() {
        if !enabled() {
            return;
        }
        // `BADC_FUZZ_SEED` re-runs the same generator on a different draw; the
        // default keeps the case set reproducible.
        let mut st = match std::env::var("BADC_FUZZ_SEED") {
            Ok(v) => v.parse().unwrap_or(0x0123_4567_89ab_cdefu64).max(1),
            Err(_) => 0x0123_4567_89ab_cdefu64,
        };
        let mut next = || {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            st
        };
        let forms = super::super::super::isa_x86_table::FORMS;
        let mut cases: Vec<(&'static str, Vec<Opnd>)> = Vec::new();
        'draw: while cases.len() < 2000 {
            let f = &forms[(next() as usize) % forms.len()];
            let widths = form_widths(f);
            let opw = widths[(next() as usize) % widths.len()];
            let eff = effective_width(f, opw);
            let mut ops = Vec::new();
            for &p in f.ops {
                let rnd_mem = |wb: u8, next: &mut dyn FnMut() -> u64| -> Opnd {
                    let base = (next() as u8) & 15;
                    match next() % 4 {
                        0 => m(base, wb),
                        1 => md(base, (next() as i32 % 0x200) - 0x100, wb),
                        2 => {
                            // SIB index rsp (4) means "no index"; skip it.
                            let mut index = (next() as u8) & 15;
                            if index == 4 {
                                index = 5;
                            }
                            let scale = 1u8 << (next() % 4);
                            msib(base, index, scale, (next() as i32 % 0x100) - 0x80, wb)
                        }
                        _ => mrip((next() as i32 % 0x1000) - 0x800, wb),
                    }
                };
                let o = match p {
                    OpPat::Rel(_) => continue 'draw,
                    OpPat::Reg(w) => match wbytes(w, opw) {
                        Some(wb) => r((next() as u8) & 15, wb),
                        None => continue 'draw,
                    },
                    OpPat::Rm(w) => match wbytes(w, opw) {
                        Some(wb) => {
                            if next() % 2 == 0 {
                                r((next() as u8) & 15, wb)
                            } else {
                                rnd_mem(wb, &mut next)
                            }
                        }
                        None => continue 'draw,
                    },
                    OpPat::Mem(w) => match wbytes(w, opw) {
                        Some(wb) => rnd_mem(wb, &mut next),
                        None => continue 'draw,
                    },
                    OpPat::MemAny => rnd_mem(8, &mut next),
                    OpPat::Fixed(n, w) => match wbytes(w, opw) {
                        Some(wb) => r(n, wb),
                        None => continue 'draw,
                    },
                    OpPat::Imm(ImmC::One) => Opnd::Imm(1),
                    OpPat::Imm(c) => rnd_imm(imm_width(c, eff), next()),
                };
                ops.push(o);
            }
            cases.push((f.mnemonic, ops));
        }
        let t = check(&cases);
        for f in t.fails.iter().take(30) {
            std::eprintln!("  FUZZ FAIL {f}");
        }
        std::eprintln!(
            "seeded_fuzz: OK={} BAD={} GAP={} SKIP={} DIVERGENT={} (gaps e.g. {:?})",
            t.ok,
            t.bad,
            t.gap,
            t.skip,
            t.divergent,
            t.gaps.iter().take(3).collect::<Vec<_>>()
        );
        assert_eq!(
            t.bad, 0,
            "fuzzed table encodings disagree with the assembler"
        );
        // The generator draws catalog forms with operands each form admits,
        // so every case must encode. A gap means the draw is unrepresentable
        // (it once fed out-of-range immediates to byte operands) or the
        // catalog row is unreachable.
        assert_eq!(t.gap, 0, "fuzzed case not encodable: {:?}", t.gaps);
    }

    /// The differential tests run concurrently and alias mnemonics make them
    /// hand identical bytes to `disasm` (`sal r9b, cl` and `shl r9b, cl` are
    /// one encoding), so the helper must not share temp files between calls.
    #[test]
    fn concurrent_disasm_is_isolated() {
        if !enabled() {
            return;
        }
        assert_eq!(
            super::enc("sal", &[r(9, 1), r(1, 1)]),
            super::enc("shl", &[r(9, 1), r(1, 1)])
        );
        let bytes = super::enc("sal", &[r(9, 1), r(1, 1)]);
        let errs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut threads = Vec::new();
        for _ in 0..4 {
            let (bytes, errs) = (bytes.clone(), errs.clone());
            threads.push(std::thread::spawn(move || {
                for _ in 0..100 {
                    match disasm(&bytes) {
                        Ok(d) => assert_eq!(d.insn.mnem, "shl"),
                        Err(e) => errs.lock().unwrap().push(e),
                    }
                }
            }));
        }
        for t in threads {
            t.join().unwrap();
        }
        let errs = errs.lock().unwrap();
        assert!(
            errs.is_empty(),
            "{} of 400 concurrent disasm calls failed, e.g. {:?}",
            errs.len(),
            errs.first()
        );
    }

    /// LLVM ends the bytes column at a tab; GNU tabs on both sides of it and
    /// wraps after seven bytes onto a line with no text.
    #[test]
    fn listing_lines_carry_bytes_and_text() {
        let bytes = vec![0xf2, 0x49, 0x0f, 0x38, 0xf8, 0xd8];
        assert_eq!(
            insn_line("       0: f2 49 0f 38 f8 d8            \turdmsr\t%r8, %rbx"),
            Some((bytes.clone(), "urdmsr\t%r8, %rbx"))
        );
        assert_eq!(
            insn_line("   0:\tf2 49 0f 38 f8 d8    \trex.WB urdmsr %r8,%rbx"),
            Some((bytes, "rex.WB urdmsr %r8,%rbx"))
        );
        assert_eq!(
            insn_line("   7:\t33 22 11 "),
            Some((vec![0x33, 0x22, 0x11], ""))
        );
        assert_eq!(insn_line("0000000000000000 <.text>:"), None);
        assert_eq!(insn_line("x.o:\tfile format elf64-x86-64"), None);
        assert_eq!(insn_line(""), None);
    }

    #[test]
    fn unfolded_prefix_is_not_the_mnemonic() {
        let i = normalize("rex.WB urdmsr %r8,%rbx");
        assert_eq!(i.prefix, ["rex.WB"]);
        assert_eq!(i.mnem, "urdmsr");
        assert_eq!(i.ops, ["r8", "rbx"]);
        let i = normalize("addr32\t\tnop");
        assert_eq!(
            (i.prefix.as_slice(), i.mnem.as_str()),
            (&["addr32".to_string()][..], "nop")
        );
        assert_eq!(normalize("urdmsr\t%r8, %rbx"), normalize("urdmsr %r8,%rbx"));
        assert_ne!(normalize("rex.W ret"), normalize("ret"));
    }

    /// The reference bytes decide what the disassembler's text cannot: a
    /// REX.W it ignores, and a prefix byte it drops.
    #[test]
    fn an_exchanged_operand_order_counts_apart_for_the_divergent_forms() {
        let insn = |mnem: &str, a: &str, b: &str| Insn {
            prefix: Vec::new(),
            mnem: mnem.into(),
            ops: alloc::vec![a.into(), b.into()],
        };
        let got = Decoded {
            bytes: alloc::vec![0xf2, 0x41, 0x0f, 0x38, 0xf8, 0xd8],
            insn: insn("urdmsr", "r8", "rbx"),
        };
        let exchanged = Decoded {
            bytes: alloc::vec![0xf2, 0x44, 0x0f, 0x38, 0xf8, 0xc3],
            insn: insn("urdmsr", "rbx", "r8"),
        };
        assert!(!agrees(&got, &exchanged));
        assert!(agrees_with_operands_exchanged(&got, &exchanged));
        // The direction the toolchains agree on stays a hard failure when
        // exchanged, and a different length never passes.
        let wr = Decoded {
            bytes: alloc::vec![0xf3, 0x44, 0x0f, 0x38, 0xf8, 0xc3],
            insn: insn("uwrmsr", "rbx", "r8"),
        };
        let wr_exchanged = Decoded {
            bytes: alloc::vec![0xf3, 0x41, 0x0f, 0x38, 0xf8, 0xd8],
            insn: insn("uwrmsr", "r8", "rbx"),
        };
        assert!(!agrees_with_operands_exchanged(&wr, &wr_exchanged));
        let longer = Decoded {
            bytes: alloc::vec![0xf2, 0x44, 0x0f, 0x38, 0xf8, 0xc3, 0x90],
            insn: insn("urdmsr", "rbx", "r8"),
        };
        assert!(!agrees_with_operands_exchanged(&got, &longer));
    }

    #[test]
    fn dropped_prefix_fails_the_check() {
        let d = |bytes: &[u8], text: &str| Decoded {
            bytes: bytes.to_vec(),
            insn: normalize(text),
        };
        let t = "uwrmsr\t%rbx, %r8";
        assert!(!agrees(
            &d(&[0xf3, 0x4c, 0x0f, 0x38, 0xf8, 0xc3], t),
            &d(&[0xf3, 0x44, 0x0f, 0x38, 0xf8, 0xc3], t)
        ));
        let t = "uwrmsr\t%rcx, %rax";
        assert!(!agrees(
            &d(&[0xf3, 0x48, 0x0f, 0x38, 0xf8, 0xc1], t),
            &d(&[0xf3, 0x0f, 0x38, 0xf8, 0xc1], t)
        ));
        assert!(agrees(
            &d(&[0xf3, 0x44, 0x0f, 0x38, 0xf8, 0xc3], t),
            &d(&[0xf3, 0x44, 0x0f, 0x38, 0xf8, 0xc3], t)
        ));
        // The two ModRM placements of one exchange differ in REX.R / REX.B only.
        let t = "xchg\t%rbx, %r8";
        assert!(agrees(
            &d(&[0x4c, 0x87, 0xc3], t),
            &d(&[0x49, 0x87, 0xd8], t)
        ));
        assert_eq!(
            prefixes(&[0x66, 0xf3, 0x48, 0x0f, 0xc7, 0xf8]),
            (vec![0x66, 0xf3], true)
        );
        assert_eq!(
            prefixes(&[0xf3, 0x66, 0x41, 0x0f, 0xc7, 0xf8]),
            (vec![0x66, 0xf3], false)
        );
    }

    /// The SIMD catalog against the assembler: every form with low and high
    /// registers, and with each memory shape in its memory slot.
    #[test]
    fn simd_differential_sweep() {
        use crate::badc_codegen::ir::AsmRegSize;
        use crate::badc_codegen::x86_64::asm::{Concrete, MASK_BASE, MMX_BASE, XMM_BASE, YMM_BASE};
        use crate::badc_codegen::x86_64::simd::{self, VPat};
        if !enabled() {
            return;
        }
        let gp = |n: u8, w: u8| Concrete::Reg {
            reg: n,
            size: if w == 8 {
                AsmRegSize::Quad
            } else {
                AsmRegSize::Long
            },
        };
        let mems = [
            (
                Concrete::Mem {
                    base: 0,
                    index: None,
                    scale: 1,
                    disp: 0,
                    size: AsmRegSize::Quad,
                },
                "[rax]",
            ),
            (
                Concrete::Mem {
                    base: 9,
                    index: Some(10),
                    scale: 4,
                    disp: -0x40,
                    size: AsmRegSize::Quad,
                },
                "[r9 + 4*r10 - 64]",
            ),
            (
                Concrete::RipRel {
                    disp: 0x1234,
                    size: AsmRegSize::Quad,
                },
                "[rip + 0x1234]",
            ),
        ];
        let size_kw = |b: u8| match b {
            1 => "byte ptr ",
            2 => "word ptr ",
            4 => "dword ptr ",
            8 => "qword ptr ",
            16 => "xmmword ptr ",
            32 => "ymmword ptr ",
            _ => "",
        };
        let mut t = (0usize, 0usize, 0usize, Vec::new());
        for f in crate::badc_codegen::x86_64::isa_x86_simd_table::FORMS {
            let shapes: &[Option<usize>] = if f
                .ops
                .iter()
                .any(|p| matches!(p, VPat::M(_) | VPat::VM(..) | VPat::RM(..) | VPat::KM(_)))
            {
                &[None, Some(0), Some(1), Some(2)]
            } else {
                &[None]
            };
            for &high in &[false, true] {
                for &shape in shapes {
                    let mut ops = Vec::new();
                    let mut text = Vec::new();
                    let mut skip = false;
                    for (i, &p) in f.ops.iter().enumerate() {
                        let n = i as u8 + 1 + if high { 8 } else { 0 };
                        let (o, s) = match (p, shape) {
                            (
                                VPat::M(b) | VPat::VM(_, b) | VPat::RM(_, b) | VPat::KM(b),
                                Some(k),
                            ) => (mems[k].0, alloc::format!("{}{}", size_kw(b), mems[k].1)),
                            (VPat::M(_), None) => {
                                skip = true;
                                break;
                            }
                            (VPat::V(w) | VPat::VM(w, _), _) => {
                                // The MMX file has eight registers.
                                let (base, n, bank) = match w {
                                    8 => (MMX_BASE, n % 8, "mm"),
                                    16 => (XMM_BASE, n, "xmm"),
                                    _ => (YMM_BASE, n, "ymm"),
                                };
                                let c = Concrete::Reg {
                                    reg: base + n,
                                    size: AsmRegSize::Quad,
                                };
                                (c, alloc::format!("{bank}{n}"))
                            }
                            (VPat::R(w) | VPat::RM(w, _), _) => {
                                (gp(n, w), String::from(rname(n, w)))
                            }
                            // A VSIB address over rax, its index distinct from
                            // the other registers as a gather requires.
                            (VPat::Vsib(w), _) => {
                                let (base, bank) = match w {
                                    16 => (XMM_BASE, "xmm"),
                                    _ => (YMM_BASE, "ymm"),
                                };
                                let c = Concrete::Vsib {
                                    base: 0,
                                    index: base + n,
                                    scale: 4,
                                    disp: 8,
                                };
                                (c, alloc::format!("[rax + {bank}{n}*4 + 8]"))
                            }
                            (VPat::K | VPat::KM(_), _) => {
                                let k = n % 8;
                                (
                                    Concrete::Reg {
                                        reg: MASK_BASE + k,
                                        size: AsmRegSize::Quad,
                                    },
                                    alloc::format!("k{k}"),
                                )
                            }
                            (VPat::Imm8, _) => (Concrete::Imm(0x5a), String::from("0x5a")),
                        };
                        ops.push(o);
                        text.push(s);
                    }
                    if skip {
                        continue;
                    }
                    // `{vex}` keeps the reference off an EVEX twin it would prefer.
                    let vex = if f.vex { "{vex} " } else { "" };
                    let itxt = alloc::format!("{vex}{} {}", f.mnemonic, text.join(", "));
                    let Some(intent) = clang_intent(&itxt) else {
                        t.2 += 1;
                        continue;
                    };
                    let mut code = Vec::new();
                    // The width an AT&T suffix states: the general-register slot's.
                    let width = f.ops.iter().find_map(|&p| match p {
                        VPat::RM(_, b) if shape.is_some() => Some(b),
                        VPat::R(b) | VPat::RM(b, _) => Some(b),
                        _ => None,
                    });
                    // A memory operand alone does not state these converts'
                    // vector length; the `ptr` width becomes the `x` / `y`
                    // spelling, as the Intel-syntax reader writes it.
                    let vm = f.ops.iter().find_map(|&p| match p {
                        VPat::VM(_, b) => Some(b),
                        _ => None,
                    });
                    let name = match vm {
                        Some(b) if shape.is_some() && simd::length_suffixed(f.mnemonic) => {
                            alloc::format!("{}{}", f.mnemonic, if b == 16 { 'x' } else { 'y' })
                        }
                        _ => String::from(f.mnemonic),
                    };
                    let m = simd::by_name(&name).expect("a catalog mnemonic");
                    let r = simd::encode(&mut code, Mode::Bits64, 8, m, &ops, width);
                    match r.and_then(|()| disasm(&code)) {
                        Ok(got) if agrees(&got, &intent) => t.0 += 1,
                        other => {
                            t.1 += 1;
                            if std::env::var("BADC_FUZZ_DEBUG").is_ok() || t.3.len() < 40 {
                                t.3.push(alloc::format!(
                                    "{itxt}: {:?} bytes={} ref={} {:?}",
                                    other.as_ref().map(|g| &g.insn),
                                    hex(&code),
                                    hex(&intent.bytes),
                                    intent.insn
                                ));
                            }
                        }
                    }
                }
            }
        }
        for f in &t.3 {
            std::eprintln!("  FAIL {f}");
        }
        std::eprintln!(
            "simd_differential_sweep: OK={} BAD={} SKIP={}",
            t.0,
            t.1,
            t.2
        );
        assert_eq!(t.1, 0, "SIMD encodings disagree with the assembler");
    }

    /// The AVX-512 catalog against the assembler: every form with low and
    /// high registers, a memory operand whose displacement compresses to a
    /// disp8 and one whose does not, masked and zeroing, and broadcast.
    #[test]
    fn evex_differential_sweep() {
        use crate::badc_codegen::ir::AsmRegSize;
        use crate::badc_codegen::x86_64::asm::{Concrete, MASK_BASE, XMM_BASE, YMM_BASE, ZMM_BASE};
        use crate::badc_codegen::x86_64::simd::{self, Decor, VPat};
        if !enabled() {
            return;
        }
        let q = AsmRegSize::Quad;
        let mut t = (0usize, 0usize, 0usize, Vec::new());
        for f in crate::badc_codegen::x86_64::isa_x86_evex_table::FORMS {
            let has_mem = f.ops.iter().any(|p| {
                matches!(
                    p,
                    VPat::M(_) | VPat::VM(..) | VPat::RM(..) | VPat::KM(_) | VPat::Vsib(_)
                )
            });
            // A gather or scatter names its mask in every form.
            let vsib = f.ops.iter().any(|p| matches!(p, VPat::Vsib(_)));
            let n = i32::from(f.n);
            let mut variants: Vec<(bool, Option<i32>, Decor)> = Vec::new();
            for high in [false, true] {
                variants.push((high, None, Decor::default()));
            }
            if has_mem {
                variants.push((false, Some(2 * n), Decor::default()));
                variants.push((true, Some(n + 1), Decor::default()));
            }
            if f.masking >= 1 && !vsib {
                variants.push((
                    false,
                    None,
                    Decor {
                        mask: 3,
                        zeroing: f.masking == 2,
                        ..Decor::default()
                    },
                ));
            }
            if vsib {
                variants.iter_mut().for_each(|v| v.2.mask = 3);
            }
            // A broadcast repeats one element over the memory operand.
            let mem = f.ops.iter().find_map(|&p| match p {
                VPat::VM(_, b) | VPat::M(b) => Some(b),
                _ => None,
            });
            if f.bcast != 0
                && let Some(m) = mem
            {
                let bcast = m / f.bcast;
                variants.push((
                    false,
                    Some(0),
                    Decor {
                        bcast,
                        ..Decor::default()
                    },
                ));
            }
            for (high, disp, d) in variants {
                let mut ops = Vec::new();
                let mut text = Vec::new();
                let mut skip = false;
                for (i, &p) in f.ops.iter().enumerate() {
                    let n = i as u8 + 1;
                    let (o, mut s) = match (p, disp) {
                        (VPat::M(b) | VPat::VM(_, b) | VPat::RM(_, b) | VPat::KM(b), Some(dp)) => {
                            let base = if high { 9 } else { 0 };
                            let kw = if d.bcast != 0 {
                                match f.bcast {
                                    2 => "word ptr ",
                                    4 => "dword ptr ",
                                    _ => "qword ptr ",
                                }
                            } else {
                                match b {
                                    1 => "byte ptr ",
                                    2 => "word ptr ",
                                    4 => "dword ptr ",
                                    8 => "qword ptr ",
                                    16 => "xmmword ptr ",
                                    32 => "ymmword ptr ",
                                    64 => "zmmword ptr ",
                                    _ => "",
                                }
                            };
                            let r = if high { "r9" } else { "rax" };
                            let mut s = alloc::format!("{kw}[{r} + {dp}]");
                            if d.bcast != 0 {
                                s.push_str(&alloc::format!("{{1to{}}}", d.bcast));
                            }
                            (
                                Concrete::Mem {
                                    base,
                                    index: None,
                                    scale: 1,
                                    disp: dp,
                                    size: q,
                                },
                                s,
                            )
                        }
                        (VPat::M(_), None) => {
                            skip = true;
                            break;
                        }
                        (VPat::V(w) | VPat::VM(w, _), _) => {
                            let n = n + if high { 16 } else { 0 };
                            let (base, bank) = match w {
                                16 => (XMM_BASE, "xmm"),
                                32 => (YMM_BASE, "ymm"),
                                _ => (ZMM_BASE, "zmm"),
                            };
                            (
                                Concrete::Reg {
                                    reg: base + n,
                                    size: q,
                                },
                                alloc::format!("{bank}{n}"),
                            )
                        }
                        (VPat::R(w) | VPat::RM(w, _), _) => {
                            let n = n + if high { 8 } else { 0 };
                            let size = if w == 8 { q } else { AsmRegSize::Long };
                            (Concrete::Reg { reg: n, size }, String::from(rname(n, w)))
                        }
                        (VPat::Vsib(w), _) => {
                            let n = n + if high { 16 } else { 0 };
                            let (bank, name) = match w {
                                16 => (XMM_BASE, "xmm"),
                                32 => (YMM_BASE, "ymm"),
                                _ => (ZMM_BASE, "zmm"),
                            };
                            let (base, r) = if high { (9, "r9") } else { (0, "rax") };
                            let dp = disp.unwrap_or(8);
                            (
                                Concrete::Vsib {
                                    base,
                                    index: bank + n,
                                    scale: 4,
                                    disp: dp,
                                },
                                alloc::format!("[{r} + {name}{n}*4 + {dp}]"),
                            )
                        }
                        (VPat::K | VPat::KM(_), _) => (
                            Concrete::Reg {
                                reg: MASK_BASE + n % 8,
                                size: q,
                            },
                            alloc::format!("k{}", n % 8),
                        ),
                        (VPat::Imm8, _) => (Concrete::Imm(0x5a), String::from("0x5a")),
                    };
                    if i == 0 && d.mask != 0 {
                        s.push_str(&alloc::format!(" {{k{}}}", d.mask));
                        if d.zeroing {
                            s.push_str(" {z}");
                        }
                    }
                    ops.push(o);
                    text.push(s);
                }
                if skip {
                    continue;
                }
                let itxt = alloc::format!("{{evex}} {} {}", f.mnemonic, text.join(", "));
                let Some(intent) = clang_intent(&itxt) else {
                    t.2 += 1;
                    continue;
                };
                let mut code = Vec::new();
                let width = disp.and_then(|_| {
                    f.ops.iter().find_map(|&p| match p {
                        VPat::M(b) | VPat::VM(_, b) | VPat::RM(_, b) | VPat::KM(b) => Some(b),
                        _ => None,
                    })
                });
                let r = simd::encode_evex(&mut code, Mode::Bits64, f.mnemonic, &ops, d, width);
                match r.and_then(|()| disasm(&code)) {
                    Ok(got) if agrees(&got, &intent) => t.0 += 1,
                    other => {
                        t.1 += 1;
                        if std::env::var("BADC_FUZZ_DEBUG").is_ok() || t.3.len() < 40 {
                            t.3.push(alloc::format!(
                                "{itxt}: {:?} bytes={} ref={}",
                                other.as_ref().map(|g| &g.insn),
                                hex(&code),
                                hex(&intent.bytes)
                            ));
                        }
                    }
                }
            }
        }
        for f in &t.3 {
            std::eprintln!("  FAIL {f}");
        }
        std::eprintln!(
            "evex_differential_sweep: OK={} BAD={} SKIP={}",
            t.0,
            t.1,
            t.2
        );
        assert_eq!(t.1, 0, "AVX-512 encodings disagree with the assembler");
    }
}
