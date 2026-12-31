//! Prologue, epilogue, and exception records for native unwinding.

use super::*;

/// x86_64 prologue unwind descriptor for one function.
///
/// `begin` / `end` are absolute byte offsets in [`Build::text`];
/// every `*_end` prologue boundary is relative to `begin` (the
/// `CodeOffset` domain a Win64 `UNWIND_CODE` uses). The PE writer
/// adds the entry-stub prologue length to `begin` / `end` to derive
/// RVAs and synthesizes the `UNWIND_CODE` array (Win64 ABI, x64
/// exception handling) from the recorded boundaries; the DWARF
/// `.debug_frame` builder installs its CFA rules at the same
/// boundaries.
///
/// The prologue's steps run in order; the return address is at `[rsp]`
/// on entry and at `[rbp + 8]` once rbp is set. Each step's offset is the
/// byte just past its instruction, which the unwind codes use as their
/// `CodeOffset` (the offset of the next instruction).
#[derive(Debug, Clone, Default)]
pub struct FnUnwind {
    /// Byte offset of the function's first instruction in `text`.
    pub begin: u32,
    /// Byte offset one past the function's last instruction in
    /// `text` (its `[begin, end)` extent).
    pub end: u32,
    /// `true` for a leaf-elided function with no standard frame
    /// (no `push rbp` / `mov rbp,rsp`): the `UNWIND_INFO` carries
    /// no codes and no frame register, and the unwinder treats it
    /// as a frameless body returning off the top-of-stack RA.
    pub leaf: bool,
    /// The described steps, each with its offset from `begin`.
    pub steps: alloc::vec::Vec<(u32, PrologueStep)>,
    /// The System V callee saves past the steps.
    pub saves: alloc::vec::Vec<X64Save>,
    /// The epilogues, which the DWARF frame tables describe.
    pub exits: alloc::vec::Vec<X64Exit>,
    pub landings: alloc::vec::Vec<Landing>,
}

impl FnUnwind {
    /// For a frame with no pointer, rsp's distance below where `push rbp`
    /// would have put rbp once the prologue is done: what the steps move
    /// rsp, less those 8 bytes. `None` for a frame that sets rbp.
    pub fn sp_frame_base(&self) -> Option<i64> {
        let mut moved = 0i64;
        for &(_, step) in &self.steps {
            match step {
                PrologueStep::Push(_) => moved += 8,
                PrologueStep::Alloc(n) => moved += i64::from(n),
                PrologueStep::SaveXmm { .. } => {}
                PrologueStep::SetFrame(_) => return None,
            }
        }
        Some(moved - 8)
    }
}

/// A callee save after rbp is set: machine register `reg`, an xmm register
/// when `xmm`, `below_fp` bytes below rbp, stored by the instruction ending
/// at `at` bytes from [`FnUnwind::begin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct X64Save {
    pub at: u32,
    pub reg: u8,
    pub xmm: bool,
    pub below_fp: u32,
}

/// An x86_64 epilogue: each instruction that reloads a saved register or
/// drops the frame, at the offset past it from [`FnUnwind::begin`], and the
/// offset past its `ret` or jump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X64Exit {
    pub steps: Vec<(u32, X64ExitStep)>,
    pub end: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum X64ExitStep {
    /// `pop r`; `pop rbp` drops the frame as `leave` does.
    Pop(u8),
    /// `leave`.
    Leave,
    /// `add rsp, n`, dropping a frame with no pointer.
    Dealloc(u32),
    /// `movups xmm, [...]`, the reload of a saved non-volatile xmm register.
    LoadXmm(u8),
}

/// One x86_64 prologue instruction an unwinder replays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrologueStep {
    /// `push r`, r a register number.
    Push(u8),
    /// A single `sub rsp, n`.
    Alloc(u32),
    /// `movups [rsp + off], xmm`.
    SaveXmm { xmm: u8, off: u32 },
    /// `lea rbp, [rsp + off]`, or `mov rbp, rsp` for 0.
    SetFrame(u32),
}

/// An arm64 function's `[begin, end)` in `Build::text`, its prologue's
/// steps as the emitter recorded them, one per instruction from `begin`,
/// or from the frame path's start where an [`EarlyReturn`] precedes it,
/// its exits, and the callee saves past the steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A64Unwind {
    pub begin: u32,
    pub end: u32,
    pub steps: Vec<A64Step>,
    /// Empty for a frameless function, which states no prologue.
    pub exits: Vec<A64Exit>,
    pub saves: Vec<A64Save>,
    pub landings: Vec<Landing>,
}

/// Where a panic that leaves a call goes on: the offsets of the return address and of the
/// cleanup code from the function's start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landing {
    pub call_end: u32,
    pub cleanup: u32,
}

impl A64Unwind {
    /// SP-relative byte offset of the virtual frame base in a pointerless
    /// AArch64 frame (`sp + moved`); `None` when the prologue sets `x29`.
    pub fn sp_frame_base(&self) -> Option<i64> {
        let mut moved = 0i64;
        for &step in &self.steps {
            match step {
                A64Step::Alloc(n) => moved += i64::from(n),
                A64Step::SaveReg {
                    pre: true, bytes, ..
                } => moved += i64::from(bytes),
                A64Step::SetFp | A64Step::AddFp(_) | A64Step::SaveFpLrX(_) => return None,
                A64Step::Nop
                | A64Step::PacSignLr
                | A64Step::ShadowLr
                | A64Step::SaveReg { pre: false, .. }
                | A64Step::SaveFpLr(_) => {}
            }
        }
        Some(moved)
    }
}

/// A callee save the prologue makes at the frame bottom, after the steps
/// end: `reg`, and `reg2` in the slot above it, x or (`fp`) d registers,
/// `below_fp` bytes below x29, stored by the instruction ending at `at`
/// bytes from [`A64Unwind::begin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct A64Save {
    pub at: u32,
    pub fp: bool,
    pub reg: u8,
    pub reg2: Option<u8>,
    pub below_fp: u32,
}

/// An arm64 epilogue: the offset of its first instruction from
/// [`A64Unwind::begin`] and one step per instruction before its `ret`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A64Exit {
    pub at: u32,
    pub steps: Vec<A64Step>,
}

/// One arm64 prologue instruction, or the epilogue instruction that
/// reverses it, as an unwinder replays it (Microsoft, "ARM64 exception
/// handling"): each takes one unwind code. The epilogue's forms follow the
/// prologue's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A64Step {
    /// `bti c`, `nop`, an argument register's store into its home, or an
    /// epilogue instruction leaving sp, x29 and the saved registers alone.
    Nop,
    /// `paciasp`; `autiasp`.
    PacSignLr,
    /// Push lr via x18 on entry, pop on exit (Linux AArch64).
    ShadowLr,
    /// `sub sp, sp, #n`; `add sp, sp, #n`.
    Alloc(u32),
    /// `stp x29, x30, [sp, #-n]!`; `ldp x29, x30, [sp], #n`.
    SaveFpLrX(u32),
    /// `mov x29, sp`; an epilogue's write of x29 to sp.
    SetFp,
    /// A store of `reg`, and of `reg2` for a pair, x or (`fp`) d registers,
    /// at `[sp, #bytes]` or (`pre`) pre-indexing `bytes`; the load, or
    /// post-indexing load, of the same.
    SaveReg {
        fp: bool,
        reg: u8,
        reg2: Option<u8>,
        pre: bool,
        bytes: u32,
    },
    /// `stp x29, x30, [sp, #off]`; `ldp x29, x30, [sp, #off]`.
    SaveFpLr(u32),
    /// `add x29, sp, #off`; an epilogue's write of `x29 - off` to sp.
    AddFp(u32),
}

/// A function's recorded unwind steps as an object's `.note.badc` carries
/// them to the link, keyed by its entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnwindSteps {
    /// [`FnUnwind::leaf`], [`FnUnwind::steps`], [`FnUnwind::saves`] and
    /// [`FnUnwind::exits`].
    X64 {
        leaf: bool,
        steps: Vec<(u32, PrologueStep)>,
        saves: Vec<X64Save>,
        exits: Vec<X64Exit>,
    },
    /// [`A64Unwind::steps`], [`A64Unwind::exits`] and [`A64Unwind::saves`];
    /// none for a frameless function.
    A64 {
        steps: Vec<A64Step>,
        exits: Vec<A64Exit>,
        saves: Vec<A64Save>,
    },
}

impl UnwindSteps {
    /// Append the record, 12-byte fields `[offset u32, tag u8, a u8, b u8,
    /// flags u8, value u32]`: its kind and counts, its steps, then an arm64
    /// record's exits (each a header and its steps) and saves, an x86_64
    /// record's saves and exits.
    pub fn encode(&self, out: &mut Vec<u8>) {
        let mut step = |offset: u32, tag: u8, a: u8, b: u8, flags: u8, value: u32| {
            out.extend(offset.to_le_bytes());
            out.extend([tag, a, b, flags]);
            out.extend(value.to_le_bytes());
        };
        match self {
            UnwindSteps::X64 {
                leaf,
                steps,
                saves,
                exits,
            } => {
                let (n_exits, n_saves) = (exits.len() as u32, saves.len() as u8);
                step(n_exits, u8::from(*leaf), n_saves, 0, 0, steps.len() as u32);
                for &(at, s) in steps {
                    match s {
                        PrologueStep::Push(r) => step(at, 0, r, 0, 0, 0),
                        PrologueStep::Alloc(n) => step(at, 1, 0, 0, 0, n),
                        PrologueStep::SaveXmm { xmm, off } => step(at, 2, xmm, 0, 0, off),
                        PrologueStep::SetFrame(off) => step(at, 3, 0, 0, 0, off),
                    }
                }
                for s in saves {
                    step(s.at, 11, s.reg, u8::from(s.xmm), 0, s.below_fp);
                }
                for e in exits {
                    step(e.end, 10, 0, 0, 0, e.steps.len() as u32);
                    for &(at, s) in &e.steps {
                        match s {
                            X64ExitStep::Pop(r) => step(at, 0, r, 0, 0, 0),
                            X64ExitStep::Leave => step(at, 1, 0, 0, 0, 0),
                            X64ExitStep::Dealloc(n) => step(at, 2, 0, 0, 0, n),
                            X64ExitStep::LoadXmm(x) => step(at, 3, x, 0, 0, 0),
                        }
                    }
                }
            }
            UnwindSteps::A64 {
                steps,
                exits,
                saves,
            } => {
                step(
                    exits.len() as u32,
                    2,
                    saves.len() as u8,
                    0,
                    0,
                    steps.len() as u32,
                );
                let exits = exits.iter().map(|e| (Some(e), &e.steps[..]));
                for (exit, steps) in core::iter::once((None, &steps[..])).chain(exits) {
                    if let Some(e) = exit {
                        step(e.at, 8, 0, 0, 0, e.steps.len() as u32);
                    }
                    for &s in steps {
                        let (tag, reg, reg2, flags, value) = match s {
                            A64Step::Nop => (0, 0, 0, 0, 0),
                            A64Step::PacSignLr => (1, 0, 0, 0, 0),
                            A64Step::ShadowLr => (10, 0, 0, 0, 0),
                            A64Step::Alloc(n) => (2, 0, 0, 0, n),
                            A64Step::SaveFpLrX(n) => (3, 0, 0, 0, n),
                            A64Step::SetFp => (4, 0, 0, 0, 0),
                            A64Step::SaveReg {
                                fp,
                                reg,
                                reg2,
                                pre,
                                bytes,
                            } => {
                                let pair = reg2.is_some();
                                let flags = u8::from(fp) | u8::from(pair) << 1 | u8::from(pre) << 2;
                                (5, reg, reg2.unwrap_or(0), flags, bytes)
                            }
                            A64Step::SaveFpLr(off) => (6, 0, 0, 0, off),
                            A64Step::AddFp(off) => (7, 0, 0, 0, off),
                        };
                        step(0, tag, reg, reg2, flags, value);
                    }
                }
                for s in saves {
                    let flags = u8::from(s.fp) | u8::from(s.reg2.is_some()) << 1;
                    step(s.at, 9, s.reg, s.reg2.unwrap_or(0), flags, s.below_fp);
                }
            }
        }
    }

    /// The record at the start of `bytes` and its length; `None` for a
    /// truncated or unknown one.
    pub fn decode(bytes: &[u8]) -> Option<(Self, usize)> {
        let field = |at: usize| -> Option<(u32, [u8; 4], u32)> {
            let b = bytes.get(at..at + 12)?;
            let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
            Some((word(0), [b[4], b[5], b[6], b[7]], word(8)))
        };
        let (exit_count, [kind, save_count, ..], count) = field(0)?;
        let records = (1..=count as usize).map(|i| field(12 * i));
        let mut len = 12 * (count as usize + 1);
        // `count` arm64 steps from record `first`.
        let a64 = |first: usize, count: u32| -> Option<Vec<A64Step>> {
            (first..first + count as usize)
                .map(|i| {
                    let (_, [tag, reg, reg2, flags], value) = field(12 * i)?;
                    Some(match tag {
                        0 => A64Step::Nop,
                        1 => A64Step::PacSignLr,
                        10 => A64Step::ShadowLr,
                        2 => A64Step::Alloc(value),
                        3 => A64Step::SaveFpLrX(value),
                        4 => A64Step::SetFp,
                        5 => A64Step::SaveReg {
                            fp: flags & 1 != 0,
                            reg,
                            reg2: (flags & 2 != 0).then_some(reg2),
                            pre: flags & 4 != 0,
                            bytes: value,
                        },
                        6 => A64Step::SaveFpLr(value),
                        7 => A64Step::AddFp(value),
                        _ => return None,
                    })
                })
                .collect()
        };
        let steps = match kind {
            0 | 1 => {
                let steps = records
                    .map(|r| {
                        let (at, [tag, a, ..], value) = r?;
                        Some((
                            at,
                            match tag {
                                0 => PrologueStep::Push(a),
                                1 => PrologueStep::Alloc(value),
                                2 => PrologueStep::SaveXmm { xmm: a, off: value },
                                3 => PrologueStep::SetFrame(value),
                                _ => return None,
                            },
                        ))
                    })
                    .collect::<Option<_>>()?;
                let mut saves = Vec::with_capacity(save_count.into());
                for _ in 0..save_count {
                    let (at, [tag, reg, xmm, _], below_fp) = field(len)?;
                    if tag != 11 {
                        return None;
                    }
                    saves.push(X64Save {
                        at,
                        reg,
                        xmm: xmm != 0,
                        below_fp,
                    });
                    len += 12;
                }
                let mut exits = Vec::new();
                for _ in 0..exit_count {
                    let (end, [tag, ..], n) = field(len)?;
                    if tag != 10 {
                        return None;
                    }
                    let steps = (1..=n as usize)
                        .map(|i| {
                            let (at, [tag, reg, ..], value) = field(len + 12 * i)?;
                            match tag {
                                0 => Some((at, X64ExitStep::Pop(reg))),
                                1 => Some((at, X64ExitStep::Leave)),
                                2 => Some((at, X64ExitStep::Dealloc(value))),
                                3 => Some((at, X64ExitStep::LoadXmm(reg))),
                                _ => None,
                            }
                        })
                        .collect::<Option<_>>()?;
                    exits.push(X64Exit { steps, end });
                    len += 12 * (n as usize + 1);
                }
                UnwindSteps::X64 {
                    leaf: kind == 1,
                    steps,
                    saves,
                    exits,
                }
            }
            2 => {
                let steps = a64(1, count)?;
                let mut exits = Vec::new();
                for _ in 0..exit_count {
                    let (at, [tag, ..], n) = field(len)?;
                    if tag != 8 {
                        return None;
                    }
                    exits.push(A64Exit {
                        at,
                        steps: a64(len / 12 + 1, n)?,
                    });
                    len += 12 * (n as usize + 1);
                }
                let mut saves = Vec::with_capacity(save_count.into());
                for _ in 0..save_count {
                    let (at, [tag, reg, reg2, flags], below_fp) = field(len)?;
                    if tag != 9 {
                        return None;
                    }
                    saves.push(A64Save {
                        at,
                        fp: flags & 1 != 0,
                        reg,
                        reg2: (flags & 2 != 0).then_some(reg2),
                        below_fp,
                    });
                    len += 12;
                }
                UnwindSteps::A64 {
                    steps,
                    exits,
                    saves,
                }
            }
            _ => return None,
        };
        Some((steps, len))
    }
}

/// An input's `RUNTIME_FUNCTION`: `[begin, end)` in `Build::text`, and its unwind data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeUnwindRange {
    pub begin: u64,
    pub end: u64,
    pub data: PeUnwindRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeUnwindRef {
    /// The `UNWIND_INFO` record at this data-byte offset.
    Info(u64),
    /// An arm64 packed unwind word.
    Packed(u32),
}

/// A function whose entry test branches to a return placed after the body,
/// ahead of the frame (`ssa::early_exit`). Offsets are from `begin`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EarlyReturn {
    /// Byte offset of the function's first instruction in `text`.
    pub begin: u32,
    /// Where the frame path starts.
    pub frame: u32,
    /// Where the early return starts; it runs to the function's end.
    pub exit: u32,
}

/// A row of a function's `__try` scope table, for `__C_specific_handler`:
/// an exception raised in `[begin, end)` that the filter accepts enters
/// `target`, and one that unwinds a `__finally` region, which has no
/// target, runs its funclet. Byte offsets in `text`; a function's rows are
/// adjacent, innermost region first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SehRow {
    /// The function's first instruction.
    pub func: u32,
    pub begin: u32,
    pub end: u32,
    pub target: Option<u32>,
    /// The filter or `__finally` funclet, `None` for the constant filter
    /// `EXCEPTION_EXECUTE_HANDLER`. Its `ent_pc` until the unit's lowering
    /// places it.
    pub handler: Option<u32>,
}
