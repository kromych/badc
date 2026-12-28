//! Parameter and return placement under the target calling convention.

use super::*;

/// Post-call extension recipe for a libc return value. The host
/// ABI puts sub-word integer returns in the low bits of the
/// platform's return register and leaves the upper bits undefined
/// (Win64 spec) or merely unspecified (SysV); c5's accumulator is
/// 64-bit so the codegen must extend before downstream ops read
/// it. Built from a [`ResolvedImport::return_type_tag`] via
/// [`return_extension`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnExt {
    /// Already 64-bit (pointer, `long long`, LP64 `long`, FP), or no
    /// value at all (`void`) -- the caller takes the host return
    /// register as it is.
    None,
    /// Sign-extend the low 8 / 16 / 32 bits.
    Sign8,
    Sign16,
    Sign32,
    /// Zero-extend the low 8 / 16 / 32 bits.
    Zero8,
    Zero16,
    Zero32,
}

impl ReturnExt {
    /// True for the widenings that write only bits 32..63, leaving the
    /// low word as the callee set it.
    pub(crate) fn high_word_only(self) -> bool {
        matches!(self, ReturnExt::Sign32 | ReturnExt::Zero32)
    }
}

/// The extension a call site applies to `v`, the result of an import
/// returning `return_type_tag`: none for a result nothing reads, none for
/// a 32-bit widening whose high word nothing reads, and none without a
/// prototype on record.
pub(crate) fn call_result_extension(
    return_type_tag: Option<i64>,
    target: Target,
    alloc: &ssa::reg_alloc::Allocation,
    v: crate::badc_codegen::ir::ValueId,
) -> ReturnExt {
    let ext = return_type_tag.map_or(ReturnExt::None, |tag| return_extension(tag, target));
    if alloc.is_unread(v) || (ext.high_word_only() && alloc.high_dead(v)) {
        return ReturnExt::None;
    }
    ext
}

/// Where a single call argument lands on the host ABI. Produced
/// by [`plan_call_args`], consumed by the per-arch lowering at
/// `Inst::CallExt` and (in non-variadic shape) at `Inst::Call`
/// / `Inst::CallIndirect`. The placement is target-agnostic; the
/// per-arch emitter turns each variant into the right load /
/// store instruction pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgPlacement {
    /// Goes into this integer arg register (one of `Abi::int_arg_regs`).
    IntReg(u8),
    /// Goes into a floating-point arg register. Index is the
    /// register number (d0..d7 on aarch64, xmm0..xmm7 on
    /// x86_64), or z0..z7 for an SVE vector.
    FpReg(u8),
    /// An SVE predicate in p0..p3.
    PredReg(u8),
    /// Goes onto the host outgoing-args stack at `[sp + offset]`
    /// (post-`shadow_space`, post-scratch-allocation). 8-byte
    /// stride.
    Stack(u32),
    /// An aggregate passed by value in up to four register slots
    /// (`regs[0..n]`), one per eightbyte / HFA member. Each
    /// [`ClassReg`] names the concrete register and whether it is an
    /// integer or FP register; the emitter loads the k-th slot from the
    /// offset `abi_classify::register_slots` gives it (System V) or from
    /// the HFA member's own. C99 aggregates pass at most two GPRs
    /// (System V eightbytes) or four FP registers (AAPCS64 HFA), so
    /// four slots suffice and the placement stays `Copy`. `align` is
    /// the aggregate's own alignment, the bound on the width of an
    /// access against it under [`NativeOptions::strict_align`].
    StructRegs {
        regs: [ClassReg; 4],
        n: u8,
        align: u32,
    },
    /// An aggregate passed wholly on the outgoing-args stack: the
    /// caller copies `size` bytes to `[sp + off]` (System V MEMORY
    /// class, or a register-bank-exhausted small aggregate). `align`
    /// bounds the copy's transfer width as in [`Self::StructRegs`];
    /// the destination stack slot is 8-aligned.
    StructStack { off: u32, size: u32, align: u32 },
    /// A composite whose first eightbyte goes into integer argument register
    /// `reg` and whose other `size - 8` bytes go to `[sp + off]`: the Windows
    /// arm64 variadic rule that loads the first 64 bytes of the argument stack
    /// into x0-x7.
    StructSplit {
        reg: u8,
        off: u32,
        size: u32,
        align: u32,
    },
}

impl ArgPlacement {
    /// The register word of a [`Self::StructSplit`] as the one-register
    /// aggregate it is loaded like; any other placement unchanged.
    pub(crate) fn register_part(self) -> Self {
        match self {
            Self::StructSplit { reg, align, .. } => {
                let mut regs = [ClassReg {
                    reg: 0,
                    is_fp: false,
                }; 4];
                regs[0].reg = reg;
                Self::StructRegs { regs, n: 1, align }
            }
            p => p,
        }
    }
}

/// One register slot of an [`ArgPlacement::StructRegs`]: the
/// concrete register number plus whether it is an FP register, so
/// the emitter picks the integer vs FP load without re-deriving the
/// class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassReg {
    pub reg: u8,
    pub is_fp: bool,
}

/// Per-call argument plan + the host outgoing-args reservation
/// the call site has to pre-allocate before staging the args.
#[derive(Debug, Clone)]
pub struct CallPlan {
    /// One entry per c5-stack arg, in source order. Length
    /// matches `arg_count`.
    pub placements: alloc::vec::Vec<ArgPlacement>,
    /// Total bytes the caller must subtract from SP before
    /// writing stack args, rounded up to a multiple of `sp_align`
    /// to keep SP aligned at the call. Includes `shadow_space`
    /// (Win64 reserves 32 bytes for the callee to spill its
    /// register args; AAPCS64 / SysV reserve 0).
    pub scratch_bytes: u32,
    /// The alignment of SP at the call: 16, or more where a stack argument
    /// needs it ([`Abi::stack_arg_align`]).
    pub sp_align: u32,
    /// AAPCS64 NGRN and NSRN after the arguments, and their unrounded stack bytes.
    pub next_gpr: usize,
    pub next_fpr: usize,
    pub stack_bytes: u32,
    /// The bytes each `Stack` placement takes: 8, or under
    /// `Abi::packed_stack_args` a named argument's own width.
    pub stack_widths: crate::badc_codegen::ir::ArgWidths,
    /// `(fp, int)`: an `FpReg(fp)` argument the call also copies into
    /// integer register `int` (see [`plan_mirrored_call`]).
    pub fp_mirrors: alloc::vec::Vec<(u8, u8)>,
}

impl CallPlan {
    /// The integer registers the placements fill.
    pub(crate) fn int_regs(&self) -> impl Iterator<Item = u8> + '_ {
        self.placements
            .iter()
            .flat_map(|p| {
                let (one, parts): (Option<u8>, &[ClassReg]) = match p {
                    ArgPlacement::IntReg(r) => (Some(*r), &[]),
                    ArgPlacement::StructSplit { reg, .. } => (Some(*reg), &[]),
                    ArgPlacement::StructRegs { regs, n, .. } => (None, &regs[..*n as usize]),
                    _ => (None, &[]),
                };
                one.into_iter()
                    .chain(parts.iter().filter(|c| !c.is_fp).map(|c| c.reg))
            })
            .chain(self.fp_mirrors.iter().map(|&(_, r)| r))
    }

    /// [`Self::int_regs`] less those an argument that is `value` itself fills.
    pub(crate) fn int_regs_besides<'a>(
        &'a self,
        args: &'a [u32],
        value: u32,
    ) -> impl Iterator<Item = u8> + 'a {
        self.int_regs().filter(move |&r| {
            !self
                .placements
                .iter()
                .zip(args)
                .any(|(p, &a)| a == value && matches!(*p, ArgPlacement::IntReg(x) if x == r))
        })
    }
}

/// The Microsoft x64 placement of a call to a variadic or unprototyped
/// callee: each argument by its position, a floating-point one in the xmm
/// register of its position and copied into the integer register of the
/// same position, where a callee reading its arguments as integers finds
/// it. Past the four register positions every argument takes its stack
/// slot.
pub(crate) fn plan_mirrored_call(
    arg_count: usize,
    fp_arg_mask: &crate::badc_codegen::ir::FpMask,
    abi: Abi,
    aggs: &[Option<ArgAgg>],
) -> CallPlan {
    debug_assert!(abi.position_indexed_args);
    let mut plan = plan_call_args_aggs(
        arg_count,
        arg_count,
        fp_arg_mask,
        abi,
        aggs,
        false,
        crate::badc_codegen::ir::ArgWidths::default(),
    );
    plan.fp_mirrors = plan
        .placements
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match *p {
            ArgPlacement::FpReg(x) => abi.int_arg_regs.get(i).map(|&r| (x, r)),
            _ => None,
        })
        .collect();
    plan
}

/// The leading arguments a call places as named: none of a Windows arm64 variadic callee's.
pub(crate) fn named_args(abi: Abi, callee_variadic: bool, fixed_args: usize, args: usize) -> usize {
    if !callee_variadic {
        args
    } else if int_bank_call(abi, callee_variadic) {
        0
    } else {
        fixed_args
    }
}

/// Whether a call places every argument in the integer bank, a
/// floating-point one as its bits: a Windows arm64 variadic callee's.
pub(crate) fn int_bank_call(abi: Abi, callee_variadic: bool) -> bool {
    callee_variadic && abi.win_arm64_variadic()
}

/// Decide where each of `arg_count` call arguments lands per
/// `abi`'s ABI dialect, given the per-arg FP-ness bitmap and how
/// many of the args are fixed (the rest are variadic). The
/// returned [`CallPlan`] is consumed by the per-arch emitter.
///
/// Argument-placement rules across the four supported dialects:
///
/// * **Standard AAPCS64 / SysV** (Linux aarch64, Linux x86_64):
///   ints to `int_arg_regs`, FP scalars to the FP-reg bank,
///   overflow to the host stack. Variadic args are placed
///   identically to fixed ones.
/// * **macOS arm64** (`variadic_on_stack`): fixed args follow
///   AAPCS64; variadic args spill to the host stack at 8-byte
///   stride, no FP regs used.
/// * **Win64** (`position_indexed_args`): each argument by its
///   position in either bank, then the stack; a call to a variadic
///   or unprototyped callee is [`plan_mirrored_call`]'s.
/// * **Windows aarch64** (`variadic_int_only`): fixed args follow
///   the standard placement; variadic args use the integer reg bank
///   only (FP variadic args ride int regs as their raw bit pattern),
///   then overflow to the stack.
pub(crate) fn plan_call_args(
    arg_count: usize,
    fixed_args: usize,
    fp_arg_mask: &crate::badc_codegen::ir::FpMask,
    abi: Abi,
) -> CallPlan {
    let widths = crate::badc_codegen::ir::ArgWidths::default();
    plan_call_args_aggs(arg_count, fixed_args, fp_arg_mask, abi, &[], false, widths)
}

/// One call argument's aggregate classification, for the
/// struct-aware planner. `class` comes from
/// [`abi_classify::classify_aggregate`]; `size` is the aggregate's
/// byte size (needed for the stack reservation when it is passed by
/// memory or by an implicit-reference copy); `align` is its own
/// alignment, which the placement carries to the marshalling site.
#[derive(Clone)]
#[allow(dead_code)] // constructed by the per-arch emit's struct path
pub struct ArgAgg {
    pub class: abi_classify::AggClass,
    pub size: u32,
    pub align: u32,
    /// `abi_classify::arg_align`; `align` still bounds the transfer width.
    pub arg_align: u32,
    /// Alignment and bytes of its stack slot as a named argument, where the
    /// platform's compilers depart from AAPCS64 6.8.2 ([`named_slot`]).
    pub named_slot: Option<(u32, u32)>,
}

/// The slot of a named argument of type `desc` that no vector register
/// takes. clang for Apple targets packs a homogeneous aggregate as its
/// elements and a narrow vector as the 32-bit integer it crosses as; cl for
/// Windows starts a homogeneous aggregate at any multiple of 8.
fn named_slot(desc: &crate::badc_codegen::ir::AggDesc, abi: Abi) -> Option<(u32, u32)> {
    if abi.packed_stack_args {
        if abi_classify::is_narrow_vector(desc) {
            return Some((4, 4));
        }
        return desc.homogeneous.map(|h| (h.width(), desc.size));
    }
    let composite = desc.kind == crate::badc_codegen::ir::AggKind::Composite;
    (abi.win_arm64_variadic() && composite && desc.homogeneous.is_some())
        .then(|| (8, desc.size.next_multiple_of(8)))
}

impl ArgAgg {
    /// An SVE vector, or predicate when `pred`, which the planner places
    /// by [`abi_classify::AggClass::Scalable`]'s rule.
    pub fn scalable(pred: bool) -> Self {
        Self {
            class: abi_classify::AggClass::Scalable { pred },
            size: 8,
            align: 8,
            arg_align: 8,
            named_slot: None,
        }
    }

    /// The classification every call site and callee entry takes for `desc`.
    pub fn new(desc: &crate::badc_codegen::ir::AggDesc, abi: Abi) -> Self {
        Self {
            class: abi_classify::classify_aggregate(desc, abi, false),
            size: desc.size,
            align: desc.align,
            arg_align: abi_classify::arg_align(desc.align, desc.member_align, abi),
            named_slot: named_slot(desc, abi),
        }
    }
}

impl crate::badc_codegen::ir::CallOperands {
    /// The placement of the arguments under `abi`, the callee's convention, with
    /// `aggs` the aggregates among them.
    pub(crate) fn plan(&self, aggs: &[Option<ArgAgg>], abi: Abi) -> CallPlan {
        let n = self.args.len();
        let named = named_args(abi, self.callee_variadic, self.fixed_args.min(n), n);
        let (mask, widths) = (&self.fp_arg_mask, self.arg_widths);
        plan_call_args_aggs(n, named, mask, abi, aggs, false, widths)
    }
}

/// C.10: the next general register, rounded up to even for a 16-aligned `agg`.
fn pair_align16(int_idx: usize, int_max: usize, agg: &ArgAgg, abi: Abi) -> usize {
    if abi.pair_align16_gprs && agg.arg_align >= 16 {
        int_idx.next_multiple_of(2).min(int_max)
    } else {
        int_idx
    }
}

/// Struct-aware [`plan_call_args`]. `aggs[i]` is `Some` when
/// `args[i]` is an aggregate passed by value; the scalar arms are
/// identical to the no-aggregate planner. `ret_via_first_int`
/// reserves the first integer argument register for a hidden
/// return-value pointer (System V MEMORY / Win64 oversize return);
/// AAPCS64 uses x8 instead and passes `false`.
pub(crate) fn plan_call_args_aggs(
    arg_count: usize,
    fixed_args: usize,
    fp_arg_mask: &crate::badc_codegen::ir::FpMask,
    abi: Abi,
    aggs: &[Option<ArgAgg>],
    ret_via_first_int: bool,
    widths: crate::badc_codegen::ir::ArgWidths,
) -> CallPlan {
    use abi_classify::{AggClass, RegClass};
    let mut placements = alloc::vec::Vec::with_capacity(arg_count);
    let int_max = abi.int_arg_regs.len();
    let mut int_idx = if ret_via_first_int { 1 } else { 0 };
    let mut fp_idx = 0usize;
    let mut stack_used: u32 = 0;
    let mut stack_widths = crate::badc_codegen::ir::ArgWidths::default();
    // A scalar's stack slot: 8 bytes, or a named argument's own width at
    // its own alignment where the convention packs them.
    let mut scalar_slot = |stack_used: &mut u32, i: usize| {
        let bytes = if abi.packed_stack_args && i < fixed_args {
            widths.bytes(i)
        } else {
            8
        };
        stack_widths.set(i, bytes);
        let off = stack_used.next_multiple_of(bytes);
        *stack_used = off + bytes;
        off
    };
    let mut sp_align = 16;
    let mut agg_slot = |stack_used: &mut u32, agg: &ArgAgg| {
        let align = abi.stack_arg_align(agg.arg_align);
        sp_align = sp_align.max(align);
        let off = stack_used.next_multiple_of(align);
        *stack_used = off + agg.size.next_multiple_of(8);
        ArgPlacement::StructStack {
            off,
            size: agg.size,
            align: agg.align,
        }
    };
    let mut pred_idx = 0u8;
    for i in 0..arg_count {
        // An SVE argument the registers do not take passes as the address
        // of the caller's copy, an integer argument.
        if let Some(Some(ArgAgg {
            class: AggClass::Scalable { pred },
            ..
        })) = aggs.get(i)
        {
            let named = i < fixed_args;
            let placement = if named && *pred && pred_idx < 4 {
                pred_idx += 1;
                ArgPlacement::PredReg(pred_idx - 1)
            } else if named && !*pred && fp_idx < 8 {
                fp_idx += 1;
                ArgPlacement::FpReg(fp_idx as u8 - 1)
            } else if int_idx < int_max {
                int_idx += 1;
                ArgPlacement::IntReg(abi.int_arg_regs[int_idx - 1])
            } else {
                ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
            };
            placements.push(placement);
            continue;
        }
        // Aggregate argument: classify into registers / by-reference
        // / by-stack per the host ABI. A variadic aggregate on the
        // macOS AAPCS64 variadic ABI rides the overflow stack like
        // every other variadic argument (the callee's va_arg reads it
        // from there); on the register-save variadic ABIs it stays in
        // the argument registers and the callee spills them to its
        // save area.
        if let Some(Some(agg)) = aggs.get(i) {
            // An aggregate classed in no register, an empty record, takes no
            // stack slot either, variadic or not.
            if matches!(&agg.class, AggClass::Regs(c) if c.is_empty()) {
                placements.push(ArgPlacement::StructRegs {
                    regs: [ClassReg {
                        reg: 0,
                        is_fp: false,
                    }; 4],
                    n: 0,
                    align: agg.align,
                });
                continue;
            }
            let aligned = (agg.size + 7) & !7;
            if i >= fixed_args && abi.variadic_on_stack {
                placements.push(agg_slot(&mut stack_used, agg));
                continue;
            }
            // Win64 (Microsoft x64) places arguments positionally: each
            // argument, including an aggregate, occupies the single
            // register slot for its position rather than a separate
            // integer / SSE bank. The host-ABI path tags only
            // {1,2,4,8}-byte aggregates here, each one GPR; place it at
            // `int_arg_regs[i]` so it lines up with the scalar
            // positional placement above, then overflow to the stack.
            if abi.position_indexed_args {
                let placement = if i < int_max {
                    let mut regs = [ClassReg {
                        reg: 0,
                        is_fp: false,
                    }; 4];
                    regs[0] = ClassReg {
                        reg: abi.int_arg_regs[i],
                        is_fp: false,
                    };
                    ArgPlacement::StructRegs {
                        regs,
                        n: 1,
                        align: agg.align,
                    }
                } else {
                    agg_slot(&mut stack_used, agg)
                };
                placements.push(placement);
                continue;
            }
            // Windows aarch64 variadic convention: an anonymous composite
            // is passed as if all SIMD/FP registers were unavailable -- a
            // <= 16-byte composite (HFA or not) rides the integer bank
            // x0-x7 then the stack, a larger one goes by reference, its
            // copy's address an integer argument. The callee's va_arg walks
            // one 8-byte-stride region, so an FP bank placement would read
            // garbage on both sides.
            if i >= fixed_args && abi.win_arm64_variadic() {
                let placement = if agg.size > 16 {
                    if int_idx < int_max {
                        let r = abi.int_arg_regs[int_idx];
                        int_idx += 1;
                        ArgPlacement::IntReg(r)
                    } else {
                        let off = stack_used.next_multiple_of(8);
                        stack_used = off + 8;
                        ArgPlacement::Stack(off)
                    }
                } else {
                    let need = (aligned as usize / 8).max(1);
                    int_idx = pair_align16(int_idx, int_max, agg, abi);
                    if int_idx + need <= int_max {
                        let mut regs = [ClassReg {
                            reg: 0,
                            is_fp: false,
                        }; 4];
                        for (n, slot) in regs.iter_mut().enumerate().take(need) {
                            *slot = ClassReg {
                                reg: abi.int_arg_regs[int_idx],
                                is_fp: false,
                            };
                            let _ = n;
                            int_idx += 1;
                        }
                        ArgPlacement::StructRegs {
                            regs,
                            n: need as u8,
                            align: agg.align,
                        }
                    } else if int_idx < int_max {
                        let reg = abi.int_arg_regs[int_idx];
                        int_idx = int_max;
                        let off = stack_used;
                        stack_used = off + aligned - 8;
                        ArgPlacement::StructSplit {
                            reg,
                            off,
                            size: agg.size,
                            align: agg.align,
                        }
                    } else {
                        agg_slot(&mut stack_used, agg)
                    }
                };
                placements.push(placement);
                continue;
            }
            // An unnamed 32-byte vector goes in memory, where a gcc-compiled
            // `va_arg` reads it.
            let memory = AggClass::ByStack;
            let class = match &agg.class {
                AggClass::Regs(c) if i >= fixed_args && c[..] == [RegClass::Vector256] => &memory,
                c => c,
            };
            let placement = match class {
                AggClass::Regs(classes) => {
                    let need_int = classes.iter().filter(|c| **c == RegClass::Integer).count();
                    let need_fp = classes
                        .iter()
                        .filter(|c| {
                            matches!(c, RegClass::Sse | RegClass::Vector | RegClass::Vector256)
                        })
                        .count();
                    if need_int > 0 && need_fp == 0 {
                        int_idx = pair_align16(int_idx, int_max, agg, abi);
                    }
                    if int_idx + need_int <= int_max && fp_idx + need_fp <= 8 {
                        let mut regs = [ClassReg {
                            reg: 0,
                            is_fp: false,
                        }; 4];
                        let mut n = 0u8;
                        for (c, _) in abi_classify::register_slots(classes) {
                            regs[n as usize] = match c {
                                RegClass::Integer => {
                                    let r = abi.int_arg_regs[int_idx];
                                    int_idx += 1;
                                    ClassReg {
                                        reg: r,
                                        is_fp: false,
                                    }
                                }
                                RegClass::X87 | RegClass::NoClass => {
                                    unreachable!("an argument register is never {c:?}")
                                }
                                RegClass::Sse | RegClass::Vector | RegClass::Vector256 => {
                                    let r = fp_idx as u8;
                                    fp_idx += 1;
                                    ClassReg {
                                        reg: r,
                                        is_fp: true,
                                    }
                                }
                            };
                            n += 1;
                        }
                        ArgPlacement::StructRegs {
                            regs,
                            n,
                            align: agg.align,
                        }
                    } else {
                        // The aggregate spills to the stack. AAPCS64
                        // 6.8.2 then exhausts the matching register file
                        // for the rest of the call: a general (GP)
                        // composite sets NGRN = 8 (C.13), an HFA/HVA sets
                        // NSRN = 8 (C.5). System V AMD64 3.2.3 exhausts
                        // nothing -- only this argument goes to memory and
                        // later arguments keep filling free registers.
                        if matches!(abi.arch, Arch::Aarch64) {
                            if need_fp > 0 && need_int == 0 {
                                fp_idx = 8;
                            } else {
                                int_idx = int_max;
                            }
                        }
                        if let Some((align, bytes)) = agg.named_slot
                            && i < fixed_args
                        {
                            let off = stack_used.next_multiple_of(align);
                            stack_used = off + bytes;
                            ArgPlacement::StructStack {
                                off,
                                size: agg.size,
                                align: agg.align,
                            }
                        } else {
                            agg_slot(&mut stack_used, agg)
                        }
                    }
                }
                // The argument is the address of the caller's copy.
                AggClass::ByRef => {
                    if int_idx < int_max {
                        let r = abi.int_arg_regs[int_idx];
                        int_idx += 1;
                        ArgPlacement::IntReg(r)
                    } else {
                        let off = stack_used.next_multiple_of(8);
                        stack_used = off + 8;
                        ArgPlacement::Stack(off)
                    }
                }
                // `ReturnIndirect` is no classification of an argument;
                // treat it as by-stack defensively.
                AggClass::ByStack | AggClass::ReturnIndirect => agg_slot(&mut stack_used, agg),
                AggClass::Scalable { .. } => unreachable!("placed above"),
            };
            placements.push(placement);
            continue;
        }
        let is_fp = fp_arg_mask.has(i);
        let is_variadic = i >= fixed_args;
        let force_stack = is_variadic && abi.variadic_on_stack;
        let allow_fp_reg = !is_variadic || !abi.variadic_int_only;

        let placement = if force_stack {
            ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
        } else if abi.position_indexed_args {
            // Win64: arg position i picks reg i for both int and
            // FP, a variadic argument's as a named one's. No separate
            // counters; arg 0 burns slot 0 even if a prior FP arg
            // already used xmm0.
            if i < int_max {
                if is_fp {
                    ArgPlacement::FpReg(i as u8)
                } else {
                    ArgPlacement::IntReg(abi.int_arg_regs[i])
                }
            } else {
                ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
            }
        } else if is_fp && allow_fp_reg && fp_idx < 8 {
            let r = fp_idx as u8;
            fp_idx += 1;
            ArgPlacement::FpReg(r)
        } else if is_fp && allow_fp_reg {
            // A fixed floating-point argument that exhausted the eight
            // FP argument registers overflows to the host stack, not the
            // integer bank (System V AMD64 3.2.3 / AAPCS64 6.4.1). The
            // integer-bank fall-through below is reserved for variadic
            // FP arguments under `variadic_int_only` (Windows arm64),
            // where `allow_fp_reg` is already false.
            ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
        } else if int_idx < int_max {
            // Routes both real int args and variadic FP args
            // (under `variadic_int_only`) through the integer
            // bank. The c5 stack stores every value as its raw
            // 8-byte bit pattern, so the int-reg transfer
            // matches what va_arg(double) on Microsoft reads
            // back from the saved-int area.
            let r = abi.int_arg_regs[int_idx];
            int_idx += 1;
            ArgPlacement::IntReg(r)
        } else {
            ArgPlacement::Stack(scalar_slot(&mut stack_used, i))
        };
        placements.push(placement);
    }

    // Shadow space rides ABOVE the outgoing-args region on Win64
    // (caller-reserved area the callee may spill register args
    // into). Add it to the reservation so the
    // `[sp + offset]` writes from `Stack(offset)` land past it.
    let raw = stack_used + abi.shadow_space;
    let scratch_bytes = raw.next_multiple_of(sp_align);
    // Per `Stack(offset)` semantics, the caller writes each arg
    // at `[sp + shadow_space + offset]`. Rebase the offsets so
    // the emitter can use them directly without re-adding
    // shadow_space on each store.
    if abi.shadow_space > 0 {
        for p in placements.iter_mut() {
            match p {
                ArgPlacement::Stack(off)
                | ArgPlacement::StructStack { off, .. }
                | ArgPlacement::StructSplit { off, .. } => *off += abi.shadow_space,
                _ => {}
            }
        }
    }
    CallPlan {
        fp_mirrors: alloc::vec::Vec::new(),
        placements,
        scratch_bytes,
        sp_align,
        next_gpr: int_idx,
        next_fpr: fp_idx,
        stack_bytes: stack_used,
        stack_widths,
    }
}

/// Per-parameter placement for a callee: resolves each parameter's
/// incoming placement, with `aggs[k]` describing an aggregate
/// parameter passed by value. Mirrors the caller's
/// [`plan_call_args_aggs`] so both ends agree on register
/// assignment.
pub fn plan_param_regs_aggs(
    n_params: usize,
    fp_mask: &crate::badc_codegen::ir::FpMask,
    abi: Abi,
    aggs: &[Option<ArgAgg>],
    widths: crate::badc_codegen::ir::ArgWidths,
) -> CallPlan {
    plan_call_args_aggs(n_params, n_params, fp_mask, abi, aggs, false, widths)
}

/// Decide how to extend a return value of type `return_type_tag` into the
/// c5 accumulator. `target` is needed to decide the `long` width:
/// LP64 (Linux / macOS) -- 8 bytes, no extension; LLP64 (Windows)
/// -- 4 bytes, extend per the unsigned bit.
pub(crate) fn return_extension(return_type_tag: i64, target: Target) -> ReturnExt {
    use crate::badc_codegen::types as ty_helpers;
    use crate::badc_codegen::types::Ty;
    // `void` shares `unsigned char`'s band; the call leaves no value.
    if ty_helpers::is_void_ty(return_type_tag) {
        return ReturnExt::None;
    }
    let unsigned = ty_helpers::is_unsigned_ty(return_type_tag);
    let bare = ty_helpers::strip_unsigned(return_type_tag);
    if ty_helpers::is_pointer_ty(bare) {
        return if target.ptr_width_bytes() == 4 {
            ReturnExt::Zero32
        } else {
            ReturnExt::None
        };
    }
    if ty_helpers::is_float_ty(bare) || ty_helpers::is_double_ty(bare) {
        // FP returns ride XMM / V0; the int-return-register copy
        // is dead code for those signatures.
        return ReturnExt::None;
    }
    if ty_helpers::is_long_long_ty(bare) {
        return ReturnExt::None;
    }
    if ty_helpers::is_long_ty(bare) {
        // LP64: long is 8 bytes -- no extension. LLP64: long is
        // 4 bytes -- extend per signedness.
        if target.long_width_bytes() == 8 {
            return ReturnExt::None;
        }
        return if unsigned {
            ReturnExt::Zero32
        } else {
            ReturnExt::Sign32
        };
    }
    if bare == Ty::Int as i64 {
        return if unsigned {
            ReturnExt::Zero32
        } else {
            ReturnExt::Sign32
        };
    }
    if bare == Ty::Bool as i64 {
        // `_Bool` holds 0 / 1 in the low byte; zero-extend.
        return ReturnExt::Zero8;
    }
    if bare == Ty::Short as i64 {
        return if unsigned {
            ReturnExt::Zero16
        } else {
            ReturnExt::Sign16
        };
    }
    if bare == Ty::Char as i64 {
        return if unsigned {
            ReturnExt::Zero8
        } else {
            ReturnExt::Sign8
        };
    }
    ReturnExt::None
}

/// True when `return_type_tag` is an integer type narrower than the return
/// register at `target`, so the result occupies the low word and bits 32..63
/// carry none of it (SysV AMD64 3.2.3, AAPCS64 6.9, Win64: a sub-register
/// return leaves the rest of the register unspecified): `long` on LLP64,
/// and the types narrower than `int` on every target. A caller reading such
/// a result above the type's width extends it itself.
pub fn return_rides_low_word(return_type_tag: i64, target: Target) -> bool {
    use crate::badc_codegen::types as ty_helpers;
    use crate::badc_codegen::types::Ty;
    if ty_helpers::is_void_ty(return_type_tag) {
        return false;
    }
    let bare = ty_helpers::strip_unsigned(return_type_tag);
    if ty_helpers::is_pointer_ty(bare) {
        return target.ptr_width_bytes() == 4;
    }
    [Ty::Bool, Ty::Char, Ty::Short, Ty::Int]
        .iter()
        .any(|&t| bare == t as i64)
        || (bare == Ty::Long as i64 && target.long_width_bytes() == 4)
}

/// Per-target ABI description. Replaces the old free-form
/// `TargetOptions { variadic_on_stack, win64_abi }` with an
/// explicit catalog of every choice the lowering pass has to
/// make: which registers carry integer arguments, how much
/// shadow space the caller reserves, whether variadic calls go
/// through the macOS-flavoured stack-packing path, and whether
/// the System V `xor eax, eax` (zero XMM count) pre-call
/// instruction is required.
///
/// Each native backend reads only the fields it needs; adding a
/// target is one new row in [`Target::abi`]. Register lists are
/// raw `u8` codes (the same encoding `aarch64::Reg` /
/// `x86_64::Reg` use) so a single `Abi` struct can describe
/// both arches without a big sum type at the use site -- the
/// per-arch lowering wraps the bytes in its own `Reg`.
#[derive(Debug, Clone, Copy)]
pub struct Abi {
    /// Arch the lowering should produce instructions for. The
    /// `lower_for` dispatch already keys on this, but having it
    /// inside `Abi` lets ABI-aware helpers (entry stubs, fixup
    /// patchers) carry one struct around rather than two.
    #[allow(dead_code)]
    pub arch: Arch,
    /// Any args past the slice spill to the native stack at
    /// `[rsp + shadow_space + (i - regs.len()) * 8]`.
    ///
    /// AAPCS64 (Linux/macOS/Windows on aarch64): x0..x7.
    /// SysV x86_64: rdi, rsi, rdx, rcx, r8, r9.
    /// Win64 x86_64: rcx, rdx, r8, r9.
    pub int_arg_regs: &'static [u8],
    /// Bytes of caller-reserved "shadow space" at the start of
    /// the outgoing-args area. Win64 reserves 32 (4 register
    /// args' worth) so the callee may spill them to known
    /// offsets; SysV / AAPCS64 reserve none.
    pub shadow_space: u32,
    /// Variadic calls follow a non-register-only ABI on macOS
    /// arm64: variadic args spill to the native stack with
    /// 8-byte spacing rather than going through `int_arg_regs`.
    /// The lowering pre-allocates a scratch region before the
    /// call and packs args there. Linux AAPCS64 and SysV both
    /// pass variadic args identically to fixed args, so this
    /// flag is unset for them.
    pub variadic_on_stack: bool,
    /// Windows variadic ABI passes variadic args through the
    /// integer arg registers + the host stack, never through the
    /// FP arg registers. Microsoft's `va_arg(double)` reads the
    /// raw 8-byte bit pattern from the integer side (`__gr_top`
    /// on Aarch64, the saved-int area on x64), so an AAPCS64-
    /// or SysV-style FP-reg placement causes msvcrt's printf to
    /// see denormal garbage. Mutually exclusive with
    /// `variadic_on_stack` (Apple's all-stack flavor).
    pub variadic_int_only: bool,
    /// Win64 places each arg in the register at its argument
    /// position (arg 0 -> `int_arg_regs[0]` / xmm0, arg 1 ->
    /// `int_arg_regs[1]` / xmm1, ...) -- the type of arg 1 doesn't
    /// shift arg 2's register. SysV / AAPCS64 instead advance
    /// independent int and FP counters, so an FP arg in the
    /// middle of an int sequence doesn't burn an int reg slot.
    pub position_indexed_args: bool,
    /// AAPCS64 C.10: an argument with 16-byte alignment starts at an even
    /// general register. The Apple arm64 convention lets it start at an odd one.
    pub pair_align16_gprs: bool,
    /// Apple arm64: a named stack argument, and a homogeneous floating-point
    /// aggregate, takes its own size at its own alignment rather than a
    /// multiple of 8 bytes; the variadic part starts at the next multiple
    /// of 8 and takes 8-byte slots.
    pub packed_stack_args: bool,
    /// A composite argument is placed by its natural alignment (AAPCS64 B.6, C.14),
    /// which leaves out an `aligned(N)` on the aggregate itself.
    pub natural_composite_align: bool,
    /// SysV x86_64 requires `%al` to hold the count of XMM
    /// regs used at every variadic call site.
    pub variadic_zero_xmm_count: bool,
    /// Compiler-generated code must not touch the floating-point / SIMD
    /// register file. A freestanding x86_64 environment runs without
    /// CR4.OSFXSR, where any XMM access is #UD, and its callers do not
    /// maintain the System V `al` XMM-count convention; a freestanding
    /// aarch64 environment runs with CPACR_EL1.FPEN trapping, where any
    /// FP/SIMD access raises a synchronous exception. The variadic callee
    /// prologue skips the FP half of the register save area and
    /// `va_start` marks the FP area exhausted, so `va_arg` walks the
    /// general area then the overflow stack; the x86_64 zero fill keeps to
    /// integer stores and the aarch64 population count to the
    /// general-register sequence. A floating-point copy moves through a
    /// general register and any other floating-point value is refused
    /// (`passes::general_regs`).
    /// Per-run (from [`NativeOptions::no_fp_regs`]), not a `Target::abi`
    /// row property.
    pub no_fp_regs: bool,
    /// Every compiler-generated memory access must be naturally aligned
    /// for its width. Per-run (from [`NativeOptions::strict_align`]), not
    /// a `Target::abi` row property; see [`access_chunk`].
    pub strict_align: bool,
    /// Speculative-execution mitigations the emitters must honor.
    /// Per-run (from [`NativeOptions::hardening`]), not a `Target::abi`
    /// row property; see [`Hardening`].
    pub hardening: Hardening,
    /// Stack-canary configuration. Per-run (from
    /// [`NativeOptions::stack_protect`]), not a `Target::abi` row
    /// property; see [`StackProtect`].
    pub stack_protect: StackProtect,
    /// A frame in every function, for `-pg`'s `mcount` form: the callee
    /// reads the return address through rbp.
    pub mcount_frame: bool,
    /// A call whose result the function returns unchanged may become a
    /// jump. Per-run (from [`NativeOptions::sibling_calls`]).
    pub sibling_calls: bool,
    /// Code may store below rsp: the target grants a red zone, which
    /// Win64 does not, and [`NativeOptions::red_zone`] leaves it.
    pub red_zone: bool,
    /// Registers the emitters may not pick as scratch or inline-asm
    /// operands. Per-run (from [`NativeOptions::fixed_regs`]).
    pub fixed_regs: FixedRegs,
}

impl Abi {
    /// True when variadic c5 callees use the System V AMD64 host
    /// variadic ABI (Linux x86_64): the named and variadic arguments
    /// ride the standard integer + FP argument-register banks
    /// (System V AMD64 3.2.3) and the callee spills a register save
    /// area (3.5.7). System V is the x86_64 target with no shadow
    /// space, no by-position argument placement, and the `al`
    /// XMM-count convention; this distinguishes it from Win64
    /// (`position_indexed_args`, shadow space, no `al`) and from
    /// the aarch64 targets. The caller passes the real `fp_arg_mask`
    /// for such a callee so floating-point varargs land in xmm0..xmm7.
    pub fn sysv_host_variadic(self) -> bool {
        matches!(self.arch, Arch::X86_64)
            && self.shadow_space == 0
            && !self.position_indexed_args
            && self.variadic_zero_xmm_count
    }

    /// True when variadic c5 callees use the AAPCS64 host variadic ABI
    /// (Linux aarch64): the named and variadic arguments ride the
    /// standard integer + FP argument-register banks (AAPCS64 6.4.1)
    /// and the callee spills a general / vector register save area
    /// (AAPCS64 Appendix B). Among the aarch64 targets macOS sets
    /// `variadic_on_stack` (named in registers, variadic tail on the
    /// stack) and Windows sets `variadic_int_only` (one integer bank);
    /// the plain AAPCS64 target sets neither, so this gate selects
    /// Linux aarch64 alone. The caller passes the real `fp_arg_mask`
    /// for such a callee so floating-point varargs land in d0..d7.
    pub fn aarch64_host_variadic(self) -> bool {
        matches!(self.arch, Arch::Aarch64) && !self.variadic_on_stack && !self.variadic_int_only
    }

    /// True when a variadic callee follows the Microsoft ARM64 convention:
    /// named and variadic arguments alike ride x0..x7 then the stack, a
    /// floating-point one as its bits, a composite as if no SIMD and
    /// floating-point register existed.
    pub fn win_arm64_variadic(self) -> bool {
        matches!(self.arch, Arch::Aarch64) && self.variadic_int_only
    }

    /// The alignment of the stack slot of an argument whose type has the
    /// alignment `align`. System V AMD64 (3.2.3) takes the type's own, which SP
    /// at the call then has as well. AAPCS64 takes 8 or 16 (6.8.2, stages B.6
    /// and C.4), and Microsoft x64 passes a more aligned type by reference.
    pub(crate) fn stack_arg_align(self, align: u32) -> u32 {
        let most = if self.sysv_host_variadic() {
            u32::MAX
        } else {
            16
        };
        align.max(8).next_power_of_two().min(most)
    }

    /// True when the thread's stack bounds are the TEB's `NT_TIB`
    /// `StackBase` and `StackLimit`, which stack probes and unwinding check
    /// the stack pointer against: the Windows targets, the ones with a
    /// Win64 shadow space or the Microsoft ARM64 variadic convention.
    pub(crate) fn teb_stack_bounds(self) -> bool {
        self.shadow_space > 0 || self.win_arm64_variadic()
    }
}

impl Default for Abi {
    /// Picks `MacOSAarch64`'s row. Only the
    /// `#[derive(Default)]` on `Build` reaches this path; real
    /// call sites resolve through `Target::abi`. The choice of
    /// macOS-aarch64 mirrors `Target::default_target` on the
    /// macOS host (and is harmless on others, since
    /// `Build::default` outputs are never used by writers).
    fn default() -> Self {
        Target::MacOSAarch64.abi()
    }
}

impl Target {
    /// The target whose ABI row `conv` selects. Off x86_64 both
    /// attributes are inert, so the row stays this target's own; on
    /// x86_64 the two conventions are the two x86_64 targets' rows,
    /// which differ in exactly the argument placement, shadow space,
    /// variadic dialect and callee-saved register set the attributes
    /// choose. Only the ABI-shaped queries -- [`Self::abi`], the
    /// allocator's register banks, the callee-saved FP predicate --
    /// take the substituted row; nothing about the object format,
    /// relocation shapes or type widths changes.
    pub fn abi_row(self, conv: CallConv) -> Target {
        match (self, conv) {
            (Target::ElfX64(_) | Target::PeX64(_), CallConv::Ms) => Target::WindowsX64,
            (Target::ElfX64(_) | Target::PeX64(_), CallConv::SysV) => Target::LinuxX64,
            _ => self,
        }
    }

    /// [`Self::abi`] for a function or call site following `conv`.
    pub fn abi_for(self, conv: CallConv) -> Abi {
        self.abi_row(conv).abi()
    }

    /// The most alignment that every caller of a function with the convention
    /// `conv` gives the copy of an argument passed by reference. AAPCS64 asks
    /// for 16 (6.8.2, stage B.6), which is what gcc gives. For an `ms_abi`
    /// function gcc stops at 32. The compilers of the other platforms align
    /// the copy to its type.
    pub fn by_reference_align(self, conv: CallConv) -> i64 {
        match (self, conv) {
            (Target::ElfAarch64(_), _) => 16,
            (Target::ElfX64(_), CallConv::Ms) => 32,
            _ => i64::MAX,
        }
    }

    /// ABI description for this target. Used by both the
    /// lowering pass and the entry-stub builders. Kept as a
    /// match against `Target` so adding a target is one row
    /// here.
    pub fn abi(self) -> Abi {
        // Register-number constants for the per-arch register
        // banks. These match `aarch64::Reg::X0`..`X7` and
        // `x86_64::Reg::RAX`..`R15`; spelled out as raw bytes
        // so this table compiles without depending on either
        // per-arch module.
        const X86_RAX: u8 = 0;
        const X86_RCX: u8 = 1;
        const X86_RDX: u8 = 2;
        const X86_RSI: u8 = 6;
        const X86_RDI: u8 = 7;
        const X86_R8: u8 = 8;
        const X86_R9: u8 = 9;
        let _ = X86_RAX; // intentional: kept for symmetry / future use
        const AARCH64_INT_ARGS: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7];
        const SYSV_INT_ARGS: &[u8] = &[X86_RDI, X86_RSI, X86_RDX, X86_RCX, X86_R8, X86_R9];
        const WIN64_INT_ARGS: &[u8] = &[X86_RCX, X86_RDX, X86_R8, X86_R9];

        match self {
            Target::MacOSAarch64 => Abi {
                arch: Arch::Aarch64,
                int_arg_regs: AARCH64_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: true,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: false,
                packed_stack_args: true,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::ElfAarch64(_) => Abi {
                arch: Arch::Aarch64,
                int_arg_regs: AARCH64_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: false,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: true,
                packed_stack_args: false,
                natural_composite_align: true,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::ElfX64(_) => Abi {
                arch: Arch::X86_64,
                int_arg_regs: SYSV_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: false,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: false,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: true,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::PeX64(_) => Abi {
                arch: Arch::X86_64,
                int_arg_regs: WIN64_INT_ARGS,
                shadow_space: 32,
                variadic_on_stack: false,
                variadic_int_only: true,
                position_indexed_args: true,
                pair_align16_gprs: false,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: false,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::PeAarch64(_) => Abi {
                arch: Arch::Aarch64,
                int_arg_regs: AARCH64_INT_ARGS,
                shadow_space: 0,
                variadic_on_stack: false,
                variadic_int_only: true,
                position_indexed_args: false,
                pair_align16_gprs: true,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: true,
                sibling_calls: true,
                fixed_regs: FixedRegs::NONE,
            },
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => Abi {
                arch: if self.is_wasm64() {
                    Arch::Wasm64
                } else {
                    Arch::Wasm32
                },
                int_arg_regs: &[],
                shadow_space: 0,
                variadic_on_stack: true,
                variadic_int_only: false,
                position_indexed_args: false,
                pair_align16_gprs: false,
                packed_stack_args: false,
                natural_composite_align: false,
                variadic_zero_xmm_count: false,
                no_fp_regs: false,
                strict_align: false,
                hardening: Hardening::NONE,
                stack_protect: StackProtect::OFF,
                mcount_frame: false,
                red_zone: false,
                sibling_calls: false,
                fixed_regs: FixedRegs::NONE,
            },
        }
    }

    /// Width of `long` for this target, in bytes. LP64 (Linux,
    /// macOS) -- 8 bytes; LLP64 (Windows) and ILP32 (Wasm32) -- 4 bytes.
    pub fn long_width_bytes(self) -> usize {
        match self {
            Target::PeX64(_) | Target::PeAarch64(_) | Target::Wasm32 | Target::Wasm32Wasi => 4,
            Target::MacOSAarch64
            | Target::ElfAarch64(_)
            | Target::ElfX64(_)
            | Target::Wasm64
            | Target::Wasm64Wasi => 8,
        }
    }
}
