//! compiler-rt's x87 extended (XF) routines that gcc emits as a few x87
//! instructions, expanded in place of a direct call: the arguments are where
//! the call leaves them, an 80-bit one in the outgoing area from `0(%rsp)`,
//! the result where the routine returns it, and no register a call
//! preserves changes. The precision control is the psABI's 64 bits.

/// An instruction's text and encoding; a label has no bytes.
pub(crate) type Insn = (&'static str, &'static [u8]);

/// The instructions, in pieces, standing for a direct call of `name`.
pub(crate) fn body(name: &str) -> Option<&'static [&'static [Insn]]> {
    ROUTINES.iter().find(|r| r.0 == name).map(|r| r.1)
}

const A: Insn = ("fldt (%rsp)", &[0xdb, 0x2c, 0x24]);
const B: Insn = ("fldt 0x10(%rsp)", &[0xdb, 0x6c, 0x24, 0x10]);
const POP: Insn = ("fstp %st(0)", &[0xdd, 0xd8]);
const POP1: Insn = ("fstp %st(1)", &[0xdd, 0xd9]);
const SUB_RSP: Insn = ("subq $0x8, %rsp", &[0x48, 0x83, 0xec, 0x08]);
const ADD_RSP: Insn = ("addq $0x8, %rsp", &[0x48, 0x83, 0xc4, 0x08]);
const PUSH_RDI: Insn = ("pushq %rdi", &[0x57]);
const POP_RDI: Insn = ("popq %rdi", &[0x5f]);
const LOAD_DI: Insn = ("fildll (%rsp)", &[0xdf, 0x2c, 0x24]);

/// `st(0)` truncated to the 64-bit integer in `rax` under a control word
/// rounding toward zero.
const TRUNCATE: &[Insn] = &[
    ("fnstcw (%rsp)", &[0xd9, 0x3c, 0x24]),
    ("movzwl (%rsp), %eax", &[0x0f, 0xb7, 0x04, 0x24]),
    ("orl $0xc00, %eax", &[0x0d, 0x00, 0x0c, 0x00, 0x00]),
    ("movw %ax, 0x2(%rsp)", &[0x66, 0x89, 0x44, 0x24, 0x02]),
    ("fldcw 0x2(%rsp)", &[0xd9, 0x6c, 0x24, 0x02]),
    ("fistpll 0x8(%rsp)", &[0xdf, 0x7c, 0x24, 0x08]),
    ("fldcw (%rsp)", &[0xd9, 0x2c, 0x24]),
    ("movq 0x8(%rsp), %rax", &[0x48, 0x8b, 0x44, 0x24, 0x08]),
];

/// libgcc's -1, 0 or 1 from comparing `st(0)` with `st(1)`, or `unordered`.
const fn relation(unordered: Insn) -> [Insn; 7] {
    [
        unordered,
        ("jp 1f", &[0x7a, 0x0a]),
        ("seta %al", &[0x0f, 0x97, 0xc0]),
        ("sbbl %ecx, %ecx", &[0x19, 0xc9]),
        ("movzbl %al, %eax", &[0x0f, 0xb6, 0xc0]),
        ("orl %ecx, %eax", &[0x09, 0xc8]),
        ("1:", &[]),
    ]
}
const ONE: [Insn; 7] = relation(("movl $0x1, %eax", &[0xb8, 0x01, 0x00, 0x00, 0x00]));
const MINUS_ONE: [Insn; 7] = relation(("movl $-0x1, %eax", &[0xb8, 0xff, 0xff, 0xff, 0xff]));

/// The quiet comparison of equality and the signaling one of a relation.
const QUIET: &[Insn] = &[B, A, ("fucompi %st(1), %st", &[0xdf, 0xe9]), POP];
const SIGNALING: &[Insn] = &[B, A, ("fcompi %st(1), %st", &[0xdf, 0xf1]), POP];

const ADD: &[&[Insn]] = &[&[A, B, ("faddp %st, %st(1)", &[0xde, 0xc1])]];
const MUL: &[&[Insn]] = &[&[A, B, ("fmulp %st, %st(1)", &[0xde, 0xc9])]];
const SUB: &[&[Insn]] = &[&[B, A, ("fsub %st(1), %st", &[0xd8, 0xe1]), POP1]];
const DIV: &[&[Insn]] = &[&[B, A, ("fdiv %st(1), %st", &[0xd8, 0xf1]), POP1]];
const EQUAL: &[&[Insn]] = &[QUIET, &ONE];
const LESS: &[&[Insn]] = &[SIGNALING, &ONE];
const GREATER: &[&[Insn]] = &[SIGNALING, &MINUS_ONE];
const UNORDERED: &[&[Insn]] = &[
    QUIET,
    &[
        ("setp %al", &[0x0f, 0x9a, 0xc0]),
        ("movzbl %al, %eax", &[0x0f, 0xb6, 0xc0]),
    ],
];
const FROM_SF: &[&[Insn]] = &[&[
    SUB_RSP,
    ("movss %xmm0, (%rsp)", &[0xf3, 0x0f, 0x11, 0x04, 0x24]),
    ("flds (%rsp)", &[0xd9, 0x04, 0x24]),
    ADD_RSP,
]];
const FROM_DF: &[&[Insn]] = &[&[
    SUB_RSP,
    ("movsd %xmm0, (%rsp)", &[0xf2, 0x0f, 0x11, 0x04, 0x24]),
    ("fldl (%rsp)", &[0xdd, 0x04, 0x24]),
    ADD_RSP,
]];
const TO_SF: &[&[Insn]] = &[&[
    A,
    ("fstps (%rsp)", &[0xd9, 0x1c, 0x24]),
    ("movss (%rsp), %xmm0", &[0xf3, 0x0f, 0x10, 0x04, 0x24]),
]];
const TO_DF: &[&[Insn]] = &[&[
    A,
    ("fstpl (%rsp)", &[0xdd, 0x1c, 0x24]),
    ("movsd (%rsp), %xmm0", &[0xf2, 0x0f, 0x10, 0x04, 0x24]),
]];
const FROM_DI: &[&[Insn]] = &[&[PUSH_RDI, LOAD_DI, POP_RDI]];
/// 2^64 is added where bit 63 made the operand negative.
const FROM_UNDI: &[&[Insn]] = &[&[
    PUSH_RDI,
    LOAD_DI,
    ("testq %rdi, %rdi", &[0x48, 0x85, 0xff]),
    ("jns 1f", &[0x79, 0x0a]),
    (
        "movl $0x5f800000, (%rsp)",
        &[0xc7, 0x04, 0x24, 0x00, 0x00, 0x80, 0x5f],
    ),
    ("fadds (%rsp)", &[0xd8, 0x04, 0x24]),
    ("1:", &[]),
    POP_RDI,
]];
const TO_DI: &[&[Insn]] = &[&[A], TRUNCATE];
/// An operand of 2^63 or more converts less 2^63, and bit 63 adds it.
const TO_UNDI: &[&[Insn]] = &[
    &[
        A,
        (
            "movl $0x5f000000, 0x8(%rsp)",
            &[0xc7, 0x44, 0x24, 0x08, 0x00, 0x00, 0x00, 0x5f],
        ),
        ("flds 0x8(%rsp)", &[0xd9, 0x44, 0x24, 0x08]),
        ("fucompi %st(1), %st", &[0xdf, 0xe9]),
        ("movl $0x0, %ecx", &[0xb9, 0x00, 0x00, 0x00, 0x00]),
        ("ja 1f", &[0x77, 0x09]),
        ("fsubs 0x8(%rsp)", &[0xd8, 0x64, 0x24, 0x08]),
        ("movl $0x1, %ecx", &[0xb9, 0x01, 0x00, 0x00, 0x00]),
        ("1:", &[]),
    ],
    TRUNCATE,
    &[
        ("shlq $0x3f, %rcx", &[0x48, 0xc1, 0xe1, 0x3f]),
        ("xorq %rcx, %rax", &[0x48, 0x31, 0xc8]),
    ],
];

const ROUTINES: &[(&str, &[&[Insn]])] = &[
    ("__addxf3", ADD),
    ("__subxf3", SUB),
    ("__mulxf3", MUL),
    ("__divxf3", DIV),
    ("__eqxf2", EQUAL),
    ("__nexf2", EQUAL),
    ("__ltxf2", LESS),
    ("__lexf2", LESS),
    ("__gtxf2", GREATER),
    ("__gexf2", GREATER),
    ("__unordxf2", UNORDERED),
    ("__extendsfxf2", FROM_SF),
    ("__extenddfxf2", FROM_DF),
    ("__truncxfsf2", TO_SF),
    ("__truncxfdf2", TO_DF),
    ("__floatdixf", FROM_DI),
    ("__floatundixf", FROM_UNDI),
    ("__fixxfdi", TO_DI),
    ("__fixunsxfdi", TO_UNDI),
];

#[cfg(test)]
pub(crate) fn all() -> impl Iterator<Item = (&'static str, &'static [&'static [Insn]])> {
    ROUTINES.iter().copied()
}
