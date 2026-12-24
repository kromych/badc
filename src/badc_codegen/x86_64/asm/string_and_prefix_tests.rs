use super::tests::{asm_bytes, mode_asm_bytes};
use super::*;

/// The string primitives over every AT&T size suffix. The byte form is
/// the bare opcode; the wider forms take `opcode + 1` under 0x66 (word)
/// or REX.W (quad). Byte-verified against clang.
#[test]
fn string_primitives() {
    for (tmpl, want) in [
        ("movsb", &[0xA4][..]),
        ("movsw", &[0x66, 0xA5]),
        ("movsl", &[0xA5]),
        ("movsq", &[0x48, 0xA5]),
        ("cmpsb", &[0xA6]),
        ("cmpsw", &[0x66, 0xA7]),
        ("cmpsl", &[0xA7]),
        ("cmpsq", &[0x48, 0xA7]),
        ("stosb", &[0xAA]),
        ("stosw", &[0x66, 0xAB]),
        ("stosl", &[0xAB]),
        ("stosq", &[0x48, 0xAB]),
        ("lodsb", &[0xAC]),
        ("lodsw", &[0x66, 0xAD]),
        ("lodsl", &[0xAD]),
        ("lodsq", &[0x48, 0xAD]),
        ("scasb", &[0xAE]),
        ("scasw", &[0x66, 0xAF]),
        ("scasl", &[0xAF]),
        ("scasq", &[0x48, 0xAF]),
    ] {
        assert_eq!(asm_bytes(tmpl.as_bytes()), want, "{tmpl}");
    }
}

/// The string port-I/O primitives over their AT&T size suffixes, plain and
/// under `rep`. Byte and dword are the bare opcode; the word form takes
/// `opcode + 1` under 0x66. There is no 64-bit form (port width is at most
/// 32 bits). Byte-verified against clang.
#[test]
fn string_io_primitives() {
    for (tmpl, want) in [
        ("insb", &[0x6C][..]),
        ("insw", &[0x66, 0x6D]),
        ("insl", &[0x6D]),
        ("outsb", &[0x6E]),
        ("outsw", &[0x66, 0x6F]),
        ("outsl", &[0x6F]),
        ("rep insb", &[0xF3, 0x6C]),
        ("rep insw", &[0xF3, 0x66, 0x6D]),
        ("rep insl", &[0xF3, 0x6D]),
        ("rep outsb", &[0xF3, 0x6E]),
        ("rep outsw", &[0xF3, 0x66, 0x6F]),
        ("rep outsl", &[0xF3, 0x6F]),
    ] {
        assert_eq!(asm_bytes(tmpl.as_bytes()), want, "{tmpl}");
    }
    assert_eq!(split_mnemonic("insq"), None);
    assert_eq!(split_mnemonic("outsq"), None);
}

/// A prefix stands alone as a statement or leads its instruction on the
/// same statement; either way the prefix byte comes first, before the
/// operand-size prefix the instruction emits. Byte-verified against
/// clang (`rep stosw` is `f3 66 ab`, not `66 f3 ab`).
#[test]
fn prefixes_compose_with_the_next_instruction() {
    assert_eq!(asm_bytes(b"repe; cmpsb"), [0xF3, 0xA6]);
    assert_eq!(asm_bytes(b"repe cmpsb"), [0xF3, 0xA6]);
    assert_eq!(asm_bytes(b"rep; stosl"), [0xF3, 0xAB]);
    assert_eq!(asm_bytes(b"rep stosw"), [0xF3, 0x66, 0xAB]);
    assert_eq!(asm_bytes(b"repz cmpsb"), [0xF3, 0xA6]);
    assert_eq!(asm_bytes(b"repne scasb"), [0xF2, 0xAE]);
    assert_eq!(asm_bytes(b"repnz scasb"), [0xF2, 0xAE]);
    assert_eq!(asm_bytes(b"rep movsq"), [0xF3, 0x48, 0xA5]);
    // `lock` is the same mechanism and keeps its standalone form.
    assert_eq!(asm_bytes(b"lock; stosb"), [0xF0, 0xAA]);
}

/// The packed-double moves in their register, load and store forms, the
/// x87 constant loads, and the x87 loads and stores of each memory width,
/// against llvm-mc 22.1.8.
#[test]
fn packed_double_moves_and_x87_constants_and_widths() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"movapd %xmm1, %xmm2", &[0x66, 0x0F, 0x28, 0xD1]),
        (b"movapd %xmm9, %xmm3", &[0x66, 0x41, 0x0F, 0x28, 0xD9]),
        (b"movapd %xmm1, %xmm12", &[0x66, 0x44, 0x0F, 0x28, 0xE1]),
        (b"movapd (%rax), %xmm3", &[0x66, 0x0F, 0x28, 0x18]),
        (b"movapd 16(%rbx,%rcx,8), %xmm9", &[0x66, 0x44, 0x0F, 0x28, 0x4C, 0xCB, 0x10]),
        (b"movapd %xmm3, (%rax)", &[0x66, 0x0F, 0x29, 0x18]),
        (b"movapd %xmm12, -8(%rsp)", &[0x66, 0x44, 0x0F, 0x29, 0x64, 0x24, 0xF8]),
        (b"movupd %xmm1, %xmm2", &[0x66, 0x0F, 0x10, 0xD1]),
        (b"movupd %xmm9, %xmm3", &[0x66, 0x41, 0x0F, 0x10, 0xD9]),
        (b"movupd %xmm1, %xmm12", &[0x66, 0x44, 0x0F, 0x10, 0xE1]),
        (b"movupd (%rax), %xmm3", &[0x66, 0x0F, 0x10, 0x18]),
        (b"movupd 16(%rbx,%rcx,8), %xmm9", &[0x66, 0x44, 0x0F, 0x10, 0x4C, 0xCB, 0x10]),
        (b"movupd %xmm3, (%rax)", &[0x66, 0x0F, 0x11, 0x18]),
        (b"movupd %xmm12, -8(%rsp)", &[0x66, 0x44, 0x0F, 0x11, 0x64, 0x24, 0xF8]),
        (b"fld1", &[0xD9, 0xE8]),
        (b"fldl2t", &[0xD9, 0xE9]),
        (b"fldl2e", &[0xD9, 0xEA]),
        (b"fldpi", &[0xD9, 0xEB]),
        (b"fldlg2", &[0xD9, 0xEC]),
        (b"fldln2", &[0xD9, 0xED]),
        (b"fldz", &[0xD9, 0xEE]),
        (b"flds (%rax)", &[0xD9, 0x00]),
        (b"flds 4(%r9)", &[0x41, 0xD9, 0x41, 0x04]),
        (b"fsts (%rax)", &[0xD9, 0x10]),
        (b"fsts -4(%rsp)", &[0xD9, 0x54, 0x24, 0xFC]),
        (b"fstps (%rax)", &[0xD9, 0x18]),
        (b"fstps (%r13)", &[0x41, 0xD9, 0x5D, 0x00]),
        (b"fstl (%rax)", &[0xDD, 0x10]),
        (b"fstl 8(%rdi,%rdx,4)", &[0xDD, 0x54, 0x97, 0x08]),
        (b"fldt (%rax)", &[0xDB, 0x28]),
        (b"fldt 8(%rbx)", &[0xDB, 0x6B, 0x08]),
        (b"fldt (%r14)", &[0x41, 0xDB, 0x2E]),
        (b"fldt -16(%rsp)", &[0xDB, 0x6C, 0x24, 0xF0]),
        (b"fstpt (%rax)", &[0xDB, 0x38]),
        (b"fstpt 16(%rsp)", &[0xDB, 0x7C, 0x24, 0x10]),
        (b"fstpt (%r12)", &[0x41, 0xDB, 0x3C, 0x24]),
        (b"fstpt 0x1234(%rbx,%rsi,2)", &[0xDB, 0xBC, 0x73, 0x34, 0x12, 0x00, 0x00]),
    ];
    for &(src, want) in cases {
        assert_eq!(asm_bytes(src), want, "{}", String::from_utf8_lossy(src));
    }
}

/// `fninit` and the x87 / far-call memory forms. Byte-verified against
/// clang.
#[test]
fn fninit_and_memory_extension_forms() {
    assert_eq!(asm_bytes(b"fninit"), [0xDB, 0xE3]);
    assert_eq!(asm_bytes(b"fnstsw (%rax)"), [0xDD, 0x38]);
    assert_eq!(asm_bytes(b"fnstcw (%rax)"), [0xD9, 0x38]);
    assert_eq!(asm_bytes(b"fnstsw 8(%rbx)"), [0xDD, 0x7B, 0x08]);
    assert_eq!(asm_bytes(b"lcallw *(%rax)"), [0x66, 0xFF, 0x18]);
    assert_eq!(asm_bytes(b"lcallw *8(%rbx)"), [0x66, 0xFF, 0x5B, 0x08]);
    assert_eq!(asm_bytes(b"lcall *(%rax)"), [0xFF, 0x18]);
    assert_eq!(asm_bytes(b"lcalll *(%rax)"), [0xFF, 0x18]);
    // The `q` spelling is LLVM's, which its disassembler also prints;
    // `rex.W lcall` is the same encoding with the prefix written. Both are
    // accepted.
    assert_eq!(asm_bytes(b"lcallq *(%rax)"), [0x48, 0xFF, 0x18]);
    assert_eq!(asm_bytes(b"rex.W lcall *(%rax)"), [0x48, 0xFF, 0x18]);
    // x87 load / store-and-pop of a 64-bit float (DD /0, DD /3).
    assert_eq!(asm_bytes(b"fldl (%rax)"), [0xDD, 0x00]);
    assert_eq!(asm_bytes(b"fldl 8(%rbx)"), [0xDD, 0x43, 0x08]);
    assert_eq!(asm_bytes(b"fldl (%r14)"), [0x41, 0xDD, 0x06]);
    assert_eq!(asm_bytes(b"fstpl (%rax)"), [0xDD, 0x18]);
    assert_eq!(asm_bytes(b"fstpl 8(%rbx)"), [0xDD, 0x5B, 0x08]);
    assert_eq!(asm_bytes(b"fstpl (%r14)"), [0x41, 0xDD, 0x1E]);
    // Far indirect jump (FF /5); the AT&T suffix sets the operand size.
    // `ljmpq` is LLVM's spelling of the 64-bit offset form, kept beside
    // `rex.W ljmp`.
    assert_eq!(asm_bytes(b"ljmpl *(%rax)"), [0xFF, 0x28]);
    assert_eq!(asm_bytes(b"ljmpq *(%rax)"), [0x48, 0xFF, 0x28]);
    assert_eq!(asm_bytes(b"rex.W ljmp *(%rax)"), [0x48, 0xFF, 0x28]);
    assert_eq!(asm_bytes(b"ljmpl *(%r13)"), [0x41, 0xFF, 0x6D, 0x00]);
    assert_eq!(asm_bytes(b"ljmpw *(%rax)"), [0x66, 0xFF, 0x28]);
}

/// The `rex[.WRXB]` prefix. Leading an instruction on one statement its
/// bits merge into that instruction's own REX byte; a statement of its
/// own deposits the byte and the next instruction encodes independently.
/// The letters name the bits in W, R, X, B order.
#[test]
fn rex_prefix_forms_assemble() {
    assert_eq!(asm_bytes(b"rex.W ljmp *(%rax)"), [0x48, 0xFF, 0x28]);
    // The prefix's B joins the instruction's own REX, so one byte
    // carries both and the operand register is extended.
    assert_eq!(asm_bytes(b"rex.WB ljmp *(%rax)"), [0x49, 0xFF, 0x28]);
    assert_eq!(asm_bytes(b"rex.W ljmp *(%r13)"), [0x49, 0xFF, 0x6D, 0x00]);
    assert_eq!(asm_bytes(b"rex ljmp *(%rax)"), [0x40, 0xFF, 0x28]);
    assert_eq!(asm_bytes(b"rex.R ljmp *(%rax)"), [0x44, 0xFF, 0x28]);
    assert_eq!(asm_bytes(b"rex.W nop"), [0x48, 0x90]);
    assert_eq!(asm_bytes(b"rex.wb nop"), [0x49, 0x90]);
    // Standalone, and so unmerged: the `ljmp` keeps its own REX.B.
    assert_eq!(
        asm_bytes(b"rex.W; ljmp *(%r13)"),
        [0x48, 0x41, 0xFF, 0x6D, 0x00]
    );
    // The prefix rides behind the mandatory and size prefixes, where the
    // instruction's own REX sits.
    assert_eq!(
        asm_bytes(b"rex.B movsd (%rax), %xmm0"),
        [0xF2, 0x41, 0x0F, 0x10, 0x00]
    );
    // Letters out of order name no prefix.
    assert!(split_mnemonic("rex.BW").is_none());
    assert!(split_mnemonic("rex.WW").is_none());
    assert!(split_mnemonic("rex.").is_none());
}

/// Register forms whose operand size is 64-bit by opcode in long mode:
/// no REX.W, a REX only for the register extensions.
#[test]
fn fixed_64_bit_forms_take_no_rex_w() {
    assert_eq!(
        asm_bytes(b"urdmsr %rcx, %rax"),
        [0xF2, 0x0F, 0x38, 0xF8, 0xC8]
    );
    assert_eq!(
        asm_bytes(b"uwrmsr %rcx, %rax"),
        [0xF3, 0x0F, 0x38, 0xF8, 0xC1]
    );
    assert_eq!(
        asm_bytes(b"urdmsr %rbx, %r8"),
        [0xF2, 0x41, 0x0F, 0x38, 0xF8, 0xD8]
    );
    assert_eq!(
        asm_bytes(b"uwrmsr %rbx, %r8"),
        [0xF3, 0x44, 0x0F, 0x38, 0xF8, 0xC3]
    );
    assert_eq!(asm_bytes(b"rdpid %rax"), [0xF3, 0x0F, 0xC7, 0xF8]);
    assert_eq!(asm_bytes(b"rdpid %r8"), [0xF3, 0x41, 0x0F, 0xC7, 0xF8]);
    assert_eq!(asm_bytes(b"senduipi %rax"), [0xF3, 0x0F, 0xC7, 0xF0]);
    assert_eq!(asm_bytes(b"senduipi %r8"), [0xF3, 0x41, 0x0F, 0xC7, 0xF0]);
    assert_eq!(asm_bytes(b"vmread %rax, %rbx"), [0x0F, 0x78, 0xC3]);
    assert_eq!(asm_bytes(b"vmread %r8, (%rbx)"), [0x44, 0x0F, 0x78, 0x03]);
    assert_eq!(asm_bytes(b"vmwrite %rbx, %rax"), [0x0F, 0x79, 0xC3]);
    assert_eq!(asm_bytes(b"vmwrite (%rbx), %r8"), [0x44, 0x0F, 0x79, 0x03]);
    // A 64-bit register operand the database spells without `REX.W`
    // still takes it from the operand width.
    assert_eq!(
        asm_bytes(b"andq $0x7fffffff, %rax"),
        [0x48, 0x25, 0xFF, 0xFF, 0xFF, 0x7F]
    );
    assert_eq!(
        asm_bytes(b"andq $0x7fffffff, %rbx"),
        [0x48, 0x81, 0xE3, 0xFF, 0xFF, 0xFF, 0x7F]
    );
}

/// `push $imm`: the `6A` byte is sign-extended to the operand size, so it
/// carries only a value that fits a signed byte; the rest take the `68`
/// operand-width form.
#[test]
fn push_immediate_forms_assemble() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    #[rustfmt::skip]
    let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
        (Bits32, b"pushl $128",  &[0x68, 0x80, 0x00, 0x00, 0x00]),
        (Bits32, b"pushl $255",  &[0x68, 0xFF, 0x00, 0x00, 0x00]),
        (Bits32, b"pushl $127",  &[0x6A, 0x7F]),
        (Bits32, b"pushl $-128", &[0x6A, 0x80]),
        (Bits32, b"pushl $-129", &[0x68, 0x7F, 0xFF, 0xFF, 0xFF]),
        (Bits32, b"pushl $256",  &[0x68, 0x00, 0x01, 0x00, 0x00]),
        (Bits16, b"pushw $128",  &[0x68, 0x80, 0x00]),
        (Bits16, b"pushw $0xff", &[0x68, 0xFF, 0x00]),
        (Bits16, b"pushw $127",  &[0x6A, 0x7F]),
        (Bits16, b"pushw $-128", &[0x6A, 0x80]),
        (Bits16, b"pushw $-129", &[0x68, 0x7F, 0xFF]),
        (Bits64, b"pushw $128",  &[0x66, 0x68, 0x80, 0x00]),
        (Bits64, b"pushw $0xff", &[0x66, 0x68, 0xFF, 0x00]),
        (Bits64, b"pushq $128",  &[0x68, 0x80, 0x00, 0x00, 0x00]),
        (Bits64, b"pushq $255",  &[0x68, 0xFF, 0x00, 0x00, 0x00]),
        (Bits64, b"pushq $127",  &[0x6A, 0x7F]),
        (Bits64, b"pushq $-128", &[0x6A, 0x80]),
        (Bits64, b"pushq $-129", &[0x68, 0x7F, 0xFF, 0xFF, 0xFF]),
    ];
    for (mode, tmpl, want) in cases {
        assert_eq!(
            mode_asm_bytes(*mode, tmpl).unwrap().as_slice(),
            *want,
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The 16-bit descriptor fields. A selector store (`sldt`, `str`, `smsw`)
/// is sized by its destination; a selector read (`lldt`, `ltr`, `verr`,
/// `verw`) and the `lar` / `lsl` source name the same field at any
/// register width, the `lar` / `lsl` destination picking the row. None
/// takes the operand-size prefix outside the 16-bit spelling, and an AT&T
/// size suffix names the operand as written.
///
/// A 64-bit spelling takes the REX.W row the SDM gives it. Without REX.W
/// (`str %rax` as `0f 00 c8`, `lsl %rbx, %rbx` as `0f 03 db`) the
/// instruction stores the same zero-extended field. Taking the SDM row is
/// what keeps one instruction to one encoding: without it
/// `lsl %ebx, %rbx` and `lsl %rbx, %rbx` differ by the prefix.
#[test]
fn descriptor_field_spellings() {
    for (tmpl, want) in [
        (&b"sldt %bx"[..], &[0x66, 0x0F, 0x00, 0xC3][..]),
        (b"sldt %r9w", &[0x66, 0x41, 0x0F, 0x00, 0xC1][..]),
        (b"sldt %ebx", &[0x0F, 0x00, 0xC3][..]),
        (b"sldt %r9d", &[0x41, 0x0F, 0x00, 0xC1][..]),
        (b"sldt %rbx", &[0x48, 0x0F, 0x00, 0xC3][..]),
        (b"sldt %r9", &[0x49, 0x0F, 0x00, 0xC1][..]),
        (b"sldt (%rbx)", &[0x0F, 0x00, 0x03][..]),
        (b"sldtw %bx", &[0x66, 0x0F, 0x00, 0xC3][..]),
        (b"sldtl %ebx", &[0x0F, 0x00, 0xC3][..]),
        (b"sldtq %rbx", &[0x48, 0x0F, 0x00, 0xC3][..]),
        (b"str %bx", &[0x66, 0x0F, 0x00, 0xCB][..]),
        (b"str %r9w", &[0x66, 0x41, 0x0F, 0x00, 0xC9][..]),
        (b"str %ebx", &[0x0F, 0x00, 0xCB][..]),
        (b"str %r9d", &[0x41, 0x0F, 0x00, 0xC9][..]),
        (b"str %rax", &[0x48, 0x0F, 0x00, 0xC8][..]),
        (b"str %r8", &[0x49, 0x0F, 0x00, 0xC8][..]),
        (b"str %r8d", &[0x41, 0x0F, 0x00, 0xC8][..]),
        (b"str %rbx", &[0x48, 0x0F, 0x00, 0xCB][..]),
        (b"str %r9", &[0x49, 0x0F, 0x00, 0xC9][..]),
        (b"str (%rbx)", &[0x0F, 0x00, 0x0B][..]),
        (b"strw %bx", &[0x66, 0x0F, 0x00, 0xCB][..]),
        (b"strl %ebx", &[0x0F, 0x00, 0xCB][..]),
        (b"strq %rbx", &[0x48, 0x0F, 0x00, 0xCB][..]),
        (b"smsw %bx", &[0x66, 0x0F, 0x01, 0xE3][..]),
        (b"smsw %r9w", &[0x66, 0x41, 0x0F, 0x01, 0xE1][..]),
        (b"smsw %ebx", &[0x0F, 0x01, 0xE3][..]),
        (b"smsw %r9d", &[0x41, 0x0F, 0x01, 0xE1][..]),
        (b"smsw %rax", &[0x48, 0x0F, 0x01, 0xE0][..]),
        (b"smsw %rbx", &[0x48, 0x0F, 0x01, 0xE3][..]),
        (b"smsw %r9", &[0x49, 0x0F, 0x01, 0xE1][..]),
        (b"smsw (%rbx)", &[0x0F, 0x01, 0x23][..]),
        (b"smsww %bx", &[0x66, 0x0F, 0x01, 0xE3][..]),
        (b"smswl %ebx", &[0x0F, 0x01, 0xE3][..]),
        (b"smswq %rbx", &[0x48, 0x0F, 0x01, 0xE3][..]),
        (b"lldt %bx", &[0x0F, 0x00, 0xD3][..]),
        (b"lldt %r9w", &[0x41, 0x0F, 0x00, 0xD1][..]),
        (b"lldt %ebx", &[0x0F, 0x00, 0xD3][..]),
        (b"lldt %r9d", &[0x41, 0x0F, 0x00, 0xD1][..]),
        (b"lldt %rbx", &[0x0F, 0x00, 0xD3][..]),
        (b"lldt %r9", &[0x41, 0x0F, 0x00, 0xD1][..]),
        (b"lldt (%rbx)", &[0x0F, 0x00, 0x13][..]),
        (b"lldtw %bx", &[0x0F, 0x00, 0xD3][..]),
        (b"lldtl %ebx", &[0x0F, 0x00, 0xD3][..]),
        (b"lldtq %rbx", &[0x0F, 0x00, 0xD3][..]),
        (b"ltr %bx", &[0x0F, 0x00, 0xDB][..]),
        (b"ltr %r9w", &[0x41, 0x0F, 0x00, 0xD9][..]),
        (b"ltr %ebx", &[0x0F, 0x00, 0xDB][..]),
        (b"ltr %r9d", &[0x41, 0x0F, 0x00, 0xD9][..]),
        (b"ltr %rbx", &[0x0F, 0x00, 0xDB][..]),
        (b"ltr %r9", &[0x41, 0x0F, 0x00, 0xD9][..]),
        (b"ltr (%rbx)", &[0x0F, 0x00, 0x1B][..]),
        (b"ltrw %bx", &[0x0F, 0x00, 0xDB][..]),
        (b"ltrl %ebx", &[0x0F, 0x00, 0xDB][..]),
        (b"ltrq %rbx", &[0x0F, 0x00, 0xDB][..]),
        (b"verr %bx", &[0x0F, 0x00, 0xE3][..]),
        (b"verr %r9w", &[0x41, 0x0F, 0x00, 0xE1][..]),
        (b"verr %ebx", &[0x0F, 0x00, 0xE3][..]),
        (b"verr %r9d", &[0x41, 0x0F, 0x00, 0xE1][..]),
        (b"verr %rbx", &[0x0F, 0x00, 0xE3][..]),
        (b"verr %r9", &[0x41, 0x0F, 0x00, 0xE1][..]),
        (b"verr (%rbx)", &[0x0F, 0x00, 0x23][..]),
        (b"verrw %bx", &[0x0F, 0x00, 0xE3][..]),
        (b"verrl %ebx", &[0x0F, 0x00, 0xE3][..]),
        (b"verrq %rbx", &[0x0F, 0x00, 0xE3][..]),
        (b"verw %bx", &[0x0F, 0x00, 0xEB][..]),
        (b"verw %bp", &[0x0F, 0x00, 0xED][..]),
        (b"verw %r9w", &[0x41, 0x0F, 0x00, 0xE9][..]),
        (b"verw %ebx", &[0x0F, 0x00, 0xEB][..]),
        (b"verw %r9d", &[0x41, 0x0F, 0x00, 0xE9][..]),
        (b"verw %rbx", &[0x0F, 0x00, 0xEB][..]),
        (b"verw %r9", &[0x41, 0x0F, 0x00, 0xE9][..]),
        (b"verw (%rbx)", &[0x0F, 0x00, 0x2B][..]),
        (b"verwl %ebx", &[0x0F, 0x00, 0xEB][..]),
        (b"verwq %rbx", &[0x0F, 0x00, 0xEB][..]),
        (b"lmsw %bx", &[0x0F, 0x01, 0xF3][..]),
        (b"lmsw %r9w", &[0x41, 0x0F, 0x01, 0xF1][..]),
        (b"lmsw (%rbx)", &[0x0F, 0x01, 0x33][..]),
        (b"lmsww %bx", &[0x0F, 0x01, 0xF3][..]),
        (b"lar %bx, %bx", &[0x66, 0x0F, 0x02, 0xDB][..]),
        (b"lar %r9w, %bx", &[0x66, 0x41, 0x0F, 0x02, 0xD9][..]),
        (b"lar %ebx, %bx", &[0x66, 0x0F, 0x02, 0xDB][..]),
        (b"lar %rbx, %bx", &[0x66, 0x0F, 0x02, 0xDB][..]),
        (b"lar %bx, %eax", &[0x0F, 0x02, 0xC3][..]),
        (b"lar %ebx, %eax", &[0x0F, 0x02, 0xC3][..]),
        (b"lar %rbx, %eax", &[0x0F, 0x02, 0xC3][..]),
        (b"lar %r9d, %eax", &[0x41, 0x0F, 0x02, 0xC1][..]),
        (b"lar %bx, %rbx", &[0x48, 0x0F, 0x02, 0xDB][..]),
        (b"lar %ebx, %rbx", &[0x48, 0x0F, 0x02, 0xDB][..]),
        (b"lar %rbx, %rbx", &[0x48, 0x0F, 0x02, 0xDB][..]),
        (b"lar %r9w, %rbx", &[0x49, 0x0F, 0x02, 0xD9][..]),
        (b"lar %r9d, %rbx", &[0x49, 0x0F, 0x02, 0xD9][..]),
        (b"lar %r9, %rbx", &[0x49, 0x0F, 0x02, 0xD9][..]),
        (b"lar (%rbx), %bx", &[0x66, 0x0F, 0x02, 0x1B][..]),
        (b"lar (%rbx), %ebx", &[0x0F, 0x02, 0x1B][..]),
        (b"lar (%rbx), %rbx", &[0x48, 0x0F, 0x02, 0x1B][..]),
        (b"lsl %bx, %bx", &[0x66, 0x0F, 0x03, 0xDB][..]),
        (b"lsl %r9w, %bx", &[0x66, 0x41, 0x0F, 0x03, 0xD9][..]),
        (b"lsl %ebx, %bx", &[0x66, 0x0F, 0x03, 0xDB][..]),
        (b"lsl %rbx, %bx", &[0x66, 0x0F, 0x03, 0xDB][..]),
        (b"lsl %bx, %eax", &[0x0F, 0x03, 0xC3][..]),
        (b"lsl %ebx, %eax", &[0x0F, 0x03, 0xC3][..]),
        (b"lsl %rbx, %eax", &[0x0F, 0x03, 0xC3][..]),
        (b"lsl %r9d, %eax", &[0x41, 0x0F, 0x03, 0xC1][..]),
        (b"lsl %bx, %rbx", &[0x48, 0x0F, 0x03, 0xDB][..]),
        (b"lsl %ebx, %rbx", &[0x48, 0x0F, 0x03, 0xDB][..]),
        (b"lsl %rbx, %rbx", &[0x48, 0x0F, 0x03, 0xDB][..]),
        (b"lsl %r9w, %rbx", &[0x49, 0x0F, 0x03, 0xD9][..]),
        (b"lsl %r9d, %rbx", &[0x49, 0x0F, 0x03, 0xD9][..]),
        (b"lsl %r9, %rbx", &[0x49, 0x0F, 0x03, 0xD9][..]),
        (b"lsl (%rbx), %bx", &[0x66, 0x0F, 0x03, 0x1B][..]),
        (b"lsl (%rbx), %ebx", &[0x0F, 0x03, 0x1B][..]),
        (b"lsl (%rbx), %rbx", &[0x48, 0x0F, 0x03, 0x1B][..]),
    ] {
        assert_eq!(
            asm_bytes(tmpl),
            want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// Rejected spellings of the same fields: a byte register is narrower
/// than the field, `lmsw` admits no wider spelling than the `r/m16` the
/// SDM gives it, and a size suffix that does not name the operand as
/// written selects no form.
#[test]
fn descriptor_field_spellings_rejected() {
    for tmpl in [
        &b"lldt %bl"[..],
        b"ltr %bl",
        b"verr %bl",
        b"verw %bl",
        b"lmsw %ebx",
        b"lmsw %rbx",
        b"sldtw %ebx",
        b"sldtl %bx",
        b"sldtq %ebx",
        b"strl %rbx",
        b"smsww %rbx",
        b"lldtl %bx",
        b"lldtw %ebx",
        b"verrw %rbx",
        b"sldtl (%rbx)",
        b"lldtq (%rbx)",
    ] {
        assert!(
            mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).is_err(),
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The descriptor-table ops address a pseudo-descriptor -- a 16-bit limit
/// followed by a base whose width is the operation size -- so the AT&T
/// size suffix names that base. Long mode has only the `m16&64` row, and
/// the other modes the `m16&16` and `m16&32` ones, whichever of the two
/// is not the mode default taking the operand-size prefix.
#[test]
fn pseudo_descriptor_spellings() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    for (mode, tmpl, want) in [
        (Bits64, &b"sgdt (%rbx)"[..], &[0x0F, 0x01, 0x03][..]),
        (Bits64, b"sgdtq (%rbx)", &[0x0F, 0x01, 0x03][..]),
        (Bits64, b"sidt (%rbx)", &[0x0F, 0x01, 0x0B][..]),
        (Bits64, b"sidtq (%rbx)", &[0x0F, 0x01, 0x0B][..]),
        (Bits64, b"lgdt (%rbx)", &[0x0F, 0x01, 0x13][..]),
        (Bits64, b"lgdtq (%rbx)", &[0x0F, 0x01, 0x13][..]),
        (Bits64, b"lidt (%rbx)", &[0x0F, 0x01, 0x1B][..]),
        (Bits64, b"lidtq (%rbx)", &[0x0F, 0x01, 0x1B][..]),
        (Bits64, b"sgdt 8(%r13)", &[0x41, 0x0F, 0x01, 0x45, 0x08][..]),
        (
            Bits64,
            b"sgdtq 8(%r13)",
            &[0x41, 0x0F, 0x01, 0x45, 0x08][..],
        ),
        (Bits64, b"lidt 8(%r13)", &[0x41, 0x0F, 0x01, 0x5D, 0x08][..]),
        (Bits32, b"sgdt (%ebx)", &[0x0F, 0x01, 0x03][..]),
        (Bits32, b"sgdtl (%ebx)", &[0x0F, 0x01, 0x03][..]),
        (Bits32, b"sgdtw (%ebx)", &[0x66, 0x0F, 0x01, 0x03][..]),
        (Bits32, b"sidt (%ebx)", &[0x0F, 0x01, 0x0B][..]),
        (Bits32, b"sidtl (%ebx)", &[0x0F, 0x01, 0x0B][..]),
        (Bits32, b"sidtw (%ebx)", &[0x66, 0x0F, 0x01, 0x0B][..]),
        (Bits32, b"lgdt (%ebx)", &[0x0F, 0x01, 0x13][..]),
        (Bits32, b"lgdtl (%ebx)", &[0x0F, 0x01, 0x13][..]),
        (Bits32, b"lgdtw (%ebx)", &[0x66, 0x0F, 0x01, 0x13][..]),
        (Bits32, b"lidt (%ebx)", &[0x0F, 0x01, 0x1B][..]),
        (Bits32, b"lidtl (%ebx)", &[0x0F, 0x01, 0x1B][..]),
        (Bits32, b"lidtw (%ebx)", &[0x66, 0x0F, 0x01, 0x1B][..]),
        (Bits32, b"sgdt 8(%ebp)", &[0x0F, 0x01, 0x45, 0x08][..]),
        (
            Bits32,
            b"sgdtw 8(%ebp)",
            &[0x66, 0x0F, 0x01, 0x45, 0x08][..],
        ),
        (Bits16, b"sgdt (%bx)", &[0x0F, 0x01, 0x07][..]),
        (Bits16, b"sgdtw (%bx)", &[0x0F, 0x01, 0x07][..]),
        (Bits16, b"sgdtl (%bx)", &[0x66, 0x0F, 0x01, 0x07][..]),
        (Bits16, b"sidt (%bx)", &[0x0F, 0x01, 0x0F][..]),
        (Bits16, b"sidtw (%bx)", &[0x0F, 0x01, 0x0F][..]),
        (Bits16, b"sidtl (%bx)", &[0x66, 0x0F, 0x01, 0x0F][..]),
        (Bits16, b"lgdt (%bx)", &[0x0F, 0x01, 0x17][..]),
        (Bits16, b"lgdtw (%bx)", &[0x0F, 0x01, 0x17][..]),
        (Bits16, b"lgdtl (%bx)", &[0x66, 0x0F, 0x01, 0x17][..]),
        (Bits16, b"lidt (%bx)", &[0x0F, 0x01, 0x1F][..]),
        (Bits16, b"lidtw (%bx)", &[0x0F, 0x01, 0x1F][..]),
        (Bits16, b"lidtl (%bx)", &[0x66, 0x0F, 0x01, 0x1F][..]),
        (Bits16, b"sgdt 8(%bp)", &[0x0F, 0x01, 0x46, 0x08][..]),
        (Bits16, b"sgdtl 8(%bp)", &[0x66, 0x0F, 0x01, 0x46, 0x08][..]),
    ] {
        assert_eq!(
            mode_asm_bytes(mode, tmpl).unwrap(),
            want,
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// Size suffixes naming a pseudo-descriptor base the mode has no row for.
/// Long mode has no `m16&16` or `m16&32` row and the other modes no
/// `m16&64` one, so all of these are rejected.
#[test]
fn pseudo_descriptor_spellings_rejected() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    for (mode, tmpl) in [
        (Bits64, &b"sgdtw (%rbx)"[..]),
        (Bits64, b"sgdtl (%rbx)"),
        (Bits64, b"sidtw (%rbx)"),
        (Bits64, b"sidtl (%rbx)"),
        (Bits64, b"lgdtw (%rbx)"),
        (Bits64, b"lgdtl (%rbx)"),
        (Bits64, b"lidtw (%rbx)"),
        (Bits64, b"lidtl (%rbx)"),
        (Bits64, b"sgdtl 8(%r13)"),
        (Bits64, b"sgdtb (%rbx)"),
        (Bits32, b"sgdtq (%ebx)"),
        (Bits32, b"sidtq (%ebx)"),
        (Bits32, b"lgdtq (%ebx)"),
        (Bits32, b"lidtq (%ebx)"),
        (Bits32, b"sgdtb (%ebx)"),
        (Bits16, b"sgdtq (%bx)"),
        (Bits16, b"sidtq (%bx)"),
        (Bits16, b"lgdtq (%bx)"),
        (Bits16, b"lidtq (%bx)"),
        (Bits16, b"sgdtb (%bx)"),
    ] {
        assert!(
            mode_asm_bytes(mode, tmpl).is_err(),
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The segment-register moves over every segment register, every general
/// register width and both memory shapes. `8C` stores a selector, `8E`
/// loads one; the 16-bit register spelling takes the operand-size prefix
/// on the store alone, and the 64-bit one the REX.W row the SDM gives
/// both (`REX.W + 8C /r`, `REX.W + 8E /r`). A memory operand is `m16` in
/// either row and takes neither prefix.
///
/// An AT&T size suffix names the operand as written: a register's own
/// width, or the 16 bits both rows give the memory form.
///
/// A 64-bit spelling takes the REX.W row the SDM gives it, as in the
/// `0F 00` / `0F 02` / `0F 03` descriptor-field group whose 64-bit rows
/// `descriptor_field_spellings` pins. The encoding without REX.W moves the
/// same 16 bits and zero-fills the rest of the destination.
#[test]
fn segment_register_move_spellings() {
    for (tmpl, want) in [
        (&b"mov %ds, %ax"[..], &[0x66, 0x8C, 0xD8][..]),
        (b"movw %ds, %ax", &[0x66, 0x8C, 0xD8][..]),
        (b"mov %ds, %eax", &[0x8C, 0xD8][..]),
        (b"movl %ds, %eax", &[0x8C, 0xD8][..]),
        (b"mov %ds, %rax", &[0x48, 0x8C, 0xD8][..]),
        (b"movq %ds, %rax", &[0x48, 0x8C, 0xD8][..]),
        (b"mov %ds, %r9w", &[0x66, 0x41, 0x8C, 0xD9][..]),
        (b"movw %ds, %r9w", &[0x66, 0x41, 0x8C, 0xD9][..]),
        (b"mov %ds, %r9d", &[0x41, 0x8C, 0xD9][..]),
        (b"movl %ds, %r9d", &[0x41, 0x8C, 0xD9][..]),
        (b"mov %ds, %r9", &[0x49, 0x8C, 0xD9][..]),
        (b"movq %ds, %r9", &[0x49, 0x8C, 0xD9][..]),
        (b"mov %ds, (%rax)", &[0x8C, 0x18][..]),
        (b"movw %ds, (%rax)", &[0x8C, 0x18][..]),
        (b"mov %ds, 8(%r13)", &[0x41, 0x8C, 0x5D, 0x08][..]),
        (b"movw %ds, 8(%r13)", &[0x41, 0x8C, 0x5D, 0x08][..]),
        (b"mov %ax, %ds", &[0x8E, 0xD8][..]),
        (b"movw %ax, %ds", &[0x8E, 0xD8][..]),
        (b"mov %eax, %ds", &[0x8E, 0xD8][..]),
        (b"movl %eax, %ds", &[0x8E, 0xD8][..]),
        (b"mov %rax, %ds", &[0x48, 0x8E, 0xD8][..]),
        (b"movq %rax, %ds", &[0x48, 0x8E, 0xD8][..]),
        (b"mov %r9w, %ds", &[0x41, 0x8E, 0xD9][..]),
        (b"movw %r9w, %ds", &[0x41, 0x8E, 0xD9][..]),
        (b"mov %r9d, %ds", &[0x41, 0x8E, 0xD9][..]),
        (b"movl %r9d, %ds", &[0x41, 0x8E, 0xD9][..]),
        (b"mov %r9, %ds", &[0x49, 0x8E, 0xD9][..]),
        (b"movq %r9, %ds", &[0x49, 0x8E, 0xD9][..]),
        (b"mov (%rax), %ds", &[0x8E, 0x18][..]),
        (b"movw (%rax), %ds", &[0x8E, 0x18][..]),
        (b"mov 8(%r13), %ds", &[0x41, 0x8E, 0x5D, 0x08][..]),
        (b"movw 8(%r13), %ds", &[0x41, 0x8E, 0x5D, 0x08][..]),
        // The reg field is the architectural Sreg code, across the six.
        (b"mov %es, %rax", &[0x48, 0x8C, 0xC0][..]),
        (b"mov %cs, %rax", &[0x48, 0x8C, 0xC8][..]),
        (b"mov %ss, %rax", &[0x48, 0x8C, 0xD0][..]),
        (b"mov %fs, %rax", &[0x48, 0x8C, 0xE0][..]),
        (b"mov %gs, %rax", &[0x48, 0x8C, 0xE8][..]),
        (b"mov %es, %r9", &[0x49, 0x8C, 0xC1][..]),
        (b"mov %cs, %r9", &[0x49, 0x8C, 0xC9][..]),
        (b"mov %ss, %r9", &[0x49, 0x8C, 0xD1][..]),
        (b"mov %fs, %r9", &[0x49, 0x8C, 0xE1][..]),
        (b"mov %gs, %r9", &[0x49, 0x8C, 0xE9][..]),
        (b"mov %rax, %es", &[0x48, 0x8E, 0xC0][..]),
        (b"mov %rax, %cs", &[0x48, 0x8E, 0xC8][..]),
        (b"mov %rax, %ss", &[0x48, 0x8E, 0xD0][..]),
        (b"mov %rax, %fs", &[0x48, 0x8E, 0xE0][..]),
        (b"mov %rax, %gs", &[0x48, 0x8E, 0xE8][..]),
        (b"mov %r9, %es", &[0x49, 0x8E, 0xC1][..]),
        (b"mov %r9, %gs", &[0x49, 0x8E, 0xE9][..]),
        (b"mov %es, (%rax)", &[0x8C, 0x00][..]),
        (b"mov %gs, (%rax)", &[0x8C, 0x28][..]),
        (b"mov (%rax), %es", &[0x8E, 0x00][..]),
        (b"mov (%rax), %gs", &[0x8E, 0x28][..]),
    ] {
        assert_eq!(
            asm_bytes(tmpl),
            want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// Segment-move spellings with no row: a byte register, which neither
/// `r16/r32/r64/m16` nor `r/m16` covers, and a size suffix that does not
/// name the operand as written. Every one of these is rejected.
///
/// clang differs on four of them -- `movl %ax, %ds`, `movw %eax, %ds`,
/// `movl %r9w, %ds` and `movw %r9d, %ds` -- which it takes as `8E` reading
/// 16 bits whatever the suffix says. The SDM spells that source `r/m16`,
/// so a `movl` names an operand the row has not, and the suffix rule here
/// is the one `descriptor_field_spellings_rejected` already applies to the
/// neighboring 16-bit fields.
#[test]
fn segment_register_move_spellings_rejected() {
    for tmpl in [
        &b"mov %ds, %al"[..],
        b"movb %ds, %al",
        b"movw %ds, %al",
        b"movl %ds, %al",
        b"movq %ds, %al",
        b"mov %ds, %r9b",
        b"movb %ds, %ax",
        b"movl %ds, %ax",
        b"movq %ds, %ax",
        b"movb %ds, %eax",
        b"movw %ds, %eax",
        b"movq %ds, %eax",
        b"movb %ds, %rax",
        b"movw %ds, %rax",
        b"movl %ds, %rax",
        b"movb %ds, %r9w",
        b"movl %ds, %r9w",
        b"movq %ds, %r9w",
        b"movw %ds, %r9d",
        b"movq %ds, %r9d",
        b"movw %ds, %r9",
        b"movb %ds, (%rax)",
        b"movl %ds, (%rax)",
        b"movq %ds, (%rax)",
        b"movl %ds, 8(%r13)",
        b"mov %al, %ds",
        b"movb %al, %ds",
        b"movw %al, %ds",
        b"movl %al, %ds",
        b"movq %al, %ds",
        b"mov %r9b, %ds",
        b"movb %ax, %ds",
        b"movl %ax, %ds",
        b"movq %ax, %ds",
        b"movb %eax, %ds",
        b"movw %eax, %ds",
        b"movq %eax, %ds",
        b"movb %rax, %ds",
        b"movw %rax, %ds",
        b"movl %rax, %ds",
        b"movb %r9w, %ds",
        b"movl %r9w, %ds",
        b"movq %r9w, %ds",
        b"movw %r9d, %ds",
        b"movq %r9d, %ds",
        b"movw %r9, %ds",
        b"movb (%rax), %ds",
        b"movl (%rax), %ds",
        b"movq (%rax), %ds",
        b"movl 8(%r13), %ds",
    ] {
        assert!(
            mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).is_err(),
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The control / debug register moves: `0F 20` / `0F 21` read one into a
/// general register, `0F 22` / `0F 23` write one from it, the special
/// register in ModRM.reg with REX.R reaching `cr8`. The row is `r64` in
/// 64-bit mode and `r32` in the other two, and its width is the row's
/// rather than the mode's, so the 64-bit rows carry no REX.W and
/// `.code16` no `66`. An AT&T size suffix names that width.
#[test]
fn control_debug_register_move_spellings() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    for (mode, tmpl, want) in [
        (Bits64, &b"mov %cr0, %rax"[..], &[0x0F, 0x20, 0xC0][..]),
        (Bits64, b"movq %cr0, %rax", &[0x0F, 0x20, 0xC0][..]),
        (Bits64, b"mov %rax, %cr0", &[0x0F, 0x22, 0xC0][..]),
        (Bits64, b"movq %rax, %cr0", &[0x0F, 0x22, 0xC0][..]),
        (Bits64, b"mov %cr3, %rbx", &[0x0F, 0x20, 0xDB][..]),
        (Bits64, b"mov %cr4, %r9", &[0x41, 0x0F, 0x20, 0xE1][..]),
        (Bits64, b"mov %cr8, %rax", &[0x44, 0x0F, 0x20, 0xC0][..]),
        (Bits64, b"mov %rax, %cr8", &[0x44, 0x0F, 0x22, 0xC0][..]),
        (Bits64, b"mov %dr0, %rax", &[0x0F, 0x21, 0xC0][..]),
        (Bits64, b"movq %dr7, %rax", &[0x0F, 0x21, 0xF8][..]),
        (Bits64, b"mov %rax, %dr7", &[0x0F, 0x23, 0xF8][..]),
        (Bits64, b"movq %r9, %dr0", &[0x41, 0x0F, 0x23, 0xC1][..]),
        (Bits32, b"mov %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
        (Bits32, b"movl %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
        (Bits32, b"mov %eax, %cr0", &[0x0F, 0x22, 0xC0][..]),
        (Bits32, b"movl %eax, %cr0", &[0x0F, 0x22, 0xC0][..]),
        (Bits32, b"movl %cr4, %ebx", &[0x0F, 0x20, 0xE3][..]),
        (Bits32, b"movl %dr7, %eax", &[0x0F, 0x21, 0xF8][..]),
        (Bits32, b"movl %eax, %dr0", &[0x0F, 0x23, 0xC0][..]),
        // The row is `r32` outside 64-bit mode whatever the mode's own
        // default operand size, so no `66` in `.code16` either.
        (Bits16, b"mov %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
        (Bits16, b"movl %cr0, %eax", &[0x0F, 0x20, 0xC0][..]),
        (Bits16, b"movl %eax, %cr0", &[0x0F, 0x22, 0xC0][..]),
        (Bits16, b"movl %dr7, %eax", &[0x0F, 0x21, 0xF8][..]),
    ] {
        assert_eq!(
            mode_asm_bytes(mode, tmpl).unwrap(),
            want,
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// Control / debug move spellings with no row: a register of any width
/// but the mode's, a size suffix that does not name it, and a memory
/// operand, which neither `0F 20`-`0F 23` row has.
#[test]
fn control_debug_register_move_spellings_rejected() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    for (mode, tmpl) in [
        (Bits64, &b"mov %cr0, %al"[..]),
        (Bits64, b"mov %cr0, %ax"),
        (Bits64, b"mov %cr0, %eax"),
        (Bits64, b"mov %cr0, %r9b"),
        (Bits64, b"mov %cr0, %r9d"),
        (Bits64, b"mov %al, %cr0"),
        (Bits64, b"mov %eax, %cr0"),
        (Bits64, b"mov %dr7, %eax"),
        (Bits64, b"mov %eax, %dr7"),
        (Bits64, b"movb %al, %cr0"),
        (Bits64, b"movb %cr0, %rax"),
        (Bits64, b"movw %cr0, %rax"),
        (Bits64, b"movl %cr0, %rax"),
        (Bits64, b"movl %rax, %cr0"),
        (Bits64, b"movl %dr7, %rax"),
        (Bits64, b"mov %cr0, (%rax)"),
        (Bits64, b"mov (%rax), %cr0"),
        (Bits64, b"movq %dr0, (%rax)"),
        (Bits32, b"mov %cr0, %al"),
        (Bits32, b"mov %cr0, %ax"),
        (Bits32, b"mov %ax, %cr0"),
        (Bits32, b"movb %cr0, %eax"),
        (Bits32, b"movw %cr0, %eax"),
        (Bits32, b"movq %cr0, %eax"),
        (Bits32, b"movq %eax, %cr0"),
        (Bits32, b"movw %dr7, %eax"),
        (Bits32, b"mov %cr0, (%eax)"),
        (Bits16, b"mov %cr0, %al"),
        (Bits16, b"mov %cr0, %ax"),
        (Bits16, b"mov %ax, %cr0"),
        (Bits16, b"movw %cr0, %eax"),
        (Bits16, b"movq %cr0, %eax"),
        (Bits16, b"movw %eax, %cr0"),
        (Bits16, b"mov %cr0, (%bx)"),
    ] {
        assert!(
            mode_asm_bytes(mode, tmpl).is_err(),
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The accumulator self-exchanges: the 64-bit one is the one-byte `nop`
/// both assemblers emit, the 16-bit one keeps its operand-size prefix,
/// and the 32-bit one takes the 87 form, which zero-extends.
#[test]
fn accumulator_self_exchange_forms() {
    assert_eq!(asm_bytes(b"xchg %rax, %rax"), [0x90]);
    assert_eq!(asm_bytes(b"xchg %ax, %ax"), [0x66, 0x90]);
    assert_eq!(asm_bytes(b"xchg %eax, %eax"), [0x87, 0xC0]);
    assert_eq!(asm_bytes(b"xchg %rax, %r8"), [0x49, 0x90]);
    assert_eq!(asm_bytes(b"xchg %rbx, %rax"), [0x48, 0x93]);
}

/// System / SSE-control / invalidation memory forms on the 0F and 0F38
/// maps. Byte-verified against clang.
#[test]
fn system_memory_extension_forms() {
    // 128-bit compare-and-exchange (REX.W 0F C7 /1), bare and lock-prefixed.
    assert_eq!(asm_bytes(b"cmpxchg16b (%rax)"), [0x48, 0x0F, 0xC7, 0x08]);
    assert_eq!(
        asm_bytes(b"cmpxchg16b (%r12)"),
        [0x49, 0x0F, 0xC7, 0x0C, 0x24]
    );
    assert_eq!(
        asm_bytes(b"cmpxchg16b 8(%rbx)"),
        [0x48, 0x0F, 0xC7, 0x4B, 0x08]
    );
    assert_eq!(
        asm_bytes(b"lock; cmpxchg16b (%rax)"),
        [0xF0, 0x48, 0x0F, 0xC7, 0x08]
    );
    // SSE control/status register load / store (0F AE /2, /3).
    assert_eq!(asm_bytes(b"ldmxcsr (%rax)"), [0x0F, 0xAE, 0x10]);
    assert_eq!(asm_bytes(b"ldmxcsr (%r13)"), [0x41, 0x0F, 0xAE, 0x55, 0x00]);
    assert_eq!(asm_bytes(b"stmxcsr (%rax)"), [0x0F, 0xAE, 0x18]);
    assert_eq!(asm_bytes(b"pause"), [0xF3, 0x90]);
    assert_eq!(asm_bytes(b"wrpkru"), [0x0F, 0x01, 0xEF]);
    // `int $3` is the one-byte breakpoint.
    assert_eq!(asm_bytes(b"int $3"), [0xCC]);
    assert_eq!(asm_bytes(b"int $0x80"), [0xCD, 0x80]);
    assert_eq!(
        asm_bytes(b"stmxcsr 128(%rdx)"),
        [0x0F, 0xAE, 0x9A, 0x80, 0x00, 0x00, 0x00]
    );
    // PCID / VPID invalidation reading a 128-bit descriptor (66 0F 38 82 /
    // 81 /r): the register in ModR/M.reg, the descriptor the r/m.
    assert_eq!(
        asm_bytes(b"invpcid (%rax), %rbx"),
        [0x66, 0x0F, 0x38, 0x82, 0x18]
    );
    assert_eq!(
        asm_bytes(b"invpcid (%r10), %r11"),
        [0x66, 0x45, 0x0F, 0x38, 0x82, 0x1A]
    );
    assert_eq!(
        asm_bytes(b"invpcid 16(%rbp), %rsi"),
        [0x66, 0x0F, 0x38, 0x82, 0x75, 0x10]
    );
    assert_eq!(
        asm_bytes(b"invvpid (%rax), %rbx"),
        [0x66, 0x0F, 0x38, 0x81, 0x18]
    );
    assert_eq!(
        asm_bytes(b"invvpid (%r10), %r11"),
        [0x66, 0x45, 0x0F, 0x38, 0x81, 0x1A]
    );
}

/// Segment-register push / pop. Only FS/GS have a 64-bit-mode encoding
/// (0F A0 / A1, 0F A8 / A9); a `w` suffix adds the 0x66 operand-size
/// prefix. Byte-verified against clang. The ES/CS/SS/DS forms are invalid
/// in 64-bit mode, so the assembler rejects them and so does this.
#[test]
fn segment_register_push_pop() {
    assert_eq!(asm_bytes(b"push %fs"), [0x0F, 0xA0]);
    assert_eq!(asm_bytes(b"pop %fs"), [0x0F, 0xA1]);
    assert_eq!(asm_bytes(b"push %gs"), [0x0F, 0xA8]);
    assert_eq!(asm_bytes(b"pop %gs"), [0x0F, 0xA9]);
    assert_eq!(asm_bytes(b"pushw %fs"), [0x66, 0x0F, 0xA0]);
    assert_eq!(asm_bytes(b"popw %fs"), [0x66, 0x0F, 0xA1]);
    assert_eq!(asm_bytes(b"pushw %gs"), [0x66, 0x0F, 0xA8]);
    assert_eq!(asm_bytes(b"popw %gs"), [0x66, 0x0F, 0xA9]);
    // A `q` suffix is the 64-bit default: no operand-size prefix.
    assert_eq!(asm_bytes(b"pushq %fs"), [0x0F, 0xA0]);
    // ES(0) / CS(1) / SS(2) / DS(3) have no 64-bit push / pop encoding.
    let rejects = |tok: &str, sreg: u8| {
        let (m, sfx) = split_mnemonic(tok).unwrap();
        let mut c = Vec::new();
        encode(
            &mut c,
            8,
            m,
            sfx,
            &[Concrete::Reg {
                reg: SEG_BASE + sreg,
                size: AsmRegSize::Word,
            }],
        )
        .is_err()
    };
    assert!(rejects("pushw", 0));
    assert!(rejects("popw", 3));
    assert!(rejects("push", 2));
    assert!(rejects("pop", 1));
}

/// A string primitive names its own size, so a further AT&T suffix does
/// not apply: `movsbl` is a sign-extending move rather than `movsb`
/// widened to long.
#[test]
fn string_primitive_takes_no_further_suffix() {
    assert!(matches!(
        split_mnemonic("movsb"),
        Some((Mnemonic::StringOp { .. }, None))
    ));
    assert!(matches!(
        split_mnemonic("movsbl"),
        Some((Mnemonic::ExtMov { name: "movsx", .. }, _))
    ));
    assert!(matches!(
        split_mnemonic("movswl"),
        Some((Mnemonic::ExtMov { name: "movsx", .. }, _))
    ));
}

/// The FDIV-bug probe's x87 sequence.
#[test]
fn x87_fdiv_bug_probe_forms() {
    assert_eq!(asm_bytes(b"fmull (%%rax)"), [0xDC, 0x08]);
    assert_eq!(asm_bytes(b"fistpl (%%rax)"), [0xDB, 0x18]);
    assert_eq!(asm_bytes(b"fistpl 4(%%rbx)"), [0xDB, 0x5B, 0x04]);
    assert_eq!(asm_bytes(b"fsubp %%st,%%st(1)"), [0xDE, 0xE1]);
    assert_eq!(asm_bytes(b"fsubp"), [0xDE, 0xE1]);
    assert_eq!(asm_bytes(b"fildl (%%rax)"), [0xDB, 0x00]);
    assert_eq!(asm_bytes(b"emms"), [0x0F, 0x77]);
}

/// AT&T extending moves.
#[test]
fn extending_move_forms() {
    assert_eq!(
        asm_bytes(b"movzbl (%%rdi,%%rax), %%ecx"),
        [0x0F, 0xB6, 0x0C, 0x07]
    );
    assert_eq!(asm_bytes(b"movzbl (%%rdi), %%eax"), [0x0F, 0xB6, 0x07]);
    assert_eq!(asm_bytes(b"movsbl %%al, %%edx"), [0x0F, 0xBE, 0xD0]);
    assert_eq!(
        asm_bytes(b"movzwl 2(%%rsi), %%eax"),
        [0x0F, 0xB7, 0x46, 0x02]
    );
    assert_eq!(asm_bytes(b"movslq %%ecx, %%rax"), [0x48, 0x63, 0xC1]);
    assert_eq!(asm_bytes(b"movzbq %%dl, %%r9"), [0x4C, 0x0F, 0xB6, 0xCA]);
    assert_eq!(asm_bytes(b"movswq %%ax, %%rbx"), [0x48, 0x0F, 0xBF, 0xD8]);
}

/// The template shapes the sweep reported, end to end.
#[test]
fn reported_template_shapes() {
    assert_eq!(asm_bytes(b"repe; cmpsb"), [0xF3, 0xA6]);
    assert_eq!(
        asm_bytes(b"fninit ; fnstsw (%rax) ; fnstcw (%rbx)"),
        [0xDB, 0xE3, 0xDD, 0x38, 0xD9, 0x3B]
    );
    assert_eq!(asm_bytes(b"stosw \n\t rep;stosl"), [0x66, 0xAB, 0xF3, 0xAB]);
}

#[test]
fn skip_directive_carries_count_and_fill() {
    // `.skip count, fill` parses to a `Skip` mnemonic; the count expression
    // is kept verbatim (its labels resolve at emit time) and the fill byte
    // is separated out. A missing fill defaults to zero.
    let insns =
        parse_template(b".skip -(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b)),0x90")
            .unwrap();
    assert_eq!(insns.len(), 1);
    assert!(matches!(insns[0].mnemonic, Mnemonic::Skip));
    assert_eq!(insns[0].bytes, [0x90]);
    assert_eq!(
        insns[0].sym_exprs,
        ["-(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b))"]
    );
    let plain = parse_template(b".skip 8").unwrap();
    assert!(matches!(plain[0].mnemonic, Mnemonic::Skip));
    assert_eq!(plain[0].bytes, [0]);
    assert_eq!(plain[0].sym_exprs, ["8"]);
}
