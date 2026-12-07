//! Interactive source-level debugger over the SSA VM interpreter.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::link;
use super::ssa::{self, CallLink, Flow, Frame, LibraryCall, Memory, Program as SsaProgram};
use super::{host_index, host_index_u64};
use crate::c5::codegen::{LongDoubleKind, Target};
use crate::c5::compiler::{EnumDef, StructDef, StructField, SveElem, SveType, types};
use crate::c5::error::C5Error;
use crate::c5::host::Host;
use crate::c5::ir::{CallOperands, FunctionSsa, Inst, InstSrc, Terminator, ValueId};
use crate::c5::program::Program;
use crate::c5::softfp;
use crate::c5::token::Ty;

const MAX_DISPLAY_ELEMS: usize = 64;
const MAX_DISPLAY_FIELDS: usize = 64;
const MAX_SUMMARY_ELEMS: usize = 6;
const MAX_SUMMARY_FIELDS: usize = 4;
const MAX_STRING_PREVIEW: usize = 64;
const MAX_INLINE_DEPTH: usize = 3;
const MAX_TOTAL_NODES: usize = 512;
const MAX_STACK_FRAMES: usize = 128;
const MAX_EXPAND_DIMS: usize = 16;

#[derive(Debug, Clone, Default)]
pub(super) struct VmDebugInfo {
    pub(super) source_files: Vec<String>,
    pub(super) units: Vec<DebugUnit>,
    pub(super) funcs: Vec<DebugFuncInfo>,
    pub(super) globals: Vec<DebugGlobal>,
}

#[derive(Debug, Clone)]
pub(super) struct DebugUnit {
    pub(super) structs: Vec<StructDef>,
    pub(super) enums: Vec<EnumDef>,
    /// The name and type of each typedef the unit's objects spell, by
    /// symbol index.
    pub(super) typedefs: BTreeMap<u32, (String, i64)>,
}

#[derive(Debug, Clone)]
pub(super) struct DebugFuncInfo {
    pub(super) unit_idx: usize,
    pub(super) is_user: bool,
    pub(super) locals: Vec<DebugLocal>,
}

#[derive(Debug, Clone)]
pub(super) struct DebugLocal {
    pub(super) name: String,
    pub(super) type_tag: i64,
    pub(super) fp_slot: i64,
    pub(super) is_parameter: bool,
    pub(super) decl_line: u32,
    pub(super) decl_file: u32,
    pub(super) scope_end_line: u32,
    pub(super) vla_slots: Option<(i64, i64)>,
    pub(super) vla_high: bool,
    pub(super) slot_offset: u32,
    pub(super) array_size: i64,
    pub(super) array_dims: Vec<i64>,
    pub(super) fn_ptr_indirection: i64,
    pub(super) typedef: Option<u32>,
}

#[derive(Debug, Clone)]
pub(super) struct DebugGlobal {
    pub(super) name: String,
    pub(super) unit_idx: usize,
    pub(super) addr: usize,
    pub(super) type_tag: i64,
    pub(super) array_size: i64,
    pub(super) array_dims: Vec<i64>,
    pub(super) fn_ptr_indirection: i64,
    pub(super) is_thread_local: bool,
    pub(super) owner_ent_pc: Option<u64>,
    pub(super) decl_file: u32,
    /// For a static local: its declaration line and the closing line of
    /// its block, 0 for function scope.
    pub(super) decl_line: u32,
    pub(super) scope_end_line: u32,
    pub(super) typedef: Option<u32>,
}

/// A parameter, local or static local of a frame, as a name lookup there
/// would find it.
enum Binding<'a> {
    Local(&'a DebugLocal),
    Static(&'a DebugGlobal),
}

impl Binding<'_> {
    fn name(&self) -> &str {
        match self {
            Binding::Local(l) => &l.name,
            Binding::Static(g) => &g.name,
        }
    }

    /// `(file, declaration line, block's closing line)`.
    fn scope(&self) -> (u32, u32, u32) {
        match self {
            Binding::Local(l) => (l.decl_file, l.decl_line, l.scope_end_line),
            Binding::Static(g) => (g.decl_file, g.decl_line, g.scope_end_line),
        }
    }

    /// Whether the binding's scope holds `at`: from its declaration to the
    /// end of its block. A location in another file, which the lines cannot
    /// place, counts as within.
    fn in_scope_at(&self, at: Option<(u32, u32)>) -> bool {
        let (file, decl, end) = self.scope();
        match at {
            Some((at_file, line)) if at_file == file => {
                (decl == 0 || decl <= line) && (end == 0 || line <= end)
            }
            _ => true,
        }
    }

    /// Whether this binding's scope is nested in `other`'s: it starts
    /// later, or at the same line in a block that closes sooner.
    fn inner_to(&self, other: &Binding<'_>) -> bool {
        let (_, decl, end) = self.scope();
        let (_, o_decl, o_end) = other.scope();
        let closes_sooner = end != 0 && (o_end == 0 || end < o_end);
        decl > o_decl || (decl == o_decl && closes_sooner)
    }
}

/// Source file and 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLoc {
    pub file: String,
    pub line: u32,
}

/// Why a debug execution paused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Entry,
    Breakpoint,
    Step,
    Pause,
}

/// Execution mode for [`VmDebugger::resume`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepMode {
    StartPaused,
    Continue,
    StepOver,
    StepInto,
    StepOut,
}

/// Result of running a debug slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebugStop {
    Paused {
        reason: StopReason,
        location: Option<SourceLoc>,
        steps: u64,
    },
    Yielded {
        steps: u64,
    },
    Exited {
        code: i64,
        steps: u64,
    },
    Faulted {
        error: String,
        location: Option<SourceLoc>,
        steps: u64,
    },
}

/// Outcome of resolving a requested `(file, line)` breakpoint against executable lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBreakpoint {
    pub file: String,
    pub requested_line: u32,
    pub resolved_line: Option<u32>,
    pub verified: bool,
}

/// One frame in the call stack (index 0 is the innermost active frame).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFrameInfo {
    pub id: u64,
    pub index: usize,
    pub function: String,
    pub file: String,
    pub line: u32,
    pub is_user: bool,
}

/// Handle for lazily expanding a pointer or aggregate value at a guest address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandRef {
    pub unit_idx: usize,
    pub type_tag: i64,
    pub addr: usize,
    pub array_dims: Vec<i64>,
    pub fn_ptr_indirection: i64,
}

/// Decoded variable or member value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugVar {
    pub name: String,
    pub type_name: String,
    pub value: String,
    pub addr: Option<usize>,
    pub children: Vec<DebugVar>,
    pub expand: Option<ExpandRef>,
}

impl DebugVar {
    fn leaf(
        name: impl Into<String>,
        type_name: impl Into<String>,
        value: impl Into<String>,
        addr: Option<usize>,
    ) -> Self {
        Self {
            name: name.into(),
            type_name: type_name.into(),
            value: value.into(),
            addr,
            children: Vec::new(),
            expand: None,
        }
    }
}

/// Variables visible when inspecting a call frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameVariables {
    pub params: Vec<DebugVar>,
    pub locals: Vec<DebugVar>,
    pub globals: Vec<DebugVar>,
}

struct BlockVisited {
    low: u64,
    high: Vec<u64>,
}

impl BlockVisited {
    fn with_entry() -> Self {
        Self {
            low: 1,
            high: Vec::new(),
        }
    }

    fn reset(&mut self, idx: usize) {
        self.low = 0;
        self.high.fill(0);
        self.insert(idx);
    }

    fn insert(&mut self, idx: usize) -> bool {
        if idx < 64 {
            let mask = 1u64 << idx;
            let was_set = (self.low & mask) != 0;
            self.low |= mask;
            !was_set
        } else {
            let word = (idx - 64) / 64;
            let bit = idx % 64;
            if word >= self.high.len() {
                self.high.resize(word + 1, 0);
            }
            let mask = 1u64 << bit;
            let was_set = (self.high[word] & mask) != 0;
            self.high[word] |= mask;
            !was_set
        }
    }
}

struct StoredFrame {
    frame_id: u64,
    func_idx: usize,
    regs: Vec<i64>,
    is_addr: Vec<bool>,
    arg_is_addr: Vec<bool>,
    stack_base: usize,
    record: usize,
    frame_bytes: usize,
    locals: usize,
    realign_base: usize,
    block_idx: usize,
    vregs: BTreeMap<ValueId, [u8; 64]>,
    sregs: BTreeMap<ValueId, Vec<u8>>,
    sve_args: Vec<Option<Vec<u8>>>,
    prev_block: Option<u32>,
    inst_pos: usize,
    phis_done: bool,
    pending_call: Option<(ValueId, usize, Option<u32>, i64)>,
    cur_loc: Option<(u32, u32)>,
    call_loc: Option<(u32, u32)>,
    visited_blocks: BlockVisited,
    revisited_block: bool,
}

impl StoredFrame {
    fn from_frame(frame_id: u64, frame: Frame<'_>) -> Self {
        Self {
            frame_id,
            func_idx: frame.func_idx,
            regs: frame.regs,
            is_addr: frame.is_addr,
            arg_is_addr: frame.arg_is_addr,
            stack_base: frame.stack_base,
            record: frame.record,
            frame_bytes: frame.frame_bytes,
            locals: frame.locals,
            realign_base: frame.realign_base,
            block_idx: frame.block_idx,
            vregs: frame.vregs,
            sregs: frame.sregs,
            sve_args: frame.sve_args,
            prev_block: None,
            inst_pos: 0,
            phis_done: false,
            pending_call: None,
            cur_loc: None,
            call_loc: None,
            visited_blocks: BlockVisited::with_entry(),
            revisited_block: false,
        }
    }

    fn take_frame<'a>(&mut self, func: &'a FunctionSsa) -> Frame<'a> {
        Frame {
            func,
            regs: core::mem::take(&mut self.regs),
            is_addr: core::mem::take(&mut self.is_addr),
            arg_is_addr: core::mem::take(&mut self.arg_is_addr),
            stack_base: self.stack_base,
            record: self.record,
            func_idx: self.func_idx,
            frame_bytes: self.frame_bytes,
            locals: self.locals,
            realign_base: self.realign_base,
            block_idx: self.block_idx,
            vregs: core::mem::take(&mut self.vregs),
            sregs: core::mem::take(&mut self.sregs),
            sve_args: core::mem::take(&mut self.sve_args),
        }
    }

    fn put_frame(&mut self, frame: Frame<'_>) {
        self.regs = frame.regs;
        self.is_addr = frame.is_addr;
        self.arg_is_addr = frame.arg_is_addr;
        self.block_idx = frame.block_idx;
        self.vregs = frame.vregs;
        self.sregs = frame.sregs;
        self.sve_args = frame.sve_args;
    }

    fn slot_addr(&self, func: &FunctionSsa, off: i64) -> Option<usize> {
        ssa::slot_addr(
            func,
            self.stack_base,
            self.frame_bytes,
            self.locals,
            self.realign_base,
            off,
        )
    }
}

struct StoredCoroState {
    frames: Vec<StoredFrame>,
    stack_base: usize,
    stack_top: usize,
    stack_limit: usize,
    is_root: bool,
}

#[derive(Clone, Debug)]
enum Phase {
    NotStarted,
    Init(usize),
    Entry,
    Fini(usize),
    Exited(i64),
    Faulted(String),
}

#[derive(Clone, Copy, Debug)]
enum ActiveStep {
    StartPaused,
    Continue,
    StepOver {
        start_depth: usize,
        root_frame_id: u64,
    },
    StepInto,
    StepOut {
        start_depth: usize,
        root_frame_id: u64,
        returned: bool,
    },
}

/// Interactive steppable debugger over the SSA VM.
pub struct VmDebugger<H: Host> {
    data: Vec<u8>,
    stdio: usize,
    entry_pc: usize,
    host: H,
    trace: bool,
    args: Vec<String>,
    binding_names: Vec<String>,
    track_pointers: bool,
    sve_vl_bytes: usize,
    memory_limit: u64,
    tls_base: usize,
    ssa_funcs: Result<Vec<FunctionSsa>, C5Error>,
    ent_pc_to_idx: BTreeMap<usize, usize>,
    init_pcs: Vec<usize>,
    fini_pcs: Vec<usize>,
    target: Target,
    debug: VmDebugInfo,
    user_files: BTreeSet<String>,
    user_file_mask: Vec<bool>,
    /// Per unified `file_idx`, sorted unique executable line numbers.
    breakable_by_file: BTreeMap<u32, Vec<u32>>,
    /// Per unified `file_idx`, `(min_line, max_line)` span of each user function.
    fn_line_spans: BTreeMap<u32, Vec<(u32, u32)>>,
    active_breakpoints: BTreeSet<(u32, u32)>,
    mem: Option<Memory>,
    argc: i64,
    argv_addr: i64,
    active: StoredCoroState,
    coros: BTreeMap<usize, StoredCoroState>,
    phase: Phase,
    entry_exit_code: i64,
    active_step: Option<ActiveStep>,
    skip_stop_once: Option<(u64, usize, usize)>,
    next_frame_id: u64,
    total_steps: u64,
}

#[cfg(feature = "std")]
impl VmDebugger<crate::c5::host::StdHost> {
    pub fn new(program: Program) -> Self {
        Self::with_host(program, crate::c5::host::StdHost::default())
    }
}

impl<H: Host> VmDebugger<H> {
    pub fn with_host(program: Program, host: H) -> Self {
        #[cfg(feature = "linker")]
        {
            let sources = crate::c5::linker::OnDemandSources::new(
                program.target,
                crate::c5::compiler::CompileOptions::default(),
            );
            Self::linked(program, host, Some(&sources))
        }
        #[cfg(not(feature = "linker"))]
        Self::linked(program, host, None)
    }

    #[cfg(feature = "linker")]
    pub fn with_sources(
        program: Program,
        host: H,
        sources: &crate::c5::linker::OnDemandSources,
    ) -> Self {
        Self::linked(program, host, Some(sources))
    }

    fn linked(program: Program, host: H, sources: link::Sources<'_>) -> Self {
        let target = program.target;
        let linked = link::VmUnit::lift(program).and_then(|unit| {
            let units = link::join_on_demand(unit, sources)?;
            link::link_with_debug(units, true)
        });
        let (ssa_funcs, linked) = match linked {
            Ok(mut l) => (Ok(core::mem::take(&mut l.funcs)), l),
            Err(e) => (Err(e), link::Linked::default()),
        };
        let ent_pc_to_idx = match ssa_funcs.as_ref() {
            Ok(funcs) => funcs
                .iter()
                .enumerate()
                .map(|(i, f)| (f.ent_pc, i))
                .collect(),
            Err(_) => BTreeMap::new(),
        };
        let debug = linked.debug.unwrap_or_default();
        let mut dbg = Self {
            data: linked.data,
            stdio: linked.stdio,
            entry_pc: linked.entry_pc,
            host,
            trace: false,
            args: Vec::new(),
            binding_names: linked.binding_names,
            track_pointers: false,
            sve_vl_bytes: ssa::SVE_DEFAULT_VL_BYTES,
            memory_limit: ssa::MEMORY_LIMIT,
            tls_base: linked.tls_base,
            ssa_funcs,
            ent_pc_to_idx,
            init_pcs: linked.init_pcs,
            fini_pcs: linked.fini_pcs,
            target,
            debug,
            user_files: BTreeSet::new(),
            user_file_mask: Vec::new(),
            breakable_by_file: BTreeMap::new(),
            fn_line_spans: BTreeMap::new(),
            active_breakpoints: BTreeSet::new(),
            mem: None,
            argc: 0,
            argv_addr: 0,
            active: StoredCoroState {
                frames: Vec::new(),
                stack_base: 0,
                stack_top: 0,
                stack_limit: 0,
                is_root: true,
            },
            coros: BTreeMap::new(),
            phase: Phase::NotStarted,
            entry_exit_code: 0,
            active_step: None,
            skip_stop_once: None,
            next_frame_id: 1,
            total_steps: 0,
        };
        dbg.rebuild_line_index();
        dbg
    }

    pub fn with_trace(mut self) -> Self {
        self.trace = true;
        self
    }

    pub fn with_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args = args.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_pointer_tracking(mut self) -> Self {
        self.track_pointers = true;
        self
    }

    pub fn with_memory_limit(mut self, bytes: u64) -> Self {
        self.memory_limit = bytes;
        self
    }

    pub fn with_sve_vector_bits(mut self, bits: usize) -> Self {
        assert!(
            bits.is_multiple_of(128) && (128..=2048).contains(&bits),
            "SVE vector length {bits}"
        );
        self.sve_vl_bytes = bits / 8;
        self
    }

    /// Restrict stepping and breakpoints to the named source files.
    pub fn with_user_files<I, S>(mut self, files: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.user_files = files.into_iter().map(Into::into).collect();
        self.rebuild_line_index();
        self
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub fn total_steps(&self) -> u64 {
        self.total_steps
    }

    pub fn is_finished(&self) -> bool {
        matches!(self.phase, Phase::Exited(_) | Phase::Faulted(_))
    }

    fn is_user_file_idx(&self, file_idx: u32) -> bool {
        self.user_file_mask
            .get(file_idx as usize)
            .copied()
            .unwrap_or(false)
    }

    fn is_user_loc(&self, func_idx: usize, src: InstSrc) -> bool {
        if src.line == 0 {
            return false;
        }
        let is_user_fn = self.debug.funcs.get(func_idx).is_some_and(|f| f.is_user);
        is_user_fn && self.is_user_file_idx(src.file)
    }

    fn rebuild_line_index(&mut self) {
        self.user_file_mask = self
            .debug
            .source_files
            .iter()
            .map(|name| {
                if !self.user_files.is_empty() {
                    self.user_files.contains(name)
                } else {
                    !name.is_empty() && !name.starts_with("<badc")
                }
            })
            .collect();
        self.breakable_by_file.clear();
        self.fn_line_spans.clear();
        let Ok(funcs) = self.ssa_funcs.as_ref() else {
            return;
        };
        let mut per_file: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for (fi, f) in funcs.iter().enumerate() {
            if !self.debug.funcs.get(fi).is_some_and(|d| d.is_user) {
                continue;
            }
            let mut fn_spans: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
            let mut record_src = |src: InstSrc| {
                if src.line == 0 || !self.is_user_file_idx(src.file) {
                    return;
                }
                per_file.entry(src.file).or_default().insert(src.line);
                fn_spans
                    .entry(src.file)
                    .and_modify(|(lo, hi)| {
                        *lo = (*lo).min(src.line);
                        *hi = (*hi).max(src.line);
                    })
                    .or_insert((src.line, src.line));
            };
            for (vi, inst) in f.insts.iter().enumerate() {
                if matches!(inst, Inst::Phi { .. }) {
                    continue;
                }
                if let Some(&src) = f.inst_src.get(vi) {
                    record_src(src);
                }
            }
            for b in &f.blocks {
                if b.term_src.line > 0 {
                    record_src(b.term_src);
                }
            }
            for (file, span) in fn_spans {
                self.fn_line_spans.entry(file).or_default().push(span);
            }
        }
        for (file, lines) in per_file {
            self.breakable_by_file
                .insert(file, lines.into_iter().collect());
        }
    }

    /// Executable line numbers per user source file.
    pub fn breakable_lines(&self) -> BTreeMap<String, Vec<u32>> {
        let mut out = BTreeMap::new();
        for (&fidx, lines) in &self.breakable_by_file {
            if let Some(name) = self.debug.source_files.get(fidx as usize) {
                out.insert(name.clone(), lines.clone());
            }
        }
        out
    }

    fn find_file_idx(&self, file: &str) -> Option<u32> {
        if let Some(pos) = self.debug.source_files.iter().position(|f| f == file) {
            return Some(pos as u32);
        }
        // Single-file fallback when a user unit had no explicit source label.
        if self.breakable_by_file.len() == 1
            && let Some(&only_idx) = self.breakable_by_file.keys().next()
            && self
                .debug
                .source_files
                .get(only_idx as usize)
                .map(String::as_str)
                == Some("<source>")
        {
            return Some(only_idx);
        }
        None
    }

    /// Replace the active breakpoint set and return resolution status for each entry.
    pub fn set_breakpoints(&mut self, bps: &[(String, u32)]) -> Vec<ResolvedBreakpoint> {
        self.active_breakpoints.clear();
        let mut out = Vec::with_capacity(bps.len());
        for (file, req_line) in bps {
            let resolved = self.resolve_breakpoint(file, *req_line);
            if let Some((fidx, line)) = resolved {
                self.active_breakpoints.insert((fidx, line));
                out.push(ResolvedBreakpoint {
                    file: file.clone(),
                    requested_line: *req_line,
                    resolved_line: Some(line),
                    verified: true,
                });
            } else {
                out.push(ResolvedBreakpoint {
                    file: file.clone(),
                    requested_line: *req_line,
                    resolved_line: None,
                    verified: false,
                });
            }
        }
        out
    }

    fn resolve_breakpoint(&self, file: &str, req_line: u32) -> Option<(u32, u32)> {
        if req_line == 0 {
            return None;
        }
        let fidx = self.find_file_idx(file)?;
        let lines = self.breakable_by_file.get(&fidx)?;
        if lines.binary_search(&req_line).is_ok() {
            return Some((fidx, req_line));
        }
        let pos = lines.partition_point(|&l| l < req_line);
        let cand = *lines.get(pos)?;
        let in_fn = self.fn_line_spans.get(&fidx).is_some_and(|spans| {
            spans
                .iter()
                .any(|&(lo, hi)| req_line <= hi && cand <= hi && req_line.saturating_add(5) >= lo)
        });
        if in_fn || cand.saturating_sub(req_line) <= 3 {
            Some((fidx, cand))
        } else {
            None
        }
    }

    fn loc_to_source(&self, loc: (u32, u32)) -> SourceLoc {
        let file = self
            .debug
            .source_files
            .get(loc.0 as usize)
            .cloned()
            .unwrap_or_default();
        SourceLoc { file, line: loc.1 }
    }

    fn inst_source_loc(&self, func_idx: usize, v: ValueId) -> Option<(u32, u32)> {
        let funcs = self.ssa_funcs.as_ref().ok()?;
        let src = funcs.get(func_idx)?.inst_src.get(v as usize).copied()?;
        (src.line > 0).then_some((src.file, src.line))
    }

    fn frame_current_loc(&self, cf: &StoredFrame, is_top: bool) -> Option<(u32, u32)> {
        if is_top {
            if let Ok(funcs) = self.ssa_funcs.as_ref()
                && let Some(f) = funcs.get(cf.func_idx)
                && let Some(b) = f.blocks.get(cf.block_idx)
            {
                let block_len = (b.inst_range.end - b.inst_range.start) as usize;
                if cf.inst_pos < block_len {
                    let v = b.inst_range.start + cf.inst_pos as u32;
                    if let Some(loc) = self.inst_source_loc(cf.func_idx, v) {
                        return Some(loc);
                    }
                } else {
                    if b.term_src.line > 0 {
                        return Some((b.term_src.file, b.term_src.line));
                    }
                    if block_len > 0 {
                        let v = b.inst_range.end - 1;
                        if let Some(loc) = self.inst_source_loc(cf.func_idx, v) {
                            return Some(loc);
                        }
                    }
                }
            }
            cf.cur_loc
        } else {
            cf.call_loc.or(cf.cur_loc)
        }
    }

    fn current_location(&self) -> Option<SourceLoc> {
        let top = self.active.frames.last()?;
        let loc = self.frame_current_loc(top, true)?;
        Some(self.loc_to_source(loc))
    }

    fn active_root_frame_id(&self) -> Option<u64> {
        self.active.frames.first().map(|f| f.frame_id)
    }

    fn terminal_stop(&self) -> Option<DebugStop> {
        match &self.phase {
            Phase::Exited(code) => Some(DebugStop::Exited {
                code: *code,
                steps: self.total_steps,
            }),
            Phase::Faulted(err) => Some(DebugStop::Faulted {
                error: err.clone(),
                location: self.current_location(),
                steps: self.total_steps,
            }),
            _ => None,
        }
    }

    fn ensure_started(&mut self) -> Result<(), C5Error> {
        if !matches!(self.phase, Phase::NotStarted) {
            return Ok(());
        }
        let funcs = self.ssa_funcs.as_ref().map_err(|e| e.clone())?;
        if funcs.is_empty() {
            return Err(C5Error::Runtime("empty program".to_string()));
        }
        let too_large = funcs.len() >= ssa::CODE_POSITION_FIELD
            || funcs.iter().any(|f| {
                f.blocks.len() >= ssa::CODE_POSITION_FIELD
                    || f.blocks
                        .iter()
                        .any(|b| b.inst_range.len() >= ssa::CODE_POSITION_FIELD)
            });
        if too_large {
            return Err(C5Error::Runtime(
                "vm_ssa: the program has more functions, blocks or instructions in a block \
                 than a code position encodes"
                    .to_string(),
            ));
        }
        let (data_with_argv, argc, argv_addr) = ssa::stage_argv(&self.data, &self.args);
        let mut mem = Memory::try_new_with_limit(
            &data_with_argv,
            self.stdio,
            self.target,
            self.memory_limit,
        )?
        .with_track_pointers(self.track_pointers);
        mem.sve_vl_bytes = self.sve_vl_bytes;
        self.argc = argc;
        self.argv_addr = argv_addr;
        self.active.stack_base = mem.stack_base;
        self.active.stack_top = mem.stack_top;
        self.active.stack_limit = mem.stack_limit;
        self.active.is_root = true;
        self.mem = Some(mem);

        if !self.init_pcs.is_empty() {
            self.phase = Phase::Init(0);
            let pc = self.init_pcs[0];
            self.push_root_pc(pc, &[])?;
        } else {
            self.enter_main()?;
        }
        Ok(())
    }

    fn push_root_pc(&mut self, pc: usize, args: &[i64]) -> Result<(), C5Error> {
        let funcs = self.ssa_funcs.as_ref().map_err(|e| e.clone())?;
        let prog = SsaProgram::with_index(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_tls_base(self.tls_base)
            .with_trace(self.trace);
        let idx = prog
            .lookup(pc)
            .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: no function at ent_pc {pc}")))?;
        let mem = self.mem.as_mut().expect("memory initialized");
        let frame = ssa::enter_frame(&prog, mem, CallLink::entry(idx), args, &[], Vec::new())?;
        let fid = self.next_frame_id;
        self.next_frame_id += 1;
        self.active.frames.push(StoredFrame::from_frame(fid, frame));
        Ok(())
    }

    fn enter_main(&mut self) -> Result<(), C5Error> {
        let funcs = self.ssa_funcs.as_ref().map_err(|e| e.clone())?;
        let entry = self
            .ent_pc_to_idx
            .get(&self.entry_pc)
            .copied()
            .ok_or_else(|| {
                C5Error::Runtime(format!(
                    "vm_ssa: run_program: no function at ent_pc {}",
                    self.entry_pc
                ))
            })?;
        let entry_args: [i64; 2] = [self.argc, self.argv_addr];
        let slice: &[i64] = if funcs[entry].n_params == 0 {
            &[]
        } else {
            &entry_args
        };
        self.phase = Phase::Entry;
        self.push_root_pc(self.entry_pc, slice)
    }

    /// Start or continue execution according to `mode`, executing at most
    /// `max_steps` SSA instructions before yielding.
    pub fn resume(&mut self, mode: StepMode, max_steps: usize) -> Result<DebugStop, C5Error> {
        self.ensure_started()?;
        if let Some(stop) = self.terminal_stop() {
            return Ok(stop);
        }
        let depth = self.active.frames.len();
        let root_frame_id = self.active_root_frame_id().unwrap_or(0);
        let step = match mode {
            StepMode::StartPaused => ActiveStep::StartPaused,
            StepMode::Continue => ActiveStep::Continue,
            StepMode::StepOver => ActiveStep::StepOver {
                start_depth: depth,
                root_frame_id,
            },
            StepMode::StepInto => ActiveStep::StepInto,
            StepMode::StepOut => ActiveStep::StepOut {
                start_depth: depth,
                root_frame_id,
                returned: false,
            },
        };
        if !matches!(mode, StepMode::StartPaused)
            && let Some(top) = self.active.frames.last()
            && top.cur_loc.is_some()
        {
            self.skip_stop_once = Some((top.frame_id, top.block_idx, top.inst_pos));
        }
        self.active_step = Some(step);
        self.resume_slice(max_steps)
    }

    fn eval_stop_reason(
        &self,
        active_step: ActiveStep,
        loc: (u32, u32),
        at_line_entry: bool,
        force_step_out_stop: bool,
    ) -> Option<StopReason> {
        let depth = self.active.frames.len();
        let cur_root = self.active_root_frame_id();
        if at_line_entry {
            match active_step {
                ActiveStep::StartPaused => return Some(StopReason::Entry),
                _ if self.active_breakpoints.contains(&loc) => {
                    return Some(StopReason::Breakpoint);
                }
                ActiveStep::Continue => return None,
                ActiveStep::StepInto => return Some(StopReason::Step),
                ActiveStep::StepOver {
                    start_depth,
                    root_frame_id,
                } if depth <= start_depth && cur_root == Some(root_frame_id) => {
                    return Some(StopReason::Step);
                }
                ActiveStep::StepOut {
                    start_depth,
                    root_frame_id,
                    ..
                } if depth < start_depth && cur_root == Some(root_frame_id) => {
                    return Some(StopReason::Step);
                }
                ActiveStep::StepOver { .. } | ActiveStep::StepOut { .. } => return None,
            }
        }
        if force_step_out_stop
            && let ActiveStep::StepOut {
                start_depth,
                root_frame_id,
                returned: true,
            } = active_step
            && depth < start_depth
            && cur_root == Some(root_frame_id)
        {
            return Some(StopReason::Step);
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn check_stop_at_loc(
        &mut self,
        active_step: ActiveStep,
        fid: u64,
        bidx: usize,
        ipos: usize,
        loc: (u32, u32),
        allow_line_entry: bool,
        force_step_out: bool,
    ) -> Option<DebugStop> {
        if self.skip_stop_once == Some((fid, bidx, ipos)) {
            self.skip_stop_once = None;
            return None;
        }
        let cf = self.active.frames.last_mut().expect("non-empty frames");
        let at_line_entry = if allow_line_entry && (cf.cur_loc != Some(loc) || cf.revisited_block) {
            cf.cur_loc = Some(loc);
            cf.visited_blocks.reset(bidx);
            cf.revisited_block = false;
            true
        } else {
            false
        };
        let reason = self.eval_stop_reason(active_step, loc, at_line_entry, force_step_out)?;
        self.active_step = None;
        Some(DebugStop::Paused {
            reason,
            location: Some(self.loc_to_source(loc)),
            steps: self.total_steps,
        })
    }

    /// Continue a previously yielded debug operation for up to `max_steps` instructions.
    pub fn resume_slice(&mut self, max_steps: usize) -> Result<DebugStop, C5Error> {
        if let Some(stop) = self.terminal_stop() {
            return Ok(stop);
        }
        if matches!(self.phase, Phase::NotStarted) {
            return self.resume(StepMode::StartPaused, max_steps);
        }
        if self.active_step.is_none() {
            return Ok(DebugStop::Paused {
                reason: StopReason::Pause,
                location: self.current_location(),
                steps: self.total_steps,
            });
        }

        let budget = max_steps.max(1);
        let mut slice_steps: usize = 0;
        let mut phi_updates: Vec<(u32, i64, bool)> = Vec::new();

        loop {
            if self.active.frames.is_empty() {
                match self.advance_root_phase()? {
                    Some(stop) => {
                        self.active_step = None;
                        return Ok(stop);
                    }
                    None => continue,
                }
            }
            if slice_steps >= budget {
                return Ok(DebugStop::Yielded {
                    steps: self.total_steps,
                });
            }

            let active_step = self.active_step.expect("active step");

            // Evaluate leading phis once per block entry.
            let (block_len, term, term_src, func_idx, fid, bidx) = {
                let funcs = self.ssa_funcs.as_ref().expect("started");
                let cf = self.active.frames.last_mut().expect("non-empty frames");
                let func = &funcs[cf.func_idx];
                let block = &func.blocks[cf.block_idx];
                let block_range = block.inst_range.clone();
                if !cf.phis_done {
                    if let Some(pred) = cf.prev_block {
                        let mem = self.mem.as_ref().expect("memory initialized");
                        let mut frame = cf.take_frame(func);
                        ssa::eval_phis(
                            &mut frame,
                            mem,
                            pred,
                            block_range.clone(),
                            &mut phi_updates,
                        );
                        cf.put_frame(frame);
                    }
                    cf.phis_done = true;
                }
                let block_len = (block_range.end - block_range.start) as usize;
                if cf.inst_pos < block_len {
                    let v = block_range.start + cf.inst_pos as u32;
                    if matches!(func.insts[v as usize], Inst::Phi { .. }) {
                        cf.inst_pos += 1;
                        continue;
                    }
                    let src = func.inst_src.get(v as usize).copied().unwrap_or_default();
                    let is_call = matches!(
                        func.insts[v as usize],
                        Inst::Call { .. } | Inst::CallIndirect { .. }
                    );
                    let func_idx = cf.func_idx;
                    let fid = cf.frame_id;
                    let bidx = cf.block_idx;
                    let ipos = cf.inst_pos;
                    if self.is_user_loc(func_idx, src)
                        && let Some(stop) = self.check_stop_at_loc(
                            active_step,
                            fid,
                            bidx,
                            ipos,
                            (src.file, src.line),
                            true,
                            is_call,
                        )
                    {
                        return Ok(stop);
                    }
                    // Execute one SSA instruction.
                    let step_outcome = self.exec_one_inst(v);
                    slice_steps += 1;
                    self.total_steps += 1;
                    if let Err(e) = step_outcome {
                        return Ok(self.handle_runtime_error(e));
                    }
                    continue;
                }
                (
                    block_len,
                    block.terminator,
                    block.term_src,
                    cf.func_idx,
                    cf.frame_id,
                    cf.block_idx,
                )
            };

            // Check terminator-only lines and mid-line StepOut before returning.
            let is_return = matches!(term, Terminator::Return(_));
            let has_own_term_loc = self.is_user_loc(func_idx, term_src);
            let term_loc = if has_own_term_loc {
                Some((term_src.file, term_src.line))
            } else if is_return {
                self.active
                    .frames
                    .last()
                    .and_then(|cf| cf.cur_loc)
                    .filter(|&(file, line)| {
                        self.is_user_loc(
                            func_idx,
                            InstSrc {
                                file,
                                line,
                                offset: 0,
                            },
                        )
                    })
            } else {
                None
            };
            if let Some(loc) = term_loc
                && let Some(stop) = self.check_stop_at_loc(
                    active_step,
                    fid,
                    bidx,
                    block_len,
                    loc,
                    has_own_term_loc,
                    is_return,
                )
            {
                return Ok(stop);
            }

            // End of block: evaluate terminator.
            let branch_res = {
                let funcs = self.ssa_funcs.as_ref().expect("started");
                let cf = self.active.frames.last_mut().expect("non-empty frames");
                let func = &funcs[cf.func_idx];
                let mem = self.mem.as_mut().expect("memory initialized");
                let frame = cf.take_frame(func);
                let res = ssa::branch(&frame, mem, term);
                cf.put_frame(frame);
                res
            };
            slice_steps += 1;
            self.total_steps += 1;
            match branch_res {
                Err(e) => return Ok(self.handle_runtime_error(e)),
                Ok(Flow::Goto(next_b)) => {
                    let cf = self.active.frames.last_mut().expect("non-empty frames");
                    if !cf.visited_blocks.insert(next_b) {
                        cf.revisited_block = true;
                    }
                    cf.prev_block = Some(cf.block_idx as u32);
                    cf.block_idx = next_b;
                    cf.inst_pos = 0;
                    cf.phis_done = false;
                }
                Ok(Flow::Return(r)) => {
                    let sb = self.active.frames.last().expect("non-empty").stack_base;
                    self.mem.as_mut().expect("memory").release_frame(sb);
                    self.active.frames.pop();
                    if self.active.frames.is_empty() {
                        if !self.active.is_root {
                            return Ok(self.handle_runtime_error(C5Error::Runtime(
                                "vm_ssa: coroutine returned past its bottom frame".to_string(),
                            )));
                        }
                        if matches!(self.phase, Phase::Entry) {
                            self.entry_exit_code = r;
                        }
                    } else {
                        let depth_after = self.active.frames.len();
                        let cur_root = self.active_root_frame_id();
                        if let Some(ActiveStep::StepOut {
                            start_depth,
                            root_frame_id,
                            returned,
                        }) = self.active_step.as_mut()
                            && depth_after < *start_depth
                            && cur_root == Some(*root_frame_id)
                        {
                            *returned = true;
                        }
                        let caller = self.active.frames.last_mut().expect("caller");
                        if let Some((call_v, copies, ret_agg, ret_slot)) =
                            caller.pending_call.take()
                        {
                            let funcs = self.ssa_funcs.as_ref().expect("started");
                            let func = &funcs[caller.func_idx];
                            let mem = self.mem.as_mut().expect("memory");
                            mem.release_frame(copies);
                            let frame = caller.take_frame(func);
                            let fin = ssa::finish_agg_return(&frame, mem, ret_agg, ret_slot, r);
                            caller.put_frame(frame);
                            match fin {
                                Ok(val) => caller.regs[call_v as usize] = val,
                                Err(e) => return Ok(self.handle_runtime_error(e)),
                            }
                        }
                    }
                }
            }
        }
    }

    /// Pause a yielded run, stepping briefly to land on a user source line if possible.
    /// Calling `pause_now` while already paused is a no-op.
    pub fn pause_now(&mut self) -> Result<DebugStop, C5Error> {
        if let Some(stop) = self.terminal_stop() {
            return Ok(stop);
        }
        if matches!(self.phase, Phase::NotStarted) {
            return self.resume(StepMode::StartPaused, 100_000);
        }
        if self.active_step.is_none() {
            return Ok(DebugStop::Paused {
                reason: StopReason::Pause,
                location: self.current_location(),
                steps: self.total_steps,
            });
        }
        self.active_step = Some(ActiveStep::StepInto);
        self.skip_stop_once = None;
        let stop = self.resume_slice(4096)?;
        match stop {
            DebugStop::Paused {
                reason: StopReason::Breakpoint,
                location,
                steps,
            } => Ok(DebugStop::Paused {
                reason: StopReason::Breakpoint,
                location,
                steps,
            }),
            DebugStop::Paused {
                location, steps, ..
            } => Ok(DebugStop::Paused {
                reason: StopReason::Pause,
                location,
                steps,
            }),
            DebugStop::Yielded { steps } => {
                self.active_step = None;
                Ok(DebugStop::Paused {
                    reason: StopReason::Pause,
                    location: self.current_location(),
                    steps,
                })
            }
            other => Ok(other),
        }
    }

    fn advance_root_phase(&mut self) -> Result<Option<DebugStop>, C5Error> {
        if let Some(stop) = self.terminal_stop() {
            return Ok(Some(stop));
        }
        match self.phase.clone() {
            Phase::Init(i) => {
                let next = i + 1;
                if next < self.init_pcs.len() {
                    self.phase = Phase::Init(next);
                    let pc = self.init_pcs[next];
                    self.push_root_pc(pc, &[])?;
                } else {
                    self.enter_main()?;
                }
                Ok(None)
            }
            Phase::Entry => {
                if !self.fini_pcs.is_empty() {
                    let last = self.fini_pcs.len() - 1;
                    self.phase = Phase::Fini(last);
                    let pc = self.fini_pcs[last];
                    self.push_root_pc(pc, &[])?;
                    Ok(None)
                } else {
                    let code = self.entry_exit_code;
                    self.phase = Phase::Exited(code);
                    Ok(Some(DebugStop::Exited {
                        code,
                        steps: self.total_steps,
                    }))
                }
            }
            Phase::Fini(i) => {
                if i > 0 {
                    let next = i - 1;
                    self.phase = Phase::Fini(next);
                    let pc = self.fini_pcs[next];
                    self.push_root_pc(pc, &[])?;
                    Ok(None)
                } else {
                    let code = self.entry_exit_code;
                    self.phase = Phase::Exited(code);
                    Ok(Some(DebugStop::Exited {
                        code,
                        steps: self.total_steps,
                    }))
                }
            }
            Phase::Exited(_) | Phase::Faulted(_) | Phase::NotStarted => Ok(None),
        }
    }

    fn handle_runtime_error(&mut self, e: C5Error) -> DebugStop {
        self.active_step = None;
        if let Some(code) = ssa::exit_status_of(&e) {
            self.active.frames.clear();
            self.phase = Phase::Exited(code);
            return DebugStop::Exited {
                code,
                steps: self.total_steps,
            };
        }
        let msg = e.to_string();
        self.phase = Phase::Faulted(msg.clone());
        DebugStop::Faulted {
            error: msg,
            location: self.current_location(),
            steps: self.total_steps,
        }
    }

    fn exec_one_inst(&mut self, v: ValueId) -> Result<(), C5Error> {
        let funcs = self.ssa_funcs.as_ref().expect("started");
        let prog = SsaProgram::with_index(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_tls_base(self.tls_base)
            .with_trace(self.trace);
        let mem = self.mem.as_mut().expect("memory");
        let cf = self.active.frames.last_mut().expect("frame");
        let func = &funcs[cf.func_idx];
        let call_src = func
            .inst_src
            .get(v as usize)
            .copied()
            .filter(|s| s.line > 0)
            .map(|s| (s.file, s.line));

        #[cfg(feature = "std")]
        if self.trace {
            let inst = &func.insts[v as usize];
            std::eprintln!("{} b{} v{v} {inst:?}", func.name, cf.block_idx);
        }

        match &func.insts[v as usize] {
            Inst::Call {
                target_pc, call, ..
            } => {
                let callee = prog.lookup(*target_pc).ok_or_else(|| {
                    C5Error::Runtime(format!("vm_ssa: Call: no function at ent_pc {target_pc}"))
                })?;
                let next = prepare_and_enter_call(&prog, mem, cf, callee, v, call, call_src)?;
                let fid = self.next_frame_id;
                self.next_frame_id += 1;
                self.active.frames.push(StoredFrame::from_frame(fid, next));
                Ok(())
            }
            Inst::CallIndirect { target, call, .. } => {
                let raw = cf.regs[*target as usize];
                if raw & ssa::IMPORT_ADDR_TAG != 0 {
                    let name = prog.binding_name(raw & !ssa::IMPORT_ADDR_TAG)?;
                    let lib_call = LibraryCall {
                        name,
                        ret_agg: call.ret_agg,
                        ret_slot_local: call.ret_slot_local,
                    };
                    let frame = cf.take_frame(func);
                    let res = ssa::call_library(
                        &prog,
                        mem,
                        &mut self.host,
                        &frame,
                        v,
                        lib_call,
                        &call.args,
                    );
                    cf.put_frame(frame);
                    cf.regs[v as usize] = res?;
                    cf.inst_pos += 1;
                    return Ok(());
                }
                let callee = ssa::function_at(&prog, raw)?;
                let next = prepare_and_enter_call(&prog, mem, cf, callee, v, call, call_src)?;
                let fid = self.next_frame_id;
                self.next_frame_id += 1;
                self.active.frames.push(StoredFrame::from_frame(fid, next));
                Ok(())
            }
            Inst::Intrinsic { kind, args }
                if *kind == crate::c5::op::Intrinsic::CoroInit as i64 =>
            {
                if args.len() != 4 {
                    return Err(C5Error::Runtime(
                        "vm_ssa: CoroInit expects 4 args".to_string(),
                    ));
                }
                let ctx_ptr = host_index(cf.regs[args[0] as usize]);
                if ctx_ptr == 0 {
                    return Err(C5Error::Runtime(
                        "vm_ssa: CoroInit null context pointer".to_string(),
                    ));
                }
                let entry_raw = cf.regs[args[1] as usize];
                let work_size = host_index(cf.regs[args[3] as usize]).max(65_536);
                let callee = ssa::function_at(&prog, entry_raw)?;
                let (sbase, slimit) = match self.coros.remove(&ctx_ptr) {
                    Some(old) if old.stack_limit - old.stack_base >= work_size => {
                        (old.stack_base, old.stack_limit)
                    }
                    _ => {
                        let base = mem.heap_alloc(work_size as u64);
                        if base == 0 {
                            return Err(C5Error::Runtime(
                                "vm_ssa: CoroInit out of heap memory for stack".to_string(),
                            ));
                        }
                        (base, base + work_size)
                    }
                };
                let saved = (mem.stack_base, mem.stack_top, mem.stack_limit);
                mem.stack_base = sbase;
                mem.stack_top = sbase;
                mem.stack_limit = slimit;
                let init_frame =
                    ssa::enter_frame(&prog, mem, CallLink::entry(callee), &[], &[], Vec::new());
                let new_top = mem.stack_top;
                (mem.stack_base, mem.stack_top, mem.stack_limit) = saved;
                let init_frame = init_frame?;
                cf.inst_pos += 1;
                let fid = self.next_frame_id;
                self.next_frame_id += 1;
                self.coros.insert(
                    ctx_ptr,
                    StoredCoroState {
                        frames: vec![StoredFrame::from_frame(fid, init_frame)],
                        stack_base: sbase,
                        stack_top: new_top,
                        stack_limit: slimit,
                        is_root: false,
                    },
                );
                Ok(())
            }
            Inst::Intrinsic { kind, args }
                if *kind == crate::c5::op::Intrinsic::CoroSwitch as i64 =>
            {
                if args.len() != 2 {
                    return Err(C5Error::Runtime(
                        "vm_ssa: CoroSwitch expects 2 args".to_string(),
                    ));
                }
                let from_ctx = host_index(cf.regs[args[0] as usize]);
                let to_ctx = host_index(cf.regs[args[1] as usize]);
                if from_ctx == 0 || to_ctx == 0 {
                    return Err(C5Error::Runtime(
                        "vm_ssa: CoroSwitch null context pointer".to_string(),
                    ));
                }
                if from_ctx != to_ctx {
                    let next = self.coros.remove(&to_ctx).ok_or_else(|| {
                        C5Error::Runtime(format!(
                            "vm_ssa: CoroSwitch target 0x{to_ctx:x} is not an initialized coroutine"
                        ))
                    })?;
                    cf.inst_pos += 1;
                    self.active.stack_base = mem.stack_base;
                    self.active.stack_top = mem.stack_top;
                    self.active.stack_limit = mem.stack_limit;
                    let prev = core::mem::replace(&mut self.active, next);
                    self.coros.insert(from_ctx, prev);
                    mem.stack_base = self.active.stack_base;
                    mem.stack_top = self.active.stack_top;
                    mem.stack_limit = self.active.stack_limit;
                } else {
                    cf.inst_pos += 1;
                }
                Ok(())
            }
            _ => {
                let mut frame = cf.take_frame(func);
                let res = ssa::run_inst(&prog, mem, &mut self.host, &mut frame, v);
                cf.put_frame(frame);
                res?;
                cf.inst_pos += 1;
                Ok(())
            }
        }
    }

    fn build_stack_frame_info(
        &self,
        funcs: &[FunctionSsa],
        cf: &StoredFrame,
        index: usize,
    ) -> StackFrameInfo {
        let func = &funcs[cf.func_idx];
        let loc = self.frame_current_loc(cf, index == 0);
        let (file, line) = match loc {
            Some((fidx, line)) => (
                self.debug
                    .source_files
                    .get(fidx as usize)
                    .cloned()
                    .unwrap_or_default(),
                line,
            ),
            None => (String::new(), 0),
        };
        let is_user = self.debug.funcs.get(cf.func_idx).is_some_and(|d| d.is_user)
            && loc.is_some_and(|(fidx, _)| self.is_user_file_idx(fidx));
        let name = if func.name.is_empty() {
            format!("fn_{}", func.ent_pc)
        } else {
            func.name.clone()
        };
        StackFrameInfo {
            id: cf.frame_id,
            index,
            function: name,
            file,
            line,
            is_user,
        }
    }

    /// Return the active call stack, innermost frame first.
    /// Very deep stacks are bounded to [`MAX_STACK_FRAMES`], preserving the
    /// innermost frames and the outermost root frames with their true indices.
    pub fn stack_frames(&self) -> Vec<StackFrameInfo> {
        let Ok(funcs) = self.ssa_funcs.as_ref() else {
            return Vec::new();
        };
        let len = self.active.frames.len();
        if len <= MAX_STACK_FRAMES {
            return self
                .active
                .frames
                .iter()
                .rev()
                .enumerate()
                .map(|(i, cf)| self.build_stack_frame_info(funcs, cf, i))
                .collect();
        }
        const TAIL_KEEP: usize = 8;
        let head_keep = MAX_STACK_FRAMES - TAIL_KEEP;
        let mut out = Vec::with_capacity(MAX_STACK_FRAMES);
        for i in 0..head_keep {
            let cf = &self.active.frames[len - 1 - i];
            out.push(self.build_stack_frame_info(funcs, cf, i));
        }
        for i in (len - TAIL_KEEP)..len {
            let cf = &self.active.frames[len - 1 - i];
            out.push(self.build_stack_frame_info(funcs, cf, i));
        }
        out
    }

    /// Inspect parameters, locals, and globals for stack frame `frame_index`
    /// (0 = innermost active frame). The parameters and locals are the
    /// bindings in scope at the frame's location; of those sharing a name
    /// only the innermost is listed, the one the name denotes there.
    pub fn frame_variables(&self, frame_index: usize) -> FrameVariables {
        let mut out = FrameVariables::default();
        let (Ok(funcs), Some(mem)) = (self.ssa_funcs.as_ref(), self.mem.as_ref()) else {
            return out;
        };
        let mut budget = MAX_TOTAL_NODES;
        let len = self.active.frames.len();
        if frame_index < len
            && let cf = &self.active.frames[len - 1 - frame_index]
            && let Some(dfunc) = self.debug.funcs.get(cf.func_idx)
        {
            let func = &funcs[cf.func_idx];
            let at = self.frame_current_loc(cf, frame_index == 0);
            let ent_pc = func.ent_pc as u64;
            let statics = self
                .debug
                .globals
                .iter()
                .filter(|g| g.owner_ent_pc == Some(ent_pc));
            let candidates: Vec<Binding<'_>> = (dfunc.locals.iter().map(Binding::Local))
                .chain(statics.map(Binding::Static))
                .filter(|b| b.in_scope_at(at))
                .collect();
            for (i, b) in candidates.iter().enumerate() {
                if candidates
                    .iter()
                    .any(|o| o.name() == b.name() && o.inner_to(b))
                {
                    continue;
                }
                // Of two bindings alike in scope, the later listed one.
                if candidates[i + 1..]
                    .iter()
                    .any(|o| o.name() == b.name() && !b.inner_to(o))
                {
                    continue;
                }
                match b {
                    Binding::Local(local) => {
                        let var =
                            self.decode_local(cf, func, dfunc.unit_idx, local, mem, &mut budget);
                        let list = if local.is_parameter {
                            &mut out.params
                        } else {
                            &mut out.locals
                        };
                        list.push(var);
                    }
                    Binding::Static(g) => {
                        let mut v = self.decode_global(g, mem, &mut budget);
                        v.type_name = format!("static {}", v.type_name);
                        out.locals.push(v);
                    }
                }
            }
        }
        // File-scope objects declared in the user's files.
        for g in &self.debug.globals {
            if g.owner_ent_pc.is_some() || !self.is_user_file_idx(g.decl_file) {
                continue;
            }
            let mut v = self.decode_global(g, mem, &mut budget);
            if g.is_thread_local {
                v.type_name = format!("_Thread_local {}", v.type_name);
            }
            out.globals.push(v);
        }
        out
    }

    fn decode_local(
        &self,
        cf: &StoredFrame,
        func: &FunctionSsa,
        unit_idx: usize,
        local: &DebugLocal,
        mem: &Memory,
        budget: &mut usize,
    ) -> DebugVar {
        let mut var = if let Some((ptr_slot, size_slot)) = local.vla_slots {
            self.decode_vla_local(cf, func, unit_idx, local, ptr_slot, size_slot, mem, budget)
        } else if let Some(a) = cf
            .slot_addr(func, local.fp_slot)
            .map(|a| a.saturating_add(local.slot_offset as usize))
        {
            self.decode_named_object(
                &local.name,
                unit_idx,
                a,
                local.type_tag,
                local.array_size,
                &local.array_dims,
                local.fn_ptr_indirection,
                mem,
                0,
                budget,
            )
        } else {
            DebugVar::leaf(
                &local.name,
                self.format_var_type(
                    unit_idx,
                    local.type_tag,
                    local.array_size,
                    &local.array_dims,
                    local.fn_ptr_indirection,
                ),
                "<unavailable>",
                None,
            )
        };
        if local.vla_slots.is_none() {
            self.apply_typedef_name(
                &mut var,
                unit_idx,
                local.typedef,
                local.type_tag,
                local.fn_ptr_indirection,
            );
        }
        var
    }

    fn decode_global(&self, g: &DebugGlobal, mem: &Memory, budget: &mut usize) -> DebugVar {
        let mut v = self.decode_named_object(
            &g.name,
            g.unit_idx,
            g.addr,
            g.type_tag,
            g.array_size,
            &g.array_dims,
            g.fn_ptr_indirection,
            mem,
            0,
            budget,
        );
        self.apply_typedef_name(
            &mut v,
            g.unit_idx,
            g.typedef,
            g.type_tag,
            g.fn_ptr_indirection,
        );
        v
    }

    /// Name `var`'s type by the typedef its declaration spelled, keeping
    /// the pointer levels and array extent around it.
    fn apply_typedef_name(
        &self,
        var: &mut DebugVar,
        unit_idx: usize,
        typedef: Option<u32>,
        ty: i64,
        fn_ptr_indirection: i64,
    ) {
        let unit = self.debug.units.get(unit_idx);
        let Some((name, base_ty)) = typedef.and_then(|i| unit?.typedefs.get(&i)) else {
            return;
        };
        if fn_ptr_indirection > 0 {
            return;
        }
        let structs = self.unit_structs(unit_idx);
        let plain = types::format_type(ty, structs);
        if let (Some(spelled), Some(rest)) = (
            types::format_type_over(ty, name, *base_ty),
            var.type_name.strip_prefix(plain.as_str()),
        ) {
            var.type_name = format!("{spelled}{rest}");
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_vla_local(
        &self,
        cf: &StoredFrame,
        func: &FunctionSsa,
        unit_idx: usize,
        local: &DebugLocal,
        ptr_slot: i64,
        size_slot: i64,
        mem: &Memory,
        budget: &mut usize,
    ) -> DebugVar {
        let base_type =
            self.format_var_type(unit_idx, local.type_tag, 0, &[], local.fn_ptr_indirection);
        let ptr_addr = cf
            .slot_addr(func, ptr_slot)
            .and_then(|a| mem.peek_bytes(a, 8))
            .map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        // An SVE object's size is the vector length's (an eighth of it for
        // a predicate), which its declaration does not keep in a slot.
        let sve = self.sve_type(unit_idx, local.type_tag);
        let byte_size = match sve {
            Some(SveType::Vector { .. }) => Some(mem.sve_vl_bytes as u64),
            Some(SveType::Predicate) => Some(mem.sve_vl_bytes as u64 / 8),
            None => cf
                .slot_addr(func, size_slot)
                .and_then(|a| mem.peek_bytes(a, 8))
                .map(|b| u64::from_le_bytes(b.try_into().unwrap())),
        };
        let (Some(raw_ptr), Some(bytes)) = (ptr_addr, byte_size) else {
            return DebugVar::leaf(
                &local.name,
                format!("{base_type}[*]"),
                "<unavailable>",
                None,
            );
        };
        if raw_ptr == 0 {
            return DebugVar::leaf(
                &local.name,
                format!("{base_type}[*]"),
                "<uninitialized>",
                None,
            );
        }
        let base = host_index_u64(raw_ptr);
        if local.vla_high {
            let elem = types::pointee_ty(local.type_tag);
            let count = bytes.saturating_add(1).min(u64::from(u32::MAX)) as i64;
            return self.decode_array(
                &local.name,
                unit_idx,
                base,
                elem,
                &[count],
                0,
                mem,
                0,
                budget,
            );
        }
        if let Some(sve) = sve {
            let type_name = types::format_type(local.type_tag, self.unit_structs(unit_idx));
            return decode_sve(&local.name, type_name, sve, base, bytes, mem);
        }
        let elem_size = self.type_byte_size(unit_idx, local.type_tag);
        if elem_size == 0 {
            return DebugVar::leaf(
                &local.name,
                format!("{base_type}[*]"),
                format!("<vla, {bytes} bytes>"),
                Some(base),
            );
        }
        let count = (bytes / elem_size as u64).min(u64::from(u32::MAX)) as i64;
        let dims = [count];
        self.decode_array(
            &local.name,
            unit_idx,
            base,
            local.type_tag,
            &dims,
            local.fn_ptr_indirection,
            mem,
            0,
            budget,
        )
    }

    /// Lazily expand a pointer target or aggregate referenced by [`ExpandRef`].
    pub fn expand_value(&self, expand: &ExpandRef) -> Vec<DebugVar> {
        let Some(mem) = self.mem.as_ref() else {
            return Vec::new();
        };
        if expand.unit_idx >= self.debug.units.len() {
            return Vec::new();
        }
        let fn_ind = expand.fn_ptr_indirection.clamp(0, 16);
        let mut budget = MAX_TOTAL_NODES;
        if !expand.array_dims.is_empty() {
            if expand.array_dims.len() > MAX_EXPAND_DIMS
                || expand
                    .array_dims
                    .iter()
                    .any(|&d| d <= 0 || d > i64::from(u32::MAX))
            {
                return Vec::new();
            }
            let obj = self.decode_array(
                "",
                expand.unit_idx,
                expand.addr,
                expand.type_tag,
                &expand.array_dims,
                fn_ind,
                mem,
                0,
                &mut budget,
            );
            return obj.children;
        }
        let target = self.decode_named_object(
            "*",
            expand.unit_idx,
            expand.addr,
            expand.type_tag,
            0,
            &[],
            fn_ind,
            mem,
            0,
            &mut budget,
        );
        if !target.children.is_empty() {
            target.children
        } else {
            vec![target]
        }
    }

    /// The SVE type `ty` names, if it names one.
    fn sve_type(&self, unit_idx: usize, ty: i64) -> Option<SveType> {
        let bare = types::strip_unsigned(ty);
        if !types::is_struct_ty(bare) || types::struct_ptr_depth(bare) != 0 {
            return None;
        }
        self.unit_structs(unit_idx)
            .get(types::struct_id_of(bare))?
            .sve
    }

    fn unit_structs(&self, unit_idx: usize) -> &[StructDef] {
        self.debug
            .units
            .get(unit_idx)
            .map_or(&[], |u| u.structs.as_slice())
    }

    fn unit_enums(&self, unit_idx: usize) -> &[EnumDef] {
        self.debug
            .units
            .get(unit_idx)
            .map_or(&[], |u| u.enums.as_slice())
    }

    fn type_byte_size(&self, unit_idx: usize, ty: i64) -> usize {
        types::value_size(ty, self.unit_structs(unit_idx), self.target)
    }

    fn format_var_type(
        &self,
        unit_idx: usize,
        ty: i64,
        array_size: i64,
        array_dims: &[i64],
        fn_ptr_indirection: i64,
    ) -> String {
        let structs = self.unit_structs(unit_idx);
        let arr_suffix = format_array_dims(array_size, array_dims);
        if fn_ptr_indirection > 0 {
            let mut ret_ty = ty;
            for _ in 0..fn_ptr_indirection {
                if types::is_pointer_ty(ret_ty) {
                    ret_ty = types::pointee_ty(ret_ty);
                }
            }
            let ret = types::format_type(ret_ty, structs);
            let stars = "*".repeat(fn_ptr_indirection.min(16) as usize);
            return format!("{ret} ({stars}{arr_suffix})(...)");
        }
        let base = types::format_type(ty, structs);
        if !arr_suffix.is_empty() {
            return format!("{base}{arr_suffix}");
        }
        base
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_named_object(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        ty: i64,
        array_size: i64,
        array_dims: &[i64],
        fn_ptr_indirection: i64,
        mem: &Memory,
        depth: usize,
        budget: &mut usize,
    ) -> DebugVar {
        if array_size < 0
            || array_size > i64::from(u32::MAX)
            || array_dims.iter().any(|&d| d > i64::from(u32::MAX))
        {
            let type_name = self.format_var_type(unit_idx, ty, -1, &[], fn_ptr_indirection);
            return DebugVar::leaf(name, type_name, "[]", Some(addr));
        }
        if valid_array_dims(array_dims, array_size) {
            return self.decode_array(
                name,
                unit_idx,
                addr,
                ty,
                array_dims,
                fn_ptr_indirection,
                mem,
                depth,
                budget,
            );
        }
        if array_size > 0 {
            let dims = [array_size];
            return self.decode_array(
                name,
                unit_idx,
                addr,
                ty,
                &dims,
                fn_ptr_indirection,
                mem,
                depth,
                budget,
            );
        }
        if fn_ptr_indirection > 0 {
            return self.decode_fn_pointer(name, unit_idx, addr, ty, fn_ptr_indirection, mem);
        }
        if types::is_pointer_ty(ty) {
            return self.decode_pointer(name, unit_idx, addr, ty, mem);
        }
        let bare = types::strip_unsigned(ty);
        if types::is_struct_ty(bare) && types::struct_ptr_depth(bare) == 0 {
            let sid = types::struct_id_of(bare);
            let structs = self.unit_structs(unit_idx);
            if let Some(sd) = structs.get(sid) {
                if sd.name == "__int128" {
                    return self.decode_int128(name, unit_idx, addr, ty, mem);
                }
                if sd.is_vector {
                    return self.decode_vector(name, unit_idx, addr, ty, sd, mem, depth, budget);
                }
                if sd.is_array && sd.fields.len() == 1 {
                    let f = &sd.fields[0];
                    let array_size = if f.array_size <= 0 { -1 } else { f.array_size };
                    return self.decode_named_object(
                        name,
                        unit_idx,
                        addr,
                        f.ty,
                        array_size,
                        &f.array_dims,
                        f.fn_ptr_indirection,
                        mem,
                        depth,
                        budget,
                    );
                }
                return self.decode_struct(name, unit_idx, addr, ty, sd, mem, depth, budget);
            }
        }
        self.decode_scalar(name, unit_idx, addr, ty, mem)
    }

    fn decode_fn_pointer(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        ty: i64,
        indirection: i64,
        mem: &Memory,
    ) -> DebugVar {
        let type_name = self.format_var_type(unit_idx, ty, 0, &[], indirection);
        let Some(bytes) = mem.peek_bytes(addr, 8) else {
            return DebugVar::leaf(name, type_name, "<unreadable>", Some(addr));
        };
        let raw = i64::from_le_bytes(bytes.try_into().unwrap());
        let mut expand = None;
        let value = if raw == 0 {
            "NULL".to_string()
        } else if indirection == 1 {
            self.format_code_addr(raw)
        } else {
            if raw & (ssa::CODE_ADDR_MASK | ssa::IMPORT_ADDR_TAG) == 0 {
                let target_addr = host_index_u64(raw as u64);
                if mem.peek_bytes(target_addr, 8).is_some() {
                    expand = Some(ExpandRef {
                        unit_idx,
                        type_tag: types::pointee_ty(ty),
                        addr: target_addr,
                        array_dims: Vec::new(),
                        fn_ptr_indirection: indirection - 1,
                    });
                }
            }
            format!("0x{:x}", raw as u64)
        };
        DebugVar {
            name: name.to_string(),
            type_name,
            value,
            addr: Some(addr),
            children: Vec::new(),
            expand,
        }
    }

    fn format_code_addr(&self, raw: i64) -> String {
        if raw & ssa::IMPORT_ADDR_TAG != 0 {
            let idx = (raw & !ssa::IMPORT_ADDR_TAG) as usize;
            if let Some(name) = self.binding_names.get(idx) {
                return format!("&{name}");
            }
            return format!("0x{:x}", raw as u64);
        }
        let pos = ssa::CODE_ADDR_TAG | ssa::CODE_POSITION_TAG;
        if raw & pos == pos {
            return format!("0x{:x}", raw as u64);
        }
        let target_pc = if raw & ssa::CODE_ADDR_MASK != 0 {
            Some(host_index(raw & !ssa::CODE_ADDR_MASK))
        } else if host_index(raw) >= crate::c5::CODE_BASE {
            Some(host_index(raw) - crate::c5::CODE_BASE)
        } else {
            None
        };
        if let (Some(pc), Ok(funcs)) = (target_pc, self.ssa_funcs.as_ref())
            && let Some(&idx) = self.ent_pc_to_idx.get(&pc)
            && !funcs[idx].name.is_empty()
        {
            return format!("&{}", funcs[idx].name);
        }
        format!("0x{:x}", raw as u64)
    }

    fn decode_pointer(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        ty: i64,
        mem: &Memory,
    ) -> DebugVar {
        let type_name = self.format_var_type(unit_idx, ty, 0, &[], 0);
        let ptr_size = if types::is_ptr32_ty(ty) { 4 } else { 8 };
        let Some(bytes) = mem.peek_bytes(addr, ptr_size) else {
            return DebugVar::leaf(name, type_name, "<unreadable>", Some(addr));
        };
        let raw = if ptr_size == 4 {
            u64::from(u32::from_le_bytes(bytes.try_into().unwrap()))
        } else {
            u64::from_le_bytes(bytes.try_into().unwrap())
        };
        if raw == 0 {
            return DebugVar::leaf(name, type_name, "NULL", Some(addr));
        }
        let raw_i64 = raw as i64;
        if raw_i64 & (ssa::CODE_ADDR_MASK | ssa::IMPORT_ADDR_TAG) != 0 {
            return DebugVar::leaf(name, type_name, self.format_code_addr(raw_i64), Some(addr));
        }
        let target_addr = host_index_u64(raw);
        let pointee_ty = types::pointee_ty(ty);
        let is_void_ptr = types::is_void_ty(pointee_ty);

        // `char *` / `const char *` C-string preview.
        let bare_pointee = types::strip_unsigned(pointee_ty);
        let is_char_ptr = !is_void_ptr
            && !types::is_pointer_ty(pointee_ty)
            && types::enum_id_of(pointee_ty).is_none()
            && bare_pointee == Ty::Char as i64;
        if is_char_ptr && let Some(preview) = read_c_string_preview(mem, target_addr) {
            return DebugVar::leaf(name, type_name, format!("0x{raw:x} {preview}"), Some(addr));
        }

        let pointee_size = if is_void_ptr {
            0
        } else {
            self.type_byte_size(unit_idx, pointee_ty)
        };
        let can_read = pointee_size > 0 && mem.peek_bytes(target_addr, pointee_size).is_some();

        let mut value = format!("0x{raw:x}");
        let mut expand = None;
        if can_read {
            let is_agg = !types::is_pointer_ty(pointee_ty)
                && types::is_struct_ty(bare_pointee)
                && types::struct_ptr_depth(bare_pointee) == 0;
            if is_agg {
                expand = Some(ExpandRef {
                    unit_idx,
                    type_tag: pointee_ty,
                    addr: target_addr,
                    array_dims: Vec::new(),
                    fn_ptr_indirection: 0,
                });
            } else {
                let mut zero_budget = 0;
                let preview = self.decode_named_object(
                    "*",
                    unit_idx,
                    target_addr,
                    pointee_ty,
                    0,
                    &[],
                    0,
                    mem,
                    MAX_INLINE_DEPTH,
                    &mut zero_budget,
                );
                value = format!("0x{raw:x} (-> {})", preview.value);
                if types::is_pointer_ty(pointee_ty) {
                    expand = Some(ExpandRef {
                        unit_idx,
                        type_tag: pointee_ty,
                        addr: target_addr,
                        array_dims: Vec::new(),
                        fn_ptr_indirection: 0,
                    });
                }
            }
        }

        DebugVar {
            name: name.to_string(),
            type_name,
            value,
            addr: Some(addr),
            children: Vec::new(),
            expand,
        }
    }

    fn decode_int128(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        ty: i64,
        mem: &Memory,
    ) -> DebugVar {
        let type_name = self.format_var_type(unit_idx, ty, 0, &[], 0);
        let value = match mem.peek_bytes(addr, 16) {
            Some(b) => {
                let arr: [u8; 16] = b.try_into().unwrap();
                if types::is_unsigned_ty(ty) {
                    format!("{}", u128::from_le_bytes(arr))
                } else {
                    format!("{}", i128::from_le_bytes(arr))
                }
            }
            None => "<unreadable>".to_string(),
        };
        DebugVar::leaf(name, type_name, value, Some(addr))
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_vector(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        ty: i64,
        sd: &StructDef,
        mem: &Memory,
        depth: usize,
        budget: &mut usize,
    ) -> DebugVar {
        let type_name = self.format_var_type(unit_idx, ty, 0, &[], 0);
        let Some(f) = sd.fields.first() else {
            return DebugVar::leaf(name, type_name, "{}", Some(addr));
        };
        let count = f.array_size.max(0) as usize;
        let dims = [count as i64];
        let mut arr = self.decode_array(name, unit_idx, addr, f.ty, &dims, 0, mem, depth, budget);
        arr.type_name = type_name;
        arr
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_array(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        elem_ty: i64,
        dims: &[i64],
        fn_ptr_indirection: i64,
        mem: &Memory,
        depth: usize,
        budget: &mut usize,
    ) -> DebugVar {
        let type_name = if dims.len() >= 2 {
            self.format_var_type(unit_idx, elem_ty, 0, dims, fn_ptr_indirection)
        } else {
            self.format_var_type(
                unit_idx,
                elem_ty,
                dims.first().copied().unwrap_or(0).max(0),
                &[],
                fn_ptr_indirection,
            )
        };
        let outer = usize::try_from(
            dims.first()
                .copied()
                .unwrap_or(0)
                .clamp(0, i64::from(u32::MAX)),
        )
        .unwrap_or(0);
        let tail = if dims.len() > 1 { &dims[1..] } else { &[] };
        let elem_size = self.type_byte_size(unit_idx, elem_ty).max(1);
        let row_elems: usize = tail.iter().fold(1usize, |acc, &d| {
            let n = usize::try_from(d.clamp(0, i64::from(u32::MAX))).unwrap_or(usize::MAX);
            acc.saturating_mul(n)
        });
        let stride = elem_size.saturating_mul(row_elems);

        // `char[N]` string summary.
        let bare = types::strip_unsigned(elem_ty);
        let is_char_arr = tail.is_empty()
            && !types::is_pointer_ty(elem_ty)
            && !types::is_void_ty(elem_ty)
            && types::enum_id_of(elem_ty).is_none()
            && bare == Ty::Char as i64;
        let char_preview = if is_char_arr && outer > 0 {
            read_char_array_preview(mem, addr, outer)
        } else {
            None
        };

        if depth >= MAX_INLINE_DEPTH || *budget == 0 {
            let value = if let Some(s) = char_preview {
                s
            } else if outer == 0 {
                "[]".to_string()
            } else {
                format!("[... ({outer})]")
            };
            let expand = if outer > 0 && dims.len() <= MAX_EXPAND_DIMS {
                Some(ExpandRef {
                    unit_idx,
                    type_tag: elem_ty,
                    addr,
                    array_dims: dims.to_vec(),
                    fn_ptr_indirection,
                })
            } else {
                None
            };
            return DebugVar {
                name: name.to_string(),
                type_name,
                value,
                addr: Some(addr),
                children: Vec::new(),
                expand,
            };
        }

        let max_iter = outer.min(MAX_DISPLAY_ELEMS);
        let mut children = Vec::new();
        let mut summary_parts = Vec::new();

        for i in 0..max_iter {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            let elem_addr = addr.saturating_add(i.saturating_mul(stride));
            let elem_name = format!("[{i}]");
            let child = if tail.is_empty() {
                self.decode_named_object(
                    &elem_name,
                    unit_idx,
                    elem_addr,
                    elem_ty,
                    0,
                    &[],
                    fn_ptr_indirection,
                    mem,
                    depth + 1,
                    budget,
                )
            } else {
                self.decode_array(
                    &elem_name,
                    unit_idx,
                    elem_addr,
                    elem_ty,
                    tail,
                    fn_ptr_indirection,
                    mem,
                    depth + 1,
                    budget,
                )
            };
            if char_preview.is_none() && i < MAX_SUMMARY_ELEMS {
                summary_parts.push(child.value.clone());
            }
            children.push(child);
        }
        if outer > children.len() {
            children.push(DebugVar::leaf(
                format!("... ({} more)", outer - children.len()),
                "",
                "",
                None,
            ));
        }

        let value = if let Some(s) = char_preview {
            s
        } else if outer == 0 {
            "[]".to_string()
        } else if summary_parts.len() < outer {
            if summary_parts.is_empty() {
                format!("[... ({outer})]")
            } else {
                format!("[{}, ... ({outer})]", summary_parts.join(", "))
            }
        } else {
            format!("[{}]", summary_parts.join(", "))
        };

        DebugVar {
            name: name.to_string(),
            type_name,
            value,
            addr: Some(addr),
            children,
            expand: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_struct(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        ty: i64,
        sd: &StructDef,
        mem: &Memory,
        depth: usize,
        budget: &mut usize,
    ) -> DebugVar {
        let type_name = self.format_var_type(unit_idx, ty, 0, &[], 0);
        if !sd.is_complete {
            return DebugVar::leaf(name, type_name, "<incomplete>", Some(addr));
        }
        let string_preview = read_slice_string_preview(sd, addr, mem);
        let fields = self.shown_fields(unit_idx, sd, addr, mem);
        let total_fields = fields.len();
        if depth >= MAX_INLINE_DEPTH || *budget == 0 {
            let value = if let Some(s) = string_preview {
                s
            } else if total_fields == 0 {
                "{}".to_string()
            } else {
                "{...}".to_string()
            };
            let expand = if total_fields > 0 {
                Some(ExpandRef {
                    unit_idx,
                    type_tag: ty,
                    addr,
                    array_dims: Vec::new(),
                    fn_ptr_indirection: 0,
                })
            } else {
                None
            };
            return DebugVar {
                name: name.to_string(),
                type_name,
                value,
                addr: Some(addr),
                children: Vec::new(),
                expand,
            };
        }

        let mut children = Vec::new();
        let mut summary_parts = Vec::new();

        for (idx, field) in fields.into_iter().take(MAX_DISPLAY_FIELDS).enumerate() {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            let child = self.decode_struct_field(unit_idx, addr, field, mem, depth + 1, budget);
            if idx < MAX_SUMMARY_FIELDS {
                summary_parts.push(format!("{} = {}", field.name, child.value));
            }
            children.push(child);
        }
        if total_fields > children.len() {
            children.push(DebugVar::leaf(
                format!("... ({} more)", total_fields - children.len()),
                "",
                "",
                None,
            ));
        }

        let value = if let Some(s) = string_preview {
            s
        } else if total_fields == 0 {
            "{}".to_string()
        } else if summary_parts.len() < total_fields {
            if summary_parts.is_empty() {
                "{...}".to_string()
            } else {
                format!("{{ {}, ... }}", summary_parts.join(", "))
            }
        } else {
            format!("{{ {} }}", summary_parts.join(", "))
        };

        DebugVar {
            name: name.to_string(),
            type_name,
            value,
            addr: Some(addr),
            children,
            expand: None,
        }
    }

    /// The members of the aggregate at `addr` a value has: all of them,
    /// or of a tagged union the tag and the member it selects.
    fn shown_fields<'s>(
        &self,
        unit_idx: usize,
        sd: &'s StructDef,
        addr: usize,
        mem: &Memory,
    ) -> Vec<&'s StructField> {
        let Some(tag) = sd.fields.first().filter(|_| sd.tagged) else {
            return sd.fields.iter().collect();
        };
        let selected = mem
            .peek_bytes(addr.saturating_add(tag.offset), 4)
            .map(|b| i64::from(u32::from_le_bytes(b.try_into().unwrap())))
            .and_then(|value| {
                let id = types::enum_id_of(tag.ty)?;
                let ed = self
                    .unit_enums(unit_idx)
                    .iter()
                    .find(|e| e.tag_id == Some(id))?;
                ed.constants
                    .iter()
                    .find(|&&(_, v)| v == value)
                    .map(|(n, _)| n)
            });
        let member = selected.and_then(|n| sd.fields[1..].iter().find(|f| &f.name == n));
        core::iter::once(tag).chain(member).collect()
    }

    fn decode_struct_field(
        &self,
        unit_idx: usize,
        struct_addr: usize,
        field: &StructField,
        mem: &Memory,
        depth: usize,
        budget: &mut usize,
    ) -> DebugVar {
        let field_addr = struct_addr.saturating_add(field.offset);
        if field.bit_width > 0 {
            return self.decode_bitfield(unit_idx, field_addr, field, mem);
        }
        let mut var = self.decode_named_object(
            &field.name,
            unit_idx,
            field_addr,
            field.ty,
            field.array_size,
            &field.array_dims,
            field.fn_ptr_indirection,
            mem,
            depth,
            budget,
        );
        let typedef = field.decl_spelling.typedef;
        self.apply_typedef_name(
            &mut var,
            unit_idx,
            typedef,
            field.ty,
            field.fn_ptr_indirection,
        );
        var
    }

    fn decode_bitfield(
        &self,
        unit_idx: usize,
        unit_addr: usize,
        field: &StructField,
        mem: &Memory,
    ) -> DebugVar {
        let base_type = self.format_var_type(unit_idx, field.ty, 0, &[], 0);
        let type_name = format!("{base_type} : {}", field.bit_width);
        let start_byte = (field.bit_offset / 8) as usize;
        let bit_in_byte = field.bit_offset % 8;
        let width = field.bit_width.min(128);
        let byte_len = ((bit_in_byte + width) as usize).div_ceil(8).clamp(1, 17);
        let value = match mem.peek_bytes(unit_addr.saturating_add(start_byte), byte_len) {
            Some(bytes) => {
                let mut val = 0u128;
                for bit in 0..width {
                    let total_bit = bit_in_byte + bit;
                    let b = bytes[(total_bit / 8) as usize];
                    if (b >> (total_bit % 8)) & 1 != 0 {
                        val |= 1u128 << bit;
                    }
                }
                if types::strip_unsigned(field.ty) == Ty::Bool as i64 {
                    if val != 0 {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    }
                } else if types::is_unsigned_ty(field.ty) || width == 0 {
                    format!("{val}")
                } else if width == 128 {
                    format!("{}", val as i128)
                } else {
                    let sign_bit = 1u128 << (width - 1);
                    let signed = if (val & sign_bit) != 0 {
                        (val | !((1u128 << width) - 1)) as i128
                    } else {
                        val as i128
                    };
                    format!("{signed}")
                }
            }
            None => "<unreadable>".to_string(),
        };
        DebugVar::leaf(&field.name, type_name, value, Some(unit_addr))
    }

    fn decode_scalar(
        &self,
        name: &str,
        unit_idx: usize,
        addr: usize,
        ty: i64,
        mem: &Memory,
    ) -> DebugVar {
        let type_name = self.format_var_type(unit_idx, ty, 0, &[], 0);
        if types::is_long_double_scalar(ty) {
            let value = self.read_long_double(addr, mem);
            return DebugVar::leaf(name, type_name, value, Some(addr));
        }
        let bare = types::strip_unsigned(ty);
        let unsigned = types::is_unsigned_ty(ty);
        let value = if bare == Ty::Bool as i64 {
            match mem.peek_bytes(addr, 1) {
                Some(&[0]) => "false".to_string(),
                Some(&[1]) => "true".to_string(),
                Some(&[b]) => format!("true ({b})"),
                _ => "<unreadable>".to_string(),
            }
        } else if bare == Ty::Float as i64 {
            match mem.peek_bytes(addr, 4) {
                Some(b) => format!("{}", f32::from_le_bytes(b.try_into().unwrap())),
                None => "<unreadable>".to_string(),
            }
        } else if bare == Ty::Double as i64 {
            match mem.peek_bytes(addr, 8) {
                Some(b) => format!("{}", f64::from_le_bytes(b.try_into().unwrap())),
                None => "<unreadable>".to_string(),
            }
        } else if bare == Ty::Char as i64 && types::enum_id_of(ty).is_none() {
            match mem.peek_bytes(addr, 1) {
                Some(&[b]) => {
                    let num = if unsigned {
                        format!("{b}")
                    } else {
                        format!("{}", b as i8)
                    };
                    if let Some(lit) = format_char_literal(b) {
                        format!("{num} ({lit})")
                    } else {
                        num
                    }
                }
                _ => "<unreadable>".to_string(),
            }
        } else {
            let size = self.type_byte_size(unit_idx, ty);
            match mem.peek_bytes(addr, size) {
                Some(bytes) => {
                    let enum_val = if unsigned {
                        read_unsigned_int(bytes) as i64
                    } else {
                        read_signed_int(bytes)
                    };
                    if let Some(enum_name) = self.format_enum_constant(unit_idx, ty, enum_val) {
                        enum_name
                    } else if unsigned {
                        format!("{}", read_unsigned_int(bytes))
                    } else {
                        format!("{}", read_signed_int(bytes))
                    }
                }
                None => "<unreadable>".to_string(),
            }
        };

        DebugVar::leaf(name, type_name, value, Some(addr))
    }

    fn format_enum_constant(&self, unit_idx: usize, ty: i64, val: i64) -> Option<String> {
        let id = types::enum_id_of(ty)?;
        let enums = self.unit_enums(unit_idx);
        let ed = enums.iter().find(|e| e.tag_id == Some(id)).or_else(|| {
            let tag = self.unit_structs(unit_idx).get(id)?;
            (!tag.name.is_empty())
                .then(|| enums.iter().find(|e| e.name == tag.name))
                .flatten()
        })?;
        let (cname, _) = ed.constants.iter().find(|&&(_, v)| v == val)?;
        if types::is_unsigned_ty(ty) {
            Some(format!("{cname} ({})", val as u64))
        } else {
            Some(format!("{cname} ({val})"))
        }
    }

    fn read_long_double(&self, addr: usize, mem: &Memory) -> String {
        match self.target.long_double() {
            LongDoubleKind::F64 => match mem.peek_bytes(addr, 8) {
                Some(b) => format!("{}", f64::from_le_bytes(b.try_into().unwrap())),
                None => "<unreadable>".to_string(),
            },
            LongDoubleKind::X87 => match mem.peek_bytes(addr, 10) {
                Some(b) => {
                    let frac = u64::from_le_bytes(b[0..8].try_into().unwrap());
                    let sign_exp = u16::from_le_bytes(b[8..10].try_into().unwrap());
                    format!("{}", f64::from_bits(softfp::f80_to_f64(frac, sign_exp)))
                }
                None => "<unreadable>".to_string(),
            },
            LongDoubleKind::Binary128 => match mem.peek_bytes(addr, 16) {
                Some(b) => {
                    let lo = u64::from_le_bytes(b[0..8].try_into().unwrap());
                    let hi = u64::from_le_bytes(b[8..16].try_into().unwrap());
                    format!("{}", f64::from_bits(softfp::f128_to_f64(lo, hi)))
                }
                None => "<unreadable>".to_string(),
            },
        }
    }
}

fn prepare_and_enter_call<'a>(
    prog: &SsaProgram<'a>,
    mem: &mut Memory,
    cf: &mut StoredFrame,
    callee: usize,
    v: ValueId,
    call: &CallOperands,
    call_src: Option<(u32, u32)>,
) -> Result<Frame<'a>, C5Error> {
    let func = &prog.funcs[cf.func_idx];
    let frame = cf.take_frame(func);
    let setup = (|| -> Result<(Vec<i64>, usize, CallLink), C5Error> {
        let mut arg_vals =
            ssa::collect_call_args(&frame, mem, &call.args, &call.arg_aggs, call.fixed_args)?;
        let copies = ssa::pass_sve_args(&frame, mem, &call.args, &mut arg_vals)?;
        let link = frame.link_to(callee, v);
        Ok((arg_vals, copies, link))
    })();
    cf.put_frame(frame);
    let (arg_vals, copies, link) = setup?;
    let next = match ssa::enter_frame(prog, mem, link, &arg_vals, &call.arg_aggs, Vec::new()) {
        Ok(frame) => frame,
        Err(e) => {
            mem.release_frame(copies);
            return Err(e);
        }
    };
    cf.call_loc = call_src.or(cf.cur_loc);
    cf.inst_pos += 1;
    cf.pending_call = Some((v, copies, call.ret_agg, call.ret_slot_local));
    Ok(next)
}

/// An SVE value of `bytes` bytes at `addr`, lane by lane: a vector's
/// elements, a predicate's bytes (one bit for each byte of a vector).
fn decode_sve(
    name: &str,
    type_name: String,
    sve: SveType,
    addr: usize,
    bytes: u64,
    mem: &Memory,
) -> DebugVar {
    let (lane, kind) = match sve {
        SveType::Vector { size, kind } => (1usize << size, Some(kind)),
        SveType::Predicate => (1, None),
    };
    let count = usize::try_from(bytes).unwrap_or(usize::MAX) / lane;
    let mut children = Vec::new();
    for i in 0..count.min(MAX_DISPLAY_ELEMS) {
        let at = addr.saturating_add(i * lane);
        let value = mem
            .peek_bytes(at, lane)
            .map_or_else(|| "<unreadable>".to_string(), |b| format_lane(b, kind));
        children.push(DebugVar::leaf(format!("[{i}]"), "", value, Some(at)));
    }
    let mut parts: Vec<&str> = (children.iter().take(MAX_SUMMARY_ELEMS))
        .map(|c| c.value.as_str())
        .collect();
    if count > parts.len() {
        parts.push("...");
    }
    let value = format!("[{}]", parts.join(", "));
    if count > children.len() {
        let more = format!("... ({} more)", count - children.len());
        children.push(DebugVar::leaf(more, "", "", None));
    }
    DebugVar {
        name: name.to_string(),
        type_name,
        value,
        addr: Some(addr),
        children,
        expand: None,
    }
}

/// One SVE lane: an element of `kind`, or a predicate byte when `None`.
/// A 16-bit floating-point lane shows its bits.
fn format_lane(bytes: &[u8], kind: Option<SveElem>) -> String {
    match (kind, bytes.len()) {
        (Some(SveElem::Signed), _) => read_signed_int(bytes).to_string(),
        (Some(SveElem::Unsigned), _) => read_unsigned_int(bytes).to_string(),
        (Some(SveElem::Float), 4) => f32::from_le_bytes(bytes.try_into().unwrap()).to_string(),
        (Some(SveElem::Float), 8) => f64::from_le_bytes(bytes.try_into().unwrap()).to_string(),
        _ => format!("{:#x}", read_unsigned_int(bytes)),
    }
}

fn valid_array_dims(dims: &[i64], array_size: i64) -> bool {
    if dims.len() < 2 || dims.iter().any(|&d| d <= 0 || d > i64::from(u32::MAX)) {
        return false;
    }
    let Some(prod) = dims.iter().try_fold(1i64, |acc, &d| acc.checked_mul(d)) else {
        return false;
    };
    if array_size == 0 {
        prod <= i64::from(u32::MAX)
    } else {
        prod == array_size
    }
}

fn format_array_dims(array_size: i64, array_dims: &[i64]) -> String {
    if array_size < 0 || array_size > i64::from(u32::MAX) {
        return "[]".to_string();
    }
    if valid_array_dims(array_dims, array_size) {
        let mut s = String::new();
        for &d in array_dims {
            s.push_str(&format!("[{d}]"));
        }
        return s;
    }
    if array_size > 0 {
        return format!("[{array_size}]");
    }
    String::new()
}

fn read_unsigned_int(bytes: &[u8]) -> u64 {
    match bytes.len() {
        1 => u64::from(bytes[0]),
        2 => u64::from(u16::from_le_bytes(bytes.try_into().unwrap())),
        4 => u64::from(u32::from_le_bytes(bytes.try_into().unwrap())),
        8 => u64::from_le_bytes(bytes.try_into().unwrap()),
        _ => 0,
    }
}

fn read_signed_int(bytes: &[u8]) -> i64 {
    match bytes.len() {
        1 => i64::from(bytes[0] as i8),
        2 => i64::from(i16::from_le_bytes(bytes.try_into().unwrap())),
        4 => i64::from(i32::from_le_bytes(bytes.try_into().unwrap())),
        8 => i64::from_le_bytes(bytes.try_into().unwrap()),
        _ => 0,
    }
}

fn format_char_literal(b: u8) -> Option<String> {
    match b {
        0 => Some("'\\0'".to_string()),
        b'\n' => Some("'\\n'".to_string()),
        b'\r' => Some("'\\r'".to_string()),
        b'\t' => Some("'\\t'".to_string()),
        b'\\' => Some("'\\\\'".to_string()),
        b'\'' => Some("'\\''".to_string()),
        0x20..=0x7e => Some(format!("'{}'", b as char)),
        _ => None,
    }
}

fn escape_bytes_preview(bytes: &[u8], truncated: bool) -> String {
    let mut out = String::from("\"");
    for &b in bytes {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x20..=0x7e => out.push(b as char),
            _ => out.push_str(&format!("\\x{b:02x}")),
        }
    }
    if truncated {
        out.push_str("...");
    }
    out.push('"');
    out
}

fn read_c_string_preview(mem: &Memory, addr: usize) -> Option<String> {
    let mut buf = Vec::new();
    let mut truncated = false;
    for i in 0..=MAX_STRING_PREVIEW {
        let &[b] = mem.peek_bytes(addr.checked_add(i)?, 1)? else {
            return None;
        };
        if b == 0 {
            break;
        }
        if i == MAX_STRING_PREVIEW {
            truncated = true;
            break;
        }
        buf.push(b);
    }
    Some(escape_bytes_preview(&buf, truncated))
}

fn read_slice_string_preview(sd: &StructDef, addr: usize, mem: &Memory) -> Option<String> {
    if !sd.string_view {
        return None;
    }
    let ptr_bytes = mem.peek_bytes(addr, 8)?;
    let len_bytes = mem.peek_bytes(addr.checked_add(8)?, 8)?;
    let raw_ptr = u64::from_le_bytes(ptr_bytes.try_into().unwrap());
    let raw_len = u64::from_le_bytes(len_bytes.try_into().unwrap());
    if raw_len == 0 {
        return Some("\"\"".to_string());
    }
    if raw_ptr == 0 {
        return None;
    }
    let data_addr = host_index_u64(raw_ptr);
    let show = raw_len.min(MAX_STRING_PREVIEW as u64) as usize;
    let bytes = mem.peek_bytes(data_addr, show)?;
    Some(escape_bytes_preview(
        bytes,
        raw_len > MAX_STRING_PREVIEW as u64,
    ))
}

fn read_char_array_preview(mem: &Memory, addr: usize, len: usize) -> Option<String> {
    let cap = len.min(MAX_STRING_PREVIEW);
    let bytes = mem.peek_bytes(addr, cap)?;
    let nul = bytes.iter().position(|&b| b == 0);
    let slice = match nul {
        Some(pos) => &bytes[..pos],
        None => bytes,
    };
    let printable = slice
        .iter()
        .all(|&b| (0x20..=0x7e).contains(&b) || matches!(b, b'\n' | b'\r' | b'\t'));
    if !printable {
        return None;
    }
    let truncated = nul.is_none() && len > MAX_STRING_PREVIEW;
    Some(escape_bytes_preview(slice, truncated))
}
