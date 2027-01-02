//! SSA-driven VM interpreter: walks `Vec<FunctionSsa>`. The [`engine`]
//! runs the calls; this module runs the instructions and the C library.
//!
//! Per-call state is a `Vec<i64>` register file keyed by `ValueId`.

mod asm_a64;
mod asm_x86;
mod ctfe;
mod dispatch;
pub(super) mod engine;
mod fd;
mod formatting;
mod fortify;
mod heap;
mod intrinsics;
mod locale;
mod math;
mod memory;
mod printf;
mod scan;
mod sort;
mod stat;
mod stream;
mod string;
mod strtox;
mod sve;
mod system;
mod win32;
mod win32_process;

pub(super) use asm_x86::crc32;
use asm_x86::{run_inline_asm, run_x86_simd, width_load_kind, width_store_kind};
use ctfe::ctfe_track_addr;
pub use ctfe::{run_ctfe_agg_call, run_ctfe_call};
use dispatch::dispatch_callext;
pub(super) use dispatch::{dispatch_host_or_lib, interp_supplies};
use formatting::format_printf;
use heap::guest_alloc;
use intrinsics::{
    atomic_addr_check, atomic_kinds, atomic_load_kind, binop, ctfe_runs_intrinsic,
    load_from_memory, load_width, narrow_store, run_intrinsic, store_to_memory, vec_binop,
};
use sve::{run_sve_governed, run_sve_row};

use super::{host_index, host_index_u64};
use crate::badc_codegen::ir::CallOperands;
use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;

use super::VmMemory;
use super::fenv::{BINARY32, BINARY64, Format, FpEnv, Round};
use crate::badc_backend::host::{Host, HostCall};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::eval;
use crate::badc_codegen::ir::eval::round_if_f32;
use crate::badc_codegen::ir::{
    AtomicRmwOp, BinOp, FpCastKind, FunctionSsa, Inst, LoadKind, StoreKind, Terminator, ValueId,
};

/// `Inst::ImmCode` results are tagged with this bit set so
/// `Inst::CallIndirect` can distinguish a function pointer from
/// a real memory address. The low bits hold the callee's
/// `ent_pc`; the tag is cleared before `Program::lookup`.
/// `Vm::with_host` patches static-initializer function pointers in
/// the data image with the same tag so a value loaded from data
/// compares equal to one materialized from an `Inst::ImmCode`.
pub(super) const CODE_ADDR_TAG: i64 = 0x4000_0000_0000_0000;
pub(super) const CODE_ADDR_MASK: i64 = 0x4000_0000_0000_0000;

/// Set, besides `CODE_ADDR_TAG`, on a position inside a function's code,
/// so that no label or return address equals a function pointer.
pub(super) const CODE_POSITION_TAG: i64 = 0x1000_0000_0000_0000;

/// 32-bit tagged code / import / label / return addresses for ILP32 targets
/// (wasm32), where pointer slots are 4 bytes wide and every guest data/stack/
/// heap address sits below `MEMORY_LIMIT` (< 0x8000_0000).
const CODE_ADDR_TAG_32: i64 = 0x8000_0000;
const IMPORT_ADDR_TAG_32: i64 = 0xA000_0000;
const CODE_POSITION_TAG_32: i64 = 0xC000_0000;
const TAG_MASK_32: i64 = 0xE000_0000;
const CODE_POSITION_MASK_32: i64 = 0xC000_0000;
const PAYLOAD_MASK_32: i64 = 0x1FFF_FFFF;

/// First value that would occupy a tag bit of a function pointer.
pub(super) fn code_addr_limit(target: crate::badc_codegen::target::Target) -> u64 {
    if target.ptr_width_bytes() == 4 {
        PAYLOAD_MASK_32 as u64 + 1
    } else {
        CODE_POSITION_TAG as u64
    }
}

pub(super) fn tag_code_addr(target: crate::badc_codegen::target::Target, pc: usize) -> i64 {
    if target.ptr_width_bytes() == 4 {
        CODE_ADDR_TAG_32 | ((pc as i64) & PAYLOAD_MASK_32)
    } else {
        CODE_ADDR_TAG | (pc as i64)
    }
}

pub(super) fn tag_import_addr(target: crate::badc_codegen::target::Target, idx: i64) -> i64 {
    if target.ptr_width_bytes() == 4 {
        IMPORT_ADDR_TAG_32 | (idx & PAYLOAD_MASK_32)
    } else {
        IMPORT_ADDR_TAG | idx
    }
}

pub(super) fn decode_import_addr(
    target: crate::badc_codegen::target::Target,
    raw: i64,
) -> Option<i64> {
    if target.ptr_width_bytes() == 4 {
        let low = raw & 0xFFFF_FFFF;
        (low & TAG_MASK_32 == IMPORT_ADDR_TAG_32).then_some(low & PAYLOAD_MASK_32)
    } else {
        (raw & IMPORT_ADDR_TAG != 0).then_some(raw & (IMPORT_THUNK_TAG - 1))
    }
}

pub(super) fn is_tagged_addr(target: crate::badc_codegen::target::Target, raw: i64) -> bool {
    if target.ptr_width_bytes() == 4 {
        (raw & 0xFFFF_FFFF) & 0x8000_0000 != 0
    } else {
        raw & (CODE_ADDR_MASK | IMPORT_ADDR_TAG) != 0
    }
}

/// Each field of a code position holds fewer than this many values.
pub(super) const CODE_POSITION_FIELD: usize = 1 << 20;
/// Field limit on 32-bit targets where all three fields share 30 payload bits.
pub(super) const CODE_POSITION_FIELD_32: usize = 1 << 10;

/// A position inside a function's code: on 64-bit targets, the function's
/// index in `Program::funcs` above bit 40, the block above bit 20 and the
/// instruction offset within the block below it. On 32-bit targets, all
/// code positions (labels at `offset == 0` and return addresses at
/// `offset > 0`) share `CODE_POSITION_TAG_32` with 10-bit fields so
/// `before_label < return_addr <= after_label` holds across 32-bit round-trips.
pub(super) fn code_position_for(
    target: crate::badc_codegen::target::Target,
    func_idx: usize,
    block: usize,
    offset: usize,
) -> i64 {
    if target.ptr_width_bytes() == 4 {
        let clamped_off = offset.min(CODE_POSITION_FIELD_32 - 1);
        CODE_POSITION_TAG_32
            | (((func_idx as i64) & 0x3FF) << 20)
            | (((block as i64) & 0x3FF) << 10)
            | (clamped_off as i64)
    } else {
        CODE_ADDR_TAG
            | CODE_POSITION_TAG
            | ((func_idx as i64) << 40)
            | ((block as i64) << 20)
            | offset as i64
    }
}

/// The block of `func`, at `func_idx` in `Program::funcs`, that a `goto *`
/// to `position` enters: a block whose address `Inst::BlockAddr` or a
/// `&&label` initializer gives, which `computed_goto_targets` lists. `None`
/// for any other value, which no label address of this function equals.
fn label_block(
    target: crate::badc_codegen::target::Target,
    func: &FunctionSsa,
    func_idx: usize,
    position: i64,
) -> Option<usize> {
    let (block, expected) = if target.ptr_width_bytes() == 4 {
        let low = position & 0xFFFF_FFFF;
        if low & CODE_POSITION_MASK_32 != CODE_POSITION_TAG_32 {
            return None;
        }
        let block = ((low >> 10) & 0x3FF) as usize;
        (block, code_position_for(target, func_idx, block, 0))
    } else {
        let block = host_index((position >> 20) & 0xF_FFFF);
        (block, code_position_for(target, func_idx, block, 0))
    };
    let pos_norm = if target.ptr_width_bytes() == 4 {
        position & 0xFFFF_FFFF
    } else {
        position
    };
    let label = func.computed_goto_targets.contains(&(block as u32));
    (label && pos_norm == expected).then_some(block)
}

/// `Inst::ImmExtCode` results carry this bit so `Inst::CallIndirect`
/// routes a call through an imported-function address (`&strcmp`)
/// to the libc dispatch by binding index rather than looking up a
/// c5 function body. The low bits hold the binding index, past the
/// program's bindings one a lookup by name added (`Memory::procs`).
pub(super) const IMPORT_ADDR_TAG: i64 = 0x2000_0000_0000_0000;

/// Set, besides `IMPORT_ADDR_TAG`, on the address a PE image gives an imported
/// function in data and in code without dllimport: its import thunk's, which
/// differs from the DLL's own address that dllimport code, GetProcAddress and
/// dlsym give.
pub(super) const IMPORT_THUNK_TAG: i64 = 1 << 48;

/// Byte-addressed memory backing the SSA-VM. Layout:
///
///   bytes[0..data_end]              -- read-only data segment
///   bytes[data_end..stack_end]      -- per-frame stack region;
///                                     `Frame::stack_base` /
///                                     `Frame::frame_size` bound
///                                     each call's slot bytes.
///   bytes[heap_base..heap_top]      -- bump-pointer heap;
///                                     `malloc` advances
///                                     `heap_top`, `free` is a
///                                     no-op (the SSA-VM is
///                                     short-lived). The whole
///                                     memory stays within
///                                     the run's memory limit,
///                                     [`MEMORY_LIMIT`] by default.
///
/// `Inst::LocalAddr(off)` returns a real byte address into
/// `bytes`. `Inst::ImmData(off)` returns `off` (which lands in
/// the data region). `Inst::ImmCode` is the only address that
/// stays tagged because code addresses don't map to bytes.
/// The SVE vector length a run models unless the VM is given another:
/// 128 bits, the architecture's least.
pub(crate) const SVE_DEFAULT_VL_BYTES: usize = 16;

/// The default of the bytes the guest memory may span
/// ([`super::Vm::with_memory_limit`]). A request past the bound, or past what
/// the host reserves, is space that cannot be allocated, for which the
/// allocation functions return a null pointer (C99 7.20.3).
pub(crate) const MEMORY_LIMIT: u64 = 4 << 30;

/// The stack of a run: what a program has on Linux and macOS.
pub(super) const STACK_BYTES: usize = 8 << 20;
/// The stack of an evaluation at compile time, and the least one of a run.
pub(super) const LEAST_STACK_BYTES: usize = 256 << 10;

pub(super) struct Memory {
    bytes: Vec<u8>,
    /// A linked program has a null page. Raw SSA and compile-time
    /// evaluation use the data image's own guard.
    data_start: usize,
    /// The bytes the guest memory may span.
    limit: u64,
    /// The SVE vector length in bytes the run models, fixed for the run.
    pub(super) sve_vl_bytes: usize,
    /// The SVE values of the call being entered, by argument position, and
    /// the SVE value the last return left, as `z0` / `p0` carry them.
    sve_args: Vec<Option<Vec<u8>>>,
    sve_ret: Vec<u8>,
    data_end: usize,
    /// Bump-pointer next-frame-allocation cursor. Pushed by
    /// `alloc_frame` on call entry; reset to the saved base on
    /// return. Each frame's locals + params occupy
    /// `(locals + n_params) * 8` bytes starting at this offset.
    pub(super) stack_top: usize,
    /// First byte of the heap region, the end of the stack region rounded up
    /// to [`Memory::MAX_ALIGN`].
    /// Fixed at construction; `malloc` allocations start here
    /// and grow upward. Retained so a future `free`/`realloc`
    /// can resolve a pointer back to its allocator origin.
    heap_base: usize,
    /// Next free byte in the heap, a multiple of [`Memory::MAX_ALIGN`].
    heap_top: usize,
    /// Memory claimed by the Wasm module itself, kept separate from
    /// malloc blocks so that free and realloc cannot release these pages.
    wasm_ranges: Vec<core::ops::Range<usize>>,
    /// First byte of the stack region (= `data_end`). Stack
    /// addresses are exempt from the allocations check since
    /// frames come and go on every call.
    pub(super) stack_base: usize,
    /// Exclusive upper bound of the active stack region (initialized to
    /// `heap_base`; swapped per coroutine when `CoroSwitch` is active).
    pub(super) stack_limit: usize,
    /// Per-allocation registry; populated for every `malloc`
    /// regardless of `track_pointers` so the lists stay
    /// consistent across feature toggles.
    allocations: Vec<Allocation>,
    /// The freed blocks a new allocation may take, by capacity, as indices
    /// into `allocations`; kept only while pointers are not tracked, so a
    /// tracked run still reports an access after `free`.
    free_blocks: alloc::collections::BTreeMap<usize, Vec<usize>>,
    /// Monotonic allocation id; surfaces in error messages so
    /// the offending heap region is identifiable even after
    /// addresses get reused.
    next_alloc_id: u64,
    /// When true, every heap-side load / store / bulk-copy goes
    /// through `check_data_access`. Off by default; opt in via
    /// `Vm::with_pointer_tracking`.
    track_pointers: bool,
    /// As [`crate::badc_codegen::program::Program::strict_align`].
    check_align: bool,
    /// Base of the stdio block ([`STDIO_ERRNO`]) in the data image.
    stdio: usize,
    /// The interpreted target, whose `long` and `long double` formats and
    /// libc conventions the library shims follow.
    pub(super) target: crate::badc_codegen::target::Target,
    /// The program's floating-point environment.
    fp: FpEnv,
    /// Where `strtok` resumes, 0 before its first call.
    strtok_next: usize,
    /// The open streams by the address of their `FILE` object.
    streams: alloc::collections::BTreeMap<usize, stream::Stream>,
    /// The "C" locale's strings and `struct lconv`, 0 before first use.
    locale: usize,
    /// The paths of the attributes-only handles `CreateFileA` opened.
    path_handles: alloc::collections::BTreeMap<i64, alloc::string::String>,
    /// A Windows target's descriptors in binary mode.
    binary_fds: alloc::collections::BTreeSet<i64>,
    /// The character a text-mode read took from a pipe past its request.
    fd_lookahead: alloc::collections::BTreeMap<i64, u8>,
    /// The names of the library functions by binding index: the program's
    /// bindings, then the functions a lookup by name gave an address for.
    pub(super) procs: Vec<alloc::string::String>,
    /// The generator `rand` draws from.
    rand: system::Rand,
    /// The functions `atexit` registered, as function pointer values, in
    /// the order of registration.
    pub(super) at_exit: Vec<i64>,
    /// What `pthread_self` points to, once it was called.
    thread: usize,
    /// The `strerror` messages installed so far, by error number.
    messages: alloc::collections::BTreeMap<i32, usize>,
    /// What the program has set with `signal`, by signal number.
    signals: alloc::collections::BTreeMap<i32, i64>,
    process: win32_process::State,
    /// CTFE mode: forbid writes into the data segment `[0..data_end)`.
    ctfe_readonly_data: bool,
    /// CTFE mode: `[lo, hi)` byte ranges of mutable globals/statics whose
    /// values must not be read during pure compile-time evaluation.
    ctfe_mutable_ranges: Vec<(usize, usize)>,
    /// CTFE mode: whether the most recently returned scalar carried address provenance.
    ctfe_ret_is_addr: bool,
    /// CTFE mode: memory byte offsets currently holding a stored address so
    /// loads from stack slots preserve address provenance.
    ctfe_addr_slots: alloc::collections::BTreeSet<usize>,
}

/// Metadata for one heap allocation. The SSA-VM never reuses
/// heap addresses (the bump-pointer `heap_top` only grows), so
/// each allocation gets a fresh window recorded here. `free`
/// flips `freed`; subsequent loads / stores into the window
/// land in a `use-after-free` diagnostic.
#[derive(Clone, Debug)]
struct Allocation {
    start: usize,
    len: usize,
    /// The bytes the block holds, which a later allocation may reuse.
    cap: usize,
    freed: bool,
    id: u64,
}

/// `base`, or the first address past the code window when `size` bytes
/// from `base` would reach into it: the heap steps over the addresses code
/// takes.
fn past_code_window(base: usize, size: usize) -> usize {
    let (code, code_end) = (
        crate::badc_codegen::CODE_BASE,
        crate::badc_codegen::CODE_BASE + crate::badc_codegen::CODE_WINDOW,
    );
    if base < code_end && base.saturating_add(size) > code {
        code_end
    } else {
        base
    }
}

/// Direction of a tracked access. Used purely for diagnostic
/// wording in `check_data_access`.
#[derive(Clone, Copy, Debug)]
enum AccessKind {
    Read,
    Write,
}

impl AccessKind {
    fn label(self) -> &'static str {
        match self {
            AccessKind::Read => "read",
            AccessKind::Write => "write",
        }
    }
}

/// Multi-function program context. The SSA-VM walks
/// `Vec<FunctionSsa>`; `Inst::Call` resolves a callee by
/// `target_pc` through `ent_pc_to_idx`; `Inst::CallExt`
/// resolves a libc binding by index into `binding_names`.
pub(super) struct Program<'a> {
    pub(super) funcs: &'a [FunctionSsa],
    /// `ent_pc` -> index into `funcs`; `Inst::Call` looks its callee up.
    ent_pc_to_idx: &'a alloc::collections::BTreeMap<usize, usize>,
    /// Flat list of `local_name`s in `#pragma binding(...)`
    /// declaration order -- the same enumeration the parser
    /// used when assigning `Inst::CallExt::binding_idx`. The
    /// SSA-VM looks the name up and dispatches to the matching
    /// libc shim.
    binding_names: &'a [alloc::string::String],
    /// Per-binding flag for symbols supplied by [`Host::supplies_ext`] rather
    /// than the interpreter's built-in C library; those route through the
    /// engine so a host call can cooperatively suspend execution.
    host_ext_mask: Vec<bool>,
    /// Byte offset within `Memory::bytes` where the thread-local
    /// block starts. `Inst::TlsAddr(off)` resolves to
    /// `tls_base + off`. The interpreter is single-threaded and
    /// the TLS block is appended onto the data segment per C11
    /// 7.5p1 (single-thread `_Thread_local` storage duration).
    tls_base: usize,
    /// The inline asm templates are AArch64's, not x86-64's.
    aarch64: bool,
    /// Target architecture and ABI the program was compiled for.
    pub(super) target: crate::badc_codegen::target::Target,
    /// CTFE mode: reject impure / non-deterministic operations.
    ctfe: bool,
    /// CTFE mode: what the evaluation has found out about the functions it
    /// came to.
    ctfe_facts: Option<CtfeFacts<'a>>,
}

/// Facts about the functions that an evaluation at translation time comes
/// to, each found when it is first asked for: a unit can have many more
/// functions than the evaluation runs.
struct CtfeFacts<'a> {
    undefined_callees: &'a alloc::collections::BTreeSet<u32>,
    /// Per function, the values that name an object or a function defined in
    /// another unit, whose contents and effects are that unit's, and the
    /// calls of a function with no body here yet.
    foreign: core::cell::RefCell<alloc::collections::BTreeMap<usize, Vec<ValueId>>>,
    /// Per function, whether neither it nor a function it can come to call
    /// dereferences pointers or has side effects, so that a call with equal
    /// arguments has an equal result.
    scalar: core::cell::RefCell<alloc::collections::BTreeMap<usize, bool>>,
}

/// Whether the body computes with scalars alone, apart from what it calls.
fn is_scalar_body(f: &FunctionSsa) -> bool {
    f.param_aggs.iter().all(|a| a.is_none())
        && f.agg_descs.is_empty()
        && !f.insts.iter().any(|i| {
            matches!(
                i,
                Inst::Load { .. }
                    | Inst::Store { .. }
                    | Inst::LoadIndexed { .. }
                    | Inst::StoreIndexed { .. }
                    | Inst::SegLoad { .. }
                    | Inst::SegStore { .. }
                    | Inst::Mcpy { .. }
                    | Inst::CallExt { .. }
                    | Inst::CallIndirect { .. }
                    | Inst::InlineAsm { .. }
                    | Inst::TlsAddr(_)
                    | Inst::AtomicRmw { .. }
                    | Inst::AtomicCas { .. }
                    | Inst::AtomicCas16 { .. }
                    | Inst::AtomicLoad { .. }
                    | Inst::AtomicStore { .. }
            )
        })
}

/// Each function's index in `funcs` by its `ent_pc`.
pub(super) fn entry_index(funcs: &[FunctionSsa]) -> alloc::collections::BTreeMap<usize, usize> {
    (funcs.iter().enumerate())
        .map(|(i, f)| (f.ent_pc, i))
        .collect()
}

impl<'a> Program<'a> {
    pub(super) fn new(
        funcs: &'a [FunctionSsa],
        ent_pc_to_idx: &'a alloc::collections::BTreeMap<usize, usize>,
        target: crate::badc_codegen::target::Target,
    ) -> Self {
        Self {
            funcs,
            ent_pc_to_idx,
            binding_names: &[],
            host_ext_mask: Vec::new(),
            tls_base: 0,
            aarch64: target.is_aarch64(),
            target,
            ctfe: false,
            ctfe_facts: None,
        }
    }

    fn enable_ctfe(&mut self, undefined_callees: &'a alloc::collections::BTreeSet<u32>) {
        self.ctfe = true;
        self.ctfe_facts = Some(CtfeFacts {
            undefined_callees,
            foreign: Default::default(),
            scalar: Default::default(),
        });
    }

    /// Whether the value `v` of the function `fi` names something of another
    /// unit, in an evaluation at translation time.
    pub(super) fn is_ctfe_foreign(&self, fi: usize, v: ValueId) -> bool {
        let Some(facts) = &self.ctfe_facts else {
            return false;
        };
        let mut foreign = facts.foreign.borrow_mut();
        let values = foreign.entry(fi).or_insert_with(|| {
            let f = &self.funcs[fi];
            let is_undefined = |s: &u32| facts.undefined_callees.contains(s);
            let calls = (f.extern_call_refs.iter()).filter(|(_, s)| is_undefined(s));
            let names = (f.extern_imm_data_refs.iter()).chain(&f.extern_imm_code_refs);
            names.chain(calls).map(|&(v, _)| v).collect()
        });
        values.contains(&v)
    }

    /// Whether equal calls of the function `fi` have equal results in an
    /// evaluation at translation time.
    pub(super) fn is_ctfe_scalar(&self, fi: usize) -> bool {
        let Some(facts) = &self.ctfe_facts else {
            return false;
        };
        if let Some(&known) = facts.scalar.borrow().get(&fi) {
            return known;
        }
        // The functions that calls lead to, up to one that is not scalar.
        let mut seen = alloc::collections::BTreeSet::from([fi]);
        let mut work = alloc::vec![fi];
        let mut is_scalar = true;
        while let Some(i) = work.pop() {
            let known = facts.scalar.borrow().get(&i).copied();
            if known == Some(true) {
                continue;
            }
            if known == Some(false) || !is_scalar_body(&self.funcs[i]) {
                is_scalar = false;
                break;
            }
            for inst in &self.funcs[i].insts {
                let Inst::Call { target_pc, .. } = inst else {
                    continue;
                };
                match self.lookup(*target_pc) {
                    Some(callee) if seen.insert(callee) => work.push(callee),
                    Some(_) => {}
                    None => is_scalar = false,
                }
            }
            if !is_scalar {
                break;
            }
        }
        let mut scalar = facts.scalar.borrow_mut();
        match is_scalar {
            true => scalar.extend(seen.into_iter().map(|i| (i, true))),
            false => _ = scalar.insert(fi, false),
        }
        is_scalar
    }

    pub(super) fn with_bindings(mut self, names: &'a [alloc::string::String]) -> Self {
        self.binding_names = names;
        self
    }

    pub(super) fn with_host_ext<H: Host>(mut self, host: &H) -> Self {
        self.host_ext_mask = (self.binding_names.iter())
            .map(|n| !interp_supplies(n) && host.supplies_ext(n))
            .collect();
        self
    }

    pub(super) fn with_tls_base(mut self, tls_base: usize) -> Self {
        self.tls_base = tls_base;
        self
    }

    pub(super) fn lookup(&self, ent_pc: usize) -> Option<usize> {
        self.ent_pc_to_idx.get(&ent_pc).copied()
    }

    /// Whether the library function binding `idx` names calls the program
    /// back, jumps, or is supplied by the host, so the engine runs it.
    pub(super) fn runs_in_engine(&self, idx: i64) -> bool {
        let is_host = usize::try_from(idx)
            .ok()
            .and_then(|i| self.host_ext_mask.get(i).copied())
            .unwrap_or(false);
        is_host || self.binding_name(idx).is_ok_and(engine::runs)
    }

    pub(super) fn binding_name(&self, idx: i64) -> Result<&'a str, C5Error> {
        let i = usize::try_from(idx)
            .ok()
            .filter(|i| *i < self.binding_names.len())
            .ok_or_else(|| {
                C5Error::Runtime(format!(
                    "vm_ssa: CallExt: binding_idx {idx} out of range \
                     (program has {} bindings)",
                    self.binding_names.len(),
                ))
            })?;
        Ok(self.binding_names[i].as_str())
    }
}

/// Per-call frame the SSA interpreter walks. Holds the value-ID
/// register file, the basic-block cursor, and the byte range
/// inside `Memory::bytes` that backs this frame's locals + params.
pub(super) struct Frame<'a> {
    pub(super) func: &'a FunctionSsa,
    /// Indexed by `ValueId`. `i64::MIN` sentinel means "not yet
    /// written" -- harmless because the SSA tier never reads a
    /// value before its def emits.
    pub(super) regs: Vec<i64>,
    /// CTFE mode: per-SSA-value address provenance (`true` if the value
    /// originates from a data/code/stack/TLS address or pointer argument).
    pub(super) is_addr: Vec<bool>,
    /// CTFE mode: per-parameter address provenance passed into this frame.
    pub(super) arg_is_addr: Vec<bool>,
    /// Byte offset into `Memory::bytes` where this frame's
    /// locals + params start. Slot `-N` lives at
    /// `stack_base + (N - 1) * 8`; param `i + 2` lives at
    /// `stack_base + (locals + i) * 8`.
    pub(super) stack_base: usize,
    /// Byte offset of this frame's record, just above its slots: the
    /// caller's record offset in its first eight bytes and the return
    /// address (a code position) in the next eight, both 0 for the entry
    /// frame. `Intrinsic::FrameAddress` answers with it, so a chained
    /// load walks callers the way it does on a native frame pointer, and
    /// `Intrinsic::ReturnAddress` reads the slot beside the link.
    pub(super) record: usize,
    /// Index of `func` in `Program::funcs`: the function field of every
    /// code position this frame materializes.
    pub(super) func_idx: usize,
    /// Total bytes the frame allocated; saved here so
    /// `release_frame` lines up with the alloc_frame returned by
    /// `Memory::alloc_frame`.
    pub(super) frame_bytes: usize,
    /// Number of declared locals (slot offsets `-1..=-locals`).
    pub(super) locals: usize,
    /// Base offset of the frame's realigned region (over-aligned automatic
    /// objects, C11 6.7.5), or 0 when the function has none. Each entry in
    /// `func.over_aligned` places its object at `realign_base + region_off`.
    pub(super) realign_base: usize,
    pub(super) block_idx: usize,
    /// The 128-, 256- and 512-bit values (`V128` / `V256` / `V512` loads,
    /// `Inst::VecBinop`), by `ValueId`, in the low bytes; their `regs`
    /// entries stay 0.
    pub(super) vregs: alloc::collections::BTreeMap<ValueId, [u8; 64]>,
    /// The SVE vector and predicate values, by `ValueId`: the run's vector
    /// length of bytes, or an eighth of it.
    pub(super) sregs: alloc::collections::BTreeMap<ValueId, Vec<u8>>,
    /// The SVE arguments the frame was entered with, by position.
    pub(super) sve_args: Vec<Option<Vec<u8>>>,
    /// The count of arguments past the named parameters (`__builtin_va_arg_pack_len`).
    pub(super) pack_len: usize,
}

impl Frame<'_> {
    /// The cells of the frame's arguments past its named parameters.
    pub(super) fn pack_cells(&self, mem: &Memory) -> Result<Vec<i64>, C5Error> {
        let from = self.locals + self.func.n_params;
        (from..self.frame_bytes / 8)
            .map(|cell| load_from_memory(mem, self.stack_base + cell * 8, LoadKind::I64))
            .collect()
    }

    fn vbytes(&self, v: ValueId) -> Result<[u8; 64], C5Error> {
        self.vregs
            .get(&v)
            .copied()
            .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: v{v} is not a vector value")))
    }

    /// Value `v`, the low `bytes.len()` bytes of the register.
    fn set_vbytes(&mut self, v: ValueId, bytes: &[u8]) {
        let mut b = [0u8; 64];
        b[..bytes.len()].copy_from_slice(bytes);
        self.regs[v as usize] = 0;
        self.vregs.insert(v, b);
    }

    /// The link a call at instruction `call` of this frame hands `callee`.
    pub(super) fn link_to(
        &self,
        mem: &Memory,
        target: crate::badc_codegen::target::Target,
        callee: usize,
        call: ValueId,
    ) -> CallLink {
        let block = &self.func.blocks[self.block_idx];
        let offset = (call - block.inst_range.start + 1) as usize;
        let operands = self.func.insts[call as usize].call_operands();
        let result = operands.and_then(|c| self.result_at(mem, c.ret_slot_local));
        CallLink {
            func_idx: callee,
            caller_record: self.record,
            return_address: code_position_for(target, self.func_idx, self.block_idx, offset),
            result: result.unwrap_or(0),
        }
    }

    /// Where a call puts the aggregate it returns to `slot`: there, or where
    /// the frame's own result goes if the slot holds that address.
    fn result_at(&self, mem: &Memory, slot: i64) -> Option<usize> {
        let at = self.slot_addr(slot)?;
        match slot < 0 && slot == self.func.indirect_result_slot {
            true => Some(host_index_u64(word_at(mem, at))),
            false => Some(at),
        }
    }

    /// c5-slot offset -> byte address in `Memory::bytes`.
    ///
    /// The c5 cdecl assigns local slot `-N` (N >= 1) to byte
    /// address `bp - N*8`. Translating to this interpreter's
    /// frame (which grows up from `stack_base`, with bp
    /// conceptually at `stack_base + locals*8`) gives
    /// `stack_base + (locals - N) * 8`. The previous direction
    /// (`base + (N-1)*8`) inverted the order so a multi-slot
    /// array's footprint overlapped the next-declared local.
    fn slot_addr(&self, off: i64) -> Option<usize> {
        slot_addr(
            self.func,
            self.stack_base,
            self.frame_bytes,
            self.locals,
            self.realign_base,
            off,
        )
    }
}

pub(super) fn slot_addr(
    func: &FunctionSsa,
    stack_base: usize,
    frame_bytes: usize,
    locals: usize,
    realign_base: usize,
    off: i64,
) -> Option<usize> {
    if off < 0 {
        // An over-aligned automatic object's storage is in the frame's
        // realigned region, not the fp-relative slot (C11 6.7.5).
        if realign_base != 0
            && let Some(m) = func.over_aligned.iter().find(|m| m.slot == off)
        {
            return realign_base.checked_add(host_index(m.off));
        }
        let slot_n = host_index(off.checked_neg()?);
        if slot_n < 1 || slot_n > locals {
            return None;
        }
        let byte_off = (locals - slot_n).checked_mul(8)?;
        stack_base.checked_add(byte_off)
    } else if off >= 2 {
        let i = host_index(off - 2);
        let frame_slots = frame_bytes / 8;
        let idx = locals.checked_add(i)?;
        if idx >= frame_slots {
            return None;
        }
        let byte_off = idx.checked_mul(8)?;
        stack_base.checked_add(byte_off)
    } else {
        None
    }
}

#[cfg(test)]
/// Single-function entry: wrap `func` in a one-element `Program`
/// with an empty data segment and a `NullHost`. `Inst::Call` in
/// this shape fails with a "not found" runtime error because
/// there's only one function.
pub(super) fn run_ssa(func: &FunctionSsa) -> Result<i64, C5Error> {
    let funcs = core::slice::from_ref(func);
    let mut host = NullHost;
    let target = crate::badc_codegen::target::Target::host();
    run_program(funcs, &[], &[], func.ent_pc, &mut host, target)
}

#[cfg(test)]
/// Multi-function entry: run the function at `entry_pc` with no
/// arguments. `Inst::Call` resolves callees through `funcs`' `ent_pc`
/// lookup; `Inst::ImmData(off)` indexes into `data` for string-literal /
/// global reads; `Inst::CallExt(binding_idx, ...)` resolves `binding_idx`
/// into `binding_names` and dispatches to a libc shim that either
/// operates purely on `mem` or pumps IO through `host`.
pub(super) fn run_program<H: Host>(
    funcs: &[FunctionSsa],
    data: &[u8],
    binding_names: &[alloc::string::String],
    entry_pc: usize,
    host: &mut H,
    target: crate::badc_codegen::target::Target,
) -> Result<i64, C5Error> {
    let mut data = data.to_vec();
    let stdio = reserve_stdio(&mut data);
    let launch = super::Launch {
        data,
        data_start: crate::badc_codegen::layout::DATA_GUARD,
        wasm_heap: None,
        stdio,
        tls_base: 0,
        entry_pc,
        init_pcs: Vec::new(),
        fini_pcs: Vec::new(),
    };
    let index = entry_index(funcs);
    let prog = Program::new(funcs, &index, target).with_bindings(binding_names);
    let env = host.environment();
    let (mut mem, argv) =
        engine::load(&prog, &launch, &super::RunOptions::default(), &env, target)?;
    engine::run_to_exit(&prog, &mut mem, host, &launch, argv, false)
}

/// `exit`, `_Exit` and `abort` unwind the interpreter through the `Result`
/// channel. The sentinels stay private to this module: they are produced
/// only by those shims and consumed at the program boundary, so they never
/// surface as a user-visible error. An `exit` goes on to the functions
/// `atexit` registered and the destructors (C17 7.22.4.4); `_Exit` and
/// `abort` end the program where it is (C17 7.22.4.5, 7.22.4.1).
const EXIT_SIGNAL_PREFIX: &str = "vm_ssa-exit-status:";
const ENDED_SIGNAL_PREFIX: &str = "vm_ssa-ended-status:";

/// The failure of a program that reached a trap instruction.
const TRAPPED: &str =
    "vm_ssa: the program trapped (a trap, a trapping check, or an unreachable point reached)";

fn exit_signal(status: i64) -> C5Error {
    C5Error::Runtime(format!("{EXIT_SIGNAL_PREFIX}{status}"))
}

fn ended_signal(status: i64) -> C5Error {
    C5Error::Runtime(format!("{ENDED_SIGNAL_PREFIX}{status}"))
}

/// The status a program ending in `e` exits with, and whether the at-exit
/// functions and the destructors run first.
pub(super) fn exit_status_of(e: &C5Error) -> Option<(i64, bool)> {
    let C5Error::Runtime(msg) = e else {
        return None;
    };
    let status = |prefix| msg.strip_prefix(prefix)?.parse().ok();
    (status(EXIT_SIGNAL_PREFIX).map(|s| (s, true)))
        .or_else(|| status(ENDED_SIGNAL_PREFIX).map(|s| (s, false)))
}

/// The data image with `main`'s arguments staged past it, and the
/// arguments: `argc`, then `argv` and `envp`, each a null-terminated array
/// of the addresses of its strings, as C17 5.1.2.2.1 and the common
/// three-parameter `main` have them.
pub(super) fn stage_main_args(
    data: &[u8],
    args: &[alloc::string::String],
    env: &[alloc::string::String],
    target: crate::badc_codegen::target::Target,
) -> (Vec<u8>, [i64; 3]) {
    let mut out = data.to_vec();
    let pw = target.ptr_width_bytes();
    // Address 0 stays the null pointer.
    if out.is_empty() {
        out.resize(8, 0);
    }
    let argv = stage_strings(&mut out, args, pw);
    let envp = stage_strings(&mut out, env, pw);
    (out, [args.len() as i64, argv, envp])
}

/// Appends `strings` and the null-terminated array of their addresses to
/// `out`; the array's address.
fn stage_strings(out: &mut Vec<u8>, strings: &[alloc::string::String], pw: usize) -> i64 {
    out.resize(out.len().next_multiple_of(pw.max(4)), 0);
    let at = out.len();
    out.resize(at + (strings.len() + 1) * pw, 0);
    for (i, s) in strings.iter().enumerate() {
        let addr = out.len() as u64;
        out.extend_from_slice(s.as_bytes());
        out.push(0);
        out[at + i * pw..at + (i + 1) * pw].copy_from_slice(&addr.to_le_bytes()[..pw]);
    }
    at as i64
}

#[cfg(test)]
/// Host trait stand-in for SSA-VM call sites that don't route
/// IO -- the regression tests for pure-math fixtures. Returns
/// EBADF-shaped errors on every syscall so a stray call surfaces
/// loudly.
struct NullHost;

#[cfg(test)]
impl Host for NullHost {
    fn read(&mut self, _fd: i64, _buf: &mut [u8]) -> i64 {
        -1
    }
    fn write(&mut self, _fd: i64, _buf: &[u8]) -> i64 {
        -crate::badc_backend::host::EBADF
    }
    fn open(&mut self, _path: &str) -> i64 {
        -1
    }
    fn close(&mut self, _fd: i64) -> i64 {
        -1
    }
    fn getenv(&mut self, _name: &str) -> Option<alloc::string::String> {
        None
    }
    fn setenv(
        &mut self,
        _name: &str,
        _value: &str,
        _overwrite: crate::badc_backend::host::Overwrite,
    ) {
    }
    fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
        0
    }
    fn dlsym(&mut self, _handle: i64, _name: &str) -> i64 {
        0
    }
    fn dlclose(&mut self, _handle: i64) -> i64 {
        -1
    }
    fn dlerror(&mut self) -> Option<alloc::string::String> {
        None
    }
}

/// What a call hands the callee's frame: the callee and the two words
/// its frame record holds, the caller's record and the position the
/// callee returns to. Both words are 0 for a frame the program entry
/// runs. `result` is where an aggregate result goes.
#[derive(Clone, Copy)]
pub(super) struct CallLink {
    func_idx: usize,
    caller_record: usize,
    return_address: i64,
    result: usize,
}

/// The word at `at`, 0 outside of the memory.
fn word_at(mem: &Memory, at: usize) -> u64 {
    let bytes = mem
        .peek_bytes(at, 8)
        .and_then(|b| <[u8; 8]>::try_from(b).ok());
    u64::from_le_bytes(bytes.unwrap_or_default())
}

impl CallLink {
    pub(super) fn entry(func_idx: usize) -> Self {
        Self {
            func_idx,
            caller_record: 0,
            return_address: 0,
            result: 0,
        }
    }

    /// The link of `frame`, for `callee` entered in its place by a tail
    /// call: the same caller, return address, and place for the result.
    pub(super) fn replacing(frame: &Frame<'_>, mem: &Memory, callee: usize) -> Self {
        let result = frame.result_at(mem, frame.func.indirect_result_slot);
        Self {
            func_idx: callee,
            caller_record: host_index_u64(word_at(mem, frame.record)),
            return_address: word_at(mem, frame.record + 8) as i64,
            result: result.unwrap_or(0),
        }
    }
}

/// A by-value aggregate lives in a private copy in the caller. A required
/// tail call releases that frame before entering the callee, so it brings
/// snapshots instead. Untagged arguments supply their value in one word.
pub(super) enum ArgCopies<'a> {
    InFrame(&'a [Option<u32>]),
    Saved(&'a [Option<Vec<u8>>]),
}

/// Enter a call of `link`'s function: allocate its frame and record,
/// and place `args` in its parameter slots per the c5 cdecl, arg `i` at
/// `stack_base + (locals + i) * 8`.
///
/// The registers reuse the storage of `regs`.
pub(super) fn enter_frame<'a>(
    prog: &Program<'a>,
    mem: &mut Memory,
    link: CallLink,
    args: &[i64],
    copies: ArgCopies<'_>,
    arg_is_addr: Vec<bool>,
    mut regs: Vec<i64>,
) -> Result<Frame<'a>, C5Error> {
    let func = &prog.funcs[link.func_idx];
    let locals = host_index(func.locals.max(0));
    let n_params = func.n_params.max(args.len());
    let frame_bytes = (locals + n_params) * 8;
    // The record sits above the slots: the arena grows up, so that keeps
    // the frame-address proxy above the stack-pointer one, as on a native
    // stack.
    let stack_base = mem.alloc_frame(frame_bytes + Memory::FRAME_RECORD_BYTES)?;
    let record = stack_base + frame_bytes;
    mem.write_bytes(record, &(link.caller_record as u64).to_le_bytes())?;
    mem.write_bytes(record + 8, &link.return_address.to_le_bytes())?;
    // C11 6.7.5: reserve the aligned region for over-aligned automatic objects
    // above this frame; `release_frame(stack_base)` reclaims it on return.
    let realign_base = if func.over_aligned.is_empty() {
        0
    } else {
        mem.alloc_aligned_frame(
            host_index(func.frame_align),
            host_index(func.realign_region_bytes),
        )?
    };
    regs.clear();
    regs.resize(func.insts.len(), i64::MIN);
    let frame = Frame {
        func,
        regs,
        is_addr: if mem.ctfe_readonly_data {
            alloc::vec![false; func.insts.len()]
        } else {
            Vec::new()
        },
        arg_is_addr,
        stack_base,
        record,
        func_idx: link.func_idx,
        frame_bytes,
        locals,
        realign_base,
        block_idx: 0,
        vregs: alloc::collections::BTreeMap::new(),
        sregs: alloc::collections::BTreeMap::new(),
        sve_args: core::mem::take(&mut mem.sve_args),
        pack_len: 0,
    };
    let result = Some(func.indirect_result_slot).filter(|&s| s < 0);
    if let Some(at) = result.and_then(|s| frame.slot_addr(s)) {
        mem.write_bytes(at, &(link.result as u64).to_le_bytes())?;
    }
    for (i, &v) in args.iter().enumerate() {
        // Host-ABI register-passed aggregate parameter. The callee body
        // reads the aggregate from a parser-reserved body local (no entry
        // copy in the SSA), so fill that local here -- the native
        // prologue's register scatter, in interpreter terms.
        if let Some(Some(idx)) = func.param_aggs.get(i).copied() {
            let size = func.agg_descs[idx as usize].size as usize;
            let slot = func.param_local_slots[i];
            let dst = frame.slot_addr(slot).ok_or_else(|| {
                C5Error::Runtime(format!(
                    "vm_ssa: aggregate parameter {i}: slot {slot} out of range"
                ))
            })?;
            match copies {
                ArgCopies::InFrame(tags) if matches!(tags.get(i), Some(Some(_))) => {
                    mem.copy_within(dst, host_index(v), size)?;
                }
                ArgCopies::Saved(saved) if let Some(Some(bytes)) = saved.get(i) => {
                    if bytes.len() != size {
                        return Err(C5Error::Runtime(format!(
                            "vm_ssa: size mismatch for tail call argument {i}"
                        )));
                    }
                    mem.write_bytes(dst, bytes)?;
                }
                _ => {
                    // The callee's parameter list was not in scope at the
                    // call site. The word holds the object's bytes.
                    let bytes = v.to_le_bytes();
                    mem.write_bytes(dst, &bytes[..size.min(bytes.len())])?;
                }
            }
            continue;
        }
        let addr = stack_base + (locals + i) * 8;
        mem.write_bytes(addr, &v.to_le_bytes())?;
    }
    Ok(frame)
}

/// Where control goes when a block ends.
pub(super) enum Flow {
    Return(Option<i64>),
    Goto(usize),
}

/// Assign the leading phis of the block `range` spans, entered from block
/// `pred`, all at once.
pub(super) fn eval_phis(
    frame: &mut Frame<'_>,
    mem: &Memory,
    pred: u32,
    range: core::ops::Range<u32>,
    updates: &mut Vec<(u32, i64, bool)>,
) {
    updates.clear();
    let mut scalable = Vec::new();
    for v in range {
        let Inst::Phi { incoming, kind } = &frame.func.insts[v as usize] else {
            break;
        };
        let edge = incoming.iter().find(|&&(b, _)| b == pred);
        if kind.is_sve() {
            // Stage the whole register before overwriting any phi input.
            let bytes = edge.and_then(|(_, src)| frame.sregs.get(src)).cloned();
            scalable.push((v, bytes));
            continue;
        }
        let (val, addr) = edge
            .map(|&(_, src)| {
                if src == crate::badc_codegen::ir::NO_VALUE {
                    (0, false)
                } else {
                    (
                        frame.regs[src as usize],
                        mem.ctfe_readonly_data && frame.is_addr[src as usize],
                    )
                }
            })
            .unwrap_or((0, false));
        updates.push((v, val, addr));
    }
    for (v, bytes) in scalable {
        if let Some(bytes) = bytes {
            frame.sregs.insert(v, bytes);
        } else {
            frame.sregs.remove(&v);
        }
    }
    for &(v, val, addr) in updates.iter() {
        frame.regs[v as usize] = val;
        if mem.ctfe_readonly_data {
            frame.is_addr[v as usize] = addr;
        }
    }
}

/// The exit of the current block through `term`.
pub(super) fn branch(
    frame: &Frame<'_>,
    mem: &mut Memory,
    term: Terminator,
) -> Result<Flow, C5Error> {
    Ok(match term {
        Terminator::Return(rv) => {
            if mem.ctfe_readonly_data {
                mem.ctfe_ret_is_addr = rv.is_some_and(|rv| frame.is_addr[rv as usize]);
            }
            Flow::Return(rv.map(|rv| {
                if let Some(bytes) = frame.sregs.get(&rv) {
                    mem.sve_ret = bytes.clone();
                }
                frame.regs[rv as usize]
            }))
        }
        Terminator::Jmp(target) => Flow::Goto(target as usize),
        Terminator::Bz {
            cond,
            target,
            fall_through,
        } => Flow::Goto(if frame.regs[cond as usize] == 0 {
            target as usize
        } else {
            fall_through as usize
        }),
        Terminator::Bnz {
            cond,
            target,
            fall_through,
        } => Flow::Goto(if frame.regs[cond as usize] != 0 {
            target as usize
        } else {
            fall_through as usize
        }),
        Terminator::GotoIndirect { target } => {
            // GNU C labels as values: the operand must be the address
            // of a label in this function; any other jump is undefined
            // and stops the run.
            let raw = frame.regs[target as usize];
            let Some(block) = label_block(mem.target, frame.func, frame.func_idx, raw) else {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: goto *: 0x{raw:x} is not the address of a label in this function"
                )));
            };
            Flow::Goto(block)
        }
        Terminator::JumpTable { idx, table } => {
            // The lowering's bounds check proves the index in
            // range; an out-of-range value here is a lowering bug.
            let i = host_index_u64(frame.regs[idx as usize] as u64);
            let Some(&t) = frame
                .func
                .jump_tables
                .get(table as usize)
                .and_then(|tbl| tbl.get(i))
            else {
                return Err(C5Error::Runtime(alloc::format!(
                    "vm_ssa: JumpTable index {i} out of range"
                )));
            };
            Flow::Goto(t as usize)
        }
        Terminator::TailExt(_) => {
            return Err(C5Error::Runtime(
                "vm_ssa: Terminator::TailExt not implemented".to_string(),
            ));
        }
        // A panic in the call does not come back here.
        Terminator::Invoke { normal, .. } => Flow::Goto(normal as usize),
        Terminator::AsmGoto { .. } => {
            // The template's label branches have no interpreted
            // form; asm goto is native-only.
            return Err(C5Error::Runtime(
                "vm_ssa: asm goto is not supported by the interpreter".to_string(),
            ));
        }
        Terminator::Unreachable => {
            // Native code executes a trap instruction here: the seal of a
            // trap, of a trapping `-fsanitize` check, of an unreachable
            // point, and of a noreturn call that returned.
            return Err(C5Error::Runtime(TRAPPED.to_string()));
        }
    })
}

/// Materialize a call's result. For a host-ABI aggregate return,
/// `ret` is the callee's struct address (in its just-released frame,
/// bytes intact); copy the aggregate into the caller's result temp at
/// `ret_slot` and yield the temp's address. A scalar return passes
/// `ret` through unchanged.
pub(super) fn finish_agg_return(
    frame: &Frame<'_>,
    mem: &mut Memory,
    ret_agg: Option<u32>,
    ret_slot_local: i64,
    ret: Option<i64>,
) -> Result<i64, C5Error> {
    let Some(ai) = ret_agg else {
        return Ok(ret.unwrap_or(0));
    };
    let size = frame.func.agg_descs[ai as usize].size as usize;
    let dst = frame.result_at(mem, ret_slot_local).ok_or_else(|| {
        C5Error::Runtime(format!(
            "vm_ssa: aggregate return: slot {ret_slot_local} out of range"
        ))
    })?;
    // C17 6.9.1p12: reaching `}` without a `return` yields no object; leave
    // the caller's temporary untouched unless the caller reads it.
    if let Some(src) = ret {
        mem.copy_within(dst, host_index(src), size)?;
    }
    Ok(dst as i64)
}

/// A call of the interpreter's C library function `name`. A result the
/// caller takes as an object (`ret_agg`), a `long double` wider than
/// `double`, is returned as the object's address.
struct LibraryCall<'a> {
    name: &'a str,
    ret_agg: Option<u32>,
    ret_slot_local: i64,
    /// The call ends in `__builtin_va_arg_pack()`.
    pack: bool,
}

/// Run `call` with the values of `args` of `frame`. A function that calls
/// the program back runs in the engine instead.
fn call_library<H: Host>(
    mem: &mut Memory,
    host: &mut H,
    frame: &Frame<'_>,
    call: LibraryCall<'_>,
    args: &[ValueId],
) -> Result<i64, C5Error> {
    let mut arg_vals: Vec<i64> = args.iter().map(|&a| frame.regs[a as usize]).collect();
    if call.pack {
        arg_vals.extend(frame.pack_cells(mem)?);
    }
    let ret = dispatch_callext(call.name, &arg_vals, mem, host)?;
    finish_agg_return(frame, mem, call.ret_agg, call.ret_slot_local, Some(ret))
}

/// The function a function pointer value `raw` designates, by its index:
/// `Inst::ImmCode` tags it with `CODE_ADDR_TAG`, a static initializer's
/// slot with the `CODE_BASE` bias. A label or a return address is no
/// function.
pub(super) fn decode_code_addr(
    target: crate::badc_codegen::target::Target,
    raw: i64,
) -> Option<usize> {
    if target.ptr_width_bytes() == 4 {
        let low = raw & 0xFFFF_FFFF;
        if low & TAG_MASK_32 == CODE_ADDR_TAG_32 {
            Some(host_index(low & PAYLOAD_MASK_32))
        } else if low & 0x8000_0000 == 0 && host_index(low) >= crate::badc_codegen::CODE_BASE {
            Some(host_index(low) - crate::badc_codegen::CODE_BASE)
        } else {
            None
        }
    } else {
        let position = CODE_ADDR_TAG | CODE_POSITION_TAG;
        if raw & position == position {
            None
        } else if raw & CODE_ADDR_MASK != 0 {
            Some(host_index(raw & !CODE_ADDR_MASK))
        } else if host_index(raw) >= crate::badc_codegen::CODE_BASE {
            Some(host_index(raw) - crate::badc_codegen::CODE_BASE)
        } else {
            None
        }
    }
}

pub(super) fn function_at(prog: &Program<'_>, raw: i64) -> Result<usize, C5Error> {
    let is_position = if prog.target.ptr_width_bytes() == 4 {
        ((raw & 0xFFFF_FFFF) & CODE_POSITION_MASK_32) == CODE_POSITION_TAG_32
    } else {
        let position = CODE_ADDR_TAG | CODE_POSITION_TAG;
        raw & position == position
    };
    if is_position {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: CallIndirect: target 0x{raw:016x} is a label or return address, \
             not a function",
        )));
    }
    let Some(target_pc) = decode_code_addr(prog.target, raw) else {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: CallIndirect: target raw=0x{raw:016x} is not a code pointer",
        )));
    };
    prog.lookup(target_pc).ok_or_else(|| {
        C5Error::Runtime(format!(
            "vm_ssa: CallIndirect: no function at ent_pc {target_pc}",
        ))
    })
}

/// The `-fsanitize=function` prefix of the function `raw` designates, as
/// native code reads it ahead of the entry: the signature and the type hash
/// the function was compiled with, or 0 for an address that is no function
/// or one compiled without.
fn function_prefix(prog: &Program<'_>, raw: i64) -> i64 {
    let hash = function_at(prog, raw)
        .ok()
        .and_then(|i| prog.funcs[i].type_hash);
    hash.map_or(0, |h| h.prefix())
}

/// Hand a call its SVE arguments as the callee reads either form of one:
/// the value its register carries, and the address of a copy, the integer
/// argument a callee whose registers ran out reads (AAPCS64 6.8.2). The
/// stack top the copies take, to release after the call.
pub(super) fn pass_sve_args(
    frame: &Frame<'_>,
    mem: &mut Memory,
    args: &[ValueId],
    arg_vals: &mut [i64],
) -> Result<usize, C5Error> {
    let top = mem.stack_top;
    if frame.sregs.is_empty() {
        mem.sve_args = Vec::new();
        return Ok(top);
    }
    let mut values = Vec::with_capacity(args.len());
    for (i, a) in args.iter().enumerate() {
        let bytes = frame.sregs.get(a).cloned();
        if let Some(b) = &bytes {
            let at = mem.alloc_frame(b.len())?;
            mem.write_bytes(at, b)?;
            if let Some(slot) = arg_vals.get_mut(i) {
                *slot = at as i64;
            }
        }
        values.push(bytes);
    }
    mem.sve_args = values;
    Ok(top)
}

/// Build the callee's flat argument list. A variadic by-value
/// aggregate (`arg_aggs[i]` set, `i` past the fixed parameters) is
/// expanded into its eightbytes so the callee's `va_arg`, which
/// advances by the aggregate's span, reads them contiguously. A fixed
/// struct parameter stays its source address; `enter_frame`'s
/// `param_aggs` scatter copies it into the body local.
///
/// A `float`-typed argument's cell carries the f32 bit pattern: the
/// callee reads it back with `ParamRef { F32 }` / `LoadLocal { F32 }`
/// (native callers store the s-register view the same way). The
/// interpreter's register convention holds every f32 value as the f64
/// pattern of its single-precision value, so narrow at the cell
/// boundary.
pub(super) fn collect_call_args(
    frame: &Frame<'_>,
    mem: &Memory,
    args: &[ValueId],
    arg_aggs: &[Option<u32>],
    fixed_args: usize,
) -> Result<alloc::vec::Vec<i64>, C5Error> {
    let mut out = alloc::vec::Vec::with_capacity(args.len());
    for (i, &a) in args.iter().enumerate() {
        let val = frame.regs[a as usize];
        let agg = arg_aggs.get(i).copied().flatten();
        if let Some(idx) = agg {
            let desc = &frame.func.agg_descs[idx as usize];
            let size = desc.size as usize;
            mem.check_block_align(host_index(val), size, desc.align, AccessKind::Read)?;
        }
        if i >= fixed_args
            && let Some(idx) = agg
        {
            let size = frame.func.agg_descs[idx as usize].size as usize;
            let mut off = 0usize;
            while off < size {
                out.push(load_from_memory(mem, host_index(val) + off, LoadKind::I64)?);
                off += 8;
            }
            continue;
        }
        if matches!(frame.func.f32_values.get(a as usize), Some(true)) {
            out.push(i64::from(super::fenv::reg_to_f32(val as u64)));
            continue;
        }
        out.push(val);
    }
    Ok(out)
}

/// The loads, stores, block copies and atomic operations of [`run_inst`].
fn run_memory_inst(
    prog: &Program<'_>,
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    v: ValueId,
) -> Result<(), C5Error> {
    let inst = &frame.func.insts[v as usize];
    match inst {
        Inst::Load { volatile: true, .. }
        | Inst::Store { volatile: true, .. }
        | Inst::LoadLocal { volatile: true, .. }
        | Inst::StoreLocal { volatile: true, .. }
            if prog.ctfe =>
        {
            Err(C5Error::Runtime(
                "CTFE: volatile access is not permitted".to_string(),
            ))
        }
        Inst::Load {
            addr,
            disp,
            kind,
            align,
            ..
        } => {
            let a = frame.regs[*addr as usize].wrapping_add(*disp as i64);
            if a & CODE_ADDR_MASK != 0
                || a < 0
                || (host_index(a) >= crate::badc_codegen::CODE_BASE
                    && host_index(a)
                        < crate::badc_codegen::CODE_BASE + crate::badc_codegen::CODE_WINDOW)
            {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: Load: addr 0x{a:016x} is not a data pointer (code is not data)",
                )));
            }
            mem.check_data_access(host_index(a), load_width(*kind), AccessKind::Read)?;
            mem.check_access_align(host_index(a), load_width(*kind), *align, AccessKind::Read)?;
            if matches!(kind, LoadKind::V128 | LoadKind::V256 | LoadKind::V512) {
                let bytes = mem.read_bytes(host_index(a), load_width(*kind))?;
                frame.set_vbytes(v, bytes);
                return Ok(());
            }
            frame.regs[v as usize] = load_from_memory(mem, host_index(a), *kind)?;
            Ok(())
        }
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            align,
            ..
        } => {
            let a = frame.regs[*addr as usize].wrapping_add(*disp as i64);
            if a & CODE_ADDR_MASK != 0
                || a < 0
                || (host_index(a) >= crate::badc_codegen::CODE_BASE
                    && host_index(a)
                        < crate::badc_codegen::CODE_BASE + crate::badc_codegen::CODE_WINDOW)
            {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: Store: addr 0x{a:016x} is not a data pointer (code is not data)",
                )));
            }
            let width = usize::from(kind.bytes());
            mem.check_data_access(host_index(a), width, AccessKind::Write)?;
            mem.check_access_align(host_index(a), width, *align, AccessKind::Write)?;
            if matches!(kind, StoreKind::V128 | StoreKind::V256 | StoreKind::V512) {
                let bytes = frame.vbytes(*value)?;
                mem.write_bytes(host_index(a), &bytes[..usize::from(kind.bytes())])?;
                return Ok(());
            }
            let stored = narrow_store(frame.regs[*value as usize], *kind);
            store_to_memory(mem, host_index(a), stored, *kind)?;
            // c5 Store leaves the stored value in the accumulator;
            // downstream uses of this Inst id read that value.
            frame.regs[v as usize] = stored;
            Ok(())
        }
        Inst::LoadLocal {
            off, disp, kind, ..
        } => {
            let addr = frame
                .slot_addr(*off)
                .map(|a| host_index(a as i64 + i64::from(*disp)))
                .ok_or_else(|| {
                    C5Error::Runtime(format!("vm_ssa: LoadLocal: slot {off} out of range"))
                })?;
            frame.regs[v as usize] = load_from_memory(mem, addr, *kind)?;
            Ok(())
        }
        Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            ..
        } => {
            let addr = frame
                .slot_addr(*off)
                .map(|a| host_index(a as i64 + i64::from(*disp)))
                .ok_or_else(|| {
                    C5Error::Runtime(format!("vm_ssa: StoreLocal: slot {off} out of range"))
                })?;
            let stored = narrow_store(frame.regs[*value as usize], *kind);
            store_to_memory(mem, addr, stored, *kind)?;
            frame.regs[v as usize] = stored;
            Ok(())
        }
        Inst::Mcpy {
            dst,
            src,
            size,
            align,
            ..
        } => {
            let dst_addr = frame.regs[*dst as usize];
            let src_addr = frame.regs[*src as usize];
            if dst_addr & CODE_ADDR_MASK != 0 || src_addr & CODE_ADDR_MASK != 0 {
                return Err(C5Error::Runtime(
                    "vm_ssa: Mcpy: src or dst is a code pointer".to_string(),
                ));
            }
            if dst_addr < 0 || src_addr < 0 || *size < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: Mcpy: bad operands (dst=0x{dst_addr:x}, src=0x{src_addr:x}, size={size})",
                )));
            }
            let bytes = host_index(*size);
            mem.check_data_access(host_index(src_addr), bytes, AccessKind::Read)?;
            mem.check_data_access(host_index(dst_addr), bytes, AccessKind::Write)?;
            mem.check_block_align(host_index(src_addr), bytes, *align, AccessKind::Read)?;
            mem.check_block_align(host_index(dst_addr), bytes, *align, AccessKind::Write)?;
            mem.copy_within(
                host_index(dst_addr),
                host_index(src_addr),
                host_index(*size),
            )?;
            // Mcpy returns the destination address (c5 model).
            frame.regs[v as usize] = dst_addr;
            Ok(())
        }
        Inst::Mzero {
            dst, size, align, ..
        } => {
            let dst_addr = frame.regs[*dst as usize];
            if dst_addr & CODE_ADDR_MASK != 0 {
                return Err(C5Error::Runtime(
                    "vm_ssa: Mzero: dst is a code pointer".to_string(),
                ));
            }
            if dst_addr < 0 || *size < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: Mzero: bad operands (dst=0x{dst_addr:x}, size={size})",
                )));
            }
            let bytes = host_index(*size);
            mem.check_data_access(host_index(dst_addr), bytes, AccessKind::Write)?;
            mem.check_block_align(host_index(dst_addr), bytes, *align, AccessKind::Write)?;
            mem.fill_bytes(host_index(dst_addr), 0, host_index(*size))?;
            Ok(())
        }
        Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. }
        | Inst::AtomicLoad { .. }
        | Inst::AtomicStore { .. }
            if prog.ctfe =>
        {
            Err(C5Error::Runtime(
                "CTFE: atomic operation is not permitted".to_string(),
            ))
        }
        Inst::AtomicRmw {
            op,
            addr,
            value,
            width,
            ..
        } => {
            // C11 7.17.7. The interpreter is single-threaded, so a
            // load-op-store reproduces the architectural effect, whatever
            // the order; the prior contents are the result (7.17.7p2).
            let a = frame.regs[*addr as usize];
            let operand = frame.regs[*value as usize];
            atomic_addr_check(a, "AtomicRmw")?;
            let (lk, sk) = atomic_kinds(*width);
            mem.check_data_access(host_index(a), *width as usize, AccessKind::Read)?;
            mem.check_data_access(host_index(a), *width as usize, AccessKind::Write)?;
            let old = load_from_memory(mem, host_index(a), lk)?;
            let new = match op {
                AtomicRmwOp::Xchg => operand,
                AtomicRmwOp::Add => old.wrapping_add(operand),
                AtomicRmwOp::Sub => old.wrapping_sub(operand),
                AtomicRmwOp::And => old & operand,
                AtomicRmwOp::Or => old | operand,
                AtomicRmwOp::Xor => old ^ operand,
                // atomic_kinds sign-extends the loaded value. Compare at
                // the object's width, including for narrow unsigned loads.
                AtomicRmwOp::Smax => old.max(narrow_store(operand, sk)),
                AtomicRmwOp::Smin => old.min(narrow_store(operand, sk)),
                AtomicRmwOp::Umax | AtomicRmwOp::Umin => {
                    let mask = u64::MAX >> (64 - 8 * width);
                    let (a, b) = (old as u64 & mask, operand as u64 & mask);
                    if *op == AtomicRmwOp::Umax {
                        a.max(b) as i64
                    } else {
                        a.min(b) as i64
                    }
                }
            };
            store_to_memory(mem, host_index(a), narrow_store(new, sk), sk)?;
            frame.regs[v as usize] = old;
            Ok(())
        }
        Inst::AtomicCas {
            addr,
            expected,
            desired,
            width,
            ..
        } => {
            // C11 7.17.7.4. Single-threaded: load, compare the low `width`
            // bytes with the comparand's, store `desired` on a match. The
            // prior contents, zero-extended, are the result.
            let a = frame.regs[*addr as usize];
            atomic_addr_check(a, "AtomicCas")?;
            let (_, sk) = atomic_kinds(*width);
            mem.check_data_access(host_index(a), *width as usize, AccessKind::Read)?;
            mem.check_data_access(host_index(a), *width as usize, AccessKind::Write)?;
            let cur = load_from_memory(mem, host_index(a), atomic_load_kind(*width))?;
            let mask = if *width < 8 {
                (1i64 << (8 * *width)) - 1
            } else {
                -1
            };
            if cur == frame.regs[*expected as usize] & mask {
                let des = frame.regs[*desired as usize];
                store_to_memory(mem, host_index(a), narrow_store(des, sk), sk)?;
            }
            frame.regs[v as usize] = cur;
            Ok(())
        }
        Inst::AtomicCas16 {
            addr,
            expected,
            desired,
            ..
        } => {
            // C11 7.17.7.4 on 16 bytes, single-threaded: compare the object
            // with the comparand, store the replacement on a match, else
            // write the prior contents over the comparand.
            let a = frame.regs[*addr as usize];
            let (e, d) = (
                frame.regs[*expected as usize],
                frame.regs[*desired as usize],
            );
            atomic_addr_check(a, "AtomicCas16")?;
            let pair = |mem: &mut Memory, at: i64| -> Result<[i64; 2], C5Error> {
                Ok([
                    load_from_memory(mem, host_index(at), LoadKind::I64)?,
                    load_from_memory(mem, host_index(at) + 8, LoadKind::I64)?,
                ])
            };
            mem.check_data_access(host_index(a), 16, AccessKind::Read)?;
            mem.check_data_access(host_index(a), 16, AccessKind::Write)?;
            let cur = pair(mem, a)?;
            let matched = cur == pair(mem, e)?;
            let (to, val) = if matched {
                (a, pair(mem, d)?)
            } else {
                (e, cur)
            };
            store_to_memory(mem, host_index(to), val[0], StoreKind::I64)?;
            store_to_memory(mem, host_index(to) + 8, val[1], StoreKind::I64)?;
            frame.regs[v as usize] = i64::from(matched);
            Ok(())
        }
        // C11 7.17.7.1 / 7.17.7.2. The order has no effect in the
        // single-threaded interpreter; the load zero-extends as the
        // native access does.
        Inst::AtomicLoad { addr, width, .. } => {
            let a = frame.regs[*addr as usize];
            atomic_addr_check(a, "AtomicLoad")?;
            mem.check_data_access(host_index(a), *width as usize, AccessKind::Read)?;
            frame.regs[v as usize] =
                load_from_memory(mem, host_index(a), atomic_load_kind(*width))?;
            Ok(())
        }
        Inst::AtomicStore {
            addr, value, width, ..
        } => {
            let a = frame.regs[*addr as usize];
            atomic_addr_check(a, "AtomicStore")?;
            let (_, sk) = atomic_kinds(*width);
            mem.check_data_access(host_index(a), *width as usize, AccessKind::Write)?;
            let stored = narrow_store(frame.regs[*value as usize], sk);
            store_to_memory(mem, host_index(a), stored, sk)?;
            Ok(())
        }
        _ => unreachable!("run_memory_inst takes a memory access"),
    }
}

pub(super) fn run_inst<H: Host>(
    prog: &Program<'_>,
    mem: &mut Memory,
    host: &mut H,
    frame: &mut Frame<'_>,
    v: ValueId,
) -> Result<(), C5Error> {
    let inst = &frame.func.insts[v as usize];
    let name = match inst {
        Inst::Imm(k) => {
            // An f32-marked imm carries the f32 bit pattern (the shape
            // the native emit materializes); the interpreter's register
            // convention keeps every f32 value as the f64 pattern of
            // its single-precision value, so widen at the definition.
            frame.regs[v as usize] = if matches!(frame.func.f32_values.get(v as usize), Some(true))
            {
                super::fenv::f32_to_reg(*k as u32) as i64
            } else {
                *k
            };
            return Ok(());
        }
        // Any value is the indeterminate one; zero, as the native lowering.
        Inst::Undef => {
            frame.regs[v as usize] = 0;
            return Ok(());
        }
        Inst::ImmData(_) | Inst::ImmCode(_) if prog.is_ctfe_foreign(frame.func_idx, v) => {
            return Err(C5Error::Runtime(
                "CTFE: an object or a function of another unit".to_string(),
            ));
        }
        Inst::ImmData(super::link::WASM_HEAP_BASE) if prog.target.is_wasm() => {
            frame.regs[v as usize] = mem.heap_base as i64;
            return Ok(());
        }
        Inst::ImmData(off) => {
            // Data-segment offset lands directly in the
            // byte-addressed memory; `ImmData(off)` returns the
            // real address (which sits below `mem.data_end`).
            frame.regs[v as usize] = *off;
            return Ok(());
        }
        // `--interp` refuses a program with one up front; an evaluation at
        // translation time meets it here.
        Inst::ExceptionCode | Inst::ParentLocalAddr { .. } => {
            return Err(C5Error::Runtime(
                "vm_ssa: a `__try` region does not run under the interpreter".to_string(),
            ));
        }
        Inst::ImmCode(target_pc) => {
            // Code pointers don't map to bytes; tag so `CallIndirect` recognizes them.
            frame.regs[v as usize] = tag_code_addr(prog.target, *target_pc);
            return Ok(());
        }
        Inst::ImmExtCode(binding_idx) => {
            // Address of an imported function (`&strcmp`). The VM has
            // no native code for libc, so the pointer carries the
            // binding index under the import tag, and `IMPORT_THUNK_TAG`
            // where the link set it; `CallIndirect` routes it to the libc
            // dispatch.
            frame.regs[v as usize] = tag_import_addr(prog.target, *binding_idx);
            return Ok(());
        }
        Inst::BlockAddr(b) => {
            // Label address (GNU C `&&label`): the code position at the
            // start of the label's block, which GotoIndirect decodes.
            frame.regs[v as usize] = code_position_for(prog.target, frame.func_idx, *b as usize, 0);
            return Ok(());
        }
        Inst::LocalAddr(off) => {
            let addr = frame.slot_addr(*off).ok_or_else(|| {
                C5Error::Runtime(format!("vm_ssa: LocalAddr: slot {off} out of range"))
            })?;
            frame.regs[v as usize] = addr as i64;
            return Ok(());
        }
        Inst::TlsAddr(off) => {
            if prog.ctfe {
                return Err(C5Error::Runtime(
                    "CTFE: thread-local storage is not permitted".to_string(),
                ));
            }
            // C11 7.5: the implementation chooses where the
            // thread-local block lives. The VM is single-threaded;
            // we concatenate the TLS block onto the data segment
            // at `Program::tls_base` so a TLS address is just a
            // regular data-segment offset.
            frame.regs[v as usize] = (prog.tls_base as i64).wrapping_add(*off);
            return Ok(());
        }
        Inst::Load { .. }
        | Inst::Store { .. }
        | Inst::LoadLocal { .. }
        | Inst::StoreLocal { .. }
        | Inst::Mcpy { .. }
        | Inst::Mzero { .. }
        | Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. }
        | Inst::AtomicLoad { .. }
        | Inst::AtomicStore { .. } => return run_memory_inst(prog, mem, frame, v),
        Inst::LoadIndexed { .. } => "LoadIndexed",
        Inst::StoreIndexed { .. } => "StoreIndexed",
        Inst::Binop { op, lhs, rhs } => {
            let lv = frame.regs[*lhs as usize];
            let rv = frame.regs[*rhs as usize];
            frame.regs[v as usize] = binop(&mut mem.fp, *op, lv, rv, format_of(frame, v))?;
            return Ok(());
        }
        Inst::BinopI { op, lhs, rhs_imm } => {
            let lv = frame.regs[*lhs as usize];
            frame.regs[v as usize] = binop(&mut mem.fp, *op, lv, *rhs_imm, format_of(frame, v))?;
            return Ok(());
        }
        Inst::Neg(src) => {
            frame.regs[v as usize] = frame.regs[*src as usize].wrapping_neg();
            return Ok(());
        }
        Inst::Fneg(src) => {
            let raw = frame.regs[*src as usize];
            let neg = eval::eval_fneg(raw);
            frame.regs[v as usize] = round_if_f32(neg, frame.func.f32_values.get(v as usize));
            return Ok(());
        }
        Inst::Bswap { value, width } => {
            frame.regs[v as usize] = eval::eval_bswap(frame.regs[*value as usize], *width);
            return Ok(());
        }
        Inst::BitCount { op, value, width } => {
            frame.regs[v as usize] = eval::eval_bit_count(*op, frame.regs[*value as usize], *width);
            return Ok(());
        }
        Inst::Fma {
            a,
            b,
            c,
            neg_product,
            neg_addend,
        } => {
            let negate = |x: i64, neg: bool| x as u64 ^ (u64::from(neg) << 63);
            let a = negate(frame.regs[*a as usize], *neg_product);
            let c = negate(frame.regs[*c as usize], *neg_addend);
            let f = format_of(frame, v);
            frame.regs[v as usize] = mem.fp.fma(a, frame.regs[*b as usize] as u64, c, f) as i64;
            return Ok(());
        }
        Inst::Udiv128 { hi, lo, divisor } => {
            let (h, l, d) = (
                frame.regs[*hi as usize],
                frame.regs[*lo as usize],
                frame.regs[*divisor as usize],
            );
            let Some(q) = eval::udiv128(h, l, d) else {
                return Err(C5Error::Runtime(
                    "vm_ssa: 128-by-64 division overflow".into(),
                ));
            };
            frame.regs[v as usize] = q;
            return Ok(());
        }
        Inst::MulAdd {
            a,
            b,
            c,
            neg_product,
        } => {
            let product = frame.regs[*a as usize].wrapping_mul(frame.regs[*b as usize]);
            let c = frame.regs[*c as usize];
            frame.regs[v as usize] = if *neg_product {
                c.wrapping_sub(product)
            } else {
                c.wrapping_add(product)
            };
            return Ok(());
        }
        Inst::ShiftOp {
            op,
            lhs,
            rhs,
            shift,
            amount,
        } => {
            let eval = |op, a, b| crate::badc_codegen::ir::eval_int_binop(op, a, b).unwrap_or(0);
            let shifted = eval(*shift, frame.regs[*rhs as usize], i64::from(*amount));
            frame.regs[v as usize] = eval(*op, frame.regs[*lhs as usize], shifted);
            return Ok(());
        }
        Inst::BitField {
            value,
            lsb,
            width,
            signed,
        } => {
            let x = frame.regs[*value as usize];
            frame.regs[v as usize] =
                crate::badc_codegen::ir::eval_bit_field(x, *lsb, *width, *signed);
            return Ok(());
        }
        Inst::Extend { value, kind, .. } => {
            let raw = frame.regs[*value as usize];
            frame.regs[v as usize] = eval::eval_extend(raw, *kind);
            return Ok(());
        }
        Inst::Copy { value, .. } | Inst::NonZero(value) => {
            frame.regs[v as usize] = frame.regs[*value as usize];
            return Ok(());
        }
        Inst::Select { cond, a, b, .. } => {
            let c = frame.regs[*cond as usize];
            let low_word = matches!(frame.func.cmp32.get(v as usize), Some(true));
            let pick = if (if low_word { c as u32 as i64 } else { c }) != 0 {
                a
            } else {
                b
            };
            frame.regs[v as usize] = frame.regs[*pick as usize];
            return Ok(());
        }
        Inst::FpCast { kind, value } => {
            let raw = frame.regs[*value as usize];
            let f = format_of(frame, v);
            let src_f = format_of(frame, *value);
            let fp = &mut mem.fp;
            frame.regs[v as usize] = match kind {
                FpCastKind::FpToInt => fp.float_to_int(raw as u64, true),
                FpCastKind::UFpToInt => fp.float_to_int(raw as u64, false),
                FpCastKind::FpToIntSat | FpCastKind::UFpToIntSat => {
                    let x = if src_f == BINARY32 {
                        f64::from(f32::from_bits(raw as u32))
                    } else {
                        f64::from_bits(raw as u64)
                    };
                    let signed = *kind == FpCastKind::FpToIntSat;
                    fp.float_to_int(x.to_bits(), signed);
                    crate::badc_codegen::ir::fp_to_int_sat(x, signed)
                }
                FpCastKind::IntToFp => fp.int_to_float(i128::from(raw), f) as i64,
                FpCastKind::UIntToFp => fp.int_to_float(i128::from(raw as u64), f) as i64,
                FpCastKind::F32ToF64 => fp.widen(raw as u64) as i64,
                FpCastKind::F64ToF32 => fp.narrow(raw as u64) as i64,
                FpCastKind::FpBits | FpCastKind::BitsFp => raw,
            };
            return Ok(());
        }
        Inst::Call { .. } | Inst::CallIndirect { .. } => {
            unreachable!("the engine runs the program's calls")
        }
        Inst::CallExt {
            binding_idx, call, ..
        } => {
            if prog.ctfe {
                return Err(C5Error::Runtime(
                    "CTFE: cannot call external function".to_string(),
                ));
            }
            let CallOperands {
                args,
                ret_agg,
                ret_slot_local,
                pack,
                ..
            } = &**call;
            let call = LibraryCall {
                name: prog.binding_name(*binding_idx)?,
                ret_agg: *ret_agg,
                ret_slot_local: *ret_slot_local,
                pack: *pack,
            };
            frame.regs[v as usize] = call_library(mem, host, frame, call, args)?;
            return Ok(());
        }
        Inst::Intrinsic { kind, .. } if prog.ctfe && !ctfe_runs_intrinsic(*kind) => {
            return Err(C5Error::Runtime(
                "CTFE: the intrinsic reads the machine, not its operands".to_string(),
            ));
        }
        Inst::SimdVal { op, .. } if prog.ctfe && crate::badc_codegen::simd::sve_row(*op) => {
            return Err(C5Error::Runtime(
                "CTFE: a scalable vector's length is the machine's".to_string(),
            ));
        }
        Inst::Intrinsic { kind, args }
            if *kind == crate::badc_codegen::op::Intrinsic::FunctionPrefix as i64 =>
        {
            let raw = args.first().map_or(0, |&a| frame.regs[a as usize]);
            frame.regs[v as usize] = function_prefix(prog, raw);
            return Ok(());
        }
        Inst::Intrinsic { kind, args }
            if *kind == crate::badc_codegen::op::Intrinsic::FunctionBounds as i64 =>
        {
            let raw = args.first().map_or(0, |&a| frame.regs[a as usize]);
            frame.regs[v as usize] = function_at(prog, raw)
                .ok()
                .and_then(|i| prog.funcs[i].type_hash?.bounds)
                .map_or(0, i64::from);
            return Ok(());
        }
        // Counted from 1, so that like the processors' counters it never
        // reads 0; 1 throughout where the host has no clock.
        Inst::Intrinsic { kind, .. }
            if *kind == crate::badc_codegen::op::Intrinsic::CycleCounter as i64 =>
        {
            frame.regs[v as usize] = host.elapsed_micros().max(0) + 1;
            return Ok(());
        }
        Inst::Intrinsic { kind, args } => {
            run_intrinsic(mem, frame, v, *kind, args)?;
            return Ok(());
        }
        Inst::Simd { op, imm, args } => {
            run_x86_simd(mem, frame, *op, *imm, args)?;
            return Ok(());
        }
        // The -O rewrites producing these never reach the VM.
        Inst::SimdVal { op, imm, args } if crate::badc_codegen::simd::sve_row(*op) => {
            run_sve_row(mem, frame, v, (*op, *imm), args)?;
            return Ok(());
        }
        Inst::SimdVal { .. } => "SimdVal",
        Inst::VecInsert { .. } => "VecInsert",
        Inst::VecSplat { .. } => "VecSplat",
        Inst::VecConst { .. } => "VecConst",
        Inst::VecExtract { .. } => "VecExtract",
        Inst::MaskedStore { .. } => "MaskedStore",
        Inst::VecBinop {
            op,
            lane,
            bytes,
            lhs,
            rhs,
        } => {
            if *bytes == 8 {
                // The 8-byte operands are the bits of their registers.
                let wide = |x: i64| {
                    let mut b = [0u8; 16];
                    b[..8].copy_from_slice(&x.to_le_bytes());
                    b
                };
                let (a, c) = (frame.regs[*lhs as usize], frame.regs[*rhs as usize]);
                let r = vec_binop(*op, *lane, wide(a), wide(c));
                frame.regs[v as usize] = i64::from_le_bytes(r[..8].try_into().unwrap());
            } else {
                // A wider operation is the 128-bit one on each 16 bytes.
                let (a, c) = (frame.vbytes(*lhs)?, frame.vbytes(*rhs)?);
                let n = usize::from(*bytes);
                let mut r = [0u8; 64];
                for h in (0..n).step_by(16) {
                    let part = |x: &[u8; 64]| -> [u8; 16] { x[h..h + 16].try_into().unwrap() };
                    r[h..h + 16].copy_from_slice(&vec_binop(*op, *lane, part(&a), part(&c)));
                }
                frame.set_vbytes(v, &r[..n]);
            }
            return Ok(());
        }
        Inst::InlineAsm { asm, args } => {
            if prog.ctfe {
                return Err(C5Error::Runtime(
                    "CTFE: inline assembly is not permitted".to_string(),
                ));
            }
            if prog.aarch64 {
                asm_a64::run(mem, frame, asm, args, v)?;
            } else {
                run_inline_asm(mem, frame, asm, args, v)?;
            }
            return Ok(());
        }
        Inst::LifetimeEnd(_) => {
            // A lifetime marker names no storage the interpreter
            // reclaims: the frame cell stays until the call returns.
            return Ok(());
        }
        Inst::AsmOut { .. } => return Ok(()),
        Inst::AllocaInit(_) => {
            // No-op for v0 == AllocaInit(0); the SSA-VM does not
            // expose alloca yet -- callers requesting a real
            // arena get the "not implemented" path below.
            return Ok(());
        }
        Inst::ParamRef { idx, kind } if kind.is_sve() => {
            let bytes = frame.sve_args.get(*idx as usize).cloned().flatten();
            let bytes = bytes.ok_or_else(|| {
                C5Error::Runtime(format!("vm_ssa: ParamRef({idx}): no SVE argument"))
            })?;
            frame.sregs.insert(v, bytes);
            return Ok(());
        }
        Inst::RetPart { kind, .. } if kind.is_sve() => {
            frame.sregs.insert(v, core::mem::take(&mut mem.sve_ret));
            return Ok(());
        }
        Inst::ParamRef { idx, kind } => {
            // The i-th declared parameter sits at c5 cdecl slot
            // i+2 (run_func wrote each `args[i]` to
            // `stack_base + (locals + i) * 8`). Read the 8-byte
            // value back so the SSA-VM sees the same i64 the
            // call site passed. A `float` parameter's cell holds
            // the f32 bit pattern (see `collect_call_args`); the
            // F32 read widens it back to the f64-pattern register
            // convention.
            let off = (*idx as i64) + 2;
            let addr = frame.slot_addr(off).ok_or_else(|| {
                C5Error::Runtime(format!("vm_ssa: ParamRef({idx}): slot {off} out of range"))
            })?;
            let read_kind = if matches!(kind, LoadKind::F32) {
                LoadKind::F32
            } else {
                LoadKind::I64
            };
            let raw = load_from_memory(mem, addr, read_kind)?;
            // Mirror the native entry lowering: a narrow signed kind
            // sign-extends from its width (C99 6.5.2.2p4 / 6.3.1.3), so
            // a caller that passed the value unextended still yields
            // the canonical parameter value.
            frame.regs[v as usize] = match kind {
                LoadKind::I8 => raw as i8 as i64,
                LoadKind::I16 => raw as i16 as i64,
                LoadKind::I32 => raw as i32 as i64,
                _ => raw,
            };
            return Ok(());
        }
        // The interpreter has no segment base to model an x86 named
        // address space; a direct segment access reports unimplemented
        // rather than reading the generic address space.
        Inst::SegLoad { .. } => "SegLoad",
        Inst::SegStore { .. } => "SegStore",
        // Emitted by the `-O` pipeline, which the interpreter's SSA skips.
        Inst::ParamPart { .. } => "ParamPart",
        Inst::RetPart { .. } => "RetPart",
        Inst::AggParts { .. } => "AggParts",
        Inst::Phi { .. } => return Ok(()),
    };
    Err(C5Error::Runtime(format!("vm_ssa: {name} not implemented",)))
}

/// The stdio block: a record per standard stream, as far apart as msvcrt's
/// `__iob_func()` array steps on Windows, then the `FILE *` object
/// each stream's data symbol names, then the `errno` cell, then the object a
/// library function returning a `long double` wider than `double` fills.
const STDIO_FILE_BYTES: usize = 48;
const STDIO_SLOTS: usize = 3 * STDIO_FILE_BYTES;
const STDIO_ERRNO: usize = STDIO_SLOTS + 3 * 8;
const STDIO_RETURN: usize = STDIO_ERRNO + 8;
const STDIO_BYTES: usize = STDIO_RETURN + 16;

/// Append a stdio block to the data image `data`; its offset.
pub(super) fn reserve_stdio(data: &mut Vec<u8>) -> usize {
    let at = data.len().next_multiple_of(16);
    data.resize(at + STDIO_BYTES, 0);
    at
}

/// The `FILE *` object of the standard stream a data symbol names, in the
/// stdio block at `stdio`: the cell `dlsym` gives for the name as well.
pub(super) fn std_stream_object(stdio: usize, sym: &str) -> Option<usize> {
    std_stream_index(sym).map(|i| stdio + STDIO_SLOTS + i * 8)
}
/// `ENOMEM` as the bundled `<errno.h>` numbers it on every target.
const ENOMEM: i32 = 12;

fn std_stream_index(sym: &str) -> Option<usize> {
    match sym {
        "stdin" | "__stdinp" => Some(0),
        "stdout" | "__stdoutp" => Some(1),
        "stderr" | "__stderrp" => Some(2),
        _ => None,
    }
}

/// The descriptor of the stream that standard stream `i` names.
/// The descriptor of the open stream argument `idx` of `name` names.
fn stream_fd(name: &str, args: &[i64], idx: usize, mem: &Memory) -> Result<i64, C5Error> {
    let stream = args.get(idx).copied().unwrap_or(0);
    match mem.streams.get(&host_index(stream)) {
        Some(s) => Ok(s.fd),
        None => Err(C5Error::Runtime(format!(
            "vm_ssa: {name}: 0x{stream:x} is not an open stream"
        ))),
    }
}

fn cstring_arg(name: &str, args: &[i64], idx: usize, mem: &Memory) -> Result<Vec<u8>, C5Error> {
    match args.get(idx).copied() {
        Some(addr) if addr >= 0 => read_cstring_bytes(mem, host_index(addr)),
        _ => Err(C5Error::Runtime(format!(
            "vm_ssa: {name}: bad string argument"
        ))),
    }
}

/// Read the NUL-terminated C string at `addr` as raw bytes. A C string
/// is an arbitrary byte sequence; the caller decides how to interpret
/// bytes >= 0x80 rather than forcing a Latin-1 -> UTF-8 round-trip.
fn read_cstring_bytes(mem: &Memory, addr: usize) -> Result<Vec<u8>, C5Error> {
    mem.c_string(addr)
}

/// Read a C string for a Rust `&str` consumer (path names, env keys).
/// Bytes >= 0x80 that are not valid UTF-8 become U+FFFD, giving defined
/// behavior rather than the prior plausible-but-wrong Latin-1 mapping.
fn read_cstring(mem: &Memory, addr: usize) -> Result<alloc::string::String, C5Error> {
    let bytes = read_cstring_bytes(mem, addr)?;
    Ok(alloc::string::String::from_utf8_lossy(&bytes).into_owned())
}

/// The variable arguments of a formatting function: the call's own values,
/// or the eightbyte slots a `va_list` cursor points at, where a `long
/// double` wider than `double` occupies two holding its image.
enum Varargs<'a> {
    Values(&'a [i64], usize),
    List(usize),
}

impl<'a> Varargs<'a> {
    fn values(args: &'a [i64]) -> Self {
        Varargs::Values(args, 0)
    }

    /// On Linux, `ap` points to the decayed System V AMD64 array or the
    /// AAPCS64 record copy. Both store the interpreter's cursor in the
    /// first eightbyte. Elsewhere `ap` is the cursor.
    fn list(mem: &Memory, ap: i64) -> Result<Self, C5Error> {
        let cursor = if mem.target.is_windows()
            || mem.target == crate::badc_codegen::target::Target::MacOSAarch64
            || mem.target.is_wasm()
        {
            ap
        } else {
            load_from_memory(mem, host_index(ap), LoadKind::I64)?
        };
        Ok(Varargs::List(host_index(cursor)))
    }

    fn next(&mut self, mem: &Memory) -> Result<i64, C5Error> {
        match self {
            Varargs::Values(args, i) => {
                let v = args.get(*i).copied().ok_or_else(|| {
                    C5Error::Runtime(format!(
                        "vm_ssa: the format wants argument #{} but only {} were passed",
                        *i + 1,
                        args.len(),
                    ))
                })?;
                *i += 1;
                Ok(v)
            }
            Varargs::List(at) => {
                let v = load_from_memory(mem, *at, LoadKind::I64)?;
                *at += 8;
                Ok(v)
            }
        }
    }

    /// A floating argument: binary64 bits, or under `L` where `long double`
    /// is wider, the address of its image.
    fn next_float(&mut self, mem: &Memory, long_double: bool) -> Result<i64, C5Error> {
        let wide = long_double
            && mem.target.long_double() != crate::badc_codegen::target::LongDoubleKind::F64;
        match self {
            Varargs::List(at) if wide => {
                *at += 16;
                Ok(*at as i64 - 16)
            }
            _ => self.next(mem),
        }
    }
}

/// The target's C library, for the choices C99 leaves open. For `%a`
/// (7.19.6.1p8), each variant's note.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Libc {
    /// Subnormals as `0x0.` at the minimum exponent, trailing zeros
    /// dropped, a halfway tail rounded to even.
    Glibc,
    /// Subnormals normalized; a dropped tail rounds only when its first
    /// digit is nonzero: to nearest when that digit is above 8, or is 8
    /// followed by an odd digit.
    Apple,
    /// As glibc, but without a precision every fraction digit is written.
    Ucrt,
}

impl Libc {
    fn of(target: crate::badc_codegen::target::Target) -> Self {
        use crate::badc_codegen::target::Target;
        match target {
            Target::ElfX64(_)
            | Target::ElfAarch64(_)
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi => Libc::Glibc,
            Target::MacOSAarch64 => Libc::Apple,
            Target::PeX64(_) | Target::PeAarch64(_) => Libc::Ucrt,
        }
    }

    /// Whether dropping the low `shift` bits `rem` of a digit string ending
    /// in `kept`, of a value of sign `neg`, steps it away from zero in
    /// direction `r`.
    fn rounds_up(self, r: Round, neg: bool, kept: u128, rem: u128, shift: u32) -> bool {
        let d1 = rem >> (shift - 4);
        let dropped = if self == Libc::Apple {
            d1 != 0
        } else {
            rem != 0
        };
        match r {
            Round::Up => !neg && dropped,
            Round::Down => neg && dropped,
            Round::Zero => false,
            Round::Nearest if self == Libc::Apple => {
                let d2 = if shift >= 8 {
                    (rem >> (shift - 8)) & 0xf
                } else {
                    0
                };
                d1 > 8 || (d1 == 8 && d2 & 1 == 1)
            }
            Round::Nearest => {
                let half = 1u128 << (shift - 1);
                rem > half || (rem == half && kept & 1 == 1)
            }
        }
    }
}

/// Parse `(dst/buf, src/buf, n)` argument triples used by
/// memcpy / memcmp. Validates the size argument and converts
/// pointer args to `usize`.
fn libc_three_arg(name: &str, args: &[i64]) -> Result<(usize, usize, usize), C5Error> {
    if args.len() < 3 {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: {name} expects 3 args, got {}",
            args.len(),
        )));
    }
    let a = args[0];
    let b = args[1];
    let n = libc_size(name, Some(args[2]))?;
    if a < 0 || b < 0 {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: {name}: negative pointer arg",
        )));
    }
    Ok((host_index(a), host_index(b), n))
}

/// Validate a libc size argument. Negative sizes turn into
/// `~2^63` after an `as usize` cast and silently allocate /
/// loop on the host; reject them up front with a diagnostic
/// that names the offending shim.
fn libc_size(name: &str, raw: Option<i64>) -> Result<usize, C5Error> {
    let n = raw.ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing size arg")))?;
    if n < 0 {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: {name}: negative size {n}",
        )));
    }
    Ok(host_index(n))
}

/// The format value `v` of `frame`'s function rounds to.
fn format_of(frame: &Frame<'_>, v: ValueId) -> Format {
    if matches!(frame.func.f32_values.get(v as usize), Some(true)) {
        BINARY32
    } else {
        BINARY64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Compiler;

    #[test]
    fn printf_string_preserves_high_bytes() {
        // 0xC3 0xA9 (the UTF-8 encoding of U+00E9) must reach stdout as
        // those two raw bytes, not the 4-byte Latin-1 -> UTF-8 re-encoding
        // the old path produced.
        let mut mem = Memory::with_stdio(
            b"\0\xC3\xA9\x00",
            crate::badc_codegen::target::Target::LinuxX64,
        );
        let out = format_printf(b"%s", Varargs::values(&[1]), &mut mem)
            .expect("format")
            .expect("fits");
        assert_eq!(out, alloc::vec![0xC3u8, 0xA9]);
    }

    #[test]
    fn printf_char_preserves_high_byte() {
        let mut mem = Memory::with_stdio(b"\x00", crate::badc_codegen::target::Target::LinuxX64);
        let out = format_printf(b"%c", Varargs::values(&[0x80]), &mut mem)
            .expect("format")
            .expect("fits");
        assert_eq!(out, alloc::vec![0x80u8]);
    }

    /// A width or precision past `INT_MAX`, written or taken from `*`, leaves
    /// a count `printf` cannot return (C17 7.21.6.1p14); a run of digits past
    /// `usize` reads as one, not as an arithmetic overflow.
    #[test]
    fn a_printf_field_past_int_max_has_no_output() {
        let mut mem = Memory::with_stdio(b"\0\0", crate::badc_codegen::target::Target::LinuxX64);
        let mut run = |fmt: &[u8], args: &[i64]| {
            format_printf(fmt, Varargs::values(args), &mut mem).expect("format")
        };
        assert_eq!(run(b"%99999999999999999999999d", &[1]), None);
        assert_eq!(run(b"%2147483648d", &[1]), None);
        assert_eq!(run(b"%.2147483648d", &[1]), None);
        assert_eq!(run(b"%*d", &[i64::from(i32::MIN), 1]), None);
        assert_eq!(run(b"%.2147483647s", &[1]), Some(alloc::vec![]));
        assert_eq!(run(b"%5d", &[1]), Some(b"    1".to_vec()));
    }

    fn fmt1(fmt: &[u8], args: &[i64]) -> alloc::string::String {
        let mut mem = Memory::with_stdio(
            b"\0abcdef\x00",
            crate::badc_codegen::target::Target::LinuxX64,
        );
        let out = format_printf(fmt, Varargs::values(args), &mut mem)
            .expect("format")
            .expect("fits");
        alloc::string::String::from_utf8(out).expect("utf8")
    }

    #[test]
    fn printf_width_precision_flags() {
        // C99 7.19.6.1p5-p6: field width, precision, and the
        // -, +, 0, # flags across the integer conversions.
        assert_eq!(fmt1(b"%5d", &[42]), "   42");
        assert_eq!(fmt1(b"%-5d|", &[42]), "42   |");
        assert_eq!(fmt1(b"%05d", &[-42]), "-0042");
        assert_eq!(fmt1(b"%+d %+d", &[7, -7]), "+7 -7");
        assert_eq!(fmt1(b"% d", &[7]), " 7");
        assert_eq!(fmt1(b"%.5d", &[42]), "00042");
        assert_eq!(fmt1(b"%8.5d", &[42]), "   00042");
        assert_eq!(fmt1(b"%.0d", &[0]), "");
        assert_eq!(fmt1(b"%#x %#o", &[255, 8]), "0xff 010");
        assert_eq!(fmt1(b"%08x", &[0xbeef]), "0000beef");
        assert_eq!(fmt1(b"%*d", &[5, 42]), "   42");
        assert_eq!(fmt1(b"%-*d|", &[5, 42]), "42   |");
        assert_eq!(fmt1(b"%.*d", &[4, 42]), "0042");
        assert_eq!(fmt1(b"%10.3s|", &[1]), "       abc|");
        assert_eq!(fmt1(b"%-6.2s|", &[1]), "ab    |");
        assert_eq!(fmt1(b"%3c|", &[b'z' as i64]), "  z|");
    }

    #[test]
    fn printf_length_modifiers() {
        // C99 7.19.6.1p7: hh / h narrow, l / ll / z / j keep the
        // full 64-bit value; the default int case truncates to 32.
        assert_eq!(fmt1(b"%ld", &[0x1_0000_0001]), "4294967297");
        assert_eq!(fmt1(b"%lld", &[-1]), "-1");
        assert_eq!(fmt1(b"%d", &[0x1_0000_0001]), "1");
        assert_eq!(fmt1(b"%hhd", &[0x1ff]), "-1");
        assert_eq!(fmt1(b"%hu", &[0x1_0005]), "5");
        assert_eq!(fmt1(b"%zu", &[u64::MAX as i64]), "18446744073709551615");
        assert_eq!(fmt1(b"%lx", &[-1]), "ffffffffffffffff");
    }

    #[test]
    fn printf_float_conversions() {
        let b = |v: f64| v.to_bits() as i64;
        assert_eq!(fmt1(b"%f", &[b(3.5)]), "3.500000");
        assert_eq!(fmt1(b"%.2f", &[b(6.54321)]), "6.54");
        assert_eq!(fmt1(b"%8.3f", &[b(-6.54321)]), "  -6.543");
        assert_eq!(fmt1(b"%08.3f", &[b(-6.54321)]), "-006.543");
        assert_eq!(fmt1(b"%e", &[b(65432.1875)]), "6.543219e+04");
        assert_eq!(fmt1(b"%.2E", &[b(0.00123)]), "1.23E-03");
        assert_eq!(fmt1(b"%g", &[b(0.0001)]), "0.0001");
        assert_eq!(fmt1(b"%g", &[b(0.00001)]), "1e-05");
        assert_eq!(fmt1(b"%g", &[b(100.0)]), "100");
        assert_eq!(fmt1(b"%.3g", &[b(1234.5)]), "1.23e+03");
        assert_eq!(fmt1(b"%f", &[b(f64::NAN)]), "nan");
        assert_eq!(fmt1(b"%F", &[b(f64::INFINITY)]), "INF");
        assert_eq!(
            fmt1(b"%06f|%-6e|", &[b(f64::INFINITY), b(f64::NAN)]),
            "   inf|nan   |"
        );
    }

    fn fmt_on(
        target: crate::badc_codegen::target::Target,
        data: &[u8],
        fmt: &[u8],
        args: &[i64],
    ) -> String {
        let mut mem = Memory::with_stdio(data, target);
        let out = format_printf(fmt, Varargs::values(args), &mut mem)
            .expect("format")
            .expect("fits");
        String::from_utf8(out).expect("utf8")
    }

    /// C99 7.19.6.1p8 "[-]nan" as each target's C library writes it: glibc
    /// the sign bit with `+` and space honored, Apple's libc neither sign nor
    /// flag, the UCRT the sign bit and `nan(ind)` / `nan(snan)` for the x86
    /// default and a signaling NaN.
    #[test]
    fn printf_nan_follows_the_target_library() {
        use crate::badc_codegen::target::Target;
        let (pos, neg, ind) = (
            0x7FF8_0000_0000_0001_u64,
            0xFFF8_0000_0000_0001_u64,
            0xFFF8_u64 << 48,
        );
        let snan = 0x7FF0_0000_0000_0001_u64;
        let on = |t, f: &[u8], bits: u64| fmt_on(t, &[], f, &[bits as i64]);
        assert_eq!(on(Target::LinuxX64, b"%f|", neg), "-nan|");
        assert_eq!(on(Target::LinuxX64, b"%+F|", pos), "+NAN|");
        assert_eq!(on(Target::LinuxX64, b"% e|", pos), " nan|");
        assert_eq!(on(Target::MacOSAarch64, b"%f|", neg), "nan|");
        assert_eq!(on(Target::MacOSAarch64, b"%+f|", pos), "nan|");
        assert_eq!(on(Target::WindowsX64, b"%f|", ind), "-nan(ind)|");
        assert_eq!(on(Target::WindowsX64, b"%E|", ind), "-NAN(IND)|");
        assert_eq!(on(Target::WindowsX64, b"%g|", neg), "-nan|");
        assert_eq!(on(Target::WindowsX64, b"%+f|", snan), "+nan(snan)|");
    }

    #[test]
    fn printf_hex_float_follows_the_target_library() {
        // C99 7.19.6.1p8 `%a`: glibc and the UCRT write a subnormal as `0x0.`
        // and round a halfway tail to even; Apple's libc normalizes it.
        use crate::badc_codegen::target::Target;
        let on = |t, f: &[u8], v: f64| fmt_on(t, &[], f, &[v.to_bits() as i64]);
        assert_eq!(on(Target::LinuxX64, b"%a", 4.5), "0x1.2p+2");
        assert_eq!(on(Target::WindowsX64, b"%a", 4.5), "0x1.2000000000000p+2");
        assert_eq!(
            on(Target::LinuxX64, b"%a", 5e-324),
            "0x0.0000000000001p-1022"
        );
        assert_eq!(on(Target::MacOSAarch64, b"%a", 5e-324), "0x1p-1074");
        assert_eq!(on(Target::LinuxX64, b"%.0a", 1.5), "0x2p+0");
        assert_eq!(on(Target::MacOSAarch64, b"%.0a", 1.5), "0x1p+0");
        assert_eq!(on(Target::MacOSAarch64, b"%.0a", 1.50390625), "0x2p+0");
        assert_eq!(on(Target::LinuxX64, b"%#.0A", 1.0), "0X1.P+0");
        assert_eq!(on(Target::LinuxX64, b"%010a", -1.0), "-0x0001p+0");
        assert_eq!(on(Target::LinuxX64, b"%010a", f64::INFINITY), "       inf");
        assert_eq!(on(Target::LinuxX64, b"%.3a", 0.0), "0x0.000p+0");
    }

    #[test]
    fn printf_long_double_reads_the_target_image() {
        // An `L` argument on the Linux targets is the address of the 16-byte
        // image, here past the null pointer's guard; `%La` writes every digit
        // the format holds.
        use crate::badc_codegen::target::Target;
        let x87 = |frac: u64, se: u16| {
            let mut img = alloc::vec![0u8; 16];
            img.extend(frac.to_le_bytes());
            img.extend(se.to_le_bytes());
            img.resize(32, 0);
            img
        };
        let (frac, se) = crate::badc_codegen::softfp::f64_to_f80(4.5f64.to_bits());
        let f = b"%Lf %La %d";
        assert_eq!(
            fmt_on(Target::LinuxX64, &x87(frac, se), f, &[16, 16, 7]),
            "4.500000 0x9p-1 7"
        );
        let near_two = x87(u64::MAX, 0x3fff);
        assert_eq!(
            fmt_on(Target::LinuxX64, &near_two, b"%La %.0La", &[16, 16]),
            "0xf.fffffffffffffffp-3 0x1p+1"
        );
        let (lo, hi) = crate::badc_codegen::softfp::f64_to_f128((-0.25f64).to_bits());
        let mut img = alloc::vec![0u8; 16];
        img.extend(lo.to_le_bytes());
        img.extend(hi.to_le_bytes());
        assert_eq!(
            fmt_on(Target::LinuxAarch64, &img, f, &[16, 16, 7]),
            "-0.250000 -0x1p-2 7"
        );
    }

    #[test]
    fn printf_percent_n_stores_count() {
        // C99 7.19.6.1p8: %n stores the bytes written so far.
        let mut mem = Memory::with_stdio(&[0u8; 16], crate::badc_codegen::target::Target::LinuxX64);
        let out = format_printf(b"abc%nd", Varargs::values(&[8]), &mut mem)
            .expect("format")
            .expect("fits");
        assert_eq!(out, b"abcd".to_vec());
        assert_eq!(load_from_memory(&mem, 8, LoadKind::I32).unwrap(), 3);
    }

    /// A function of the bundled headers the interpreter runs by its local name it runs by the
    /// export a binding of it names too, as it dispatches a bound call by the export.
    #[cfg(feature = "headers")]
    #[test]
    fn the_exports_bound_to_supplied_functions_are_supplied() {
        use crate::badc_codegen::Target;
        let src = "#include <ctype.h>\n#include <dlfcn.h>\n#include <errno.h>\n#include <fenv.h>\n\
                   #include <locale.h>\n#include <math.h>\n#include <stdio.h>\n#include <stdlib.h>\n\
                   #include <string.h>\n#include <strings.h>\n#include <sys/stat.h>\n\
                   #include <time.h>\n#include <unistd.h>\n#ifdef _WIN32\n#include <io.h>\n#endif\n\
                   int main(void) { return 0; }\n";
        for target in [
            Target::LinuxX64,
            Target::LinuxAarch64,
            Target::MacOSAarch64,
            Target::WindowsX64,
            Target::WindowsAarch64,
        ] {
            let opts = crate::CompileOptions::default();
            let program =
                (Compiler::with_options(src.to_string(), target, opts).compile()).expect("compile");
            let format = target.binary_format();
            let missing: Vec<String> = (program.dylibs.iter().flat_map(|d| &d.bindings))
                .filter(|b| !b.is_data && interp_supplies(&b.local_name))
                .map(|b| (b, super::super::bound_name(b, format)))
                .filter(|(_, export)| !interp_supplies(export))
                .map(|(b, export)| format!("{} {export}", b.local_name))
                .collect();
            assert!(missing.is_empty(), "{target:?}: {missing:?}");
        }
    }

    fn ssa_main_of(src: &str) -> FunctionSsa {
        let program = Compiler::new(src.to_string())
            .compile()
            .expect("compile fixture");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            crate::badc_codegen::Target::MacOSAarch64,
            false,
            true,
        )
        .expect("ssa lift");
        // The first walker-produced function is the user's
        // first defined source function; without `with_prelude`
        // this is `main`.
        funcs.into_iter().next().expect("at least one function")
    }

    fn run_full_program(src: &str) -> i64 {
        let program = Compiler::new(src.to_string())
            .compile()
            .expect("compile fixture");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            crate::badc_codegen::Target::MacOSAarch64,
            false,
            true,
        )
        .expect("ssa lift");
        let binding_names: alloc::vec::Vec<alloc::string::String> = program
            .dylibs
            .iter()
            .flat_map(|d| d.bindings.iter().map(|b| b.local_name.clone()))
            .collect();
        let mut host = crate::badc_backend::host::StdHost::default();
        run_program(
            &funcs,
            &program.data,
            &binding_names,
            program.entry_pc,
            &mut host,
            crate::badc_codegen::Target::MacOSAarch64,
        )
        .expect("ssa run")
    }

    #[cfg(feature = "headers")]
    #[test]
    fn exit_terminates_with_status() {
        // C99 7.20.4.3: `exit(status)` ends the program with that
        // status; the interpreter reports it as the program result
        // instead of a runtime error.
        assert_eq!(
            run_full_program(
                "#include <stdlib.h>
                 int main(void) { exit(7); return 1; }",
            ),
            7,
        );
    }

    #[test]
    fn wasm_growth_obeys_the_byte_limit_and_keeps_guest_pages_out_of_malloc() {
        use crate::badc_codegen::target::Target;
        const PAGE: usize = 65536;
        for target in [Target::Wasm32, Target::Wasm64] {
            let mut data = alloc::vec![0; 32];
            let stdio = reserve_stdio(&mut data);
            let limit = 12 * PAGE + 1;
            let stack = LEAST_STACK_BYTES;
            let mut mem = Memory::try_new(&data, data.len(), stdio, target, limit as u64, stack)
                .expect("initial memory")
                .with_track_pointers(true);
            let old = mem.wasm_pages();
            assert_eq!(mem.bytes.len(), old * PAGE);
            assert!(old < 11);
            mem.claim_wasm_heap(mem.heap_base);
            assert_eq!(mem.wasm_grow(1), Some(old));
            let addr = old * PAGE;
            mem.write_ptr(addr, 17).unwrap();
            let block = mem.heap_alloc(16);
            assert!(block >= addr + PAGE);
            assert_eq!(mem.read_ptr(addr).unwrap(), 17);
            assert!(mem.free(addr).is_err());
            let remaining = 12 - mem.wasm_pages();
            assert_eq!(mem.wasm_grow(remaining as u64), Some(12 - remaining));
            assert_eq!(mem.wasm_grow(1), None);
            assert_eq!(mem.wasm_grow(u64::MAX), None);
            assert_eq!(mem.wasm_grow(0), Some(12));
            assert_eq!(mem.bytes.len(), 12 * PAGE);
            assert_eq!(mem.read_ptr(addr).unwrap(), 17);
        }
    }

    /// A freed block goes to the next allocation it fits, unless pointers
    /// are tracked, which keep it to report an access after the free.
    #[test]
    fn a_freed_block_is_reused_unless_pointers_are_tracked() {
        for tracked in [false, true] {
            let mut mem = Memory::with_stdio(&[], crate::badc_codegen::target::Target::LinuxX64)
                .with_track_pointers(tracked);
            let a = mem.heap_alloc(1000);
            mem.bytes[a] = 7;
            mem.release(mem.allocation_at(a).unwrap());
            let b = mem.heap_alloc(1000);
            assert_eq!((b == a, mem.bytes[b]), (!tracked, 0), "tracked: {tracked}");
        }
    }

    /// The heap's next block starts past the code window when it would
    /// reach into it, and where it was otherwise.
    #[test]
    fn the_heap_steps_over_the_code_window() {
        let (code, window) = (
            crate::badc_codegen::CODE_BASE,
            crate::badc_codegen::CODE_WINDOW,
        );
        assert_eq!(past_code_window(code - 32, 16), code - 32);
        assert_eq!(past_code_window(code - 32, 64), code + window);
        assert_eq!(past_code_window(code + 16, 16), code + window);
        assert_eq!(past_code_window(code + window, 16), code + window);
    }

    /// Repeated allocations that are freed take the same memory again, so a
    /// loop of them stays within the heap however long it runs.
    #[cfg(feature = "headers")]
    #[test]
    fn freed_allocations_keep_a_loop_within_the_heap() {
        assert_eq!(
            run_full_program(
                "#include <stdlib.h>
                 int main(void) {
                     for (int i = 0; i < 1000; i++) {
                         char *q = malloc(1 << 20);
                         if (!q) return 1;
                         q[0] = 1;
                         free(q);
                     }
                     return 0;
                 }",
            ),
            0,
        );
    }

    #[test]
    fn frame_allocation_is_bounded_by_the_stack_region() {
        // A frame past `heap_base` would zero live heap
        // allocations; exhaustion must be a hard error instead.
        let mut mem = Memory::with_stdio(&[], crate::badc_codegen::target::Target::LinuxX64);
        let heap = mem.heap_alloc(16);
        mem.bytes[heap] = 7;
        let stack_bytes = mem.heap_base - mem.stack_base;
        let err = mem.alloc_frame(stack_bytes + 8).expect_err("must overflow");
        match err {
            C5Error::Runtime(m) => assert!(m.contains("stack overflow"), "{m}"),
            other => panic!("expected Runtime, got {other:?}"),
        }
        assert_eq!(
            mem.bytes[heap], 7,
            "heap byte must survive the failed frame"
        );
    }

    #[test]
    fn deep_recursion_errors_instead_of_corrupting_the_heap() {
        // 1100 frames of 8 KiB and more are past the end of the stack
        // region, where the heap is.
        let program = Compiler::new(
            "int f(int n) { char buf[8192]; buf[0] = (char)n; \
             if (n == 0) return buf[0]; return f(n - 1); } \
             int main(void) { return f(1100); }"
                .to_string(),
        )
        .compile()
        .expect("compile fixture");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            crate::badc_codegen::Target::MacOSAarch64,
            false,
            true,
        )
        .expect("ssa lift");
        let mut host = crate::badc_backend::host::StdHost::default();
        let err = run_program(
            &funcs,
            &program.data,
            &[],
            program.entry_pc,
            &mut host,
            crate::badc_codegen::Target::MacOSAarch64,
        )
        .expect_err("recursion past the stack region must fail");
        match err {
            crate::C5Error::Runtime(m) => assert!(m.contains("stack overflow"), "{m}"),
            other => panic!("expected Runtime, got {other:?}"),
        }
    }

    fn expect_runtime_err(src: &str, needle: &str) {
        let program = Compiler::new(src.to_string())
            .compile()
            .expect("compile fixture");
        let err = crate::Vm::new(program).run().expect_err("run must fail");
        match err {
            crate::C5Error::Runtime(m) => assert!(m.contains(needle), "`{m}` lacks `{needle}`"),
            other => panic!("expected Runtime, got {other:?}"),
        }
    }

    #[cfg(feature = "headers")]
    #[test]
    fn stream_call_on_other_memory_is_diagnosed() {
        expect_runtime_err(
            "#include <stdio.h>\n\
             int main(void) { char b[48]; return fputs(\"x\", (FILE *)b); }",
            "is not an open stream",
        );
    }

    #[test]
    fn a_declared_function_the_interpreter_defines_runs_without_a_binding() {
        // No header binds `printf` or `puts` here, as on Windows, where the
        // C-library sources define the printf family; the interpreter's own
        // definitions serve the calls.
        let src = "int printf(const char *, ...);\nint puts(const char *);\n\
                   int main(void) { return printf(\"%d\", 12) + puts(\"\") - 2; }\n";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        assert_eq!(crate::Vm::new(program).run().expect("run"), 0);
    }

    /// kernel32's console output: a standard handle takes the bytes and
    /// reports their count, another handle fails.
    #[test]
    fn write_file_writes_to_a_standard_handle() {
        let src = "void *GetStdHandle(unsigned);\n\
                   int WriteFile(void *, const void *, unsigned, unsigned *, void *);\n\
                   int main(void) {\n\
                       unsigned n = 9;\n\
                       int ok = WriteFile(GetStdHandle(-12), \"ab\", 2, &n, 0);\n\
                       int bad = WriteFile((void *)8, \"ab\", 2, 0, 0);\n\
                       return ok * 100 + (int)n * 10 + bad + (GetStdHandle(7) == (void *)-1);\n\
                   }\n";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        assert_eq!(crate::Vm::new(program).run().expect("run"), 121);
    }

    /// kernel32's comparison of UTF-16 text, and the path of the program with
    /// more and with less room than it needs.
    #[test]
    fn a_windows_program_compares_text_and_knows_its_path() {
        let src = "int CompareStringOrdinal(const unsigned short *, int, const unsigned short *, int, int);\n\
                   unsigned GetModuleFileNameW(void *, unsigned short *, unsigned);\n\
                   unsigned GetLastError(void);\n\
                   int main(void) {\n\
                       unsigned short a[] = {'P', 'a', 0xe9, 0}, b[] = {'p', 'A', 0xc9, 'x'}, to[8];\n\
                       if (CompareStringOrdinal(a, -1, b, 3, 1) != 2) return 1;\n\
                       if (CompareStringOrdinal(a, 3, b, 3, 0) != 1) return 2;\n\
                       if (CompareStringOrdinal(b, 4, a, -1, 1) != 3) return 3;\n\
                       if (GetModuleFileNameW(0, to, 8) != 6 || to[5] != 'c' || to[6]) return 4;\n\
                       if (GetLastError() != 0) return 5;\n\
                       if (GetModuleFileNameW(0, to, 3) != 3 || to[1] != 'r' || to[2]) return 6;\n\
                       if (GetLastError() != 122) return 7;\n\
                       return GetModuleFileNameW(a, to, 8) != 0;\n\
                   }\n";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let vm = crate::Vm::new(program).with_args(["prog.c"].map(String::from));
        assert_eq!(vm.run().expect("run"), 0);
    }

    #[cfg(feature = "headers")]
    #[test]
    fn a_read_only_host_reports_filesystem_errors_without_stopping_the_vm() {
        let src = r#"
            #include <errno.h>
            #include <stdio.h>
            #include <sys/stat.h>
            #include <unistd.h>
            int main(void) {
                if (mkdir("dir", 0700) != -1 || errno != EROFS) return 1;
                errno = 0;
                if (rename("dir", "new") != -1 || errno != EROFS) return 2;
                errno = 0;
                if (remove("file") != -1 || errno != EROFS) return 3;
                errno = 0;
                if (rmdir("dir") != -1 || errno != EROFS) return 4;
                return 0;
            }"#;
        let program = Compiler::with_target(
            src.to_string(),
            crate::badc_codegen::target::Target::LinuxX64,
        )
        .compile()
        .expect("compile");
        assert_eq!(
            crate::Vm::with_host(program, NullHost).run().expect("run"),
            0
        );
    }

    #[test]
    fn every_function_the_interpreter_supplies_has_a_definition() {
        let mut mem = Memory::with_stdio(&[0u8; 64], crate::badc_codegen::target::Target::LinuxX64);
        let names = [
            "exit",
            "abort",
            "memcpy",
            "memmove",
            "memset",
            "memcmp",
            "write",
            "_write",
            "read",
            "_read",
            "pread",
            "pwrite",
            "lseek",
            "lseek64",
            "_lseek",
            "_lseeki64",
            "copy_file_range",
            "close",
            "printf",
            "__iob_func",
            "__acrt_iob_func",
            "errno_location",
            "fprintf",
            "fileno",
            "_fileno",
            "getenv",
            "setenv",
            "_putenv_s",
            "dlopen",
            "dlsym",
            "dlclose",
            "dlerror",
        ];
        let libraries = (strtox::NAMES.iter())
            .chain(string::NAMES)
            .chain(printf::NAMES)
            .chain(scan::NAMES)
            .chain(locale::NAMES)
            .chain(heap::NAMES)
            .chain(stream::NAMES)
            .chain(fd::NAMES)
            .chain(stat::NAMES)
            .chain(system::NAMES)
            .chain(win32::NAMES)
            .chain(win32_process::NAMES);
        for name in names.into_iter().chain(libraries.copied()) {
            assert!(interp_supplies(name), "{name}");
            if let Err(C5Error::Runtime(m)) =
                dispatch_callext(name, &[0; 4], &mut mem, &mut NullHost)
            {
                assert!(!m.contains("is not implemented"), "{name}: {m}");
            }
        }
        assert!(sort::NAMES.iter().all(|name| interp_supplies(name)));
        assert!(!interp_supplies("system"));
    }

    #[test]
    fn undefined_extern_call_is_undefined_reference() {
        // A declared-but-undefined callee must not dispatch to the
        // function whose ent_pc collides with the placeholder.
        expect_runtime_err(
            "int bar(int); int helper(int x) { return x + 1; } \
             int main(void) { return bar(41); }",
            "undefined reference to `bar`",
        );
    }

    #[test]
    fn undefined_variadic_extern_call_is_undefined_reference() {
        // main sits at ent_pc 0 here; the pre-fix sentinel made
        // this call recurse into main until the host stack overflowed.
        expect_runtime_err(
            "int ghost(int, ...); int main(void) { return ghost(1, 2); }",
            "undefined reference to `ghost`",
        );
    }

    #[test]
    fn undefined_extern_object_is_undefined_reference() {
        // C99 6.9.2: `extern int x;` defines no storage; reading it
        // with no defining TU is a link error, not a zero read.
        expect_runtime_err(
            "extern int missing_obj; int main(void) { return missing_obj + 7; }",
            "undefined reference to `missing_obj`",
        );
    }

    #[test]
    fn a_static_initializer_naming_an_undefined_object_is_undefined_reference() {
        expect_runtime_err(
            "extern int nowhere; int *p = &nowhere; int main(void) { return p != 0; }",
            "undefined reference to `nowhere`",
        );
    }

    #[test]
    fn an_undefined_weak_name_is_the_null_address() {
        // The address of a weak function or object nothing defines is 0
        // in code and in a static initializer, as a link resolves it; the
        // call the address guards is not made.
        let src = "extern int wv __attribute__((weak));\n\
                   extern int wf(void) __attribute__((weak));\n\
                   extern long pv;\n#pragma weak pv\n\
                   int *pw = &wv;\nint (*fw)(void) = wf;\nlong *pp = &pv + 1;\n\
                   int main(void) {\n\
                     if (&wv || wf || &pv || pw || fw || pp != (long *)0 + 1) return 1;\n\
                     return wf ? wf() : 0;\n\
                   }\n";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        assert_eq!(crate::Vm::new(program).run().expect("run"), 0);
    }

    #[test]
    fn undefined_extern_fn_pointer_is_undefined_reference() {
        expect_runtime_err(
            "int bar(int); int main(void) { int (*fp)(int) = bar; return fp(1); }",
            "undefined reference to `bar`",
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn bound_data_global_is_diagnosed_under_interp() {
        // `environ` binds to host data; the interpreter's memory
        // model cannot reach the host cell, so the reference is a
        // clean diagnostic rather than a phantom NULL read. Pinned
        // to the macOS target: the Windows headers route `environ`
        // per-arch and Linux defines it in the runtime, so the
        // host-target shape varies.
        let program = Compiler::with_options(
            "#include <unistd.h>\nint main(void) { return environ != 0; }".to_string(),
            crate::Target::MacOSAarch64,
            crate::CompileOptions::default(),
        )
        .compile()
        .expect("compile fixture");
        let err = crate::Vm::new(program).run().expect_err("run must fail");
        match err {
            crate::C5Error::Runtime(m) => {
                assert!(m.contains("bound to host data"), "{m}")
            }
            other => panic!("expected Runtime, got {other:?}"),
        }
    }

    #[test]
    fn return_constant() {
        // C99 5.1.2.2.3: `int main(void) { return 42; }` -- the
        // walker produces `AllocaInit(0); Imm(42); Return(v_imm)`
        // and the SSA-VM runs that to completion.
        let func = ssa_main_of("int main(void) { return 42; }");
        assert_eq!(run_ssa(&func).expect("ssa run"), 42);
    }

    #[test]
    fn locals_round_trip() {
        // `int a = 3 * 4 + 2;` -- walker constant-folds the rhs
        // to `Imm(14)`, then `LocalAddr(-1); Store(*); LoadLocal(-1)`
        // round-trips the value through the slot array.
        let func = ssa_main_of("int main(void) { int a = 3 * 4 + 2; return a; }");
        assert_eq!(run_ssa(&func).expect("ssa run"), 14);
    }

    #[test]
    fn if_branch_taken() {
        // Multi-block control flow: the conditional splits the
        // function into three blocks; the `Bz` terminator
        // dispatches to the then arm for non-zero cond.
        let func = ssa_main_of("int main(void) { if (1) return 7; return 9; }");
        assert_eq!(run_ssa(&func).expect("ssa run"), 7);
    }

    #[test]
    fn if_branch_fallthrough() {
        let func = ssa_main_of("int main(void) { if (0) return 7; return 9; }");
        assert_eq!(run_ssa(&func).expect("ssa run"), 9);
    }

    #[test]
    fn call_passes_args_and_returns() {
        // Multi-function dispatch: `main` calls `add` with two
        // arguments and returns the result. Exercises
        // `Inst::Call` + `Program::lookup` + frame nesting.
        assert_eq!(
            run_full_program(
                "int add(int a, int b) { return a + b; }
                 int main(void) { return add(7, 35); }",
            ),
            42,
        );
    }

    #[test]
    fn recursive_factorial() {
        // Recursion exercises the same `Inst::Call` path back
        // into the caller and verifies the Rust stack survives
        // a typical recursion depth (5! -> depth 6).
        assert_eq!(
            run_full_program(
                "int fact(int n) { if (n < 2) return 1; return n * fact(n - 1); }
                 int main(void) { return fact(5); }",
            ),
            120,
        );
    }

    #[test]
    fn call_indirect_through_fn_pointer() {
        // C99 6.5.2.2: a call through a function-pointer value
        // delivers the args and returns the callee's result.
        // `ImmCode` writes the encoded `ent_pc` into the register;
        // `CallIndirect` decodes and dispatches via `Program::lookup`.
        assert_eq!(
            run_full_program(
                "int double_it(int x) { return x * 2; }
                 int main(void) {
                     int (*fp)(int) = double_it;
                     return fp(21);
                 }",
            ),
            42,
        );
    }

    #[test]
    fn alloca_bumps_stack_and_returns_writable_pointer() {
        // C99 doesn't standardize `alloca`, but the c5 compiler
        // emits `Intrinsic { kind: Alloca, args: [size] }` for
        // any identifier the preprocessor tagged via
        // `#pragma intrinsic("...")`. <alloca.h> registers
        // `alloca`. The SSA-VM bumps the per-frame stack region
        // and returns a real byte address.
        assert_eq!(
            run_full_program(
                "#pragma intrinsic(\"alloca\")
                 int *alloca(int);
                 int main(void) {
                     int *p = alloca(16);
                     p[0] = 17;
                     p[1] = 25;
                     return p[0] + p[1];
                 }",
            ),
            42,
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn getenv_round_trips_through_heap() {
        // POSIX `getenv`: the SSA-VM copies the host's value into
        // its heap so the returned pointer outlives further allocs.
        // Set the var via the host adapter so the test is hermetic.
        let src = "#include <stdlib.h>
                   int main(void) {
                       char *p = getenv(\"BADC_SSA_TEST\");
                       if (p == 0) return -1;
                       return (int)p[0];
                   }";
        let program = Compiler::new(src.to_string())
            .compile()
            .expect("compile fixture");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            crate::badc_codegen::Target::MacOSAarch64,
            false,
            true,
        )
        .expect("ssa lift");
        let binding_names: alloc::vec::Vec<alloc::string::String> = program
            .dylibs
            .iter()
            .flat_map(|d| d.bindings.iter().map(|b| b.local_name.clone()))
            .collect();
        let mut host = crate::badc_backend::host::StdHost::default();
        host.setenv(
            "BADC_SSA_TEST",
            "Z",
            crate::badc_backend::host::Overwrite::Force,
        );
        let rc = run_program(
            &funcs,
            &program.data,
            &binding_names,
            program.entry_pc,
            &mut host,
            crate::badc_codegen::Target::MacOSAarch64,
        )
        .expect("ssa run");
        assert_eq!(rc, 'Z' as i64);
    }

    #[cfg(feature = "headers")]
    #[test]
    fn malloc_then_round_trip() {
        // C99 7.20.3.3 + 7.21.2.1: `malloc(16)` returns a real
        // writable pointer; we write two ints and assert the
        // sum matches.
        assert_eq!(
            run_full_program(
                "#include <stdlib.h>
                 int main(void) {
                     int *p = malloc(16);
                     if (p == 0) return 1;
                     p[0] = 17;
                     p[1] = 25;
                     int sum = p[0] + p[1];
                     free(p);
                     return sum;
                 }",
            ),
            42,
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn memcpy_memset_memcmp_round_trip() {
        // Exercises the three pure-memory libc shims through
        // `Inst::CallExt`. <string.h> registers the bindings;
        // the test memset's 8 bytes to 0xaa, memcpy's them into
        // a second buffer, and asserts memcmp returns 0.
        assert_eq!(
            run_full_program(
                "#include <string.h>
                 int main(void) {
                     char a[8];
                     char b[8];
                     memset(a, 0xaa, 8);
                     memcpy(b, a, 8);
                     return memcmp(a, b, 8);
                 }",
            ),
            0,
        );
    }

    #[cfg(feature = "headers")]
    #[test]
    fn callext_unimplemented_returns_runtime_error() {
        // A library call the interpreter has no definition of stops the
        // program with a runtime error naming it.
        use crate::Compiler;
        let program = Compiler::new(
            "#include <stdlib.h>\nint main(void) { return system(\"true\"); }".to_string(),
        )
        .compile()
        .expect("compile fixture");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            crate::badc_codegen::Target::MacOSAarch64,
            false,
            true,
        )
        .expect("ssa lift");
        let binding_names: alloc::vec::Vec<alloc::string::String> = program
            .dylibs
            .iter()
            .flat_map(|d| d.bindings.iter().map(|b| b.local_name.clone()))
            .collect();
        let mut host = crate::badc_backend::host::StdHost::default();
        let err = run_program(
            &funcs,
            &program.data,
            &binding_names,
            program.entry_pc,
            &mut host,
            crate::badc_codegen::Target::MacOSAarch64,
        )
        .expect_err("system should land in the unimplemented arm");
        match err {
            crate::C5Error::Runtime(msg) => {
                assert!(
                    msg.contains("library call `system` is not implemented"),
                    "expected system in the error, got: {msg}",
                );
            }
            other => panic!("expected Runtime, got {other:?}"),
        }
    }

    #[test]
    fn mcpy_struct_assignment() {
        // C99 6.5.16.1: `s = t` for a struct value copies
        // `sizeof(struct)` bytes through `Inst::Mcpy`. The
        // SSA-VM dispatches Mcpy through `Memory::copy_within`
        // on real byte addresses.
        assert_eq!(
            run_full_program(
                "struct P { int x; int y; };
                 int main(void) {
                     struct P a;
                     struct P b;
                     a.x = 11;
                     a.y = 31;
                     b = a;
                     return b.x + b.y;
                 }",
            ),
            42,
        );
    }

    #[test]
    fn data_segment_string_literal_byte() {
        // `"X"[0]` exercises `Inst::ImmData(off)` + `Inst::Load`
        // through the data-segment tag path. The walker emits
        // `StrLit -> ImmData(<offset>); LoadIndexed{base, idx, scale=1, kind=I8}`,
        // but the index-fold path collapses to
        // `BinopI(Add, ImmData, 0); Load { kind: I8 }` -- the
        // identity fold then drops the `Add 0`, so the Load
        // reads byte 0 of the data segment.
        assert_eq!(
            run_full_program("int main(void) { return \"X\"[0]; }"),
            'X' as i64,
        );
    }

    #[test]
    fn loops_over_locals() {
        // A short loop exercises the back-edge, the Bz / Jmp
        // terminator dispatch, and StoreLocal / LoadLocal
        // round trips. Builds the constant `10` by summing
        // 0+1+2+3+4 (5 iterations).
        let func = ssa_main_of(
            "int main(void) {
                int sum = 0;
                int i = 0;
                while (i < 5) {
                    sum = sum + i;
                    i = i + 1;
                }
                return sum;
            }",
        );
        assert_eq!(run_ssa(&func).expect("ssa run"), 10);
    }
}
