//! Per-function SSA IR.
//!
//! [`crate::badc_codegen::ssa::build::SsaBuilder`] constructs the same
//! function representation for every frontend. The register allocator
//! and the machine-specific emitters consume it directly.
//!
//! Variants mirror the per-arch native instruction set wherever a
//! single Inst lowers to a single instruction (one ldr per Load,
//! one str per Store, ...). Where multiple variants pack identical
//! payload but differ in semantic meaning (`Inst::Imm` vs
//! `ImmData` vs `ImmCode`), the discriminator names the
//! relocation kind the writer applies. The in-memory shape stays
//! stable across producers so the allocator and emitters need no
//! parallel paths.

use alloc::vec::Vec;

pub(crate) mod eval;
mod stamped;
pub(crate) use stamped::{Derived, Stamped};

/// Index into a function's instruction list.
pub(crate) type ValueId = u32;
pub(crate) const NO_VALUE: ValueId = u32::MAX;

/// Index into a function's block list.
pub(crate) type BlockId = u32;

/// The operands of a call, which few instructions carry: boxed in
/// [`Inst::Call`], [`Inst::CallIndirect`] and [`Inst::CallExt`] so every
/// instruction stays small.
#[derive(Debug, Clone, Default)]
pub(crate) struct CallOperands {
    pub args: Vec<ValueId>,
    /// Count of named (fixed) parameters the callee declares.
    /// For a variadic callee this is the prototype's
    /// pre-ellipsis parameter count; `args[fixed_args..]` are
    /// the variadic arguments. For a non-variadic callee it
    /// equals `args.len()`, or 0 for a call without a prototype
    /// under the Microsoft x64 convention, which places its
    /// arguments as a variadic call's. The per-arch emit feeds it to
    /// `plan_call_args` so a host variadic ABI (macOS arm64:
    /// AAPCS64 6.4.1 for the named args, all-stack at 8-byte
    /// stride for the variadic tail) places the variadic
    /// arguments correctly.
    pub fixed_args: usize,
    /// True when the callee is variadic (declared with `...`); the one
    /// source the allocator and the emitters place the arguments by. An
    /// indirect call through an unprototyped pointer counts as variadic
    /// with no named parameter under the Microsoft x64 convention.
    pub callee_variadic: bool,
    /// True when the callee's return type is a floating-point
    /// scalar (C99 6.2.5p10). The return value lives in the FP
    /// return register (xmm0 / d0), so the call's result is
    /// FP-classed and read from there.
    pub fp_return: bool,
    /// Per-argument FP-ness mask: bit `i` set when argument `i`
    /// is a floating-point scalar passed in an FP argument
    /// register (System V AMD64 3.2.3 / AAPCS64 6.4.1). Derived
    /// from the argument's C type, not its register placement: a
    /// floating-point constant can ride an integer register as its
    /// `Imm` bit pattern, so the placement alone cannot classify
    /// it. The per-arch emit feeds this to `plan_call_args`.
    pub fp_arg_mask: FpMask,
    /// Bit `i` set when the callee reads argument `i` in the low 32
    /// bits alone: a named integer parameter no wider than 32 bits,
    /// whose upper half every supported ABI leaves unspecified (System
    /// V AMD64 3.2.3, AAPCS64 6.8.2), or such an argument past the
    /// prototype, which `va_arg` reads as a promoted `int`; a narrower
    /// one still arrives extended to 32 bits (Apple arm64). Clear past
    /// bit 63.
    pub low_word_args: u64,
    /// The width of each argument narrower than 8 bytes: a named
    /// parameter's type, past the prototype the promoted argument's.
    pub arg_widths: ArgWidths,
    /// The byte widths of the arguments past the 64 `arg_widths` holds.
    pub extra_arg_widths: Vec<u8>,
    /// The callee's declared return type tag, when known; a typed call
    /// signature (WebAssembly) states it.
    pub ret_type_tag: Option<i64>,
    /// The calling convention the callee's declaration names.
    pub callee_conv: crate::badc_codegen::target::CallConv,
    /// Host-ABI aggregate metadata. Parallel to `args`:
    /// `arg_aggs[k] = Some(i)` marks `args[k]` as the address of
    /// an aggregate laid out by the function's `agg_descs[i]`,
    /// passed by value per the host ABI; `None` is a scalar arg.
    /// Empty (treated as all-`None`) for a scalar-only call.
    pub arg_aggs: Vec<Option<u32>>,
    /// `Some(i)` when the callee returns the aggregate
    /// `agg_descs[i]` by value; `None` for scalar / void.
    pub ret_agg: Option<u32>,
    /// Negative frame slot of the caller-allocated result
    /// temporary an aggregate return materializes into: through the
    /// host ABI when `ret_agg` is set, else through the c5
    /// out-pointer the call passes as `args[0]`. A frame slot rather
    /// than a `ValueId` so it survives value renumbering. `0` for a
    /// call returning no aggregate, and for one whose `RetPart`s read
    /// the result registers.
    pub ret_slot_local: i64,
    /// The parts of each argument given as an `Inst::AggParts`, read
    /// here: the marshalling moves them from their places, so they live
    /// up to the call whatever comes between it and the `AggParts`. Always
    /// [`CallOperands::bundled_parts`]: a rewrite of either is one of both.
    /// TODO(#3042): the values only here, the `AggParts` keeping the layout.
    pub parts: Vec<ValueId>,
    /// The call ends in `__builtin_va_arg_pack()`, the variadic arguments of
    /// the call the inliner splices the enclosing function at.
    pub pack: bool,
    /// The language requires a tail call, as for Zig's `.always_tail`.
    /// The call ends its block and the block returns the call's value or
    /// nothing for a void result. The emitter jumps or reports why it
    /// cannot. The frontend checks that the signatures match, so incoming
    /// argument slots can hold the callee's arguments.
    pub must_tail: bool,
}

impl CallOperands {
    /// The `AggParts` among `args`, whose operands `parts` repeats in
    /// argument order.
    pub(crate) fn bundles<'a>(&'a self, insts: &'a [Inst]) -> impl Iterator<Item = ValueId> + 'a {
        (self.args.iter().copied())
            .filter(|&a| matches!(insts.get(a as usize), Some(Inst::AggParts { .. })))
    }

    /// The operands of the `AggParts` among `args`, in argument order: what
    /// the marshalling reads, and what `parts` must name.
    pub(crate) fn bundled_parts<'a>(
        &'a self,
        insts: &'a [Inst],
    ) -> impl Iterator<Item = ValueId> + 'a {
        self.bundles(insts)
            .flat_map(|a| match &insts[a as usize] {
                Inst::AggParts { parts, .. } => parts.as_slice(),
                _ => &[],
            })
            .copied()
    }

    /// The byte width of argument `i`: 1, 2, 4, or 8.
    #[cfg_attr(not(feature = "target-wasm"), allow(dead_code))]
    pub(crate) fn arg_width_bytes(&self, i: usize) -> u32 {
        if i < 64 {
            self.arg_widths.bytes(i)
        } else {
            self.extra_arg_widths
                .get(i - 64)
                .copied()
                .map_or(8, u32::from)
        }
    }
}

/// A single SSA instruction. Each variant carries enough operand
/// metadata for the per-arch lowering to emit native code
/// directly.
#[derive(Debug, Clone)]
pub(crate) enum Inst {
    /// Plain integer immediate with no data / code segment
    /// provenance. Lowering uses `load_imm64`.
    Imm(i64),
    /// The first instruction of a [`SehScope::target`] block: the code of
    /// the exception the language handler hands it (in rax / x0).
    ExceptionCode,
    /// An indeterminate value (C99 6.2.4p5, 6.7.8p10): what a read of an
    /// automatic object yields where no store reaches it. It emits
    /// nothing, and a phi income of it emits no move and keeps no value
    /// live; before allocation one any other instruction reads becomes
    /// `Imm(0)`.
    Undef,
    /// Integer immediate whose operand is a data-segment byte
    /// offset. The per-arch lowering emits an `adrp + add`
    /// placeholder pair and records a `DataFixup` so the writer
    /// can patch the page-relative immediate against
    /// `__data + offset`.
    ImmData(i64),
    /// Integer immediate whose operand is a function-pointer
    /// literal (`CODE_BASE + target_ent_pc`). The per-arch
    /// lowering emits an `adrp + add` placeholder pair and
    /// records a pending func-fixup so the writer can patch
    /// against the callee's body offset.
    ImmCode(usize),
    /// Address of a dynamically-imported function, by binding
    /// index. The operand is the same `Symbol::val` binding index a
    /// `Terminator::CallExt` carries. The per-arch lowering emits an
    /// address-materialization placeholder (`lea` rip-relative on
    /// x86_64, `adrp + add` on aarch64) and records an address-of
    /// PLT-call fixup so the writer resolves it to the import's
    /// shared per-import stub (the same `jmp [GOT]` / `adrp+ldr+br`
    /// stub a call to the import reaches). Taking `&strcmp` therefore
    /// yields the stub address rather than a per-TU forwarding
    /// trampoline; the deduped stub forwards every register class
    /// unchanged so an FP-returning import stays correct.
    ImmExtCode(i64),
    /// Address of a basic block within the current function, as a
    /// code pointer (GNU C labels as values, `&&label`). The per-arch
    /// lowering materializes the block's native address with a
    /// PC-relative placeholder resolved against `pc_to_native` once
    /// the block offsets are final. The value is only stored, loaded,
    /// compared, and used as the operand of `Terminator::GotoIndirect`.
    BlockAddr(BlockId),
    /// Address of a local or parameter slot relative to the
    /// frame pointer. N is the c5-slot index; locals are
    /// negative, params >= 2.
    LocalAddr(i64),
    /// Address of a thread-local variable in the per-target TLS
    /// block.
    TlsAddr(i64),
    /// In a filter funclet, the address of `funclet_slots[index]` of the
    /// function `parent` (its `ent_pc`), from the frame value `establisher`
    /// the language handler passes: rdx on x64 (the establisher frame), x1
    /// on arm64 (the frame's x29).
    ParentLocalAddr {
        establisher: ValueId,
        parent: usize,
        index: u32,
    },
    /// Load from `addr + disp`. Width / signedness driven by the
    /// source load op. `disp` is a byte offset folded from a constant
    /// pointer addition (a struct field offset) into the addressing
    /// mode; it is zero for a plain dereference. `volatile` marks an
    /// access to a volatile-qualified object (C99 6.7.3p6): the load
    /// must be performed strictly per the abstract machine, so no pass
    /// may delete, duplicate, or forward it (5.1.2.3p2).
    ///
    /// `align` is the alignment the address is proven to satisfy, in
    /// bytes. Zero means the access is naturally aligned for its width,
    /// which C99 6.3.2.3p7 guarantees for every well-formed object; a
    /// packed member or a packed bitfield storage unit records the lower
    /// bound it actually has. Under [`crate::badc_codegen::NativeOptions::strict_align`] the
    /// lowering then composes the value from accesses no wider than
    /// that. A pass that rebuilds the access at the same address must
    /// carry the field across; one that retargets it to a different
    /// address must recompute it.
    ///
    /// With `pc_rel` the address is an `ImmData` the access forms itself,
    /// PC-relative (x86-64 `disp32(%rip)`), so no register holds it. It is
    /// set immediately before allocation.
    Load {
        addr: ValueId,
        disp: i32,
        kind: LoadKind,
        volatile: bool,
        align: u8,
        pc_rel: bool,
    },
    /// Store to `addr + disp`. The c5 semantics leave the stored value
    /// in the accumulator afterward; downstream uses of this
    /// instruction's id read that value. `disp` is a byte offset folded
    /// from a constant pointer addition, zero for a plain dereference.
    /// `volatile`, `align` and `pc_rel` as for [`Self::Load`].
    Store {
        addr: ValueId,
        disp: i32,
        value: ValueId,
        kind: StoreKind,
        volatile: bool,
        align: u8,
        pc_rel: bool,
    },
    /// Load from a local / parameter slot. Equivalent to a
    /// `LocalAddr(off)` followed by `Load { disp, kind }`, but
    /// represented as a single instruction so the per-arch emit
    /// folds the address into the load's addressing mode and
    /// the allocator does not need to assign a register to the
    /// intermediate address. `disp` as for [`Self::Load`], possibly past
    /// the slot's own cell; the slot-address fold sets it after the
    /// slot-level passes. `volatile` as for [`Self::Load`]; a
    /// slot with any volatile access also stays out of mem2reg
    /// promotion and slot coalescing.
    LoadLocal {
        off: i64,
        disp: i32,
        kind: LoadKind,
        volatile: bool,
    },
    /// Store to a local / parameter slot. Same shape as
    /// [`Self::Store`] but with the address represented as a
    /// constant slot offset, so the emit folds it into the
    /// store's addressing mode. `disp` as for [`Self::LoadLocal`];
    /// `nsw`: `value` overflowed undefined
    /// (C99 6.5p5); promotion leaves a marked [`Self::Extend`] instead.
    StoreLocal {
        off: i64,
        disp: i32,
        value: ValueId,
        kind: StoreKind,
        volatile: bool,
        nsw: bool,
    },
    /// Load from `base + index * scale`. Folded form of
    /// `Add(base, Mul/Shl(index, scale))` followed by a `Load`,
    /// emitted as a single scaled-indexed memory instruction
    /// (`ldr Wt, [Xn, Xm, lsl #log2(scale)]` on aarch64, scaled
    /// SIB on x86_64). `scale` is in bytes and matches the
    /// natural width of `kind` (1 for I8/U8, 2 for I16/U16, 4 for
    /// I32/U32, 8 for I64). Carries no volatile flag: `index_fold`
    /// leaves volatile accesses on the plain `Load` / `Store` forms.
    /// `index_ext` selects how much of `index` is read. With `abs_base`
    /// the base is an `ImmData` whose link-time address the access carries
    /// as its displacement (x86-64 static-link code models), so no
    /// register holds it.
    LoadIndexed {
        base: ValueId,
        index: ValueId,
        index_ext: IndexExt,
        scale: u8,
        disp: i32,
        kind: LoadKind,
        abs_base: bool,
    },
    /// Store to `base + index * scale + disp`. Companion to
    /// [`Self::LoadIndexed`].
    StoreIndexed {
        base: ValueId,
        index: ValueId,
        index_ext: IndexExt,
        scale: u8,
        disp: i32,
        value: ValueId,
        kind: StoreKind,
        abs_base: bool,
    },
    /// Load through an x86 named-address-space pointer (`__seg_gs` /
    /// `__seg_fs`): the memory reference rides a segment-override prefix
    /// (`%gs:` / `%fs:`). Width / signedness follow `kind` as for
    /// [`Self::Load`]. `addr` holds the full effective address; kept
    /// opaque to the addressing-mode passes so a segment access is never
    /// merged with a plain access at the same numeric address (they name
    /// different memory). x86-only; `seg` is `Gs` or `Fs`.
    SegLoad {
        addr: ValueId,
        kind: LoadKind,
        volatile: bool,
        seg: AsmSeg,
        /// `addr` is an `ImmData` offset the x86-64 emitter forms PC-relative
        /// (`%seg:disp32(%rip)`).
        pc_rel: bool,
    },
    /// Store through an x86 named-address-space pointer. Companion to
    /// [`Self::SegLoad`]; leaves the stored value in the accumulator like
    /// [`Self::Store`].
    SegStore {
        addr: ValueId,
        value: ValueId,
        kind: StoreKind,
        volatile: bool,
        seg: AsmSeg,
        /// `addr` is an `ImmData` offset the x86-64 emitter forms PC-relative
        /// (`%seg:disp32(%rip)`).
        pc_rel: bool,
    },
    /// Binary arithmetic / comparison / shift. `lhs` is the value
    /// that was on top of the c5 stack at the op; `rhs` is the
    /// current accumulator (matches `a = pop() <op> a` semantics).
    Binop {
        op: BinOp,
        lhs: ValueId,
        rhs: ValueId,
    },
    /// Same as `Binop` but `rhs` is a literal immediate.
    BinopI {
        op: BinOp,
        lhs: ValueId,
        rhs_imm: i64,
    },
    /// Two's-complement integer negation of the full 64-bit operand,
    /// `0 - value` modulo 2^64 (C99 6.5.3.3p3 over the promoted operand;
    /// the negation of the type minimum wraps to itself). Lowers to one
    /// `neg`. A narrow result is renormalized by the `Extend` the walker
    /// emits after it, as it is for the other width-preserving binops.
    Neg(ValueId),
    /// Unary floating-point negation.
    Fneg(ValueId),
    /// Fused multiply-add computed with a single rounding (C99 6.5p8,
    /// FP_CONTRACT). The value is
    /// `(neg_product ? -(a*b) : a*b) + (neg_addend ? -c : c)`. Produced
    /// by `fma` from an `fadd` / `fsub` whose single-use operand is
    /// an `fmul` of the same floating-point width; the result's width
    /// follows the contracted `fadd` / `fsub` (tracked in `f32_values`).
    /// The four sign combinations map to the host fmadd / fmsub /
    /// fnmadd / fnmsub family.
    Fma {
        a: ValueId,
        b: ValueId,
        c: ValueId,
        neg_product: bool,
        neg_addend: bool,
    },
    /// Integer multiply-accumulate: `c + (neg_product ? -(a*b) : a*b)`,
    /// computed in 64 bits. Produced by `mul_add` from an `Add` / `Sub`
    /// whose single-use operand is a `Mul`; two's-complement multiply
    /// and add are exact modulo 2^64, so the fused form equals the
    /// pair bit for bit. Lowers to one `madd` / `msub` on AArch64 and
    /// to `imul` plus `add` / `sub` on x86-64.
    MulAdd {
        a: ValueId,
        b: ValueId,
        c: ValueId,
        neg_product: bool,
    },
    /// `lhs <op> (rhs <shift> amount)` in 64 bits: an `Add`, `Sub`, `And`,
    /// `Or` or `Xor` of a `Shl`, `Shr` or `Shru` by 1..=63, one AArch64
    /// shifted-register instruction (`passes::shifted_operand`).
    ShiftOp {
        op: BinOp,
        lhs: ValueId,
        rhs: ValueId,
        shift: BinOp,
        amount: u8,
    },
    /// Bits `lsb..lsb + width` of `value`, sign- or zero-extended, `width` in
    /// 1..=63 and `lsb + width <= 64`: AArch64 SBFX / UBFX (`passes::bit_field`).
    BitField {
        value: ValueId,
        lsb: u8,
        width: u8,
        signed: bool,
    },
    /// The quotient of the unsigned 128-bit `hi:lo` by `divisor`, for `hi <
    /// divisor`: x86_64 `div` of rdx:rax (`irgen::int128`).
    Udiv128 {
        hi: ValueId,
        lo: ValueId,
        divisor: ValueId,
    },
    /// Sign-extend the low bytes of `value` to 64 bits: discard the
    /// bits above `kind`'s width and replicate the sign bit, the fused
    /// `trunc; sext` that lowers to one `sxtb`/`sxth`/`sxtw` (AArch64)
    /// or `movsx`/`movsxd` (x86-64). The width comes from `kind`, one
    /// of the signed narrow kinds (`I8`, `I16`, `I32`). Two origins,
    /// one operation:
    ///   * widening a signed narrow load (C99 6.3.1.3) -- promotion
    ///     lifts a narrow local slot whose frame round-trip sign
    ///     extended, or a load feeds a 64-bit use;
    ///   * renormalizing a signed integer result to its declared
    ///     width after a 64-bit computation (C99 6.5p5), from a
    ///     `Renormalize` node or a `Shl K; Shr K` pair.
    /// `nsw` marks the renormalization of an operation whose overflow is
    /// undefined (`+ - *`, unary `-`, and the step a marked
    /// [`Self::StoreLocal`] stores, without `-fwrapv`): in a defined
    /// execution `value` fits `kind`. Two copies merge to the conjunction
    /// of their marks.
    Extend {
        value: ValueId,
        kind: LoadKind,
        nsw: bool,
    },
    /// Reverse the low `width` bytes of `value` (`__builtin_bswap16/32/64`,
    /// C99 has no operator; the builtin is the existing practice). `width`
    /// is 2, 4, or 8. Operand bits above `width * 8` do not affect the
    /// result; the reversed bytes are zero-extended to 64 bits. Lowers to
    /// the byte-reversal instruction (`bswap` / `rev`); the 16-bit form
    /// needs one extra instruction to zero the upper bits.
    Bswap { value: ValueId, width: u8 },
    /// Count the bits of the low `width` bytes of `value` that `op` names
    /// (`__builtin_clz` / `ctz` / `popcount`, GNU C builtins; C99 has no
    /// operator). `width` is 4 or 8; operand bits above `width * 8` do not
    /// affect the result. A leading or trailing count of 0 is `width * 8`,
    /// so the result is in `0..=width * 8`, zero-extended to 64 bits.
    BitCount {
        op: BitCountOp,
        value: ValueId,
        width: u8,
    },
    /// Register-to-register copy of `value`, with `is_fp` naming the
    /// bank the copy runs in (the operand's own bank, which the
    /// instruction cannot otherwise be asked for). Emitted by the
    /// live-range split to give a value a second, shorter range the
    /// allocator can place independently; the copy is bit-exact, so a
    /// single-precision operand keeps its pattern.
    Copy { value: ValueId, is_fp: bool },
    /// Floating-point <-> integer cast.
    FpCast { kind: FpCastKind, value: ValueId },
    /// Direct call to a c5 user function at ent_pc `target_pc`.
    /// The call site marshals the arguments of `call` per the host ABI;
    /// the per-arch emit picks per-arg placements. The instruction's
    /// defined value is the call's return slot.
    Call {
        target_pc: usize,
        call: alloc::boxed::Box<CallOperands>,
    },
    /// Indirect call: the target's address comes from `target`
    /// (typically the loaded value of a function pointer). Args
    /// flow through the same planner.
    CallIndirect {
        target: ValueId,
        call: alloc::boxed::Box<CallOperands>,
    },
    /// External library call. Its `call` leaves `callee_conv` and `parts`
    /// at their defaults, which no lowering of a library call reads; the
    /// binding's signature sets its variadic flag and `fixed_args` before
    /// allocation.
    CallExt {
        binding_idx: i64,
        call: alloc::boxed::Box<CallOperands>,
    },
    /// Whole-object zero fill: `size` bytes at `dst` become zero. What
    /// an assignment from a zero image lowers to once the image is not
    /// built; `align` is what `dst` is known to satisfy. Has no value.
    Mzero { dst: ValueId, size: i64, align: u32 },
    /// Whole-struct memory copy. Never names a volatile-qualified object:
    /// the walker lowers a copy to or from one to volatile `Load` / `Store`
    /// pairs, so every read and write of it stays an access (C99 6.7.3p6).
    Mcpy {
        dst: ValueId,
        src: ValueId,
        size: i64,
        /// Alignment both endpoints are known to satisfy, in bytes: the
        /// aggregate type's alignment, or a larger value the walker can
        /// prove (a frame slot and a `.data` staging offset are both
        /// 8-aligned). The per-arch lowering caps its transfer width at
        /// this under `-mstrict-align`; without the flag it copies in
        /// 8-byte units regardless.
        align: u32,
    },
    /// Atomic read-modify-write on the `width`-byte object at `addr`
    /// (C11 7.17.7.2-7.17.7.5), carrying `order`. `op` selects the
    /// operator; the operand is `value`. The defined value is the
    /// object's prior contents (C11 7.17.7p2), of which only the low
    /// `width` bytes are defined. One instruction on aarch64, the LSE
    /// `LDADD` / `LDCLR` / `LDEOR` / `LDSET` / `SWP` with the order's
    /// acquire and release bits (ARM ARM C6.2); on x86_64 `LOCK XADD`,
    /// `XCHG`, and for the bitwise operators a `LOCK` op when the prior
    /// contents are unread, else a `LOCK CMPXCHG` retry (Intel SDM Vol.2).
    AtomicRmw {
        op: AtomicRmwOp,
        addr: ValueId,
        value: ValueId,
        width: u8,
        order: MemOrder,
    },
    /// Atomic compare-and-exchange on the `width`-byte object at `addr`
    /// (C11 7.17.7.4): the low `width` bytes of `*addr` are compared with
    /// those of `expected` and on a match replaced by those of `desired`.
    /// The defined value is the prior contents, zero-extended; the
    /// exchange happened when they equal `expected`'s low bytes. `order`
    /// is the one the instruction carries on either outcome
    /// ([`MemOrder::with_failure`]). `CAS` on aarch64 (LSE), `LOCK
    /// CMPXCHG` on x86_64.
    AtomicCas {
        addr: ValueId,
        expected: ValueId,
        desired: ValueId,
        width: u8,
        order: MemOrder,
    },
    /// Atomic compare-and-exchange on the 16-byte object at `addr` (C11
    /// 7.17.7.4): `expected` and `desired` are the addresses of 16-byte
    /// objects holding the comparand and the replacement. On a mismatch
    /// the prior contents are written to the object at `expected`. The
    /// defined value is 1 on a match, else 0. `LOCK CMPXCHG16B` on
    /// x86_64, `CASP` with the order's acquire and release bits on
    /// aarch64 (LSE).
    AtomicCas16 {
        addr: ValueId,
        expected: ValueId,
        desired: ValueId,
        order: MemOrder,
    },
    /// Atomic load of the `width`-byte object at `addr` (C11 7.17.7.2),
    /// zero-extended. `order` selects the access: on aarch64 a plain
    /// load for relaxed, the RCpc `ldapr` for acquire and `ldar` for
    /// seq_cst; on x86_64 a plain `mov` for every order, which is an
    /// acquire and, against the `xchg` seq_cst store, sequentially
    /// consistent. Never pure: an atomic access happens whatever its
    /// order (C11 7.17.3p16).
    AtomicLoad {
        addr: ValueId,
        width: u8,
        order: MemOrder,
    },
    /// Atomic store of the low `width` bytes of `value` to `addr` (C11
    /// 7.17.7.1). Defines no value. On aarch64 a plain store for
    /// relaxed and `stlr` otherwise; on x86_64 a plain `mov`, which is
    /// a release, and `xchg` for seq_cst.
    AtomicStore {
        addr: ValueId,
        value: ValueId,
        width: u8,
        order: MemOrder,
    },
    /// Compiler-builtin intrinsic. The discriminant is the
    /// `Intrinsic` enum value. Single-arg intrinsics carry one
    /// element in `args`; two-arg intrinsics (longjmp, va_start,
    /// va_copy) carry two elements with `args[0]` the pushed
    /// first arg and `args[1]` the accumulator-resident second
    /// arg. Most intrinsics return a value (alloca's new pointer,
    /// setjmp's 0-on-initial-call); longjmp does not return at
    /// all.
    Intrinsic { kind: i64, args: Vec<ValueId> },
    /// One x86 SIMD instruction. `op` indexes
    /// [`crate::badc_codegen::x86_simd::OPS`]; `imm` is the encoded immediate, or
    /// `None` for a shift whose count is not a constant. `args` start with
    /// the destination address (the pointer operand for a store) and
    /// continue with the sources: an address for a 128-bit operand, the
    /// value itself for a pointer or integer one. Defines no SSA value --
    /// the result is written through the destination address.
    Simd {
        op: u32,
        imm: Option<u8>,
        args: Vec<ValueId>,
    },
    /// The GNU vector extension's element-wise `op` over two vectors of
    /// `bytes` bytes, 16 held as `V128` values and 8 as the `F64` bits of a
    /// floating-point register, `lane` naming the element type: the integer
    /// `Add`, `Sub`, `Mul`, `And`, `Or` and `Xor`, wrapping, and the
    /// floating `Fadd`, `Fsub`, `Fmul` and `Fdiv`. Defines the result in
    /// the operands' form. The walker emits one only where
    /// [`VecLane::binop_in_one_instruction`] holds for the target.
    VecBinop {
        op: BinOp,
        lane: VecLane,
        bytes: u8,
        lhs: ValueId,
        rhs: ValueId,
    },
    /// The vector value `vec` of `bytes` bytes with the lane at byte `off`
    /// replaced by `value` stored as `kind` (an integer or `F32` / `F64`
    /// kind, or `V128` for a 128-bit part of a wider vector; `off` a
    /// multiple of its width); `vec` an `Undef` leaves the other lanes
    /// unspecified. `vector_slots` makes a lane store into a promoted
    /// vector object one.
    VecInsert {
        vec: ValueId,
        value: ValueId,
        off: u8,
        kind: StoreKind,
        bytes: u8,
    },
    /// The `bytes`-byte vector with every lane `value` stored as `kind`
    /// (an integer kind, `F32` or `F64`): `dup`, `vpbroadcast*`.
    /// `vector_slots` makes one of inserts of one value into every lane.
    VecSplat {
        value: ValueId,
        kind: StoreKind,
        bytes: u8,
    },
    /// The `bytes`-byte vector with every lane `imm` stored as the integer
    /// `kind`: a splat of a constant, which needs no general register --
    /// `pxor` / `movi #0` for zero, `pcmpeqd` / `movi` of 0xff bytes for
    /// all ones.
    VecConst {
        imm: i64,
        kind: StoreKind,
        bytes: u8,
    },
    /// `a` when `cond` is nonzero, else `b`, both computed, of an integer
    /// kind, `F32` or `F64`: `csel`, `fcsel` or `cmov`.
    Select {
        cond: ValueId,
        a: ValueId,
        b: ValueId,
        kind: LoadKind,
    },
    /// The lane at byte `off` of the vector value `vec` of `bytes` bytes,
    /// read as `kind` would read it from memory; `V128` reads a 128-bit
    /// part of a wider vector.
    VecExtract {
        vec: ValueId,
        off: u8,
        kind: LoadKind,
        bytes: u8,
    },
    /// [`Inst::Simd`] on values, as `passes::simd_values` rewrites
    /// it under `-O`: `args` are the sources, a 128-bit operand as a `V128`
    /// value and an integer one as itself, and the instruction defines its
    /// result, a `V128` value for a row returning a vector and an integer
    /// otherwise. Never a load, a store or `rdrand`.
    SimdVal {
        op: u32,
        imm: Option<u8>,
        args: Vec<ValueId>,
    },
    /// GNU C extended inline asm with operands (`asm(template : outputs :
    /// inputs : clobbers)`). `asm` carries the template, per-operand
    /// constraints, and clobbers; `args` is parallel to `asm.operands`
    /// and holds each operand's SSA value -- the destination address for
    /// an output, the value for an input. Every arg is a read for
    /// liveness; outputs are stored through their addresses but for a value
    /// output ([`AsmOperand::value`]). The per-arch lowering assigns a
    /// machine register to each register operand per its constraint,
    /// loads the inputs, encodes the register-concrete template, and
    /// stores the outputs back through their addresses.
    InlineAsm {
        asm: alloc::boxed::Box<AsmBlock>,
        args: Vec<ValueId>,
    },
    /// Marks the function as using `alloca` / VLAs when non-zero: the
    /// frame slot the parser reserves for the alloca bookkeeping, a
    /// negative offset like every slot reference. The body moves sp at
    /// runtime, so the codegen switches spill addressing to the frame
    /// pointer. Zero means no alloca. Produces no SSA value.
    AllocaInit(i64),
    /// End of the lifetime of the automatic object based at this frame
    /// slot (C99 6.2.4p2): control has left the block the object was
    /// declared in, so no access to its storage is defined from here,
    /// whatever its address reached. Emitted by the walker at each block
    /// exit; read by `ssa::slot_coalesce`, which bounds an escaped
    /// object's storage lifetime with it. Produces no SSA value and no
    /// code. Dropping a marker is conservative -- it leaves the object
    /// live to the end of the function -- so a pass may delete one, but
    /// a pass that renumbers slot offsets must carry it.
    LifetimeEnd(i64),
    /// The i-th declared parameter's incoming value, tagged with
    /// the parameter's natural load width. The walker emits one
    /// per non-relocated integer parameter on a non-variadic,
    /// non-struct-returning function so mem2reg sees a reaching
    /// store to the c5 cdecl arg slot. The per-arch emit moves
    /// the incoming argument register into the allocator's
    /// chosen `Place` (x0..x7 on AAPCS64; rdi rsi rdx rcx r8 r9 on
    /// System V x86_64; rcx rdx r8 r9 on Win64), sign-extending
    /// the low `kind` bytes to 64 bits for narrow integer kinds
    /// so the value held in the register is canonically
    /// sign-extended per C99 6.3.1.3. Downstream `Inst::Extend`
    /// sites that mem2reg inserts for the LoadLocal -> Extend
    /// rewrite then collapse to a plain copy when their kind
    /// matches the ParamRef's kind.
    ParamRef { idx: u32, kind: LoadKind },
    /// Register `part` of aggregate parameter `idx`, which the host ABI
    /// passes in registers: the k-th eightbyte or floating-point member
    /// of `agg_descs[param_aggs[idx]]`, as a value of `kind`'s bank
    /// (`abi_classify::register_parts`). `passes::agg_parts` emits one
    /// per register for a parameter it takes out of its frame object,
    /// whose `param_local_slots` entry is then 0.
    ParamPart { idx: u32, part: u8, kind: LoadKind },
    /// The value a call left in its `slot`-th result register of `kind`'s
    /// bank: part of an aggregate the host ABI returns in registers, which
    /// `passes::agg_parts` stores into the call's result temporary in the
    /// tape, leaving the call no `ret_slot_local`. It follows its call in
    /// the block with nothing between them that writes the result
    /// registers; the allocator keeps what does stand there off them.
    RetPart { slot: u8, kind: LoadKind },
    /// Value output `op` past the first of the inline asm statement it
    /// follows (after other `AsmOut`s of it) in its block; the lowering
    /// leaves it in a `kind` register. Emits nothing.
    AsmOut { op: u8, kind: LoadKind },
    /// The aggregate `agg_descs[desc]` as the values of its register
    /// parts in class order, bit `k` of `fp_mask` set where part `k` is
    /// floating-point (a calling convention passes an aggregate in a few
    /// registers), for a `Terminator::Return` or a call argument in
    /// registers. Produces no value. Ahead of a return, the last
    /// instruction of its block, so the parts are still in their places
    /// when the return moves them.
    AggParts {
        desc: u32,
        parts: Vec<ValueId>,
        fp_mask: u64,
    },
    /// SSA phi: at a join block where a promoted slot has more
    /// than one reaching definition, mem2reg synthesizes one of
    /// these per slot to merge the predecessors' incoming
    /// values. `incoming` records one `(predecessor_block,
    /// reaching_value)` pair per predecessor in the same order
    /// as `Block::predecessors()` so the per-arch emit's
    /// predecessor-exit `mov phi_dst, source` lookup is
    /// positional. `kind` records the merged value's width so
    /// the allocator can pick the integer-vs-FP bank. The
    /// IR-position emit is a no-op: by the time control reaches
    /// the phi position the value is already in the phi's
    /// allocated `Place`, placed there by a `mov` emitted at
    /// each predecessor block's terminator. C99 6.9.1p11
    /// (parameters are modifiable lvalues) and the underlying
    /// SSA construction (Cytron et al.) justify the
    /// representation; the same shape covers any multiply-
    /// assigned scalar local.
    Phi {
        incoming: Vec<(BlockId, ValueId)>,
        kind: LoadKind,
    },
}

impl Inst {
    /// The SVE kind of the value the inst defines: that of an `SveLoadZ`
    /// or `SveLoadP` intrinsic, or of a phi, parameter or call result of an
    /// SVE kind.
    pub(crate) fn sve_kind(&self) -> Option<LoadKind> {
        use crate::badc_codegen::op::Intrinsic as I;
        match self {
            Inst::Phi { kind, .. } | Inst::ParamRef { kind, .. } | Inst::RetPart { kind, .. }
                if kind.is_sve() =>
            {
                Some(*kind)
            }
            Inst::Intrinsic { kind, .. } => I::from_i64(*kind)?.sve_result(),
            Inst::SimdVal { op, .. } => crate::badc_codegen::simd::sve_result(*op),
            _ => None,
        }
    }

    /// Whether the instruction raises a floating-point exception flag or
    /// reads a floating-point control mode (C17 7.6, F.9.1): floating
    /// arithmetic and comparisons, scalar or vector, a fused multiply-add,
    /// and every conversion but a bit move. A SIMD row is taken as one.
    pub(crate) fn touches_fenv(&self) -> bool {
        match self {
            Inst::Binop { op, .. } | Inst::BinopI { op, .. } | Inst::VecBinop { op, .. } => {
                is_fp_op(*op)
            }
            Inst::FpCast { kind, .. } => !matches!(kind, FpCastKind::FpBits | FpCastKind::BitsFp),
            Inst::Fma { .. } | Inst::SimdVal { .. } => true,
            _ => false,
        }
    }

    /// Whether the inst's only effect is defining its result, so it can be
    /// dropped when nothing reads that result. The allocator's use-count
    /// fixed point and the per-arch emit's dead-value skip must agree on
    /// this: an inst pure to one and not the other loses its operands'
    /// materialization yet is still emitted, so the access reads whatever
    /// the operand register happens to hold.
    ///
    /// A volatile load is an access the abstract machine performs even
    /// when the value is unused (C99 5.1.2.3p2, 6.7.3p6), so it is never
    /// pure.
    pub(crate) fn is_pure(&self) -> bool {
        matches!(
            self,
            Inst::Imm(_)
                | Inst::Undef
                | Inst::ImmData(_)
                | Inst::ImmCode(_)
                | Inst::ImmExtCode(_)
                | Inst::LocalAddr(_)
                | Inst::TlsAddr(_)
                | Inst::ParentLocalAddr { .. }
                | Inst::Load {
                    volatile: false,
                    ..
                }
                | Inst::LoadLocal {
                    volatile: false,
                    ..
                }
                | Inst::SegLoad {
                    volatile: false,
                    ..
                }
                | Inst::LoadIndexed { .. }
                | Inst::Binop { .. }
                | Inst::BinopI { .. }
                | Inst::Neg(_)
                | Inst::Fneg(_)
                | Inst::Fma { .. }
                | Inst::MulAdd { .. }
                | Inst::ShiftOp { .. }
                | Inst::BitField { .. }
                | Inst::Udiv128 { .. }
                | Inst::FpCast { .. }
                | Inst::Extend { .. }
                | Inst::Bswap { .. }
                | Inst::BitCount { .. }
                | Inst::Copy { .. }
                | Inst::ParamPart { .. }
                | Inst::RetPart { .. }
                | Inst::AsmOut { .. }
                | Inst::SimdVal { .. }
                | Inst::VecBinop { .. }
                | Inst::VecInsert { .. }
                | Inst::VecSplat { .. }
                | Inst::VecConst { .. }
                | Inst::VecExtract { .. }
                | Inst::Select { .. }
        ) || matches!(self, Inst::InlineAsm { asm, .. } if asm.is_pure_value())
    }

    /// Whether the inst may write memory, or transfer control to code that
    /// can, so a load of any address may read something else after it.
    /// An atomic load is an ordering point after which another thread's
    /// writes may be visible (C11 5.1.2.4); the end of an object's
    /// lifetime ends what a load of it may read; an x86 SIMD instruction
    /// in its memory form writes its result through an address.
    pub(crate) fn may_write_memory(&self) -> bool {
        matches!(
            self,
            Inst::Store { .. }
                | Inst::StoreLocal { .. }
                | Inst::StoreIndexed { .. }
                | Inst::SegStore { .. }
                | Inst::Call { .. }
                | Inst::CallIndirect { .. }
                | Inst::CallExt { .. }
                | Inst::Mcpy { .. }
                | Inst::Mzero { .. }
                | Inst::AtomicRmw { .. }
                | Inst::AtomicCas { .. }
                | Inst::AtomicCas16 { .. }
                | Inst::AtomicLoad { .. }
                | Inst::AtomicStore { .. }
                | Inst::Intrinsic { .. }
                | Inst::Simd { .. }
                | Inst::InlineAsm { .. }
                | Inst::AllocaInit(_)
                | Inst::LifetimeEnd(_)
        )
    }

    /// True for the end-of-lifetime marker, which states a fact about
    /// frame storage and issues no code: every size budget measured in
    /// emitted instructions leaves it out.
    pub(crate) fn is_lifetime_marker(&self) -> bool {
        matches!(self, Inst::LifetimeEnd(_))
    }

    /// A call's operands.
    pub(crate) fn call_operands(&self) -> Option<&CallOperands> {
        match self {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => Some(call),
            _ => None,
        }
    }

    /// The convention a call's callee follows, the target's own for a
    /// library import.
    pub(crate) fn call_conv(&self) -> Option<crate::badc_codegen::target::CallConv> {
        match self {
            Inst::Call { call, .. } | Inst::CallIndirect { call, .. } => {
                let CallOperands { callee_conv, .. } = &**call;
                Some(*callee_conv)
            }
            Inst::CallExt { .. } => Some(crate::badc_codegen::target::CallConv::Target),
            _ => None,
        }
    }

    /// Variant name for diagnostics. Exhaustive so a new variant is
    /// named rather than reported as an unknown.
    pub(crate) fn variant_name(&self) -> &'static str {
        match self {
            Inst::Imm(_) => "Imm",
            Inst::Undef => "Undef",
            Inst::ExceptionCode => "ExceptionCode",
            Inst::ImmData(_) => "ImmData",
            Inst::ImmCode(_) => "ImmCode",
            Inst::ImmExtCode(_) => "ImmExtCode",
            Inst::BlockAddr(_) => "BlockAddr",
            Inst::LocalAddr(_) => "LocalAddr",
            Inst::TlsAddr(_) => "TlsAddr",
            Inst::ParentLocalAddr { .. } => "ParentLocalAddr",
            Inst::Load { .. } => "Load",
            Inst::Store { .. } => "Store",
            Inst::SegLoad { .. } => "SegLoad",
            Inst::SegStore { .. } => "SegStore",
            Inst::LoadLocal { .. } => "LoadLocal",
            Inst::StoreLocal { .. } => "StoreLocal",
            Inst::LoadIndexed { .. } => "LoadIndexed",
            Inst::StoreIndexed { .. } => "StoreIndexed",
            Inst::Binop { .. } => "Binop",
            Inst::BinopI { .. } => "BinopI",
            Inst::Neg(_) => "Neg",
            Inst::Fneg(_) => "Fneg",
            Inst::Fma { .. } => "Fma",
            Inst::MulAdd { .. } => "MulAdd",
            Inst::ShiftOp { .. } => "ShiftOp",
            Inst::BitField { .. } => "BitField",
            Inst::Udiv128 { .. } => "Udiv128",
            Inst::Extend { .. } => "Extend",
            Inst::Bswap { .. } => "Bswap",
            Inst::BitCount { .. } => "BitCount",
            Inst::Copy { .. } => "Copy",
            Inst::FpCast { .. } => "FpCast",
            Inst::Call { .. } => "Call",
            Inst::CallIndirect { .. } => "CallIndirect",
            Inst::CallExt { .. } => "CallExt",
            Inst::Mcpy { .. } => "Mcpy",
            Inst::Mzero { .. } => "Mzero",
            Inst::AtomicRmw { .. } => "AtomicRmw",
            Inst::AtomicCas { .. } => "AtomicCas",
            Inst::AtomicCas16 { .. } => "AtomicCas16",
            Inst::AtomicLoad { .. } => "AtomicLoad",
            Inst::AtomicStore { .. } => "AtomicStore",
            Inst::Intrinsic { .. } => "Intrinsic",
            Inst::Simd { .. } => "Simd",
            Inst::SimdVal { .. } => "SimdVal",
            Inst::VecBinop { .. } => "VecBinop",
            Inst::VecInsert { .. } => "VecInsert",
            Inst::VecSplat { .. } => "VecSplat",
            Inst::VecConst { .. } => "VecConst",
            Inst::VecExtract { .. } => "VecExtract",
            Inst::Select { .. } => "Select",
            Inst::InlineAsm { .. } => "InlineAsm",
            Inst::AllocaInit(_) => "AllocaInit",
            Inst::LifetimeEnd(_) => "LifetimeEnd",
            Inst::ParamRef { .. } => "ParamRef",
            Inst::ParamPart { .. } => "ParamPart",
            Inst::RetPart { .. } => "RetPart",
            Inst::AsmOut { .. } => "AsmOut",
            Inst::AggParts { .. } => "AggParts",
            Inst::Phi { .. } => "Phi",
        }
    }

    /// Apply `f` to every `ValueId` operand the inst references.
    ///
    /// This and [`Self::for_each_operand_mut`] are the one definition of
    /// which fields are operands. Both matches are exhaustive, so a new
    /// variant does not compile until its operands are routed here; a
    /// hand-maintained copy that misses a variant silently leaves its
    /// operands out of use counts and renumbering.
    pub(crate) fn for_each_operand(&self, mut f: impl FnMut(ValueId)) {
        match self {
            Inst::Imm(_)
            | Inst::Undef
            | Inst::ExceptionCode
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::BlockAddr(_)
            | Inst::LocalAddr(_)
            | Inst::TlsAddr(_)
            | Inst::LoadLocal { .. }
            | Inst::AllocaInit(_)
            | Inst::LifetimeEnd(_)
            | Inst::ParamRef { .. }
            | Inst::ParamPart { .. }
            | Inst::RetPart { .. }
            | Inst::AsmOut { .. } => {}
            Inst::AggParts { parts, .. } => parts.iter().for_each(|&v| f(v)),
            Inst::Load { addr, .. } => f(*addr),
            Inst::Store { addr, value, .. } => {
                f(*addr);
                f(*value);
            }
            Inst::SegLoad { addr, .. } => f(*addr),
            Inst::SegStore { addr, value, .. } => {
                f(*addr);
                f(*value);
            }
            Inst::StoreLocal { value, .. } => f(*value),
            Inst::LoadIndexed { base, index, .. } => {
                f(*base);
                f(*index);
            }
            Inst::StoreIndexed {
                base, index, value, ..
            } => {
                f(*base);
                f(*index);
                f(*value);
            }
            Inst::Binop { lhs, rhs, .. }
            | Inst::ShiftOp { lhs, rhs, .. }
            | Inst::VecBinop { lhs, rhs, .. }
            | Inst::VecInsert {
                vec: lhs,
                value: rhs,
                ..
            } => {
                f(*lhs);
                f(*rhs);
            }
            Inst::VecExtract { vec, .. } => f(*vec),
            Inst::VecSplat { value, .. } => f(*value),
            Inst::VecConst { .. } => {}
            Inst::Select { cond, a, b, .. } => {
                f(*cond);
                f(*a);
                f(*b);
            }
            Inst::BinopI { lhs, .. } | Inst::BitField { value: lhs, .. } => f(*lhs),
            Inst::Neg(v) | Inst::Fneg(v) | Inst::ParentLocalAddr { establisher: v, .. } => f(*v),
            Inst::Fma { a, b, c, .. } | Inst::MulAdd { a, b, c, .. } => {
                f(*a);
                f(*b);
                f(*c);
            }
            Inst::Udiv128 { hi, lo, divisor } => {
                f(*hi);
                f(*lo);
                f(*divisor);
            }
            Inst::Extend { value, .. } => f(*value),
            Inst::Bswap { value, .. } | Inst::BitCount { value, .. } => f(*value),
            Inst::Copy { value, .. } => f(*value),
            Inst::FpCast { value, .. } => f(*value),
            Inst::Call { call, .. } => {
                let CallOperands { args, parts, .. } = &**call;
                for &a in args.iter().chain(parts) {
                    f(a);
                }
            }
            Inst::CallExt { call, .. } => {
                let CallOperands { args, parts, .. } = &**call;
                for &a in args.iter().chain(parts) {
                    f(a);
                }
            }
            Inst::Intrinsic { args, .. } | Inst::Simd { args, .. } | Inst::SimdVal { args, .. } => {
                for &a in args {
                    f(a);
                }
            }
            // A static operand is formed at the site, not read from a place.
            Inst::InlineAsm { asm, args } => {
                for (i, &a) in args.iter().enumerate() {
                    if a != NO_VALUE && !asm.operands.get(i).is_some_and(|op| op.static_arg) {
                        f(a);
                    }
                }
            }
            Inst::CallIndirect { target, call, .. } => {
                let CallOperands { args, parts, .. } = &**call;
                f(*target);
                for &a in args.iter().chain(parts) {
                    f(a);
                }
            }
            Inst::Mcpy { dst, src, .. } => {
                f(*dst);
                f(*src);
            }
            Inst::Mzero { dst, .. } => f(*dst),
            Inst::AtomicRmw { addr, value, .. } | Inst::AtomicStore { addr, value, .. } => {
                f(*addr);
                f(*value);
            }
            Inst::AtomicLoad { addr, .. } => f(*addr),
            Inst::AtomicCas {
                addr,
                expected,
                desired,
                ..
            }
            | Inst::AtomicCas16 {
                addr,
                expected,
                desired,
                ..
            } => {
                f(*addr);
                f(*expected);
                f(*desired);
            }
            Inst::Phi { incoming, .. } => {
                for (_, v) in incoming {
                    f(*v);
                }
            }
        }
    }

    /// Apply `f` to every `ValueId` operand in place. Mutable counterpart
    /// of [`Self::for_each_operand`]; the two visit the same fields in the
    /// same order.
    pub(crate) fn for_each_operand_mut(&mut self, mut f: impl FnMut(&mut ValueId)) {
        match self {
            Inst::Imm(_)
            | Inst::Undef
            | Inst::ExceptionCode
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::BlockAddr(_)
            | Inst::LocalAddr(_)
            | Inst::TlsAddr(_)
            | Inst::LoadLocal { .. }
            | Inst::AllocaInit(_)
            | Inst::LifetimeEnd(_)
            | Inst::ParamRef { .. }
            | Inst::ParamPart { .. }
            | Inst::RetPart { .. }
            | Inst::AsmOut { .. } => {}
            Inst::AggParts { parts, .. } => parts.iter_mut().for_each(f),
            Inst::Load { addr, .. } => f(addr),
            Inst::Store { addr, value, .. } => {
                f(addr);
                f(value);
            }
            Inst::SegLoad { addr, .. } => f(addr),
            Inst::SegStore { addr, value, .. } => {
                f(addr);
                f(value);
            }
            Inst::StoreLocal { value, .. } => f(value),
            Inst::LoadIndexed { base, index, .. } => {
                f(base);
                f(index);
            }
            Inst::StoreIndexed {
                base, index, value, ..
            } => {
                f(base);
                f(index);
                f(value);
            }
            Inst::Binop { lhs, rhs, .. }
            | Inst::ShiftOp { lhs, rhs, .. }
            | Inst::VecBinop { lhs, rhs, .. }
            | Inst::VecInsert {
                vec: lhs,
                value: rhs,
                ..
            } => {
                f(lhs);
                f(rhs);
            }
            Inst::VecExtract { vec, .. } => f(vec),
            Inst::VecSplat { value, .. } => f(value),
            Inst::VecConst { .. } => {}
            Inst::Select { cond, a, b, .. } => {
                f(cond);
                f(a);
                f(b);
            }
            Inst::BinopI { lhs, .. } | Inst::BitField { value: lhs, .. } => f(lhs),
            Inst::Neg(v) | Inst::Fneg(v) | Inst::ParentLocalAddr { establisher: v, .. } => f(v),
            Inst::Fma { a, b, c, .. } | Inst::MulAdd { a, b, c, .. } => {
                f(a);
                f(b);
                f(c);
            }
            Inst::Udiv128 { hi, lo, divisor } => {
                f(hi);
                f(lo);
                f(divisor);
            }
            Inst::Extend { value, .. } => f(value),
            Inst::Bswap { value, .. } | Inst::BitCount { value, .. } => f(value),
            Inst::Copy { value, .. } => f(value),
            Inst::FpCast { value, .. } => f(value),
            Inst::Call { call, .. } => {
                let CallOperands { args, parts, .. } = &mut **call;
                for a in args.iter_mut().chain(parts) {
                    f(a);
                }
            }
            Inst::CallExt { call, .. } => {
                let CallOperands { args, parts, .. } = &mut **call;
                for a in args.iter_mut().chain(parts) {
                    f(a);
                }
            }
            Inst::Intrinsic { args, .. } | Inst::Simd { args, .. } | Inst::SimdVal { args, .. } => {
                for a in args {
                    f(a);
                }
            }
            Inst::InlineAsm { args, .. } => {
                for a in args.iter_mut().filter(|a| **a != NO_VALUE) {
                    f(a);
                }
            }
            Inst::CallIndirect { target, call, .. } => {
                let CallOperands { args, parts, .. } = &mut **call;
                f(target);
                for a in args.iter_mut().chain(parts) {
                    f(a);
                }
            }
            Inst::Mcpy { dst, src, .. } => {
                f(dst);
                f(src);
            }
            Inst::Mzero { dst, .. } => f(dst),
            Inst::AtomicRmw { addr, value, .. } | Inst::AtomicStore { addr, value, .. } => {
                f(addr);
                f(value);
            }
            Inst::AtomicLoad { addr, .. } => f(addr),
            Inst::AtomicCas {
                addr,
                expected,
                desired,
                ..
            }
            | Inst::AtomicCas16 {
                addr,
                expected,
                desired,
                ..
            } => {
                f(addr);
                f(expected);
                f(desired);
            }
            Inst::Phi { incoming, .. } => {
                for (_, v) in incoming {
                    f(v);
                }
            }
        }
    }
}

/// The element type of a 16-byte vector operation: its width and whether it
/// is a floating type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum VecLane {
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
}

impl VecLane {
    pub(crate) fn bytes(self) -> u8 {
        match self {
            VecLane::I8 => 1,
            VecLane::I16 => 2,
            VecLane::I32 | VecLane::F32 => 4,
            VecLane::I64 | VecLane::F64 => 8,
        }
    }

    pub(crate) fn is_float(self) -> bool {
        matches!(self, VecLane::F32 | VecLane::F64)
    }

    /// Narrower than the 64-bit scalar register width SSA integer ops run at.
    pub(crate) fn is_narrow_int(self) -> bool {
        matches!(self, VecLane::I8 | VecLane::I16 | VecLane::I32)
    }

    pub(crate) fn matches_load_kind(self, kind: LoadKind) -> bool {
        Self::from_load_kind(kind) == Some(self)
    }

    pub(crate) fn from_store_kind(kind: StoreKind) -> Option<Self> {
        match kind {
            StoreKind::I8 => Some(VecLane::I8),
            StoreKind::I16 => Some(VecLane::I16),
            StoreKind::I32 => Some(VecLane::I32),
            StoreKind::I64 => Some(VecLane::I64),
            StoreKind::F32 => Some(VecLane::F32),
            StoreKind::F64 => Some(VecLane::F64),
            _ => None,
        }
    }

    pub(crate) fn from_load_kind(kind: LoadKind) -> Option<Self> {
        match kind {
            LoadKind::I8 | LoadKind::U8 => Some(VecLane::I8),
            LoadKind::I16 | LoadKind::U16 => Some(VecLane::I16),
            LoadKind::I32 | LoadKind::U32 => Some(VecLane::I32),
            LoadKind::I64 => Some(VecLane::I64),
            LoadKind::F32 => Some(VecLane::F32),
            LoadKind::F64 => Some(VecLane::F64),
            _ => None,
        }
    }

    pub(crate) fn store_kind(self) -> StoreKind {
        match self {
            VecLane::I8 => StoreKind::I8,
            VecLane::I16 => StoreKind::I16,
            VecLane::I32 => StoreKind::I32,
            VecLane::I64 => StoreKind::I64,
            VecLane::F32 => StoreKind::F32,
            VecLane::F64 => StoreKind::F64,
        }
    }

    pub(crate) fn load_kind(self) -> LoadKind {
        match self {
            VecLane::I8 => LoadKind::I8,
            VecLane::I16 => LoadKind::I16,
            VecLane::I32 => LoadKind::I32,
            VecLane::I64 => LoadKind::I64,
            VecLane::F32 => LoadKind::F32,
            VecLane::F64 => LoadKind::F64,
        }
    }

    /// Whether the target has one instruction for the element-wise `op` on
    /// vectors of `bytes` bytes: SSE2 has no 8-, 32- or 64-bit integer
    /// multiply, AdvSIMD no 64-bit one, and a 32-byte vector is one ymm
    /// register on x86-64, whose baseline has AVX2; `x86` holds the unit's
    /// extensions beyond it. An 8-byte vector of one element is
    /// a scalar, a bitwise operation on an 8-byte one a single integer
    /// instruction, and on x86-64 an 8-byte one fills the low half of an xmm
    /// register, whose floating upper lanes the instruction would compute
    /// too, raising their exceptions.
    pub(crate) fn binop_in_one_instruction(
        self,
        op: BinOp,
        x86: Option<crate::badc_codegen::X86Features>,
        bytes: u8,
    ) -> bool {
        let bitwise = matches!(op, BinOp::And | BinOp::Or | BinOp::Xor);
        if bytes == 8 && (self.bytes() == 8 || bitwise || x86.is_some() && self.is_float()) {
            return false;
        }
        // x86-64 code assumes x86-64-v3, whose AVX2 has every ymm form; the
        // zmm ones are AVX-512's, which a unit enables.
        let zmm = |f: crate::badc_codegen::X86Features| {
            f.avx512f() && (self.bytes() >= 4 || f.avx512bw())
        };
        if bytes == 32 && x86.is_none() || bytes == 64 && !x86.is_some_and(zmm) || bytes > 64 {
            return false;
        }
        let x86 = x86.is_some();
        match op {
            BinOp::Add | BinOp::Sub | BinOp::And | BinOp::Or | BinOp::Xor => !self.is_float(),
            BinOp::Mul if x86 => self == VecLane::I16,
            BinOp::Mul => matches!(self, VecLane::I8 | VecLane::I16 | VecLane::I32),
            BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::Fdiv => self.is_float(),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum LoadKind {
    /// 8-byte signed integer.
    I64,
    /// 1-byte unsigned char, zero-extended.
    U8,
    /// 1-byte signed char, sign-extended.
    I8,
    /// 4-byte signed int, sign-extended.
    I32,
    /// 4-byte unsigned int, zero-extended.
    U32,
    /// 2-byte signed short, sign-extended.
    I16,
    /// 2-byte unsigned short, zero-extended.
    U16,
    /// 4-byte float widened to f64.
    F32,
    /// 8-byte double held in an FP register; loaded with a single
    /// FP move (no widen/narrow).
    F64,
    /// x87 80-bit `long double` read from a 16-byte object and
    /// narrowed to the f64 the compute path carries (round to
    /// nearest, ties to even). Bytes 10..16 are padding.
    F80,
    /// IEEE binary128 `long double` read from a 16-byte object and
    /// narrowed to f64 like [`Self::F80`].
    F128,
    /// 16 bytes read whole into a SIMD register: a 128-bit vector value.
    V128,
    /// 32 bytes read whole into a ymm register: a 256-bit vector value,
    /// which exists only on x86-64 under AVX.
    V256,
    /// 64 bytes read whole into a zmm register, under AVX-512F.
    V512,
    /// An SVE vector (a Z register) or predicate (a P register), of a size
    /// known at run time. Only a phi carries these kinds: the accesses are
    /// intrinsics, opaque to every pass, as no static extent describes them.
    SveVector,
    SvePredicate,
}

impl LoadKind {
    /// The zero-extending integer load of `width` bytes, the access an
    /// `Inst::AtomicLoad` performs.
    pub(crate) fn int_of_width(width: u8) -> LoadKind {
        match width {
            1 => LoadKind::U8,
            2 => LoadKind::U16,
            4 => LoadKind::U32,
            _ => LoadKind::I64,
        }
    }

    /// Bytes the access reads; an `F80` reads its 10 bytes from a 16-byte
    /// object. Zero for the SVE kinds, which no access carries.
    pub(crate) fn bytes(self) -> u8 {
        match self {
            LoadKind::I8 | LoadKind::U8 => 1,
            LoadKind::I16 | LoadKind::U16 => 2,
            LoadKind::I32 | LoadKind::U32 | LoadKind::F32 => 4,
            LoadKind::I64 | LoadKind::F64 => 8,
            LoadKind::F80 | LoadKind::F128 | LoadKind::V128 => 16,
            LoadKind::V256 => 32,
            LoadKind::V512 => 64,
            LoadKind::SveVector | LoadKind::SvePredicate => 0,
        }
    }

    /// Whether the kind is an SVE register's, of no static size.
    pub(crate) fn is_sve(self) -> bool {
        matches!(self, LoadKind::SveVector | LoadKind::SvePredicate)
    }

    /// Bytes an integer kind reads; `None` for the floating and vector
    /// kinds.
    pub(crate) fn int_bytes(self) -> Option<u8> {
        match self {
            LoadKind::I64 => Some(8),
            LoadKind::I32 | LoadKind::U32 => Some(4),
            LoadKind::I16 | LoadKind::U16 => Some(2),
            LoadKind::I8 | LoadKind::U8 => Some(1),
            LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector
            | LoadKind::SvePredicate => None,
        }
    }

    /// An integer kind's byte width and whether it sign-extends; `(0,
    /// false)` for the floating and vector kinds.
    pub(crate) fn int_shape(self) -> (u32, bool) {
        let signed = matches!(self, LoadKind::I32 | LoadKind::I16 | LoadKind::I8);
        (u32::from(self.int_bytes().unwrap_or(0)), signed)
    }
}

/// How much of an indexed access's `index` forms the address: all 64
/// bits, or the low word sign- / zero-extended by the access itself.
/// Only AArch64, whose register-offset addressing has the forms, sets
/// the extending ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub(crate) enum IndexExt {
    #[default]
    None,
    Sxtw,
    Uxtw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StoreKind {
    /// 8-byte integer.
    I64,
    /// 1-byte char.
    I8,
    /// 4-byte int.
    I32,
    /// 2-byte short.
    I16,
    /// 4-byte float (narrowed from f64).
    F32,
    /// 8-byte double held in an FP register; stored with a single
    /// FP move (no widen/narrow).
    F64,
    /// f64 widened exactly to the x87 80-bit format and stored as 10
    /// bytes; the 6 padding bytes of the 16-byte object are left
    /// untouched.
    F80,
    /// f64 widened exactly to IEEE binary128 and stored as 16 bytes.
    F128,
    /// See [`LoadKind::V128`].
    V128,
    /// See [`LoadKind::V256`].
    V256,
    /// See [`LoadKind::V512`].
    V512,
}

impl StoreKind {
    /// The integer store of `width` bytes.
    pub(crate) fn int_of_width(width: u8) -> StoreKind {
        match width {
            1 => StoreKind::I8,
            2 => StoreKind::I16,
            4 => StoreKind::I32,
            _ => StoreKind::I64,
        }
    }

    /// Bytes the access writes; an `F80` writes 10 of its object's 16.
    pub(crate) fn bytes(self) -> u8 {
        match self {
            StoreKind::I8 => 1,
            StoreKind::I16 => 2,
            StoreKind::I32 | StoreKind::F32 => 4,
            StoreKind::I64 | StoreKind::F64 => 8,
            StoreKind::F80 => 10,
            StoreKind::F128 | StoreKind::V128 => 16,
            StoreKind::V256 => 32,
            StoreKind::V512 => 64,
        }
    }

    /// The size of the object the store writes into, as [`LoadKind::bytes`]
    /// has it: 16 for the x87 format, whose store writes 10.
    pub(crate) fn object_bytes(self) -> u8 {
        match self {
            StoreKind::F80 => 16,
            k => k.bytes(),
        }
    }

    /// The bytes of an integer store; `None` for the other kinds.
    pub(crate) fn int_bytes(self) -> Option<u8> {
        matches!(
            self,
            StoreKind::I8 | StoreKind::I16 | StoreKind::I32 | StoreKind::I64
        )
        .then(|| self.bytes())
    }
}

/// Integer / FP binary opcode. The planner's choice between
/// signed / unsigned forms is preserved (Div vs Divu, Shr vs
/// Shru).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BinOp {
    Or,
    Xor,
    And,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Ult,
    Ugt,
    Ule,
    Uge,
    Shl,
    Shr,
    Shru,
    /// Bit-rotate right: `(x >> c) | (x << (W - c))` where W is
    /// the type width. The `rotate` pass folds the canonical
    /// shift / OR shape to this opcode so x86_64's `ror` and
    /// aarch64's `ror` lower to a single instruction.
    Ror,
    /// `Ror` of the low 32 bits, the result zero-extended: the rotate of a
    /// 32-bit unsigned value, in the 32-bit forms.
    Ror32,
    Add,
    Sub,
    Mul,
    /// High half of the signed 64x64 -> 128 product (x86_64 one-operand
    /// `imul`, aarch64 `smulh`). Emitted by the constant-divide
    /// lowering; no C operator produces it directly.
    Mulh,
    /// High half of the unsigned 64x64 -> 128 product (x86_64
    /// one-operand `mul`, aarch64 `umulh`).
    Mulhu,
    Div,
    Mod,
    Divu,
    Modu,
    Fadd,
    Fsub,
    Fmul,
    /// An `Fmul` whose product is an operand of an add or subtract of its
    /// type in the same expression while `FP_CONTRACT` is on (C99 6.5p8,
    /// 7.12.2), which `passes::fma` may contract with it; otherwise `Fmul`.
    FmulContractible,
    Fdiv,
    Feq,
    Fne,
    /// The relational operators on floating operands (C99 6.5.8): an
    /// unordered operand raises invalid, as IEC 60559's signaling
    /// predicates do (F.3).
    Flt,
    Fgt,
    Fle,
    Fge,
    /// The quiet `isless`, `isgreater`, `islessequal` and `isgreaterequal`
    /// (C99 7.12.14.1-4): the relations above without the exception.
    FltQuiet,
    FgtQuiet,
    FleQuiet,
    FgeQuiet,
    /// Ordered and unequal, the quiet `islessgreater` (C99 7.12.14.5).
    Fone,
    /// Unordered, the quiet `isunordered` (C99 7.12.14.6).
    Funo,
}

/// A zero divisor reached [`eval_int_binop`]. C99 6.5.5p5 leaves integer
/// division and modulo by zero undefined; `badc` evaluates neither -- the
/// interpreter reports it, the constant folders decline the operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DivByZero;

/// Integer relational and equality operators (C99 6.5.8 / 6.5.9),
/// signed and unsigned.
pub(crate) fn is_int_comparison_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Gt
            | BinOp::Le
            | BinOp::Ge
            | BinOp::Ult
            | BinOp::Ugt
            | BinOp::Ule
            | BinOp::Uge
    )
}

/// Floating-point relational and equality operators (C99 6.5.8 /
/// 6.5.9) and the 7.12.14 comparison macros.
pub(crate) fn is_fp_comparison_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Feq
            | BinOp::Fne
            | BinOp::Flt
            | BinOp::Fgt
            | BinOp::Fle
            | BinOp::Fge
            | BinOp::FltQuiet
            | BinOp::FgtQuiet
            | BinOp::FleQuiet
            | BinOp::FgeQuiet
            | BinOp::Fone
            | BinOp::Funo
    )
}

/// The relation a floating compare tests: a quiet relational form maps to
/// its signaling one, from which it differs only in the exception.
pub(crate) fn fp_relation(op: BinOp) -> BinOp {
    match op {
        BinOp::FltQuiet => BinOp::Flt,
        BinOp::FgtQuiet => BinOp::Fgt,
        BinOp::FleQuiet => BinOp::Fle,
        BinOp::FgeQuiet => BinOp::Fge,
        op => op,
    }
}

/// Whether a floating compare raises invalid for a quiet NaN operand too.
pub(crate) fn fp_compare_signals(op: BinOp) -> bool {
    matches!(op, BinOp::Flt | BinOp::Fgt | BinOp::Fle | BinOp::Fge)
}

/// Floating-point arithmetic or comparison.
pub(crate) fn is_fp_op(op: BinOp) -> bool {
    is_fp_arith_op(op) || is_fp_comparison_op(op)
}

/// True for a relational or equality operator (integer or
/// floating-point). The result is `int` (C99 6.5.8 / 6.5.9) regardless
/// of operand type.
pub(crate) fn is_comparison_op(op: BinOp) -> bool {
    is_int_comparison_op(op) || is_fp_comparison_op(op)
}

/// Arithmetic, bitwise and shift operators the per-arch `BinopI`
/// immediate lowering covers. Excludes Div / Divu / Mod / Modu, which
/// `fold_int_binop` evaluates but the immediate path does not lower.
pub(crate) fn is_imm_arith_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::And
            | BinOp::Or
            | BinOp::Xor
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::Shru
    )
}

/// Ops whose two-constant fold and per-arch `BinopI` immediate
/// lowering are both defined.
pub(crate) fn imm_safe_binop(op: BinOp) -> bool {
    is_imm_arith_op(op) || is_int_comparison_op(op)
}

/// [`Inst::BitField`]'s value for `x`.
pub(crate) fn eval_bit_field(x: i64, lsb: u8, width: u8, signed: bool) -> i64 {
    let left = x.wrapping_shl(64 - u32::from(lsb) - u32::from(width));
    let down = 64 - u32::from(width);
    if signed {
        left >> down
    } else {
        ((left as u64) >> down) as i64
    }
}

/// The C integer operators on two known operands, in one place for the AST
/// constant folder, the SSA constant folder and the interpreter.
/// Arithmetic wraps in 64 bits, as the SSA value model does, so signed
/// `i64::MIN / -1` yields `i64::MIN` where the native divide traps. A
/// shift takes its count modulo 64, which is what the emitted shift
/// instructions do; C99 6.5.7p3 leaves a negative or too-wide count
/// undefined, so the fold gates refuse those operands instead of
/// committing to the mask at translation time. Mulh, Mulhu, Ror and the FP
/// opcodes are not C operators and are not covered here.
pub(crate) fn eval_int_binop(op: BinOp, lhs: i64, rhs: i64) -> Result<i64, DivByZero> {
    let v = match op {
        BinOp::Add => lhs.wrapping_add(rhs),
        BinOp::Sub => lhs.wrapping_sub(rhs),
        BinOp::Mul => lhs.wrapping_mul(rhs),
        BinOp::And => lhs & rhs,
        BinOp::Or => lhs | rhs,
        BinOp::Xor => lhs ^ rhs,
        BinOp::Shl => ((lhs as u64) << (rhs as u32 & 63)) as i64,
        BinOp::Shr => lhs >> (rhs as u32 & 63),
        BinOp::Shru => ((lhs as u64) >> (rhs as u32 & 63)) as i64,
        BinOp::Eq => (lhs == rhs) as i64,
        BinOp::Ne => (lhs != rhs) as i64,
        BinOp::Lt => (lhs < rhs) as i64,
        BinOp::Gt => (lhs > rhs) as i64,
        BinOp::Le => (lhs <= rhs) as i64,
        BinOp::Ge => (lhs >= rhs) as i64,
        BinOp::Ult => ((lhs as u64) < (rhs as u64)) as i64,
        BinOp::Ugt => ((lhs as u64) > (rhs as u64)) as i64,
        BinOp::Ule => ((lhs as u64) <= (rhs as u64)) as i64,
        BinOp::Uge => ((lhs as u64) >= (rhs as u64)) as i64,
        BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu if rhs == 0 => {
            return Err(DivByZero);
        }
        BinOp::Div => lhs.wrapping_div(rhs),
        BinOp::Mod => lhs.wrapping_rem(rhs),
        BinOp::Divu => ((lhs as u64) / (rhs as u64)) as i64,
        BinOp::Modu => ((lhs as u64) % (rhs as u64)) as i64,
        BinOp::Mulh
        | BinOp::Mulhu
        | BinOp::Ror
        | BinOp::Ror32
        | BinOp::Fadd
        | BinOp::Fsub
        | BinOp::Fmul
        | BinOp::FmulContractible
        | BinOp::Fdiv
        | BinOp::Feq
        | BinOp::Fne
        | BinOp::Flt
        | BinOp::Fgt
        | BinOp::Fle
        | BinOp::Fge
        | BinOp::FltQuiet
        | BinOp::FgtQuiet
        | BinOp::FleQuiet
        | BinOp::FgeQuiet
        | BinOp::Fone
        | BinOp::Funo => unreachable!("eval_int_binop reached on {op:?}"),
    };
    Ok(v)
}

/// Floating-point arithmetic operators (C99 6.5.5 / 6.5.6).
pub(crate) fn is_fp_arith_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::FmulContractible | BinOp::Fdiv
    )
}

/// Integer division and remainder, signed and unsigned (C99 6.5.5).
pub(crate) fn is_divmod_op(op: BinOp) -> bool {
    matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu)
}

/// The divide sharing a modulo's quotient, and its inverse. The two
/// halves of `n = (n / d) * d + n % d` (C99 6.5.5p6) pair by
/// signedness.
pub(crate) fn quotient_op(op: BinOp) -> Option<BinOp> {
    match op {
        BinOp::Mod => Some(BinOp::Div),
        BinOp::Modu => Some(BinOp::Divu),
        _ => None,
    }
}

pub(crate) fn remainder_op(op: BinOp) -> Option<BinOp> {
    match op {
        BinOp::Div => Some(BinOp::Mod),
        BinOp::Divu => Some(BinOp::Modu),
        _ => None,
    }
}

/// The bits [`Inst::BitCount`] counts: the zeros above the highest set
/// bit, the zeros below the lowest set bit, or the set bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BitCountOp {
    Clz,
    Ctz,
    Popcount,
    /// Leading redundant sign bits: the number of bits below the sign bit
    /// that repeat it, `w - 1` for 0 and -1 (`__builtin_clrsb`). Equals
    /// `clz((x ^ (x << 1)) | 1)` over the same width, which is the
    /// x86-64 lowering; AArch64 has `cls`.
    Clrsb,
}

/// Operator for an atomic read-modify-write (C11 7.17.7.2-7.17.7.5).
/// `Xchg` discards the prior contents in the new value; the others
/// combine the prior contents with the operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AtomicRmwOp {
    Xchg,
    Add,
    Sub,
    And,
    Or,
    Xor,
}

/// C11 7.17.1 memory order of an atomic access or fence. `consume`
/// is folded into `Acquire` where the order is parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MemOrder {
    Relaxed,
    Acquire,
    Release,
    AcqRel,
    SeqCst,
}

impl MemOrder {
    /// Whether the access acquires: acquire, acq_rel and seq_cst.
    pub(crate) fn acquires(self) -> bool {
        matches!(
            self,
            MemOrder::Acquire | MemOrder::AcqRel | MemOrder::SeqCst
        )
    }

    /// Whether the access releases: release, acq_rel and seq_cst.
    pub(crate) fn releases(self) -> bool {
        matches!(
            self,
            MemOrder::Release | MemOrder::AcqRel | MemOrder::SeqCst
        )
    }

    /// The order one compare-exchange instruction carries for success
    /// order `self` and failure order `failure`: it acquires when either
    /// does and releases when the success order does (C11 7.17.7.4p2).
    /// A failure order the standard excludes, release or acq_rel, makes
    /// both seq_cst.
    pub(crate) fn with_failure(self, failure: MemOrder) -> Self {
        if matches!(failure, MemOrder::Release | MemOrder::AcqRel)
            || self == MemOrder::SeqCst
            || failure == MemOrder::SeqCst
        {
            return MemOrder::SeqCst;
        }
        match (self.acquires() || failure.acquires(), self.releases()) {
            (false, false) => MemOrder::Relaxed,
            (true, false) => MemOrder::Acquire,
            (false, true) => MemOrder::Release,
            (true, true) => MemOrder::AcqRel,
        }
    }

    /// The `memory_order` constant naming the order.
    pub(crate) fn to_c11(self) -> i64 {
        match self {
            MemOrder::Relaxed => 0,
            MemOrder::Acquire => 2,
            MemOrder::Release => 3,
            MemOrder::AcqRel => 4,
            MemOrder::SeqCst => 5,
        }
    }

    /// The order a `memory_order` / `__ATOMIC_*` constant names.
    pub(crate) fn from_c11(v: i64) -> Option<Self> {
        Some(match v {
            0 => MemOrder::Relaxed,
            1 | 2 => MemOrder::Acquire,
            3 => MemOrder::Release,
            4 => MemOrder::AcqRel,
            5 => MemOrder::SeqCst,
            _ => return None,
        })
    }

    /// The order a load performs. C11 7.17.7.2p2 excludes release and
    /// acq_rel; those take the strongest order.
    pub(crate) fn for_load(self) -> Self {
        match self {
            MemOrder::Release | MemOrder::AcqRel => MemOrder::SeqCst,
            o => o,
        }
    }

    /// The order a store performs. C11 7.17.7.1p2 excludes consume,
    /// acquire and acq_rel; those take the strongest order.
    pub(crate) fn for_store(self) -> Self {
        match self {
            MemOrder::Acquire | MemOrder::AcqRel => MemOrder::SeqCst,
            o => o,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FpCastKind {
    /// Truncating f64 to signed i64.
    FpToInt,
    /// Truncating f64 to unsigned u64. A separate kind because a
    /// double in [2^63, 2^64) exceeds the signed range, where the
    /// signed truncate instruction saturates to the integer
    /// indefinite (C99 6.3.1.4). x86_64 SSE2 `cvttsd2si` is signed
    /// only, so the lowering subtracts 2^63 when the value is at or
    /// above it, truncates, and sets bit 63; aarch64 uses `FCVTZU`.
    UFpToInt,
    /// Float to signed i64, defined for every operand by `fp_to_int_sat`.
    #[cfg_attr(not(feature = "hare"), allow(dead_code))]
    FpToIntSat,
    /// Float to unsigned u64, defined for every operand by `fp_to_int_sat`.
    #[cfg_attr(not(feature = "hare"), allow(dead_code))]
    UFpToIntSat,
    /// Signed i64 to f64.
    IntToFp,
    /// Unsigned u64 to f64. A separate kind because the unsigned
    /// value can exceed the signed 64-bit range, where the signed
    /// convert would produce a negative result (C99 6.3.1.4). x86_64
    /// SSE2 has no unsigned convert before AVX512, so the lowering
    /// tests the high bit and halves/doubles; aarch64 uses `UCVTF`.
    UIntToFp,
    /// Widen f32 to f64 (C99 6.3.1.5). The single-precision source
    /// value is converted to double; the result is f64. Emitted at a
    /// `float` operand mixed with a `double` operand, an explicit
    /// `(double)f` cast, and the variadic / default-argument
    /// promotion of `float` to `double` (6.5.2.2p6).
    F32ToF64,
    /// Narrow f64 to f32 (C99 6.3.1.5). The double source value is
    /// rounded to single precision; the result is f32. Emitted at an
    /// explicit `(float)d` cast and an assignment / return converting
    /// a `double` value to a `float` object.
    F64ToF32,
    /// The 64 bits of a double as an integer, bit for bit: a `double`
    /// stored and read back as a 64-bit integer.
    FpBits,
    /// A 64-bit integer's bits as a double, bit for bit.
    BitsFp,
}

/// `FpToIntSat` (`signed`) or `UFpToIntSat` of `x`: `x` truncated, saturated to
/// the i64 or u64 range, a NaN giving 0.
pub(crate) fn fp_to_int_sat(x: f64, signed: bool) -> i64 {
    if signed { x as i64 } else { x as u64 as i64 }
}

/// Register-name size for an inline-asm template `%`-reference, from a
/// GNU C operand-size modifier (`%b`/`%w`/`%k`/`%q` -> byte/word/long/quad
/// sub-register name). Absent modifier defaults to the operand's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AsmRegSize {
    Byte,
    Word,
    Long,
    Quad,
}

impl AsmRegSize {
    pub(crate) fn from_width(width: u8) -> AsmRegSize {
        match width {
            1 => AsmRegSize::Byte,
            2 => AsmRegSize::Word,
            4 => AsmRegSize::Long,
            _ => AsmRegSize::Quad,
        }
    }
    pub(crate) fn bytes(self) -> u8 {
        match self {
            AsmRegSize::Byte => 1,
            AsmRegSize::Word => 2,
            AsmRegSize::Long => 4,
            AsmRegSize::Quad => 8,
        }
    }
}

/// Constraint on one extended-asm operand (x86_64 register classes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AsmConstraint {
    /// Any allocatable general register (`r`, or the register arm of
    /// `rm`/`g`).
    Reg,
    /// Any allocatable SIMD/FP register (AArch64 `w`): the operand value is
    /// held in a `d`/`s` register and `%N` resolves to it.
    Fp,
    /// A specific general register named by a class letter (`a`->rax,
    /// `b`->rbx, `c`->rcx, `d`->rdx, `S`->rsi, `D`->rdi); the value is
    /// the architectural register number.
    Fixed(u8),
    /// An operand naming a `register T v asm("reg")` variable: the
    /// operand IS that register. `%N` resolves to it, and no value moves
    /// in or out -- the variable has no storage behind it, so there is
    /// nothing to load from or store back to. The register is also left
    /// out of the save / restore set, since the binding's purpose is for
    /// the asm to see and affect that exact register.
    Bound(u8),
    /// Matching constraint (`"0".."9"`): shares the register assigned to
    /// the operand at that index (an earlier output).
    Match(u8),
    /// Register-or-immediate (`g`, `ri`, `rI`, `ci`): an input whose value
    /// is a constant the immediate class `imm` admits (`i` / `n` admit any
    /// constant, a range letter its range) prints as that immediate;
    /// otherwise the value is loaded into a register -- the architectural
    /// register `reg` names, or any allocatable one when `None`.
    RegOrImm { reg: Option<u8>, imm: char },
    /// Immediate-only (`i`, `n`).
    Imm,
    /// GCC `X`, any operand. `asm::resolve_any_operands` settles it as the
    /// SSA builder finishes the function, before any pass reads it: to `Imm`
    /// for a constant or a link-time address, which prints as `i` prints
    /// one, and to `Reg` otherwise.
    Any,
    /// A memory operand (`m`, `=m`, `+m`): the operand argument is the
    /// object's address, and the template `%N` is a memory reference
    /// through it (not a register). Assigned a register to hold the
    /// address; the instruction dereferences that register.
    Mem,
    /// A flag output (`=@cc<cond>`): the asm block's condition flags are
    /// the operand's value. The payload is the x86_64 condition-code
    /// nibble; after the template runs, `set<cond>` materializes 0 or 1
    /// into the destination, zero-extended to the operand width.
    Flags(u8),
    /// AArch64 `Q` (`Q`, `=Q`, `+Q`): a memory operand whose address is a
    /// single base register with no offset, the addressing mode the
    /// acquire/release and exclusive instructions take. Assigned a
    /// register to hold the address; a template `%N` substitutes as `[xN]`.
    MemBase,
}

/// x86 named-address-space qualifier on a memory operand's object
/// (`__seg_gs` / `__seg_fs`): the memory reference rides a segment
/// override prefix. `None` for an unqualified operand and on every
/// target without segment registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AsmSeg {
    None,
    Gs,
    Fs,
}

/// One operand of an extended-asm statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AsmOperand {
    pub constraint: AsmConstraint,
    /// `=`/`+` output: the operand argument is the destination address.
    pub is_output: bool,
    /// `+` read-write output: the current value is loaded into the
    /// operand register before the instruction and stored after.
    pub is_rw: bool,
    /// Operand access width in bytes (from the C operand type). Drives
    /// the default register-name size of a `%N` reference and the width
    /// of the load / store through an output address.
    pub width: u8,
    /// Segment override for a memory operand whose object is
    /// `__seg_gs` / `__seg_fs`-qualified (x86 only).
    pub seg: AsmSeg,
    /// The argument is a constant or an address formed at the site
    /// (`asm::asm_operand_static`): no register, no slot, and its definition
    /// may be dead. Set by `asm::mark_static_operands` before allocation.
    pub static_arg: bool,
    /// A 16-byte SIMD operand passing its value, not the object's address.
    /// An output's value, one per statement at most, is the instruction's
    /// own, and its argument `NO_VALUE`.
    pub value: bool,
    /// The operand's object is volatile-qualified, so the statement's write
    /// to it is an access the abstract machine performs (C99 6.7.3p6).
    pub volatile_object: bool,
    /// `&` output: the template writes it before it has read every input,
    /// so it may not share a register with one.
    pub early_clobber: bool,
    /// The SIMD registers an `Fp` operand may take, as a mask over the FP
    /// register file: AArch64 `x` / `y` the first 16 / 8, x86 `Yz` and a
    /// named register one; 0 for any.
    pub fp_regs: u32,
}

/// A parsed GNU C extended-asm statement (`asm(template : outputs :
/// inputs : clobbers)`). The template's `%N` / `%<size>N` references
/// are substituted with the operands' assigned registers at emit time.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct AsmBlock {
    /// Template bytes, adjacent-literal concatenation already resolved.
    pub template: Vec<u8>,
    /// Operands in `%N` numbering order (outputs first, then inputs).
    pub operands: Vec<AsmOperand>,
    /// Registers the template may destroy, as a bitmask over register
    /// numbers 0..15. The allocator keeps values live across the
    /// statement out of them; the emit saves and restores only the ones
    /// that still hold something (`Allocation::asm_preserve`).
    pub clobber_regs: u32,
    /// SIMD/FP registers named in the clobber list, as a bitmask over the FP
    /// register file (independent of `clobber_regs`): any view of a SIMD
    /// register on AArch64, an `xmm` register on x86-64.
    pub clobber_fp_regs: u32,
    /// A `"memory"` clobber was listed: an ordering barrier for memory
    /// accesses (C practice for `asm volatile("" ::: "memory")`).
    pub clobber_memory: bool,
    /// A basic asm statement, with no operand lists: its template reaches the
    /// assembler without substitution (`%k1` is an opmask register).
    pub basic: bool,
    /// `asm volatile`, basic asm, `asm goto`, or extended asm with no outputs.
    pub volatile: bool,
}

/// The register class operand `i` of `operands` takes: a matching input
/// takes the class of the output it names.
pub(crate) fn asm_operand_class(operands: &[AsmOperand], i: usize) -> AsmConstraint {
    match operands[i].constraint {
        AsmConstraint::Match(n) => operands
            .get(n as usize)
            .map_or(AsmConstraint::Match(n), |o| o.constraint),
        c => c,
    }
}

impl AsmBlock {
    /// [`asm_operand_class`] of operand `i`.
    pub(crate) fn operand_class(&self, i: usize) -> AsmConstraint {
        asm_operand_class(&self.operands, i)
    }

    /// True when this statement is a non-volatile extended asm computing a
    /// single register value purely from its operands and read-only machine
    /// state, with no memory syntax, directives, labels, or side effects.
    pub fn is_pure_value(&self) -> bool {
        if self.volatile
            || self.basic
            || self.clobber_memory
            || self.template.is_empty()
            || self.references_sp()
        {
            return false;
        }
        let mut outputs = 0usize;
        for o in &self.operands {
            if o.volatile_object
                || matches!(
                    o.constraint,
                    AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Bound(_)
                )
            {
                return false;
            }
            if o.is_output {
                outputs += 1;
                if !o.value {
                    return false;
                }
            }
        }
        outputs == 1 && Self::template_is_register_pure(&self.template)
    }

    fn template_is_register_pure(t: &[u8]) -> bool {
        let Ok(s) = core::str::from_utf8(t) else {
            return false;
        };
        if s.bytes()
            .any(|b| matches!(b, b'[' | b'(' | b'.' | b':' | b'"'))
        {
            return false;
        }
        let mut has_insn = false;
        let bytes = s.as_bytes();
        let mut cleaned = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                cleaned.push(b' ');
            } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            } else {
                cleaned.push(bytes[i]);
                i += 1;
            }
        }
        let Ok(clean) = core::str::from_utf8(&cleaned) else {
            return false;
        };
        for stmt in clean.split(['\n', ';']) {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut word = trimmed
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if word.is_empty() {
                return false;
            }
            if matches!(word.as_str(), "rex" | "data16" | "addr32") {
                word = trimmed
                    .split(|c: char| c.is_ascii_whitespace())
                    .nth(1)
                    .unwrap_or("")
                    .to_ascii_lowercase();
            }
            let m = word.as_str();
            let impure = matches!(
                m,
                "b" | "bl"
                    | "blr"
                    | "br"
                    | "brk"
                    | "cbz"
                    | "cbnz"
                    | "tbz"
                    | "tbnz"
                    | "ret"
                    | "retq"
                    | "svc"
                    | "hvc"
                    | "smc"
                    | "hlt"
                    | "msr"
                    | "rdmsr"
                    | "wrmsr"
                    | "cli"
                    | "cld"
                    | "clac"
                    | "clts"
                    | "clrex"
                    | "eret"
                    | "lock"
                    | "dc"
                    | "ic"
                    | "tlbi"
                    | "at"
                    | "dsb"
                    | "dmb"
                    | "isb"
                    | "mfence"
                    | "lfence"
                    | "sfence"
                    | "pause"
                    | "yield"
                    | "wfi"
                    | "wfe"
                    | "sev"
                    | "sevl"
                    | "cpuid"
                    | "xgetbv"
                    | "xsetbv"
                    | "rdtsc"
                    | "rdtscp"
                    | "rdpmc"
                    | "rdseed"
                    | "rdrand"
                    | "in"
                    | "inb"
                    | "inw"
                    | "inl"
                    | "out"
                    | "outb"
                    | "outw"
                    | "outl"
                    | "sgdt"
                    | "sidt"
                    | "sldt"
                    | "str"
                    | "lgdt"
                    | "lidt"
                    | "lldt"
                    | "ltr"
            ) || m.starts_with("call")
                || m.starts_with("jmp")
                || m.starts_with('j')
                || m.starts_with("int")
                || m.starts_with("iret")
                || m.starts_with("sys")
                || m.starts_with("ud")
                || m.starts_with("push")
                || m.starts_with("pop")
                || m.starts_with("rep")
                || m.starts_with("movs")
                || m.starts_with("stos")
                || m.starts_with("lods")
                || m.starts_with("cmps")
                || m.starts_with("scas")
                || m.starts_with("xchg")
                || m.starts_with("cmpxchg")
                || m.starts_with("ld")
                || m.starts_with("st")
                || m.starts_with("cas")
                || m.starts_with("swp")
                || m.starts_with("clflush")
                || m.starts_with("fnst")
                || m.starts_with("fld")
                || m.starts_with("fxsave")
                || m.starts_with("fxrstor")
                || m.starts_with("nop")
                || (m == "mrs" && Self::mrs_reads_changing_state(trimmed));
            if impure {
                return false;
            }
            has_insn = true;
        }
        has_insn
    }

    /// Whether the system register an `mrs` statement reads changes with no
    /// write from software: the counter-timer, performance-monitor and
    /// random-number registers (`rdtsc`, `rdpmc` and `rdrand` on x86-64), or
    /// one named by its generic `s<op0>_<op1>_c<n>_c<m>_<op2>` encoding.
    fn mrs_reads_changing_state(stmt: &str) -> bool {
        let reg = stmt
            .split(',')
            .nth(1)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        reg.starts_with("cnt")
            || reg.starts_with("pm")
            || reg.starts_with("rndr")
            || (reg.starts_with('s') && reg.as_bytes().get(1).is_some_and(u8::is_ascii_digit))
    }

    /// True when the template names the stack pointer (a token
    /// [`sp_tokens`] finds) other than as text a directive keeps from every
    /// instruction ([`directive_keeps_token`]). Such asm can capture or
    /// switch the stack -- the setjmp / longjmp / stack-switch idioms -- so
    /// an activation of the surrounding frame may stay live while later code
    /// in the same frame runs, and may be resumed afterwards. Lifetimes are
    /// then not bounded by the CFG or the C block structure, and
    /// frame-storage sharing decisions must exclude the function.
    pub fn references_sp(&self) -> bool {
        let t = &self.template;
        self.names_bound_operand(false)
            || sp_tokens(t).any(|(start, _)| !directive_keeps_token(t, start))
    }

    /// True when the template names an x86-64 frame-pointer register (`rbp`,
    /// `ebp`, `bp`, `bpl`), including inside directives such as `.cfi_*`.
    pub fn references_bp(&self) -> bool {
        self.references_any(&[b"rbp", b"ebp", b"bp", b"bpl"])
    }

    /// True when the template names an AArch64 frame-pointer register (`x29`,
    /// `w29`, `fp`), including inside directives such as `.cfi_*`.
    pub fn references_x29(&self) -> bool {
        self.references_any(&[b"x29", b"w29", b"fp"])
    }

    fn references_any(&self, names: &[&[u8]]) -> bool {
        let t = &self.template;
        let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let mut i = 0;
        while i < t.len() {
            if !is_word(t[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < t.len() && is_word(t[i]) {
                i += 1;
            }
            if names.iter().any(|n| t[start..i].eq_ignore_ascii_case(n)) {
                return true;
            }
        }
        false
    }

    /// True when the template may leave the stack pointer moved, as a stack
    /// switch does: it lists sp as clobbered, names a bound output operand,
    /// or, with `target`'s assembler comments stripped, names sp other than
    /// as a read ([`reads_sp_token`]) or a kept base ([`keeps_sp_base`]).
    pub fn may_move_sp(&self, target: crate::badc_codegen::target::Target) -> bool {
        use crate::badc_codegen::asm::AsmComments;
        let syntax = if target.is_aarch64() {
            AsmComments::A64
        } else {
            AsmComments::X86
        };
        let raw = alloc::string::String::from_utf8_lossy(&self.template);
        let stripped = crate::badc_codegen::asm::strip_asm_comments(&raw, syntax);
        let t = stripped.as_deref().unwrap_or(&raw).as_bytes();
        self.clobbers_sp(target)
            || self.names_bound_operand(true)
            || sp_tokens(t).any(|(start, end)| {
                !keeps_sp_base(t, start, end, syntax) && !reads_sp_token(t, start, end, syntax)
            })
    }

    /// True when the clobber list names `target`'s stack pointer.
    pub fn clobbers_sp(&self, target: crate::badc_codegen::target::Target) -> bool {
        self.clobber_regs & (1 << if target.is_aarch64() { 31 } else { 4 }) != 0
    }

    /// An operand binding a storage-less register variable, an output one
    /// when `output`: the parser admits only the stack- and frame-pointer
    /// ones. A `%N` naming it reads or writes the register itself. One the
    /// template never names (a `"+r"` stack-pointer operand that only orders
    /// a call inside the body) gives the template no way to reach it.
    fn names_bound_operand(&self, output: bool) -> bool {
        self.operands.iter().enumerate().any(|(i, o)| {
            matches!(o.constraint, AsmConstraint::Bound(_))
                && (o.is_output || !output)
                && self.names_operand(i)
        })
    }

    /// True when the template carries a `%N` / `%<modifier>N` reference to
    /// operand `idx`. Names are already rewritten to indices; `%lN` names
    /// an `asm goto` label, `%%` and `%=` name no operand.
    pub fn names_operand(&self, idx: usize) -> bool {
        let t = &self.template;
        let mut i = 0;
        while i + 1 < t.len() {
            if t[i] != b'%' {
                i += 1;
                continue;
            }
            i += 1;
            if t[i] == b'%' {
                i += 1;
                continue;
            }
            let mut j = i;
            if t[j].is_ascii_alphabetic() {
                j += 1;
            }
            let digits = j;
            while j < t.len() && t[j].is_ascii_digit() {
                j += 1;
            }
            if j == digits {
                continue;
            }
            let label = t[i] == b'l' && digits == i + 1;
            let n = core::str::from_utf8(&t[digits..j])
                .ok()
                .and_then(|s| s.parse::<usize>().ok());
            if !label && n == Some(idx) {
                return true;
            }
            i = j;
        }
        false
    }
}

/// Byte ranges of the stack-pointer register names in `t`, matched without
/// regard to case as the assemblers match them: `rsp`, `esp`, `sp` and `spl`
/// on x86-64, `sp` and `wsp` on AArch64.
fn sp_tokens(t: &[u8]) -> impl Iterator<Item = (usize, usize)> + '_ {
    const NAMES: [&[u8]; 5] = [b"sp", b"wsp", b"rsp", b"esp", b"spl"];
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    core::iter::from_fn(move || {
        while i < t.len() {
            if !is_word(t[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < t.len() && is_word(t[i]) {
                i += 1;
            }
            if NAMES.iter().any(|n| t[start..i].eq_ignore_ascii_case(n)) {
                return Some((start, i));
            }
        }
        None
    })
}

/// Whether the sp token at `t[start..end]`, in text without comments, only reads
/// sp: an operand other than the destination (AT&T's last, Intel's and AArch64's
/// first) or of a compare, test or push, or a mention in a directive. An exchange
/// and BMI2 `mulx`, which writes two, count every operand as written. Labels ahead
/// of the mnemonic, glued to it or not, are skipped; mnemonics match in any case.
/// The statement holding `t[pos]`, split at newlines and `;`: its end, and
/// the span of its first word past any labels -- the mnemonic or directive.
fn statement_head(t: &[u8], pos: usize) -> (usize, usize, usize) {
    let line_start = t[..pos]
        .iter()
        .rposition(|&b| b == b'\n' || b == b';')
        .map_or(0, |p| p + 1);
    let line_end = t[pos..]
        .iter()
        .position(|&b| b == b'\n' || b == b';')
        .map_or(t.len(), |p| pos + p);
    let skip_blank = |at: usize| {
        (at..line_end)
            .find(|&k| !t[k].is_ascii_whitespace())
            .unwrap_or(line_end)
    };
    let word_end = |at: usize| {
        (at..line_end)
            .find(|&k| t[k].is_ascii_whitespace())
            .unwrap_or(line_end)
    };
    let label_byte =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'$' | b'%' | b'=');
    let mut at = skip_blank(line_start);
    while let Some(colon) = (at..line_end)
        .find(|&k| !label_byte(t[k]))
        .filter(|&k| k > at && t[k] == b':')
    {
        at = skip_blank(colon + 1);
    }
    (line_end, at, word_end(at))
}

/// Whether the token at `t[start]` is text a directive keeps from every
/// instruction: an argument of any directive but a repetition (`.irp`,
/// `.irpc`) whose body, to its `.endr`, holds an instruction the token may
/// be substituted into.
fn directive_keeps_token(t: &[u8], start: usize) -> bool {
    let (line_end, at, ops_at) = statement_head(t, start);
    let word = &t[at..ops_at];
    if !word.starts_with(b".") || ops_at > start {
        return false;
    }
    let repeats = |w: &[u8]| {
        [&b".irp"[..], b".irpc", b".rept"]
            .iter()
            .any(|d| w.eq_ignore_ascii_case(d))
    };
    if !repeats(word) {
        return true;
    }
    let (mut depth, mut pos) = (1, line_end + 1);
    while pos < t.len() {
        let (end, at, ops_at) = statement_head(t, pos);
        let w = &t[at..ops_at];
        if repeats(w) {
            depth += 1;
        } else if w.eq_ignore_ascii_case(b".endr") {
            depth -= 1;
            if depth == 0 {
                return true;
            }
        } else if !w.is_empty() && !w.starts_with(b".") {
            return false;
        }
        pos = end + 1;
    }
    true
}

fn reads_sp_token(
    t: &[u8],
    start: usize,
    end: usize,
    syntax: crate::badc_codegen::asm::AsmComments,
) -> bool {
    let x86 = syntax == crate::badc_codegen::asm::AsmComments::X86;
    let att = start > 0 && t[start - 1] == b'%';
    let (_, mut at, mut ops_at) = statement_head(t, start);
    let line_end = t[end..]
        .iter()
        .position(|&b| b == b'\n' || b == b';')
        .map_or(t.len(), |p| end + p);
    let skip_blank = |at: usize| {
        (at..start)
            .find(|&k| !t[k].is_ascii_whitespace())
            .unwrap_or(start)
    };
    let word_end = |at: usize| {
        (at..line_end)
            .find(|&k| t[k].is_ascii_whitespace())
            .unwrap_or(line_end)
    };
    let prefixes: [&[u8]; 6] = [b"lock", b"rep", b"repe", b"repne", b"repz", b"repnz"];
    if x86
        && prefixes
            .iter()
            .any(|p| t[at..ops_at].eq_ignore_ascii_case(p))
    {
        at = skip_blank(ops_at);
        ops_at = word_end(at);
    }
    let mnemonic = &t[at..ops_at];
    if mnemonic.starts_with(b".") {
        return true;
    }
    if mnemonic.is_empty() || ops_at > start {
        return false;
    }
    let (mut depth, mut index, mut count, mut inside) = (0i32, 0usize, 1usize, false);
    for (k, &b) in t[ops_at..line_end].iter().enumerate() {
        if ops_at + k == start {
            inside = depth > 0;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                count += 1;
                if ops_at + k < start {
                    index += 1;
                }
            }
            _ => {}
        }
    }
    // A memory operand's base is a read only where `keeps_sp_base` says so.
    if inside {
        return false;
    }
    let starts = |p: &[u8]| {
        mnemonic
            .get(..p.len())
            .is_some_and(|m| m.eq_ignore_ascii_case(p))
    };
    if starts(b"xchg") || starts(b"xadd") || starts(b"cmpxchg") || starts(b"mulx") {
        return false;
    }
    let compare = if x86 {
        starts(b"cmp") || starts(b"test") || starts(b"push")
    } else {
        [&b"cmp"[..], b"cmn", b"tst"]
            .iter()
            .any(|p| mnemonic.eq_ignore_ascii_case(p))
    };
    let destination = if att { count - 1 } else { 0 };
    compare || index != destination
}

/// Whether the stack-pointer token at `t[start..end]` is the base of a
/// memory operand that leaves sp unchanged: `disp(%rsp)` or `[rsp ...]` on
/// x86-64, which writes no base back, and on AArch64 `[sp ...]` with
/// neither `!` nor a post-index after the bracket.
fn keeps_sp_base(
    t: &[u8],
    start: usize,
    end: usize,
    syntax: crate::badc_codegen::asm::AsmComments,
) -> bool {
    let blank = |b: &u8| matches!(*b, b' ' | b'\t');
    match t[..start].iter().rev().find(|&b| !blank(b) && *b != b'%') {
        Some(b'(') => true,
        Some(b'[') if syntax == crate::badc_codegen::asm::AsmComments::X86 => true,
        Some(b'[') => match t[end..].iter().position(|&b| b == b']' || b == b'\n') {
            Some(c) if t[end + c] == b']' => !matches!(
                t[end + c + 1..].iter().find(|&b| !blank(b)),
                Some(b'!' | b',')
            ),
            _ => false,
        },
        _ => false,
    }
}

/// A basic block's terminator. Drives the block's control-flow
/// successor edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Terminator {
    /// Unconditional branch to `target_block`.
    Jmp(BlockId),
    /// Conditional branch: if `cond` (the block's exit
    /// accumulator) is zero, jump to `target`; otherwise fall
    /// through to `fall_through`.
    Bz {
        cond: ValueId,
        target: BlockId,
        fall_through: BlockId,
    },
    /// Conditional branch: if `cond` is non-zero, jump to
    /// `target`; otherwise fall through.
    Bnz {
        cond: ValueId,
        target: BlockId,
        fall_through: BlockId,
    },
    /// Return a value, which the per-arch lowering moves into the host's
    /// int / FP return register, or none from a `void` function.
    Return(Option<ValueId>),
    /// Tail-jump to a libc symbol. The trampoline shape doesn't
    /// return through here.
    TailExt(i64),
    /// Indirect branch to a code address held in `target` (GNU C
    /// computed goto, `goto *expr`). The set of possible successor
    /// blocks is the function's `computed_goto_targets` (every block
    /// whose address is taken via `&&label`); the CFG treats this as
    /// a branch to all of them.
    GotoIndirect { target: ValueId },
    /// Indexed branch through a per-function jump table: control
    /// transfers to `jump_tables[table][idx]`. The switch lowering
    /// proves `idx` in range with an unsigned bounds check before
    /// this terminator, so no entry is out of bounds at runtime.
    /// The target list lives in [`FunctionSsa::jump_tables`]
    /// because `Terminator` is `Copy`.
    JumpTable { idx: ValueId, table: u32 },
    /// GNU C `asm goto`: the block's last instruction is an
    /// `Inst::InlineAsm` whose template may branch to any listed C
    /// label. `jump_tables[table][0]` is the fall-through successor;
    /// entries 1.. are the label targets in label-list order (a
    /// template `%lK` reference names entry `1 + K`). The row rides
    /// [`FunctionSsa::jump_tables`] like `JumpTable` because
    /// `Terminator` is `Copy`; every edge is opaque to the branch
    /// folds (the asm decides at runtime).
    AsmGoto { table: u32 },
    /// Control cannot reach here: the block's last real instruction
    /// diverges (a call to a `_Noreturn` function, C11 6.7.4p8). The
    /// block has no successor and yields no value; the per-arch
    /// lowering emits a trap so a mis-marked non-returning call faults
    /// rather than falling into the next block.
    Unreachable,
}

impl Terminator {
    /// Apply `f` to every `ValueId` operand the terminator references.
    ///
    /// The one definition of which terminators carry an operand, for the
    /// passes that renumber values. Exhaustive, so a new terminator does
    /// not compile until it answers here; a variant missed by a
    /// hand-maintained copy keeps a pre-rewrite value id.
    pub(crate) fn for_each_operand(&self, mut f: impl FnMut(ValueId)) {
        if let Some(v) = self.operand() {
            f(v);
        }
    }

    /// The value the terminator reads; a return of none, a jump, and an
    /// end that is not reached read none.
    pub(crate) fn operand(&self) -> Option<ValueId> {
        match self {
            Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } => Some(*cond),
            Terminator::GotoIndirect { target } => Some(*target),
            Terminator::JumpTable { idx, .. } => Some(*idx),
            Terminator::Return(v) => *v,
            Terminator::Jmp(_)
            | Terminator::TailExt(_)
            | Terminator::AsmGoto { .. }
            | Terminator::Unreachable => None,
        }
    }

    /// Mutable counterpart of [`Self::for_each_operand`], for the passes
    /// that renumber values.
    pub(crate) fn for_each_operand_mut(&mut self, mut f: impl FnMut(&mut ValueId)) {
        match self {
            Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } => f(cond),
            Terminator::GotoIndirect { target } => f(target),
            Terminator::JumpTable { idx, .. } => f(idx),
            Terminator::Return(v) => {
                if let Some(v) = v {
                    f(v);
                }
            }
            Terminator::Jmp(_)
            | Terminator::TailExt(_)
            | Terminator::AsmGoto { .. }
            | Terminator::Unreachable => {}
        }
    }
}

/// A single basic block of SSA instructions plus its terminator.
#[derive(Debug, Clone)]
pub(crate) struct Block {
    /// PC identifier of the block's first instruction. Useful
    /// for debug output and for the `pc_to_native` map the
    /// per-arch lowering builds.
    pub start_pc: usize,
    /// Instructions in execution order. Each entry's index within
    /// the function's flat `insts` list is its [`ValueId`]; the
    /// allocator and the per-arch lowering consume them in this
    /// order.
    pub inst_range: core::ops::Range<u32>,
    pub terminator: Terminator,
    /// The source position of the statement the terminator came from -- a
    /// `return`, a loop's back edge, a branch -- with `line` 0 for none. A
    /// pass that rebuilds or copies the block carries it with the block.
    pub term_src: InstSrc,
}

/// A `__try` region: an exception raised in a block of the region, or of a
/// region nested in it, that an `__except` handler's filter accepts enters
/// `target` with the exception code ([`Inst::ExceptionCode`]) and the
/// frame's registers restored, sp aside; one that unwinds the region runs
/// its `__finally` funclet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SehScope {
    pub parent: Option<u32>,
    /// The `__except` body's entry, `None` for a `__finally`.
    pub target: Option<BlockId>,
    pub handler: ScopeHandler,
}

/// What a region's scope-table row names as its HandlerAddress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScopeHandler {
    /// The constant filter `EXCEPTION_EXECUTE_HANDLER`: every exception.
    ExecuteHandler,
    /// The filter funclet at this `ent_pc`, `long (EXCEPTION_POINTERS *,
    /// void *frame)`, as cl compiles every other filter.
    Filter(usize),
    /// The `__finally` funclet at this `ent_pc`, `void (unsigned char
    /// abnormal, void *frame)`.
    Finally(usize),
}

impl ScopeHandler {
    /// The funclet's `ent_pc`.
    pub(crate) fn funclet(self) -> Option<usize> {
        match self {
            ScopeHandler::ExecuteHandler => None,
            ScopeHandler::Filter(pc) | ScopeHandler::Finally(pc) => Some(pc),
        }
    }
}

/// The byte width of each scalar argument, or parameter, narrower than 8
/// bytes: where a convention places stack arguments at their own size and
/// alignment (Apple arm64), this is the size. Two bits per position below
/// 64, 0 for 8 bytes and 1, 2, 3 for 1, 2, 4.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ArgWidths(u128);

impl ArgWidths {
    pub(crate) fn set(&mut self, i: usize, bytes: u32) {
        if i < 64 {
            let code: u128 = match bytes {
                1 => 1,
                2 => 2,
                4 => 3,
                _ => 0,
            };
            self.0 = self.0 & !(3 << (2 * i)) | code << (2 * i);
        }
    }

    pub(crate) fn bytes(self, i: usize) -> u32 {
        match self.0.checked_shr(2 * i as u32).unwrap_or(0) & 3 {
            1 => 1,
            2 => 2,
            3 => 4,
            _ => 8,
        }
    }
}

/// The positions of a call's arguments, or of a function's parameters, that
/// hold a floating-point scalar, for any argument count: positions below 64
/// in `low`, the rest by 64-bit word in `high`, which ends at the word of the
/// highest position set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FpMask {
    low: u64,
    high: Vec<u64>,
}

impl FpMask {
    pub(crate) const EMPTY: FpMask = FpMask {
        low: 0,
        high: Vec::new(),
    };

    pub(crate) fn set(&mut self, i: usize) {
        let Some(word) = (i / 64).checked_sub(1) else {
            self.low |= 1 << i;
            return;
        };
        if self.high.len() <= word {
            self.high.resize(word + 1, 0);
        }
        self.high[word] |= 1 << (i % 64);
    }

    pub(crate) fn has(&self, i: usize) -> bool {
        match (i / 64).checked_sub(1) {
            None => self.low & (1 << i) != 0,
            Some(word) => self
                .high
                .get(word)
                .is_some_and(|w| w & (1 << (i % 64)) != 0),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.low == 0 && self.high.is_empty()
    }

    pub(crate) fn count(&self) -> usize {
        let high: u32 = self.high.iter().map(|w| w.count_ones()).sum();
        (self.low.count_ones() + high) as usize
    }

    /// Every position moved up by `by`, for a hidden leading argument.
    pub(crate) fn shifted(&self, by: usize) -> FpMask {
        let mut out = FpMask::EMPTY;
        for i in (0..(self.high.len() + 1) * 64).filter(|&i| self.has(i)) {
            out.set(i + by);
        }
        out
    }

    /// The mask whose positions are the set bits of `bits`.
    #[cfg(test)]
    pub(crate) fn from_bits(bits: u64) -> FpMask {
        FpMask {
            low: bits,
            high: Vec::new(),
        }
    }
}

/// The positions as one hexadecimal integer, the form the SSA dump prints.
impl core::fmt::LowerHex for FpMask {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if f.alternate() {
            f.write_str("0x")?;
        }
        let Some((top, rest)) = self.high.split_last() else {
            return write!(f, "{:x}", self.low);
        };
        write!(f, "{top:x}")?;
        rest.iter().rev().try_for_each(|w| write!(f, "{w:016x}"))?;
        write!(f, "{:016x}", self.low)
    }
}

/// Layout of an aggregate (struct / union) value for host-ABI
/// argument / return classification. Interned per function in
/// [`FunctionSsa::agg_descs`] and referenced by index from the call
/// instructions' `arg_aggs` / `ret_agg` and the function's own
/// `param_aggs` / `ret_agg`. The layout records how the calling
/// convention classifies the aggregate.
/// Each target passes it to `abi_classify::classify_aggregate`.
#[derive(Debug, Clone)]
pub(crate) struct AggDesc {
    pub size: u32,
    pub align: u32,
    /// `StructDef::member_align`: `align` without the aggregate's own attribute.
    pub member_align: u32,
    pub fields: Vec<crate::badc_codegen::abi_classify::FlatField>,
    /// The AAPCS64 homogeneous aggregate the members form; `None` on the
    /// other ABIs.
    pub homogeneous: Option<crate::badc_codegen::abi_classify::HomogeneousAggregate>,
    /// The value is a GNU vector itself, not a composite holding one.
    pub vector: bool,
}

/// A static-initializer data slot holding the address of a labeled
/// code location in this function (GNU C `&&label`). The label's address
/// is a link-time constant, so the slot is filled by a relocation
/// rather than by stores at the declaration point.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LabelDataReloc {
    /// Byte offset in the program's data image of the 8-byte slot.
    pub data_offset: u64,
    /// Block whose code address the slot receives.
    pub block: BlockId,
}

/// An instruction's source position: its statement's line and 1-based
/// column (0 where the frontend records none), the index of its file in
/// `Program::source_files`, and the unit offset the diagnostic pragmas
/// resolve at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct InstSrc {
    pub line: u32,
    pub col: u32,
    pub file: u32,
    pub offset: u32,
}

/// A parameter object at the address argument cell `cell` holds, copied on
/// entry into the `cells` frame slots from `base`; `align` is its
/// [`Inst::Load`] alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OwnedParam {
    pub base: i64,
    pub cells: i64,
    pub cell: i64,
    pub align: u8,
}

/// An arm of a conditional branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arm {
    Target,
    FallThrough,
}

impl Arm {
    /// The arm a `Bz` (`nonzero` false) or `Bnz` takes when its condition
    /// is `truthy`.
    pub(crate) fn taken(nonzero: bool, truthy: bool) -> Arm {
        if nonzero == truthy {
            Arm::Target
        } else {
            Arm::FallThrough
        }
    }
}

/// See [`FunctionSsa::body_key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BodyKey {
    stamps: [u64; 5],
    fenv_access: bool,
}

/// Per-function SSA program. Consumed by the allocator and the
/// per-arch lowering.
#[derive(Debug, Clone, Default)]
pub(crate) struct FunctionSsa {
    /// Source-level function name. Empty for SSA functions built
    /// outside the parser (test fixtures, archive-reloaded units
    /// whose name field didn't round-trip yet). Codegen consumers
    /// use it as the canonical name for symbol-table and DWARF
    /// emission; fall back to a synthesized `fn_<ent_pc>` when
    /// empty.
    pub name: alloc::string::String,
    /// Function-entry PC in the parser's PC space; the per-arch
    /// `pc_to_native` table maps it to the native byte offset.
    pub ent_pc: usize,
    /// PC one past the function's last op (the start of
    /// whatever follows).
    pub end_pc: usize,
    /// Local-slot count for the function frame. Set by the
    /// producer; consumed by the per-arch frame layout.
    pub locals: i64,
    /// Declared parameter count.
    pub n_params: usize,
    /// True if the function's declarator ended in `...`.
    pub is_variadic: bool,
    /// True if the source declarator carried an `inline` /
    /// `__inline` / `__inline__` function specifier (C99 6.7.4) or
    /// `__attribute__((always_inline))`. The inliner measures these
    /// against a multiple of the `--inline-cap=N` body-size gate rather
    /// than against the gate itself: a marked body has a higher limit
    /// than a size-driven candidate.
    pub is_inline: bool,
    /// True if the function carried a *mandatory* inline request --
    /// `__attribute__((always_inline))` or MSVC `__forceinline` -- as
    /// opposed to the plain `inline` hint. Implies `is_inline`. No size
    /// or frame budget applies to it, and an unhonored request is
    /// diagnosed rather than silently declined, as a warning: the
    /// candidate filter does not admit every callee shape, and an error
    /// would reject conforming programs over a coverage gap. A plain `inline`
    /// that stays out of line is silent (it is only a hint).
    pub is_always_inline: bool,
    /// True if the function carried `__attribute__((noinline))`, which
    /// holds the body out of line. Suppresses every inline request,
    /// mandatory or size-driven.
    pub is_noinline: bool,
    /// True if the function carried `__attribute__((naked))`: emit no
    /// prologue/epilogue and no implicit return; the body (inline asm) is the
    /// function's entire machine code. Used for interrupt service routines.
    pub is_naked: bool,
    /// True if any declaration of the function carried `_Noreturn` /
    /// `noreturn` (C11 6.7.4): a call to it ends the path it is on. The
    /// inliner keeps such a call out of line unless the request is
    /// mandatory.
    pub is_noreturn: bool,
    /// Calling convention the definition follows when it is not the
    /// target's own: `__attribute__((ms_abi))` /
    /// `__attribute__((sysv_abi))`. The prologue binds the incoming
    /// arguments from that convention's registers and the allocator
    /// takes its callee-saved banks; see [`crate::badc_codegen::target::CallConv`].
    pub conv: crate::badc_codegen::target::CallConv,
    /// `-mno-sse` / `-mgeneral-regs-only`: no vector register is used.
    pub general_regs_only: bool,
    /// A thread-local's address comes from a TLS descriptor call (Linux
    /// `-fPIC`), so `Inst::TlsAddr` clobbers what a call does.
    pub tls_dynamic: bool,
    /// True when the definition binds STB_WEAK: `__attribute__((weak))` on
    /// the function or one of its declarations, or a file-scope asm `.weak`
    /// naming it. A strong definition in another object replaces it at link
    /// time, so the body this unit sees is not necessarily the one that runs
    /// and every call has to reach it through the symbol.
    pub is_weak: bool,
    /// True when the definition has internal linkage (C99 6.2.2): a
    /// file-scope `static` function. Every call reaching it is in this
    /// translation unit, so the whole-program facts a pass can derive
    /// from the call sites it sees are complete.
    pub is_internal: bool,
    /// Explicit placement from `__attribute__((section(...)))`, `None`
    /// for the default text section. Placement is a contract consumers
    /// read (a linker script places by it, a reference check keys on it),
    /// so a body with one is only spliced into a caller placed
    /// identically.
    pub section: Option<alloc::string::String>,
    /// `__attribute__((patchable_function_entry(N, M)))`: the NOP area
    /// this function takes in place of the option's.
    pub patchable_entry: Option<(u32, u32)>,
    /// The `-fsanitize=function` hash of the function's type, written with
    /// its signature ahead of the entry ([`crate::badc_codegen::op::Intrinsic::FunctionPrefix`]).
    pub type_hash: Option<u32>,
    /// `__attribute__((no_instrument_function))`: no profiling call.
    pub no_instrument: bool,
    /// `__attribute__((no_stack_protector))`: no canary.
    pub no_stack_protector: bool,
    /// Declared parameters, by index, whose value a whole-program
    /// constant reached (`passes::ipa_const_param`). Their incoming
    /// argument register has no reader left, so the entry spill of
    /// their frame cell buys nothing. Indices past 63 are not tracked.
    pub const_params: u64,
    /// Bit `i` set when SSA parameter `i` (`Inst::ParamRef { idx: i }`, 0..64)
    /// was declared `restrict` (C99 6.7.3.1).
    pub restrict_params: u64,
    /// Flat list of all SSA instructions in the function, indexed
    /// by [`ValueId`]. Each [`Block::inst_range`] is a contiguous
    /// slice of this list.
    pub insts: Stamped<Inst>,
    /// Source position per `Inst`, parallel to `insts`. Line 0 means "no
    /// source information"; the DWARF line table skips those rows. Filled
    /// in by the walker as it lowers AST nodes; empty for SSA produced
    /// outside the walker (sys-trampolines, archive reloads).
    pub inst_src: Vec<InstSrc>,
    /// Basic blocks in source / execution order. Block 0 is the
    /// entry block.
    pub blocks: Stamped<Block>,
    /// Operand counts keyed by the body revision they were measured on.
    pub use_counts: crate::badc_codegen::ssa::operands::HeldCounts,
    /// The states at which passes found nothing to change.
    pub settled: crate::badc_codegen::ssa::settled::Settled,
    /// The successor graph and dominator tree, held with the state of
    /// `blocks`, `jump_tables` and `computed_goto_targets` they were derived at.
    pub cfg: crate::badc_codegen::ssa::mem2reg::HeldCfg,
    /// Per-Inst extern symbol references: `(inst_idx, sym_idx)`
    /// pairs where `sym_idx` indexes the unit's
    /// [`crate::badc_codegen::program::Program::symbols`] for an `Inst::Call::target_pc`
    /// whose target lives in another translation unit. The walker
    /// records the symbol; the linker binds each pair by the symbol's
    /// name so `Inst::Call::target_pc` lands on the defining unit's
    /// `ent_pc`. Empty for functions built outside the walker.
    pub extern_call_refs: Vec<(u32, u32)>,
    /// Per-Inst extern symbol references for `Inst::ImmCode(pc)`.
    /// Same shape as `extern_call_refs`; the linker resolves the
    /// referenced symbol to its function's merged ent_pc.
    pub extern_imm_code_refs: Vec<(u32, u32)>,
    /// Per-Inst extern symbol references for `Inst::ImmData(off)`.
    /// Same shape as `extern_call_refs`; the linker resolves the
    /// referenced symbol to its object's merged data offset.
    pub extern_imm_data_refs: Vec<(u32, u32)>,
    /// Per-Inst extern symbol references for `Inst::TlsAddr(off)`.
    /// Same shape as `extern_call_refs`; the linker resolves the
    /// referenced symbol to its thread-local object's merged TLS
    /// offset.
    pub extern_tls_refs: Vec<(u32, u32)>,
    /// Per-Inst single-precision marker, parallel to `insts`. `true`
    /// when the value's FP register holds an `f32` (single) pattern in
    /// its low 32 bits rather than an `f64` (double). C99 6.3.1.8 does
    /// not promote `float` operands to `double` for the usual
    /// arithmetic conversions: `float op float` has type `float` and is
    /// computed in single precision. The per-arch emit consults this
    /// table to pick the single- vs double-precision encoder for FP
    /// binops, `Fneg`, and FP comparisons, and to reinterpret an
    /// f32-typed `Imm` constant through a 32-bit `fmov` / `movd`.
    /// Empty (treated as all-false) for SSA built outside the walker.
    pub f32_values: Stamped<bool>,
    /// Per-value table, parallel to `insts`: the instruction is an
    /// integer comparison whose operands are read at 32 bits
    /// (`crate::badc_codegen::passes::narrow`), or a select that tests the low
    /// 32 bits of its condition. Set once, after every pass
    /// that adds, removes or rewrites instructions; a shorter table is
    /// read as all-false, which is the 64-bit form.
    pub cmp32: Stamped<bool>,
    /// `cmp32`'s counterpart for divisions and remainders issued in the
    /// 32-bit form, whose result is zero-extended.
    pub div32: Stamped<bool>,
    /// Per-block table: the block's `Bz` / `Bnz` reads only the low 32
    /// bits of its condition, which `constfold_branch::strip_zero_test_conds`
    /// took from a compare `narrow` marked 32-bit. Set immediately before
    /// allocation; a shorter table is read as all-false.
    pub low_word_tests: Vec<bool>,
    /// Per-parameter floating-point mask: bit `i` set when declared
    /// parameter `i` is a floating-point scalar passed in an FP
    /// argument register (C99 6.2.5p10). The callee resolves each
    /// parameter's incoming register by running the same
    /// `plan_call_args` the caller uses, so an interleaved int / FP
    /// parameter list assigns int and FP registers from independent
    /// banks rather than by absolute parameter index. Empty for SSA built
    /// outside the walker.
    pub param_fp_mask: FpMask,
    /// The width of each parameter narrower than 8 bytes, as the caller's
    /// `Inst::Call::arg_widths` gives it.
    pub param_widths: ArgWidths,
    /// The byte widths of the parameters past the 64 `param_widths` holds.
    pub extra_param_widths: Vec<u8>,
    /// Interned aggregate layouts referenced by the call
    /// instructions' `arg_aggs` / `ret_agg` and this function's
    /// `param_aggs` / `ret_agg`. Empty for SSA built outside the
    /// walker and for functions that neither pass nor return a
    /// struct by value through the host ABI. Passes that rebuild the
    /// function copy this through; the inliner concatenates the
    /// inlinee's table and offsets the inlined call indices.
    pub agg_descs: Vec<AggDesc>,
    /// Per declared parameter: `Some(i)` when parameter `k` is an
    /// aggregate passed by value (described by `agg_descs[i]`).
    /// Empty / all-`None` for functions with no struct parameters.
    pub param_aggs: Vec<Option<u32>>,
    /// Per declared parameter: the negative frame slot the parser
    /// reserved for a struct-by-value parameter's body-visible
    /// storage, or 0 when the parameter has no dedicated local.
    /// A register-passed aggregate parameter has no SSA entry-copy;
    /// the callee prologue (native) and `run_func` (VM) write the
    /// argument's bytes directly into this slot, until `passes::agg_parts`
    /// puts the transfer in the tape and zeroes the entry. Parallel to
    /// the declared parameter list; empty for SSA built outside the
    /// walker.
    pub param_local_slots: Vec<i64>,
    /// `Some(i)` when this function returns the aggregate
    /// `agg_descs[i]` by value through the host ABI; `None` for a
    /// scalar / void return.
    pub ret_agg: Option<u32>,
    /// `Some` when the function follows the SVE procedure call standard
    /// (AAPCS64 6.1.3): it takes or returns an SVE value. Per declared
    /// parameter, its SVE kind.
    pub sve_pcs: Option<Vec<Option<LoadKind>>>,
    /// True when the function returns a floating-point scalar (C99
    /// 6.2.5p10): the result is delivered in the FP return register
    /// (d0 / xmm0). This is the declared-type signal the return emit
    /// uses; a producing instruction's register file alone is
    /// insufficient because a bare FP constant can materialize as an
    /// integer immediate in a GPR.
    pub ret_is_fp: bool,
    /// Declared return type tag (`Ty` encoding, unsigned bit OR'd in;
    /// `None` when not recorded). A sub-word integer return occupies the low
    /// bits of the return register and the caller widens it
    /// (`irgen::types::extend_scalar_call_result`); the emit-time
    /// tail-call conversion compares the caller's and callee's recipes
    /// and keeps the regular call-then-extend path when they differ.
    pub ret_type_tag: Option<i64>,
    /// The return value rides the return register's low word
    /// (`codegen::return_rides_low_word` at the target): no reader of the
    /// returned value sees bits 32..63.
    pub ret_low_word: bool,
    /// Negative frame slot holding the caller-supplied indirect-result
    /// address (AAPCS64 x8) for a function returning an aggregate
    /// larger than 16 bytes. The prologue stores x8 here; the callee
    /// writes the result through it. `0` when the function does not
    /// return through x8.
    pub indirect_result_slot: i64,
    /// Successor blocks of every `Terminator::GotoIndirect` in this
    /// function: each block whose address is taken via `&&label`
    /// (GNU C computed goto). The CFG, liveness, and the allocator
    /// treat an indirect branch as a branch to all of these. Empty
    /// for functions with no computed goto.
    pub computed_goto_targets: Stamped<BlockId>,
    /// Static-initializer data slots holding a `&&label` address: the
    /// slot at `data_offset` in the program's data image receives the
    /// runtime code address of `block` plus `addend`. Native emit
    /// resolves each once block layout is final; the VM writes the
    /// tagged block index. Every listed block is also a computed-goto
    /// target, so the CFG keeps it reachable and its id stable through
    /// the block-remapping passes. Empty for the common case.
    pub label_data_relocs: Vec<LabelDataReloc>,
    /// Target-block lists for the function's `Terminator::JumpTable`
    /// terminators, keyed by the terminator's `table` index. Entry
    /// `i` is the successor for a runtime index of `i`; blocks may
    /// repeat (case-value holes point at the default block). Empty
    /// for functions with no jump table.
    pub jump_tables: Stamped<Vec<BlockId>>,
    /// Boundary between the parser's declared local slots and the SSA
    /// builder's synthetic slots. `set_locals` records the declared-
    /// plus-alloca count here; every slot reserved afterward by
    /// `alloc_synthetic_local` / `alloc_synthetic_struct` has an offset
    /// magnitude greater than this. The declared/synthetic boundary:
    /// `slot_coalesce` confines itself to the synthetic range when
    /// debug info is emitted (preserving per-local `DW_OP_fbreg`
    /// locations); without debug info it coalesces the declared range
    /// too. -1 for SSA built outside the walker, which disables coalescing.
    pub synthetic_base: i64,
    /// `(base_offset, cells)` for each slot group -- a declared aggregate of
    /// any cell count / a multi-cell scalar (seeded from the parser) or a
    /// synthetic aggregate (`alloc_synthetic_struct`). The group occupies
    /// `base_offset ..= base_offset + cells - 1` (base is the lowest
    /// address). Declared groups may overlap a reused slot across disjoint
    /// scopes. `slot_coalesce` reserves these so a coalesced scalar never
    /// lands on an interior cell, which is referenced by no instruction, and
    /// `passes::sroa` reads them as its candidate set. Empty for SSA built
    /// outside the walker.
    pub multi_cell_slots: Vec<(i64, i64)>,
    /// Base (lowest-address) slot of each automatic object that is
    /// an array, or an aggregate with an array member at any depth --
    /// `SspFacts::has_array` per object rather than folded over the
    /// function. `ssa::slot_coalesce` places the storage holding these above
    /// every other local in a protected frame, so a linear overflow of an
    /// array reaches the canary before it reaches another object. Empty for
    /// a function that holds none.
    pub array_slots: Vec<i64>,
    /// Base slot of each automatic object of a GNU vector type, which
    /// `vector_slots` takes as a vector whether or not a SIMD operand
    /// meets it.
    pub vector_objects: Vec<i64>,
    /// Aggregate parameters the caller passes as the address of a copy the
    /// callee owns, copied into their slot groups on entry.
    pub owned_params: Vec<OwnedParam>,
    /// Automatic objects whose required alignment exceeds the 8-byte frame
    /// slot (C11 6.7.5 `_Alignas` / GNU `aligned`, or a type whose natural
    /// alignment is 16). The prologue reserves a `frame_align`-aligned
    /// region below the static frame; every backend resolves a member's slot
    /// to `region_base + off` rather than the fp-relative slot, and slot
    /// coalescing keys the member outside the locals so it holds no storage
    /// there. Empty for the common case.
    pub over_aligned: Vec<RegionMember>,
    /// Alignment of the over-aligned region (max over `over_aligned`, a power
    /// of two >= 16), or 0 when no automatic object needs it. Exactly 16 keeps
    /// a static frame: the frame base is 16-aligned and every frame region a
    /// 16-byte multiple, so the region sits at a fixed frame offset. Above 16
    /// the prologue realigns sp, which forces the dynamic-sp frame model.
    pub frame_align: i64,
    /// Byte size of the over-aligned region, a multiple of 16; 0 when
    /// `over_aligned` is empty.
    pub realign_region_bytes: i64,
    /// True when the body calls a function that may return twice into
    /// this frame: the setjmp family (C99 7.13) or vfork(2). Ordinary
    /// liveness under-approximates storage lifetime here -- a value
    /// dead on the first-return path is still read after the second
    /// return (C99 7.13.2.1p3), and under vfork the child's writes
    /// land on the parent's stack. Spill-slot sharing and frame-slot
    /// coalescing are disabled when set, and the inliner keeps such a
    /// body out of line.
    pub has_returns_twice_call: bool,
    /// True once `passes::unroll` fully expanded at least one loop in this
    /// function. Set by the unroll pass; read by the inliner's candidate
    /// pool. False for every function the unroll pass left unchanged.
    pub did_unroll: bool,
    /// Stack-protector classification of the declared automatic objects;
    /// see [`SspFacts`]. Recorded by the front end, applied against the
    /// selected `-fstack-protector*` mode by the per-arch lowering.
    pub ssp: SspFacts,
    /// True once `passes::inline` spliced a callee into this function.
    /// Set by the inliner; read post-inline to gate a mem2reg re-run to
    /// callers that received an inline. A relocated callee local can land
    /// on an address-free, single-width slot that pre-inline mem2reg never
    /// saw (the slot did not exist then), so the re-run promotes it. False
    /// for every function the inliner left unchanged.
    pub did_inline: bool,
    /// The x86-64 frame keeps no frame pointer and rbp joins the
    /// callee-saved bank, decided ahead of the allocation
    /// (`x86_64::emit::frame_pointer_free`).
    pub frees_rbp: bool,
    /// `passes::split_crit_edges` ran: from then on no block with more than
    /// one successor feeds a phi, as the predecessor-exit phi moves require.
    pub edges_split: bool,
    /// Some of the body was translated with `#pragma STDC FENV_ACCESS ON`
    /// (C17 7.6.1): its floating-point operations raise flags and read the
    /// control modes the program may test or set, so none is folded,
    /// removed, speculated or moved (`Inst::touches_fenv`).
    pub fenv_access: bool,
    /// The `__try` regions.
    pub seh_scopes: Vec<SehScope>,
    /// Per block, the innermost region its code lies in; empty when
    /// `seh_scopes` is, and a block past its end lies in none.
    pub block_seh: Vec<Option<u32>>,
    /// Per block, the arm of its `Bz` / `Bnz` its controlling expression's
    /// `__builtin_expect` predicts; read through [`Self::predicted_arm`].
    pub predicted: Vec<Option<Arm>>,
    /// The slots the function's filter funclets reach, by the index of an
    /// [`Inst::ParentLocalAddr`]: they stay in the frame for the whole body.
    pub funclet_slots: Vec<i64>,
}

/// An automatic object of the over-aligned region (`FunctionSsa::over_aligned`):
/// the frame slot that names it, its byte offset in the region, and the
/// alignment and size its placement needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RegionMember {
    pub slot: i64,
    pub off: i64,
    pub align: i64,
    pub size: i64,
}

/// Lay out the over-aligned region (C11 6.7.5): each block of members that
/// share storage takes the next offset its widest alignment allows, widest
/// alignment first and otherwise in the given order. Returns the members
/// with their offsets in placement order, the region's alignment (at least
/// 16), and its size rounded to that alignment.
pub(crate) fn place_region(mut blocks: Vec<Vec<RegionMember>>) -> (Vec<RegionMember>, i64, i64) {
    let align_of = |b: &[RegionMember]| b.iter().map(|m| m.align).max().unwrap_or(1);
    blocks.sort_by_key(|b| core::cmp::Reverse(align_of(b)));
    let (mut placed, mut region_align, mut cursor) = (Vec::new(), 16, 0);
    for block in blocks {
        let align = align_of(&block);
        region_align = region_align.max(align);
        cursor = (cursor + align - 1) & -align;
        let size = block.iter().map(|m| m.size).max().unwrap_or(0);
        placed.extend(block.into_iter().map(|m| RegionMember { off: cursor, ..m }));
        cursor += size;
    }
    let bytes = (cursor + region_align - 1) & -region_align;
    (placed, region_align, bytes)
}

/// What a function's declared automatic objects say about its exposure to
/// a stack buffer overflow. The facts are source-level, so a function keeps
/// the protection its declarations ask for whatever the optimizer later
/// does with the storage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SspFacts {
    /// Bytes in the largest character array reachable from a declared
    /// automatic object, directly or through an aggregate member.
    pub char_array_bytes: u32,
    /// A declared automatic object is an array of any element type, or an
    /// aggregate with an array member at any depth.
    pub has_array: bool,
    /// The body takes the address of a declared automatic object.
    pub addr_taken: bool,
    /// The body calls `alloca` or declares a variable-length array, so its
    /// frame holds storage no declaration bounds.
    pub dynamic_alloca: bool,
}

impl SspFacts {
    /// Fold `other`'s facts in, for a body that absorbed another's locals
    /// (function inlining).
    pub fn merge(&mut self, other: SspFacts) {
        self.char_array_bytes = self.char_array_bytes.max(other.char_array_bytes);
        self.has_array |= other.has_array;
        self.addr_taken |= other.addr_taken;
        self.dynamic_alloca |= other.dynamic_alloca;
    }
}

/// The entries of [`FunctionSsa::f32_values`], [`FunctionSsa::cmp32`] and
/// [`FunctionSsa::div32`] for one value. Two instructions of one shape over
/// the same operands are one value only under equal marks: `(float)x` and
/// `(double)x` are one `FpCast`, and a comparison of the low words one
/// `Binop` with the comparison of the full values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Marks {
    pub f32: bool,
    pub cmp32: bool,
    pub div32: bool,
}

impl FunctionSsa {
    /// [`Inst::is_pure`] in this function: under `FENV_ACCESS` on, an
    /// instruction that [touches the floating-point environment](Inst::touches_fenv)
    /// has that as an effect, so it is not removed, merged or moved.
    pub(crate) fn is_pure(&self, inst: &Inst) -> bool {
        inst.is_pure() && !(self.fenv_access && inst.touches_fenv())
    }

    pub(crate) fn has_seh(&self) -> bool {
        !self.seh_scopes.is_empty()
    }

    /// The byte width of parameter `i`: 1, 2, 4, or 8.
    #[cfg_attr(not(feature = "target-wasm"), allow(dead_code))]
    pub(crate) fn param_width_bytes(&self, i: usize) -> u32 {
        if i < 64 {
            self.param_widths.bytes(i)
        } else {
            self.extra_param_widths
                .get(i - 64)
                .copied()
                .map_or(8, u32::from)
        }
    }

    /// The stamps of the body and of its per-value marks: equal keys name
    /// equal instructions, blocks, marks and `fenv_access`.
    pub(crate) fn body_key(&self) -> BodyKey {
        BodyKey {
            stamps: [
                self.insts.stamp(),
                self.blocks.stamp(),
                self.f32_values.stamp(),
                self.cmp32.stamp(),
                self.div32.stamp(),
            ],
            fenv_access: self.fenv_access,
        }
    }

    /// Empty slot `v` of an instruction nothing reads any longer: an inert
    /// zero, without the 32-bit marks of the form it held.
    pub(crate) fn blank(&mut self, v: usize) {
        self.insts[v] = Inst::Imm(0);
        for marks in [&mut self.cmp32, &mut self.div32] {
            if marks.get(v) == Some(&true) {
                marks[v] = false;
            }
        }
    }

    /// Rewrite each operand `v` of the instructions and terminators to
    /// `map(v)`, writing only those whose operands change, so an unchanged
    /// body keeps its stamps. Returns whether any changed.
    pub(crate) fn map_operands(&mut self, map: impl Fn(ValueId) -> ValueId) -> bool {
        let mut changed = false;
        for i in 0..self.insts.len() {
            let mut moves = false;
            self.insts[i].for_each_operand(|v| moves |= map(v) != v);
            if moves {
                self.insts[i].for_each_operand_mut(|v| *v = map(*v));
                changed = true;
            }
        }
        for b in 0..self.blocks.len() {
            let mut moves = false;
            self.blocks[b]
                .terminator
                .for_each_operand(|v| moves |= map(v) != v);
            if moves {
                self.blocks[b]
                    .terminator
                    .for_each_operand_mut(|v| *v = map(*v));
                changed = true;
            }
        }
        changed
    }

    /// Whether value `v` holds a single-precision pattern
    /// ([`FunctionSsa::f32_values`]); a value past the table does not.
    pub(crate) fn is_f32(&self, v: ValueId) -> bool {
        self.f32_values.get(v as usize).copied().unwrap_or(false)
    }

    /// What value `v` is besides its instruction, from the per-value tables.
    pub(crate) fn marks(&self, v: ValueId) -> Marks {
        use crate::badc_codegen::passes::narrow;
        Marks {
            f32: self.is_f32(v),
            cmp32: narrow::is_cmp32(&self.cmp32, v),
            div32: narrow::is_narrow_div(self, v),
        }
    }

    /// The SVE kind of value `v`, through the copies a live-range split made.
    pub(crate) fn value_sve_kind(&self, mut v: ValueId) -> Option<LoadKind> {
        while let Some(Inst::Copy { value, .. }) = self.insts.get(v as usize) {
            v = *value;
        }
        self.insts.get(v as usize)?.sve_kind()
    }

    /// The innermost `__try` region block `b` lies in.
    /// The arm block `b`'s conditional branch is predicted to take: the one
    /// `__builtin_expect` names, else the one of two whose block does not
    /// end the program's path (a noreturn call or `__builtin_unreachable`).
    pub(crate) fn predicted_arm(&self, b: BlockId) -> Option<Arm> {
        let (Terminator::Bz {
            target,
            fall_through,
            ..
        }
        | Terminator::Bnz {
            target,
            fall_through,
            ..
        }) = self.blocks.get(b as usize)?.terminator
        else {
            return None;
        };
        if let Some(arm) = self.predicted.get(b as usize).copied().flatten() {
            return Some(arm);
        }
        let ends = |t: BlockId| {
            matches!(
                self.blocks.get(t as usize).map(|b| b.terminator),
                Some(Terminator::Unreachable)
            )
        };
        match (ends(target), ends(fall_through)) {
            (true, false) => Some(Arm::FallThrough),
            (false, true) => Some(Arm::Target),
            _ => None,
        }
    }

    pub(crate) fn seh_scope_of(&self, b: BlockId) -> Option<u32> {
        self.block_seh.get(b as usize).copied().flatten()
    }

    /// Whether `b` is a region's handler entry, which no edge reaches.
    pub(crate) fn is_seh_target(&self, b: BlockId) -> bool {
        self.seh_scopes.iter().any(|s| s.target == Some(b))
    }

    /// Append `block` in the region block `of` lies in.
    pub(crate) fn push_block_in_scope_of(&mut self, block: Block, of: BlockId) {
        if self.has_seh() {
            let scope = self.seh_scope_of(of);
            self.block_seh.resize(self.blocks.len(), None);
            self.block_seh.push(scope);
        }
        self.blocks.push(block);
    }

    /// Each value output of the asm statement at `site` with its value: the
    /// statement's own for the first, the following [`Inst::AsmOut`] for a
    /// later one, `NO_VALUE` for a dead one.
    pub(crate) fn asm_output_values(&self, site: ValueId) -> Vec<(usize, ValueId)> {
        let Some(Inst::InlineAsm { asm, .. }) = self.insts.get(site as usize) else {
            return Vec::new();
        };
        let outs = self.insts[site as usize + 1..]
            .iter()
            .enumerate()
            .map_while(|(k, inst)| match *inst {
                Inst::AsmOut { op, .. } => Some((op as usize, site + 1 + k as ValueId)),
                _ => None,
            });
        let mut values: Vec<(usize, ValueId)> = asm
            .operands
            .iter()
            .enumerate()
            .filter(|(_, o)| o.value && o.is_output)
            .map(|(i, _)| (i, NO_VALUE))
            .collect();
        if let Some(first) = values.first_mut() {
            first.1 = site;
        }
        for (op, v) in outs {
            if let Some(e) = values.iter_mut().find(|e| e.0 == op) {
                e.1 = v;
            }
        }
        values
    }

    /// True when any inline-asm template in the body names the stack
    /// pointer (`AsmBlock::references_sp`).
    pub fn has_sp_asm(&self) -> bool {
        self.insts.iter().any(|i| match i {
            Inst::InlineAsm { asm, .. } => asm.references_sp(),
            _ => false,
        })
    }

    /// True when an inline-asm statement in the body may leave the stack
    /// pointer moved (`AsmBlock::may_move_sp`).
    pub fn has_sp_moving_asm(&self, target: crate::badc_codegen::target::Target) -> bool {
        self.insts.iter().any(|i| match i {
            Inst::InlineAsm { asm, .. } => asm.may_move_sp(target),
            _ => false,
        })
    }

    /// The blocks ending in a `Terminator::GotoIndirect`, ascending.
    pub(crate) fn indirect_branches(&self) -> impl Iterator<Item = BlockId> + '_ {
        self.blocks.iter().enumerate().filter_map(|(b, block)| {
            matches!(block.terminator, Terminator::GotoIndirect { .. }).then_some(b as BlockId)
        })
    }
}

/// A function's `multi_cell_slots` by the cells they hold, for a pass
/// that asks per access: the first object listed that holds a cell.
/// Where no two objects overlap they are sorted by base and found by a
/// search; otherwise the list is read in order.
pub(crate) struct ObjectCells<'a> {
    listed: &'a [(i64, i64)],
    sorted: Option<Vec<(i64, i64)>>,
}

impl<'a> ObjectCells<'a> {
    pub(crate) fn new(listed: &'a [(i64, i64)]) -> Self {
        let mut sorted = listed.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        let disjoint = sorted.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0);
        ObjectCells {
            listed,
            sorted: disjoint.then_some(sorted),
        }
    }

    /// The first listed object, `(base, cells)`, that holds `cell`.
    pub(crate) fn holder(&self, cell: i64) -> Option<(i64, i64)> {
        let holds = |&(b, c): &(i64, i64)| b <= cell && cell < b + c;
        match &self.sorted {
            Some(s) => s[..s.partition_point(|&(b, _)| b <= cell)]
                .last()
                .copied()
                .filter(holds),
            None => self.listed.iter().copied().find(holds),
        }
    }

    /// [`Self::holder`], or the cell alone.
    pub(crate) fn of(&self, cell: i64) -> (i64, i64) {
        self.holder(cell).unwrap_or((cell, 1))
    }
}

/// Functions that contain stack-pointer asm or reach one through the
/// unit's direct `Inst::Call` graph, by ent_pc. A caller of such a
/// function may acquire the asm by inlining, and its frame may then host
/// an activation that stays live across CFG-sequential code (a
/// stack-switch parks it, a saved context resumes it), so frame regions
/// in every such function must stay per-site. Inlining only moves bodies
/// along existing call edges, so membership computed on pre-inline
/// bodies is stable for a whole inline run.
pub(crate) fn sp_asm_reachers(funcs: &[FunctionSsa]) -> alloc::collections::BTreeSet<usize> {
    let idx_of: alloc::collections::BTreeMap<usize, usize> = funcs
        .iter()
        .enumerate()
        .map(|(i, f)| (f.ent_pc, i))
        .collect();
    let n = funcs.len();
    let mut preds: Vec<Vec<usize>> = alloc::vec![Vec::new(); n];
    for (v, f) in funcs.iter().enumerate() {
        for inst in &f.insts {
            if let Inst::Call { target_pc, .. } = inst
                && let Some(&w) = idx_of.get(target_pc)
            {
                preds[w].push(v);
            }
        }
    }
    let mut tainted: Vec<bool> = funcs.iter().map(|f| f.has_sp_asm()).collect();
    let mut work: Vec<usize> = (0..n).filter(|&v| tainted[v]).collect();
    while let Some(v) = work.pop() {
        for &p in &preds[v] {
            if !tainted[p] {
                tainted[p] = true;
                work.push(p);
            }
        }
    }
    (0..n)
        .filter(|&v| tainted[v])
        .map(|v| funcs[v].ent_pc)
        .collect()
}

/// External functions that may return twice into the caller's frame, as
/// GCC treats them without the attribute: `setjmp` and `sigsetjmp` (C99
/// 7.13.1.1, POSIX) under up to two leading underscores, `vfork`,
/// `getcontext` and `savectx`; the Windows CRT's `_setjmpex`; and
/// `__c5_msvcrt_setjmp`, the target of the Windows `setjmp` macro
/// (libc/include/setjmp.h). `Symbol::is_returns_twice_callee` matches the C
/// name and an `asm` label alike. The AArch64 inline setjmp an in-process
/// image takes is an intrinsic, recognized structurally by
/// `codegen::ssa::reg_alloc::is_setjmp_barrier`.
pub(crate) fn returns_twice_fn_name(name: &str) -> bool {
    matches!(
        name,
        "setjmp"
            | "_setjmp"
            | "__setjmp"
            | "_setjmpex"
            | "sigsetjmp"
            | "_sigsetjmp"
            | "__sigsetjmp"
            | "__c5_msvcrt_setjmp"
            | "vfork"
            | "getcontext"
            | "savectx"
    )
}

impl crate::badc_codegen::layout::DataOffsets for Inst {
    fn remap_data_offsets(&mut self, r: &dyn crate::badc_codegen::layout::DataRemap) {
        match self {
            // The only `.data` offset the IR holds; an interior address is a
            // separate add, so the payload is always an object base. A dropped
            // object's becomes `Imm(0)`, not a placeholder `ImmData` would merge.
            Inst::ImmData(off) => {
                let off = *off;
                if r.in_data(off) {
                    *self = r.remap(off, off).map_or(Inst::Imm(0), Inst::ImmData);
                }
            }
            Inst::ExceptionCode
            | Inst::Imm { .. }
            | Inst::Undef
            | Inst::ImmCode { .. }
            | Inst::ImmExtCode { .. }
            | Inst::BlockAddr { .. }
            | Inst::LocalAddr { .. }
            | Inst::TlsAddr { .. }
            | Inst::ParentLocalAddr { .. }
            | Inst::Load { .. }
            | Inst::Store { .. }
            | Inst::LoadLocal { .. }
            | Inst::StoreLocal { .. }
            | Inst::LoadIndexed { .. }
            | Inst::StoreIndexed { .. }
            | Inst::SegLoad { .. }
            | Inst::SegStore { .. }
            | Inst::Binop { .. }
            | Inst::BinopI { .. }
            | Inst::Neg { .. }
            | Inst::Fneg { .. }
            | Inst::Fma { .. }
            | Inst::MulAdd { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Udiv128 { .. }
            | Inst::Extend { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Copy { .. }
            | Inst::FpCast { .. }
            | Inst::Call { .. }
            | Inst::CallIndirect { .. }
            | Inst::CallExt { .. }
            | Inst::Mcpy { .. }
            | Inst::Mzero { .. }
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. }
            | Inst::AtomicLoad { .. }
            | Inst::AtomicStore { .. }
            | Inst::Intrinsic { .. }
            | Inst::Simd { .. }
            | Inst::SimdVal { .. }
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::Select { .. }
            | Inst::InlineAsm { .. }
            | Inst::AllocaInit { .. }
            | Inst::LifetimeEnd { .. }
            | Inst::ParamRef { .. }
            | Inst::ParamPart { .. }
            | Inst::RetPart { .. }
            | Inst::AsmOut { .. }
            | Inst::AggParts { .. }
            | Inst::Phi { .. } => {}
        }
    }
}

impl crate::badc_codegen::layout::DataOffsets for FunctionSsa {
    fn remap_data_offsets(&mut self, r: &dyn crate::badc_codegen::layout::DataRemap) {
        let Self {
            name: _,
            ent_pc: _,
            end_pc: _,
            locals: _,
            ssp: _,
            seh_scopes: _,
            block_seh: _,
            predicted: _,
            funclet_slots: _,
            n_params: _,
            is_variadic: _,
            is_inline: _,
            is_always_inline: _,
            is_noinline: _,
            is_naked: _,
            is_noreturn: _,
            conv: _,
            general_regs_only: _,
            tls_dynamic: _,
            is_weak: _,
            is_internal: _,
            section: _,
            patchable_entry: _,
            type_hash: _,
            no_instrument: _,
            no_stack_protector: _,
            const_params: _,
            restrict_params: _,
            insts,
            inst_src: _,
            blocks: _,
            use_counts: _,
            settled: _,
            cfg: _,
            extern_call_refs: _,
            extern_imm_code_refs: _,
            extern_imm_data_refs: _,
            extern_tls_refs: _,
            f32_values: _,
            cmp32: _,
            div32: _,
            low_word_tests: _,
            param_fp_mask: _,
            param_widths: _,
            extra_param_widths: _,
            agg_descs: _,
            param_aggs: _,
            param_local_slots: _,
            ret_agg: _,
            sve_pcs: _,
            ret_is_fp: _,
            ret_type_tag: _,
            indirect_result_slot: _,
            computed_goto_targets: _,
            label_data_relocs,
            jump_tables: _,
            synthetic_base: _,
            multi_cell_slots: _,
            array_slots: _,
            vector_objects: _,
            owned_params: _,
            over_aligned: _,
            frame_align: _,
            realign_region_bytes: _,
            has_returns_twice_call: _,
            did_unroll: _,
            did_inline: _,
            frees_rbp: _,
            edges_split: _,
            fenv_access: _,
            ret_low_word: _,
        } = self;
        for i in insts.iter_mut() {
            i.remap_data_offsets(r);
        }
        // A `&&label` slot follows its object's base or goes with the object.
        label_data_relocs
            .retain_mut(|l| crate::badc_codegen::layout::remap_kept_u64(&mut l.data_offset, r));
    }
}

/// Largest number of stores a fill is expanded to inline. Past it the
/// `__builtin_memset` expansion calls the library, and a non-zero local
/// fill or an `Inst::Mzero` runs as a loop.
pub(crate) const MAX_MEM_FILL_ACCESSES: i64 = 32;

/// `__builtin_object_size`'s answer where the size is not known: the
/// maximum forms (types 0 and 1) `(size_t)-1`, the minimum forms 0.
pub(crate) fn object_size_fallback(kind: i64, target: crate::badc_codegen::target::Target) -> i64 {
    if kind & 2 == 0 {
        if target.ptr_width_bytes() == 4 {
            u32::MAX as i64
        } else {
            -1
        }
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    /// A cell belongs to the first listed object that holds it: found by
    /// a search where no two objects overlap, and down the list where two
    /// do. A cell of no object stands alone.
    #[test]
    fn a_cell_belongs_to_the_first_object_listed_that_holds_it() {
        let disjoint = [(-8, 4), (-3, 2), (-20, 10), (-8, 4)];
        let o = ObjectCells::new(&disjoint);
        assert!(o.sorted.is_some());
        for (cell, object) in [
            (-6, (-8, 4)),
            (-2, (-3, 2)),
            (-11, (-20, 10)),
            (-9, (-9, 1)),
        ] {
            assert_eq!(o.of(cell), object, "cell {cell}");
        }
        let overlapping = [(-10, 2), (-10, 4), (-12, 4)];
        let o = ObjectCells::new(&overlapping);
        assert!(o.sorted.is_none());
        for (cell, object) in [
            (-9, (-10, 2)),
            (-7, (-10, 4)),
            (-11, (-12, 4)),
            (-13, (-13, 1)),
        ] {
            assert_eq!(o.of(cell), object, "cell {cell}");
        }
    }

    #[test]
    fn a_template_reading_or_writing_machine_state_is_not_register_pure() {
        for t in [
            "add %0, %1, %2",
            "bswap %0",
            "rbit %w0, %w1",
            "clz %0, %1",
            "mrs %0, sp_el0",
            "mrs %0, tpidr_el0",
        ] {
            assert!(AsmBlock::template_is_register_pure(t.as_bytes()), "{t}");
        }
        for t in [
            "rdtsc",
            "mrs %0, cntvct_el0",
            "mrs %0, rndr",
            "mrs %0, pmccntr_el0",
            "mrs %0, s3_3_c14_c0_2",
            "sysl %0, #0, c7, c14, #0",
            "rdmsr",
            "wrmsr",
            "cli",
            "iretq",
            "sysexit",
        ] {
            assert!(!AsmBlock::template_is_register_pure(t.as_bytes()), "{t}");
        }
    }

    use super::*;

    /// The call operands live out of line and an aggregate's part mask is
    /// one word, so an instruction is five words, not the twenty of the
    /// call variants' fields.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn an_instruction_is_five_words() {
        assert_eq!(core::mem::size_of::<Inst>(), 40);
        assert_eq!(core::mem::align_of::<Inst>(), 8);
    }

    /// Positions below 64 are held inline and allocate nothing; a mask is
    /// equal to another with the same positions whatever order set them.
    #[test]
    fn fp_mask_holds_its_first_word_inline() {
        let mut m = FpMask::EMPTY;
        for i in [63, 0, 5] {
            m.set(i);
        }
        assert_eq!(m.high.capacity(), 0);
        assert_eq!(m, FpMask::from_bits(1 | 1 << 5 | 1 << 63));
        let mut wide = FpMask::EMPTY;
        for i in [130, 3] {
            wide.set(i);
        }
        let mut other = FpMask::from_bits(1 << 3);
        other.set(130);
        assert_eq!(wide, other);
        assert_eq!(wide.high.len(), 2);
        assert!(wide.has(130) && !wide.has(66) && !wide.has(194));
        assert_eq!(
            alloc::format!("{wide:#x}"),
            "0x400000000000000000000000000000008"
        );
    }

    /// One instance of every operand-bearing `Inst` shape, with distinct
    /// operand ids so a dropped field is visible in the visit order.
    fn operand_bearing_insts() -> alloc::vec::Vec<(Inst, alloc::vec::Vec<ValueId>)> {
        alloc::vec![
            (
                Inst::Load {
                    addr: 1,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                alloc::vec![1]
            ),
            (
                Inst::Store {
                    addr: 1,
                    disp: 0,
                    value: 2,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                alloc::vec![1, 2]
            ),
            (
                Inst::SegLoad {
                    addr: 1,
                    kind: LoadKind::I64,
                    volatile: false,
                    seg: AsmSeg::Gs,
                    pc_rel: false,
                },
                alloc::vec![1]
            ),
            (
                Inst::SegStore {
                    addr: 1,
                    value: 2,
                    kind: StoreKind::I64,
                    volatile: false,
                    seg: AsmSeg::Fs,
                    pc_rel: false,
                },
                alloc::vec![1, 2]
            ),
            (
                Inst::StoreLocal {
                    off: 0,
                    disp: 0,
                    value: 3,
                    kind: StoreKind::I64,
                    volatile: false,
                    nsw: false
                },
                alloc::vec![3]
            ),
            (
                Inst::LoadIndexed {
                    base: 1,
                    index: 2,
                    index_ext: IndexExt::None,
                    scale: 8,
                    disp: 0,
                    kind: LoadKind::I64,
                    abs_base: false,
                },
                alloc::vec![1, 2]
            ),
            (
                Inst::StoreIndexed {
                    base: 1,
                    index: 2,
                    index_ext: IndexExt::Sxtw,
                    scale: 8,
                    disp: 0,
                    value: 3,
                    kind: StoreKind::I64,
                    abs_base: false,
                },
                alloc::vec![1, 2, 3]
            ),
            (
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs: 2
                },
                alloc::vec![1, 2]
            ),
            (
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 1,
                    rhs_imm: 7
                },
                alloc::vec![1]
            ),
            (Inst::Fneg(4), alloc::vec![4]),
            (
                Inst::Fma {
                    a: 1,
                    b: 2,
                    c: 3,
                    neg_product: false,
                    neg_addend: false
                },
                alloc::vec![1, 2, 3]
            ),
            (
                Inst::Extend {
                    value: 5,
                    kind: LoadKind::I32,
                    nsw: false
                },
                alloc::vec![5]
            ),
            (
                Inst::FpCast {
                    kind: FpCastKind::FpToInt,
                    value: 6
                },
                alloc::vec![6]
            ),
            (
                Inst::Mcpy {
                    dst: 1,
                    src: 2,
                    size: 16,
                    align: 8
                },
                alloc::vec![1, 2]
            ),
            (
                Inst::Mzero {
                    dst: 1,
                    size: 16,
                    align: 8
                },
                alloc::vec![1]
            ),
            (
                Inst::AtomicRmw {
                    op: AtomicRmwOp::Add,
                    addr: 1,
                    value: 2,
                    width: 8,
                    order: MemOrder::SeqCst
                },
                alloc::vec![1, 2]
            ),
            (
                Inst::AtomicCas {
                    addr: 1,
                    expected: 2,
                    desired: 3,
                    width: 8,
                    order: MemOrder::SeqCst
                },
                alloc::vec![1, 2, 3]
            ),
            (
                Inst::AtomicLoad {
                    addr: 1,
                    width: 4,
                    order: MemOrder::Acquire
                },
                alloc::vec![1]
            ),
            (
                Inst::AtomicStore {
                    addr: 1,
                    value: 2,
                    width: 4,
                    order: MemOrder::Release
                },
                alloc::vec![1, 2]
            ),
            (
                Inst::Intrinsic {
                    kind: 0,
                    args: alloc::vec![7, 8]
                },
                alloc::vec![7, 8]
            ),
            (
                Inst::Phi {
                    incoming: alloc::vec![(0, 9), (1, 10)],
                    kind: LoadKind::I64
                },
                alloc::vec![9, 10]
            ),
        ]
    }

    /// The walker is the one definition of which fields are operands. A
    /// variant left out of it drops its operands from every consumer's use
    /// counts and value renumbering: the access is still emitted while the
    /// operand that feeds it is treated as unreferenced.
    #[test]
    fn for_each_operand_visits_every_operand() {
        for (inst, expect) in operand_bearing_insts() {
            let mut seen = alloc::vec::Vec::new();
            inst.for_each_operand(|v| seen.push(v));
            assert_eq!(seen, expect, "operands of {inst:?}");
        }
    }

    /// The by-value and in-place walkers must visit the same fields in the
    /// same order, so a pass that renumbers through one agrees with a pass
    /// that counts through the other.
    #[test]
    fn operand_walkers_agree() {
        for (mut inst, _) in operand_bearing_insts() {
            let mut by_ref = alloc::vec::Vec::new();
            inst.for_each_operand(|v| by_ref.push(v));
            let mut by_mut = alloc::vec::Vec::new();
            inst.for_each_operand_mut(|v| by_mut.push(*v));
            assert_eq!(by_ref, by_mut, "walker disagreement on {inst:?}");
        }
    }

    /// Renumbering through the walker must reach a segment access's address
    /// and stored value. A walk that dropped them left the operands pointing
    /// at pre-rewrite values.
    /// A store kind's object takes what the load kind of its name reads,
    /// the x87 store writing 10 of those 16 bytes; the integer kinds alone
    /// have an integer width.
    #[test]
    fn a_store_kinds_object_is_its_load_kinds() {
        use {LoadKind as L, StoreKind as S};
        let pairs = [
            (S::I8, L::I8),
            (S::I16, L::I16),
            (S::I32, L::I32),
            (S::I64, L::I64),
            (S::F32, L::F32),
            (S::F64, L::F64),
            (S::F80, L::F80),
            (S::F128, L::F128),
            (S::V128, L::V128),
            (S::V256, L::V256),
            (S::V512, L::V512),
        ];
        for (s, l) in pairs {
            assert_eq!(s.object_bytes(), l.bytes(), "{s:?}");
            assert_eq!(s.int_bytes(), l.int_bytes(), "{s:?}");
            assert_eq!(s.bytes() == s.object_bytes(), s != S::F80, "{s:?}");
        }
        assert_eq!(S::F80.bytes(), 10);
    }

    #[test]
    fn segment_access_operands_are_renumbered() {
        let mut load = Inst::SegLoad {
            addr: 1,
            kind: LoadKind::I64,
            volatile: false,
            seg: AsmSeg::Gs,
            pc_rel: false,
        };
        load.for_each_operand_mut(|v| *v += 100);
        assert!(matches!(load, Inst::SegLoad { addr: 101, .. }));

        let mut store = Inst::SegStore {
            addr: 1,
            value: 2,
            kind: StoreKind::I64,
            volatile: false,
            seg: AsmSeg::Gs,
            pc_rel: false,
        };
        store.for_each_operand_mut(|v| *v += 100);
        assert!(matches!(
            store,
            Inst::SegStore {
                addr: 101,
                value: 102,
                ..
            }
        ));
    }
}
