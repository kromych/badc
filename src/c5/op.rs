/// Compiler-builtin intrinsic discriminant. Each lowering target
/// dispatches on this value to emit the per-arch sequence.
/// Keep the discriminants stable -- the `.o` SSA-body wire
/// format serializes `Inst::Intrinsic { kind, .. }` verbatim, so
/// an archive built with an older c5 would mis-decode the
/// operand if these reshuffle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub enum Intrinsic {
    /// `alloca(n)` / `__builtin_alloca(n)` -- bumps the caller's
    /// native stack pointer down by `n` (rounded up to the
    /// platform's stack-alignment, typically 16) and returns
    /// the new SP as a `void *`. The memory is reclaimed when
    /// the caller's function returns. The VM runs this through
    /// a per-call-frame leak list -- malloc + remember to free
    /// at the matching `Terminator::Return` -- because the VM
    /// doesn't have a real native stack to bump.
    Alloca = 1,
    /// `__c5_aarch64_setjmp(env)` -- AArch64 setjmp implemented
    /// as an inline expansion at the call site. Saves x19-x28,
    /// x29, the address of the instruction after the expansion
    /// (used as the longjmp return target), SP, and d8-d15 into
    /// `env`. Returns 0 on the initial call; on a matching
    /// longjmp the saved return address is branched back to with
    /// the caller-supplied value in x19. AArch64 lowering only; it
    /// replaces msvcrt's pair in a Windows AArch64 image run in-process,
    /// which no function table describes to the unwinder msvcrt's
    /// `longjmp` needs.
    SetjmpAArch64 = 2,
    /// `__c5_aarch64_longjmp(env, val)` -- partner to
    /// `SetjmpAArch64`. Args reach this op as (env on the c5
    /// eval stack, val in x19); the expansion restores the
    /// callee-saved registers + SP from `env`, sets x19 to
    /// `val != 0 ? val : 1`, and branches to the saved return
    /// address. Does not return to its own caller.
    LongjmpAArch64 = 3,
    /// `__builtin_va_start(ap, last)`. Args reach the op as
    /// (`&ap` on the c5 eval stack, `&last` in accumulator).
    /// The expansion initializes `*ap` to point at the variadic
    /// region for the enclosing function. On AAPCS64 / SysV with
    /// the host variadic ABI this fills a struct (`__gr_top`,
    /// `__vr_top`, `__gr_offs`, `__vr_offs`, `__stack`); on
    /// Win64 / Win-arm64 it stores a single cursor pointer.
    /// Codegen consults the current function's variadic-save-area
    /// frame layout to compute the initial values.
    VaStart = 4,
    /// `__builtin_va_arg(ap, type)`: `&ap` on the c5 eval stack, the packed
    /// [`VaArgDesc`] of `type` in the accumulator. The expansion advances
    /// `*ap` per the host's variadic protocol and returns the value.
    VaArg = 5,
    /// `__builtin_va_end(ap)` -- terminates a `va_list`. A no-op
    /// on every supported host ABI but kept as an intrinsic so
    /// future hosts (real-mode / segmented / capability) can
    /// hook in.
    VaEnd = 6,
    /// `__builtin_va_copy(dst, src)` -- struct copy of one
    /// `va_list` to another. On AAPCS64 / SysV that's a 24-byte
    /// memcpy; on Win64 / Win-arm64 it's a pointer assignment.
    /// Codegen picks the right size from the target's `va_list`
    /// layout.
    VaCopy = 7,
    /// `fma(x, y, z)` -- C99 7.12.13.1, `x*y + z` rounded once. The
    /// call-site lowering produces `Inst::Fma` directly rather than an
    /// `Inst::Intrinsic`, so the three operands reach codegen as a
    /// single fused node. Double precision.
    Fma = 8,
    /// `fmaf(x, y, z)` -- the single-precision partner of [`Fma`](Self::Fma); the
    /// operands and result are `float`.
    Fmaf = 9,
    /// `__builtin_trap()` -- execute an architecture trap instruction
    /// (`ud2` on x86_64, `brk #0` on AArch64) that raises an illegal-
    /// instruction / breakpoint exception. Takes no argument, produces
    /// no value, and does not return to its caller. The VM aborts the
    /// process.
    Trap = 10,
    /// `sqrt(x)` / `sqrtf(x)` -- C99 7.12.7.5, the correctly-rounded
    /// square root. Lowered to `Inst::FUnary { op: Sqrt }` so it emits
    /// the hardware instruction (`fsqrt` / `sqrtsd` / `sqrtss`) rather
    /// than a library call. `Sqrt` is double, `Sqrtf` single precision.
    Sqrt = 11,
    Sqrtf = 12,
    /// `fabs(x)` / `fabsf(x)` -- C99 7.12.7.2, absolute value. Lowered to
    /// `Inst::FUnary { op: Abs }`, which clears the IEEE 754 sign bit.
    Fabs = 13,
    Fabsf = 14,
    /// `floor` / `ceil` / `trunc` and their single-precision partners --
    /// C99 7.12.9.2 / 7.12.9.1 / 7.12.9.8. Each lowers to one rounding
    /// instruction (x86-64 ROUNDSD/ROUNDSS with the rounding-mode
    /// immediate, AArch64 FRINTM/FRINTP/FRINTZ).
    Floor = 15,
    Floorf = 16,
    Ceil = 17,
    Ceilf = 18,
    Trunc = 19,
    Truncf = 20,
    /// `__builtin_clz(x)` / `__builtin_clzll(x)` -- count leading zero
    /// bits of a 32-bit / 64-bit unsigned value. `__builtin_ctz` /
    /// `__builtin_ctzll` count trailing zeros; `__builtin_popcount` /
    /// `__builtin_popcountll` count set bits. The result is `int`. The
    /// value at zero is undefined for clz / ctz (GCC); here it is the bit
    /// width. Lowered in the walker to `Inst::BitCount`.
    Clz = 21,
    Ctz = 22,
    Popcount = 23,
    Clzll = 24,
    Ctzll = 25,
    Popcountll = 26,
    /// `__builtin_bswap16` / `bswap32` / `bswap64` -- reverse the byte
    /// order of a 16- / 32- / 64-bit value. The result type matches the
    /// operand width. Lowered in the walker to `Inst::Bswap`.
    Bswap16 = 27,
    Bswap32 = 28,
    Bswap64 = 29,
    /// `__builtin_frame_address(0)` -- the current frame pointer (x29 /
    /// rbp), returned as a `void *`. Used for stack-depth /
    /// stack-overflow checks and as the base of a stack walk. Takes no
    /// operand: the parser requires the level to be an integer constant
    /// and emits a level above 0 as that many loads through the saved
    /// frame pointer at offset 0 of each frame record, so only level 0
    /// reaches here.
    FrameAddress = 30,
    /// CPU spin-loop relax hint, the lowering of an operand-free
    /// inline-asm spin hint (`asm volatile("pause")` on x86-64,
    /// `asm volatile("yield")` on AArch64). Emits the target hint
    /// instruction (`pause` = F3 90, `yield` = 0xD503203F); a no-op
    /// for correctness, so the interpreter ignores it. Takes no
    /// argument and produces no value.
    CpuRelax = 31,
    /// `asm("fnstcw %0" : "=m"(cw))` -- store the x87 FPU control word to
    /// the 16-bit memory operand. The op takes the operand's address;
    /// codegen emits `fnstcw m16` (x86_64 only). The interpreter writes
    /// the default control word (0x037f) since it evaluates floats with
    /// host doubles.
    X87StoreControlWord = 41,
    /// `asm("fldcw %0" : : "m"(cw))` -- load the x87 FPU control word from
    /// the 16-bit memory operand. The op takes the operand's address;
    /// codegen emits `fldcw m16` (x86_64 only). A no-op in the
    /// interpreter.
    X87LoadControlWord = 42,
    /// `__atomic_thread_fence(__ATOMIC_SEQ_CST)` / `__sync_synchronize`
    /// -- the seq_cst thread fence (C11 7.17.4.1): `dmb ish` on AArch64,
    /// `mfence` on x86_64. Takes no argument and produces no value; a
    /// no-op in the single-threaded interpreter, as are the three
    /// weaker fences below.
    AtomicThreadFence = 43,
    /// Read the current stack pointer (the VM's frame bump cursor).
    /// Takes no argument, returns the value. Snapshots the stack on
    /// entry to a block that declares a variable-length array (C99
    /// 6.7.6.2) so the storage is reclaimed on block exit.
    AllocaSave = 44,
    /// Restore the stack pointer to a value a prior `AllocaSave`
    /// captured. One argument (the saved value); returns nothing.
    /// Reclaims a VLA block's storage on exit.
    AllocaRestore = 45,
    /// `__builtin_clrsb(x)` / `__builtin_clrsbll(x)` -- count leading
    /// redundant sign bits of a 32-bit / 64-bit signed value: the number
    /// of bits after the sign bit that equal it. The result is `int`.
    /// Lowered in the walker as `clz((x ^ (x << 1)) | 1)`.
    Clrsb = 46,
    Clrsbll = 47,
    /// `__builtin_parity(x)` / `__builtin_parityll(x)` -- 1 when the value
    /// has an odd number of set bits, else 0. Lowered as `popcount(x) & 1`.
    Parity = 48,
    Parityll = 49,
    /// `asm("divq %4" : "=a"(q), "=d"(*r) : "0"(n0), "1"(n1), "rm"(d))` --
    /// x86-64 unsigned 128/64 division (the `udiv_qrnnd` assembly-macro
    /// shape). Five args: the quotient output address, the remainder
    /// output address, the dividend low (`n0`), the dividend high (`n1`),
    /// and the divisor (`d`). Computes `(n1:n0) / d` -> quotient and
    /// `(n1:n0) % d` -> remainder. x86_64 only (the source gates it on
    /// `__x86_64__`); the interpreter uses 128-bit host arithmetic.
    Divq128 = 50,
    /// AArch64 cache maintenance and barriers, each a fixed-encoding
    /// instruction. `ReadCacheType` = `mrs %0,
    /// ctr_el0` (one output address); `DcCvau` = `dc cvau, %0` and
    /// `IcIvau` = `ic ivau, %0` (one pointer input each); `DsbIsh` =
    /// `dsb ish` and `Isb` = `isb` (no operands). AArch64 only; the
    /// interpreter treats the barriers and cache ops as no-ops and
    /// returns a fixed CTR_EL0 for the read.
    AArch64ReadCacheType = 51,
    AArch64DcCvau = 52,
    AArch64IcIvau = 53,
    AArch64DsbIsh = 54,
    AArch64Isb = 55,
    /// `__builtin_ffs(x)` / `__builtin_ffsll(x)` -- one plus the index of
    /// the least-significant set bit, or 0 when `x` is 0 (POSIX `ffs`, GNU C
    /// builtin). The result is `int`. Lowered in the walker as
    /// `(ctz(x) + 1) & ((ctz(x) >> log2(w)) - 1)`: ctz is the bit width `w`
    /// only for 0, and the mask clears that case.
    Ffs = 56,
    Ffsll = 57,
    /// 128-bit atomic read-modify-write via the AArch64 `ldaxp`/`stlxp`
    /// exclusive-pair retry loop (ARMv8.0 has no 128-bit compare-and-swap).
    /// Each takes a pointer to the 128-bit object, the addresses
    /// of the two 64-bit halves of the prior value (written back), and the
    /// operand halves as inputs: `CmpXchg` compares against `cmp{l,h}` and
    /// stores `new{l,h}` on a match; `Xchg` stores unconditionally;
    /// `FetchAnd`/`FetchOr` store `old & new` / `old | new`. AArch64 only.
    Atomic128CmpXchg = 58,
    Atomic128Xchg = 59,
    Atomic128FetchAnd = 60,
    Atomic128FetchOr = 61,
    /// 128-bit atomic load / store, the AArch64 inline-asm idiom for a
    /// 16-byte access with no native LSE2 support. `Load`/`Store` are the
    /// plain `LDP`/`STP` forms; `LoadEx`/`StoreEx` are the pre-LSE2 forms
    /// built from an `LDXP`/`STXP` exclusive-pair retry loop. Loads take a
    /// pointer to the object and the addresses of the two 64-bit result
    /// halves (written back); stores take the pointer and the two halves as
    /// inputs. AArch64 only.
    Atomic128Load = 62,
    Atomic128Store = 63,
    Atomic128LoadEx = 64,
    Atomic128StoreEx = 65,
    /// `__builtin_return_address` -- the return address a frame record
    /// holds in the slot just above its saved frame pointer (`[fp + 8]`
    /// under both the AAPCS64 and SysV prologues). Without an operand
    /// the record is the current function's (level 0); with one, the
    /// operand is the frame address a level above 0 walked to, the way
    /// `FrameAddress` plus that many loads reaches it. The interpreter's
    /// record holds a code position: the caller's function, block and
    /// the instruction after the call.
    ReturnAddress = 66,
    /// 128-bit masked store-insert: `*mem = (*mem & ~msk) | val`, built from
    /// an `LDXP` / `BIC` / `ORR` / `STXP` exclusive retry loop. Takes the
    /// pointer and the value and mask halves (`vl`, `vh`, `ml`, `mh`) as
    /// inputs; there is no result. AArch64 only.
    Atomic128StoreInsert = 67,
    /// `asm("fxsave %0" : "=m"(buf))` -- save the x87/SSE state to the
    /// 512-byte memory operand. The op takes the operand's address;
    /// codegen emits `fxsave m` (0F AE /0, x86_64 only). A no-op in the
    /// interpreter (no modeled FPU/SSE state).
    X86FxSave = 68,
    /// `asm("fxrstor %0" : : "m"(buf))` -- restore the x87/SSE state from
    /// the 512-byte memory operand. Codegen emits `fxrstor m` (0F AE /1,
    /// x86_64 only). A no-op in the interpreter.
    X86FxRestore = 69,
    /// x86 descriptor-table / clflush forms, each with a single memory
    /// operand (the op takes its address, like the x87 control-word forms).
    /// `sgdt`/`sidt`/`sldt`/`str` store the GDTR/IDTR/LDTR/TR; `lgdt`/`lidt`
    /// load the GDTR/IDTR; `clflush` flushes a cache line. All x86_64 only;
    /// the interpreter stores zero (loads / flushes are no-ops).
    X86Sgdt = 70,
    X86Sidt = 71,
    X86Sldt = 72,
    X86Str = 73,
    X86Lgdt = 74,
    X86Lidt = 75,
    X86Clflush = 76,
    /// `asm("lldtw %0" : : "g"(Ldtr))` -- load the LDTR from the 16-bit
    /// operand (0F 00 /2). The op takes the operand's address; the
    /// interpreter treats it as a no-op (no modeled LDTR).
    X86Lldt = 77,
    /// Read of a `register T name asm("rsp"/"sp")` variable -- the
    /// current stack pointer, as a `void *`-shaped value. No arguments.
    /// The interpreter returns the frame's arena base (the same proxy
    /// `FrameAddress` uses); native code reads rsp / sp directly.
    StackPointer = 78,
    /// Deferred `__builtin_constant_p(x)` whose operand did not fold at
    /// parse time. `args` are the operand, or a load's address and width.
    /// The folds rewrite the node to `Imm(1)` once that operand becomes an
    /// integer immediate or a constant is known stored at that address;
    /// the branch-fold fixed point resolves every survivor to
    /// `Imm(0)`. Produced only under `-O` -- the walker answers 0 itself
    /// otherwise -- so no emitter or the interpreter ever sees one.
    ConstantP = 79,
    /// The acquire thread fence (C11 7.17.4.1): `dmb ishld` on AArch64;
    /// nothing on x86_64, where every load is an acquire and every
    /// store a release, so the instruction is the compiler barrier.
    AtomicAcquireFence = 80,
    /// The release and acq_rel thread fences: `dmb ish` on AArch64,
    /// nothing on x86_64.
    AtomicReleaseFence = 81,
    /// `__atomic_signal_fence` (C11 7.17.4.2): ordering against a
    /// signal handler on the same thread needs no instruction on either
    /// target; the intrinsic is the compiler barrier.
    AtomicSignalFence = 82,
    /// Read of a file-scope `register T name asm("x18")` variable where the
    /// OS ABI reserves x18 (Windows and Darwin on AArch64): the register at
    /// the width of `T`. No arguments. The interpreter has no such register.
    PlatformRegister = 83,
    /// The frame value the language handler passes the function's SEH
    /// funclets: the establisher frame on x86_64, the frame's x29 on
    /// AArch64. No arguments.
    FuncletFrame = 84,
    /// `__c5_establisher_frame()`: the establisher frame the unwinder
    /// reports for the function -- rbp less the unwind FrameOffset on
    /// x86_64, the sp at entry on AArch64 -- which `setjmp` stores as the
    /// frame an unwinding `longjmp` stops at. No arguments.
    EstablisherFrame = 85,
    /// Deferred `__builtin_object_size(p, type)` whose pointer did not
    /// designate an object at parse time. `args` are the pointer and the
    /// type as an immediate. Folded to the bytes remaining once the pointer
    /// reaches a defined object at a constant offset; the branch-fold fixed
    /// point answers the type's fallback for every survivor. Produced only
    /// under `-O`, so no emitter or the interpreter ever sees one.
    ObjectSize = 86,
    /// Its first argument, a pointer with the constant second argument's
    /// bytes left in its subobject, which a deferred [`Self::ObjectSize`] of
    /// types 1 and 3 answers. Only under `-O`; resolved to the pointer.
    SubobjectBound = 87,
    /// Its argument, the first of a call through a library function's
    /// `__builtin_` spelling that `-fno-builtin` leaves a plain call, so the
    /// call folds as the builtin. The walker keeps it only under `-O`;
    /// resolved to the argument.
    BuiltinArg = 88,
    /// The bytes of an SVE vector register, the vector length (`cntb`).
    /// No arguments.
    SveVlBytes = 89,
    /// The bytes of an SVE predicate register, an eighth of the vector
    /// length (`cntd`). No arguments.
    SvePlBytes = 90,
    /// The SVE vector, or predicate, at `args[0]`: a whole Z (P) register.
    SveLoadZ = 91,
    SveLoadP = 92,
    /// Store the SVE vector, or predicate, `args[1]` at `args[0]`. No result.
    SveStoreZ = 93,
    SveStoreP = 94,
    /// The SVE vector of 1-, 2-, 4- or 8-byte lanes at `args[1]`, its lanes
    /// `args[0]` governs loaded and the others zero (`ld1b` .. `ld1d`).
    SveLd1B = 95,
    SveLd1H = 96,
    SveLd1W = 97,
    SveLd1D = 98,
    /// Store the lanes of SVE vector `args[2]` that `args[0]` governs at
    /// `args[1]` (`st1b` .. `st1d`). No result.
    SveSt1B = 99,
    SveSt1H = 100,
    SveSt1W = 101,
    SveSt1D = 102,
    /// The 8 bytes ahead of the function `args[0]` points to, the
    /// `-fsanitize=function` prefix of a function compiled under the check:
    /// [`FUNCTION_PREFIX_SIGNATURE`] in the low half, its type hash in the
    /// high. The interpreter answers for its own functions from their
    /// recorded hash and with 0 for any other address.
    FunctionPrefix = 103,
    /// `coro_init(ctx_ptr, entry_fn, work_ptr, work_size)` -- initialize a
    /// stackful coroutine context buffer so switching to it enters `entry_fn`
    /// with a 16-byte-aligned stack inside `[work_ptr, work_ptr + work_size)`.
    CoroInit = 104,
    /// `coro_switch(from_ctx, to_ctx)` -- save callee-saved state, SP, and
    /// resume PC into `from_ctx`, restore them from `to_ctx`, and transfer
    /// control. Returns when another coroutine switches back to `from_ctx`.
    CoroSwitch = 105,
}

/// The low half of [`Intrinsic::FunctionPrefix`] for a function that
/// carries a type hash.
pub(crate) const FUNCTION_PREFIX_SIGNATURE: u32 = 0xc105_cafe;

/// The type operand of [`Intrinsic::VaArg`], one constant packed as
/// `eightbytes << 29 | elements << 26 | by_ref << 25 | (align == 16) << 24 |
/// kind << 16 | size`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VaArgDesc {
    pub size: u32,
    pub kind: u8,
    /// The alignment the call site places the argument by, 8 or 16.
    pub align: u32,
    /// The argument's slot holds the address of a copy, not its bytes.
    pub by_ref: bool,
    /// The element count of a [`Self::HOMOGENEOUS`] aggregate, 0 for the other kinds.
    pub elements: u8,
    /// The class of each eightbyte of an [`Self::EIGHTBYTES`] aggregate, two
    /// bits apiece from the first: 0 for none, else [`Self::EB_INTEGER`],
    /// [`Self::EB_SSE`] or [`Self::EB_SSEUP`].
    pub eightbytes: u8,
}

impl VaArgDesc {
    pub(crate) const INT: u8 = 0;
    pub(crate) const FLOAT: u8 = 1;
    pub(crate) const VECTOR: u8 = 2;
    /// Passed in memory whatever registers are left: the System V MEMORY
    /// class a `long double` takes (X87 + X87UP).
    pub(crate) const MEMORY: u8 = 3;
    /// An AAPCS64 homogeneous aggregate: one SIMD register per element,
    /// each saved in its own 16-byte slot of the vector area.
    pub(crate) const HOMOGENEOUS: u8 = 4;
    /// A System V aggregate in registers whose eightbytes are not all
    /// INTEGER: each comes from the save area of its class (3.5.7).
    pub(crate) const EIGHTBYTES: u8 = 5;
    /// Passed in nothing, an empty record: the read leaves the list as it
    /// is and yields the list's own address, of which it reads no byte.
    pub(crate) const NONE: u8 = 6;

    pub(crate) const EB_INTEGER: u8 = 1;
    pub(crate) const EB_SSE: u8 = 2;
    pub(crate) const EB_SSEUP: u8 = 3;

    /// The class of eightbyte `k` of an [`Self::EIGHTBYTES`] aggregate.
    pub(crate) fn eightbyte(self, k: u32) -> u8 {
        (self.eightbytes >> (2 * k)) & 3
    }

    pub(crate) fn pack(self) -> i64 {
        (i64::from(self.eightbytes & 0xf) << 29)
            | (i64::from(self.elements & 7) << 26)
            | (i64::from(self.by_ref) << 25)
            | (i64::from(self.align > 8) << 24)
            | (i64::from(self.kind) << 16)
            | i64::from(self.size & 0xffff)
    }

    pub(crate) fn unpack(d: i64) -> Self {
        Self {
            size: (d & 0xffff) as u32,
            kind: ((d >> 16) & 0xff) as u8,
            align: if (d >> 24) & 1 != 0 { 16 } else { 8 },
            by_ref: (d >> 25) & 1 != 0,
            elements: ((d >> 26) & 7) as u8,
            eightbytes: ((d >> 29) & 0xf) as u8,
        }
    }
}

impl Intrinsic {
    /// The intrinsic `kind` does not return to its caller.
    pub fn is_noreturn(kind: i64) -> bool {
        kind == Intrinsic::Trap as i64 || kind == Intrinsic::LongjmpAArch64 as i64
    }

    /// A deferred query the SSA folds resolve before lowering: it emits no
    /// code, so it accesses no memory.
    pub fn is_deferred_query(kind: i64) -> bool {
        [
            Self::ConstantP,
            Self::ObjectSize,
            Self::SubobjectBound,
            Self::BuiltinArg,
        ]
        .iter()
        .any(|&k| k as i64 == kind)
    }

    pub fn from_i64(v: i64) -> Option<Self> {
        match v {
            1 => Some(Intrinsic::Alloca),
            2 => Some(Intrinsic::SetjmpAArch64),
            3 => Some(Intrinsic::LongjmpAArch64),
            4 => Some(Intrinsic::VaStart),
            5 => Some(Intrinsic::VaArg),
            6 => Some(Intrinsic::VaEnd),
            7 => Some(Intrinsic::VaCopy),
            8 => Some(Intrinsic::Fma),
            9 => Some(Intrinsic::Fmaf),
            10 => Some(Intrinsic::Trap),
            11 => Some(Intrinsic::Sqrt),
            12 => Some(Intrinsic::Sqrtf),
            13 => Some(Intrinsic::Fabs),
            14 => Some(Intrinsic::Fabsf),
            15 => Some(Intrinsic::Floor),
            16 => Some(Intrinsic::Floorf),
            17 => Some(Intrinsic::Ceil),
            18 => Some(Intrinsic::Ceilf),
            19 => Some(Intrinsic::Trunc),
            20 => Some(Intrinsic::Truncf),
            21 => Some(Intrinsic::Clz),
            22 => Some(Intrinsic::Ctz),
            23 => Some(Intrinsic::Popcount),
            24 => Some(Intrinsic::Clzll),
            25 => Some(Intrinsic::Ctzll),
            26 => Some(Intrinsic::Popcountll),
            27 => Some(Intrinsic::Bswap16),
            28 => Some(Intrinsic::Bswap32),
            29 => Some(Intrinsic::Bswap64),
            30 => Some(Intrinsic::FrameAddress),
            31 => Some(Intrinsic::CpuRelax),
            41 => Some(Intrinsic::X87StoreControlWord),
            42 => Some(Intrinsic::X87LoadControlWord),
            43 => Some(Intrinsic::AtomicThreadFence),
            44 => Some(Intrinsic::AllocaSave),
            45 => Some(Intrinsic::AllocaRestore),
            46 => Some(Intrinsic::Clrsb),
            47 => Some(Intrinsic::Clrsbll),
            48 => Some(Intrinsic::Parity),
            49 => Some(Intrinsic::Parityll),
            50 => Some(Intrinsic::Divq128),
            51 => Some(Intrinsic::AArch64ReadCacheType),
            52 => Some(Intrinsic::AArch64DcCvau),
            53 => Some(Intrinsic::AArch64IcIvau),
            54 => Some(Intrinsic::AArch64DsbIsh),
            55 => Some(Intrinsic::AArch64Isb),
            56 => Some(Intrinsic::Ffs),
            57 => Some(Intrinsic::Ffsll),
            58 => Some(Intrinsic::Atomic128CmpXchg),
            59 => Some(Intrinsic::Atomic128Xchg),
            60 => Some(Intrinsic::Atomic128FetchAnd),
            61 => Some(Intrinsic::Atomic128FetchOr),
            62 => Some(Intrinsic::Atomic128Load),
            63 => Some(Intrinsic::Atomic128Store),
            64 => Some(Intrinsic::Atomic128LoadEx),
            65 => Some(Intrinsic::Atomic128StoreEx),
            66 => Some(Intrinsic::ReturnAddress),
            67 => Some(Intrinsic::Atomic128StoreInsert),
            68 => Some(Intrinsic::X86FxSave),
            69 => Some(Intrinsic::X86FxRestore),
            70 => Some(Intrinsic::X86Sgdt),
            71 => Some(Intrinsic::X86Sidt),
            72 => Some(Intrinsic::X86Sldt),
            73 => Some(Intrinsic::X86Str),
            74 => Some(Intrinsic::X86Lgdt),
            75 => Some(Intrinsic::X86Lidt),
            76 => Some(Intrinsic::X86Clflush),
            77 => Some(Intrinsic::X86Lldt),
            78 => Some(Intrinsic::StackPointer),
            79 => Some(Intrinsic::ConstantP),
            80 => Some(Intrinsic::AtomicAcquireFence),
            81 => Some(Intrinsic::AtomicReleaseFence),
            82 => Some(Intrinsic::AtomicSignalFence),
            83 => Some(Intrinsic::PlatformRegister),
            84 => Some(Intrinsic::FuncletFrame),
            85 => Some(Intrinsic::EstablisherFrame),
            86 => Some(Intrinsic::ObjectSize),
            87 => Some(Intrinsic::SubobjectBound),
            88 => Some(Intrinsic::BuiltinArg),
            89 => Some(Intrinsic::SveVlBytes),
            90 => Some(Intrinsic::SvePlBytes),
            91 => Some(Intrinsic::SveLoadZ),
            92 => Some(Intrinsic::SveLoadP),
            93 => Some(Intrinsic::SveStoreZ),
            94 => Some(Intrinsic::SveStoreP),
            95 => Some(Intrinsic::SveLd1B),
            96 => Some(Intrinsic::SveLd1H),
            97 => Some(Intrinsic::SveLd1W),
            98 => Some(Intrinsic::SveLd1D),
            99 => Some(Intrinsic::SveSt1B),
            100 => Some(Intrinsic::SveSt1H),
            101 => Some(Intrinsic::SveSt1W),
            102 => Some(Intrinsic::SveSt1D),
            103 => Some(Intrinsic::FunctionPrefix),
            104 => Some(Intrinsic::CoroInit),
            105 => Some(Intrinsic::CoroSwitch),
            _ => None,
        }
    }

    /// The lane bytes of a governed SVE load or store, and whether it stores.
    pub(crate) fn sve_lanes(self) -> Option<(u8, bool)> {
        use Intrinsic as I;
        Some(match self {
            I::SveLd1B => (1, false),
            I::SveLd1H => (2, false),
            I::SveLd1W => (4, false),
            I::SveLd1D => (8, false),
            I::SveSt1B => (1, true),
            I::SveSt1H => (2, true),
            I::SveSt1W => (4, true),
            I::SveSt1D => (8, true),
            _ => return None,
        })
    }

    /// The governed SVE load (`store` false) or store of `lane`-byte lanes.
    pub(crate) fn sve_governed(lane: u8, store: bool) -> Self {
        use Intrinsic as I;
        match (lane, store) {
            (1, false) => I::SveLd1B,
            (2, false) => I::SveLd1H,
            (4, false) => I::SveLd1W,
            (8, false) => I::SveLd1D,
            (1, true) => I::SveSt1B,
            (2, true) => I::SveSt1H,
            (4, true) => I::SveSt1W,
            _ => I::SveSt1D,
        }
    }

    /// The SVE kind of the value the intrinsic defines.
    pub(crate) fn sve_result(self) -> Option<crate::c5::ir::LoadKind> {
        use crate::c5::ir::LoadKind;
        match self {
            Intrinsic::SveLoadP => Some(LoadKind::SvePredicate),
            Intrinsic::SveLoadZ => Some(LoadKind::SveVector),
            i if i.sve_lanes().is_some_and(|(_, store)| !store) => Some(LoadKind::SveVector),
            _ => None,
        }
    }

    /// Byte-swap builtins: one integer argument, a result of the same
    /// width, lowered in the walker to `Inst::Bswap`.
    pub fn is_bswap(self) -> bool {
        matches!(
            self,
            Intrinsic::Bswap16 | Intrinsic::Bswap32 | Intrinsic::Bswap64
        )
    }

    /// Integer bit-count builtins: one integer argument, an `int`
    /// result, lowered in the walker on `Inst::BitCount`. The `ll` forms
    /// operate on 64 bits, the rest on 32.
    pub fn is_int_bit_unary(self) -> bool {
        matches!(
            self,
            Intrinsic::Clz
                | Intrinsic::Ctz
                | Intrinsic::Popcount
                | Intrinsic::Clzll
                | Intrinsic::Ctzll
                | Intrinsic::Popcountll
                | Intrinsic::Clrsb
                | Intrinsic::Clrsbll
                | Intrinsic::Parity
                | Intrinsic::Parityll
                | Intrinsic::Ffs
                | Intrinsic::Ffsll
        )
    }

    /// True for the 64-bit (`ll`) bit-count forms; the rest operate
    /// on a 32-bit value.
    pub fn is_bit_unary_64(self) -> bool {
        matches!(
            self,
            Intrinsic::Clzll
                | Intrinsic::Ctzll
                | Intrinsic::Popcountll
                | Intrinsic::Clrsbll
                | Intrinsic::Parityll
                | Intrinsic::Ffsll
        )
    }

    /// Count-leading-redundant-sign-bits forms. Unlike the other
    /// bit-count builtins these take a signed operand (the sign bit
    /// drives the count), so the argument is sign-extended, not zero-
    /// extended.
    pub fn is_clrsb(self) -> bool {
        matches!(self, Intrinsic::Clrsb | Intrinsic::Clrsbll)
    }

    /// Unary FP math intrinsics: one floating argument, a floating
    /// result of the same precision, lowered to one hardware
    /// instruction via `Inst::Intrinsic`.
    pub fn is_fp_unary(self) -> bool {
        matches!(
            self,
            Intrinsic::Sqrt
                | Intrinsic::Sqrtf
                | Intrinsic::Fabs
                | Intrinsic::Fabsf
                | Intrinsic::Floor
                | Intrinsic::Floorf
                | Intrinsic::Ceil
                | Intrinsic::Ceilf
                | Intrinsic::Trunc
                | Intrinsic::Truncf
        )
    }

    /// True for the single-precision (`float`) intrinsic forms; the
    /// rest operate on `double`.
    pub fn is_single_precision(self) -> bool {
        matches!(
            self,
            Intrinsic::Fmaf
                | Intrinsic::Sqrtf
                | Intrinsic::Fabsf
                | Intrinsic::Floorf
                | Intrinsic::Ceilf
                | Intrinsic::Truncf
        )
    }

    /// True for intrinsics whose result depends on the enclosing
    /// function's own frame, stack pointer, or return / setjmp landing.
    /// Cloning one into a caller (the inliner splice) would report the
    /// caller's frame or reclaim the caller's stack, changing behavior,
    /// so such an intrinsic keeps its function out of line. Every other
    /// intrinsic is a leaf reproduced by operand remap. `VaStart` reads
    /// the enclosing variadic save area; a body holding it is variadic
    /// and already ineligible, but it is listed for completeness.
    ///
    /// `ReturnAddress`, `FrameAddress` and `StackPointer` are absent.
    /// gcc specifies the inlined result of each as the caller's -- the
    /// return address, the frame, and the stack pointer of the function
    /// inlined into -- which is what the spliced read yields. An asm
    /// that goes on to change the stack pointer through such an operand
    /// keeps its function's frame regions per-site
    /// (`AsmBlock::references_sp`), so a splice cannot overlay a switched
    /// stack's activation. A level above 0 rides the same splice: the
    /// parser decomposes it into the level-0 frame intrinsic plus N
    /// loads through the saved frame pointer (and the return-slot read
    /// of the frame reached), so the walk starts one frame higher and
    /// still names the frame N calls above the read.
    /// Each backend's `intrinsic_keeps_frame` names the frame and
    /// return-address reads, so the frame record they need is
    /// established in whichever function ends up holding them.
    pub fn is_frame_bound(self) -> bool {
        matches!(
            self,
            Intrinsic::Alloca
                | Intrinsic::SetjmpAArch64
                | Intrinsic::LongjmpAArch64
                | Intrinsic::VaStart
                | Intrinsic::AllocaSave
                | Intrinsic::AllocaRestore
                | Intrinsic::CoroInit
                | Intrinsic::CoroSwitch
        )
    }
}
